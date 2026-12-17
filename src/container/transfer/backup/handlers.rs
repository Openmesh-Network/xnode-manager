use std::pin::Pin;

use actix_web::{Responder, post, web};
use futures::Stream;
use tokio::io::AsyncReadExt;

use crate::{
    cli::{DATADIR_BTRFS, DATADIR_SYSTEMD_BTRFS, Target, post as cli_post, post_plan},
    container::transfer::cli::{ReceiveArgs, SendArgs},
    common::{
        btrfs::{receive as btrfs_receive, send as btrfs_send},
        file::{create_folder, shift},
        path::get_scoped_path,
        response::{ResponseError, ResponseResult, command_response},
    },
    container::{handlers::ensure_initialized, transfer::backup::models::{Compression, ReceiveQuery, SendData, SendQuery}},
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn receive_cli(
    container: &str,
    args: &ReceiveArgs,
    body: Vec<u8>,
) -> ResponseResult<String> {
    let mut argv = vec!["container", container, "transfer", "backup", "receive"];
    if let Some(compression) = &args.compression {
        argv.extend(["--compression", compression]);
    }

    let plan = post_plan(
        format!("container-transfer-receive-{container}"),
        Target::Host,
        DATADIR_SYSTEMD_BTRFS,
        true,
    );
    cli_post(plan, Some(body), argv).await
}

pub async fn send_cli(container: &str, args: &SendArgs) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["container", container, "transfer", "backup", "send"]
        .into_iter()
        .map(str::to_string)
        .collect();
    for backup in &args.send {
        argv.push("--send".to_string());
        argv.push(backup.clone());
    }
    for backup in &args.common {
        argv.push("--common".to_string());
        argv.push(backup.clone());
    }
    argv.push("--receive".to_string());
    argv.push(args.receive.clone());
    if let Some(compression) = &args.compression {
        argv.push("--compression".to_string());
        argv.push(compression.clone());
    }
    if let Some(level) = args.compression_level {
        argv.push("--compression-level".to_string());
        argv.push(level.to_string());
    }

    let plan = post_plan(
        format!("container-transfer-send-{container}"),
        Target::Host,
        DATADIR_BTRFS,
        false,
    );
    cli_post(plan, None, argv).await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[post("/receive")]
async fn receive_endpoint(
    path: web::Path<String>,
    query: web::Query<ReceiveQuery>,
    body: web::Bytes,
) -> ResponseResult<impl Responder> {
    let container = path.into_inner();
    let compression = query.into_inner().compression.map(|compression| match compression {
        Compression::Zstd => "zstd".to_string(),
    });

    receive_cli(
        &container,
        &ReceiveArgs { compression },
        body.to_vec(),
    )
    .await
    .map(command_response)
}

#[post("/send")]
async fn send_endpoint(
    path: web::Path<String>,
    query: web::Query<SendQuery>,
    data: web::Json<SendData>,
) -> ResponseResult<impl Responder> {
    let container = path.into_inner();
    let query = query.into_inner();
    let data = data.into_inner();

    let args = SendArgs {
        send: data.send,
        common: data.common.unwrap_or_default(),
        receive: data.receive,
        compression: query.compression.map(|compression| match compression {
            Compression::Zstd => "zstd".to_string(),
        }),
        compression_level: query.compression_level,
    };

    send_cli(&container, &args).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(
    container: &str,
    command: &crate::container::transfer::cli::TransferBackupCommand,
    body: &[u8],
) -> ResponseResult<Vec<u8>> {
    match command {
        crate::container::transfer::cli::TransferBackupCommand::Receive(args) => {
            receive(container, args, body).await
        }
        crate::container::transfer::cli::TransferBackupCommand::Send(args) => send(container, args).await,
    }
}

async fn receive(
    name: &str,
    args: &ReceiveArgs,
    body: &[u8],
) -> ResponseResult<Vec<u8>> {
    ensure_initialized(name).await?;

    let path = get_scoped_path(&["container", name], &["backup"]);
    create_folder(&path).await?;
    shift(&path, "foreign").await?;

    let body = match args.compression.as_deref() {
        Some("zstd") => decompress_zstd(body).await?,
        Some(other) => {
            return Err(ResponseError::new(format!(
                "Unknown compression {other}. Supported: zstd."
            )));
        }
        None => body.to_vec(),
    };

    let stream: Pin<Box<dyn Stream<Item = std::io::Result<actix_web::web::Bytes>> + Send>> =
        Box::pin(futures::stream::once(async move {
            Ok::<_, std::io::Error>(actix_web::web::Bytes::from(body))
        }));

    btrfs_receive(&path, stream).await?;
    Ok(vec![])
}

async fn send(name: &str, args: &SendArgs) -> ResponseResult<Vec<u8>> {
    ensure_initialized(name).await?;

    let scope = ["container", name];
    let subvolumes: Vec<_> = args
        .send
        .iter()
        .map(|backup| get_scoped_path(&scope, &["backup", backup]))
        .collect();
    let common: Vec<_> = args
        .common
        .iter()
        .map(|backup| get_scoped_path(&scope, &["backup", backup]))
        .collect();

    let (stream, mut child) = btrfs_send(subvolumes, common).await?;

    use async_compression::{Level, tokio::bufread::ZstdEncoder};
    use reqwest::Body;
    use tokio_util::io::{ReaderStream, StreamReader};

    let body = match args.compression.as_deref() {
        Some("zstd") => {
            let encoder = match args.compression_level {
                Some(level) => {
                    ZstdEncoder::with_quality(StreamReader::new(stream), Level::Precise(level))
                }
                None => ZstdEncoder::new(StreamReader::new(stream)),
            };
            Body::wrap_stream(ReaderStream::new(encoder))
        }
        Some(other) => {
            return Err(ResponseError::new(format!(
                "Unknown compression {other}. Supported: zstd."
            )));
        }
        None => Body::wrap_stream(stream),
    };

    let response = reqwest::Client::new()
        .post(&args.receive)
        .body(body)
        .send()
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Failed to stream to receive endpoint {}: {e}",
                args.receive
            ))
        })?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(ResponseError::new(format!(
            "Receive endpoint {} returned {status}: {body}",
            args.receive
        )));
    }

    let status = child
        .wait()
        .await
        .map_err(|e| ResponseError::new(format!("btrfs send process error: {e}")))?;

    if !status.success() {
        let mut logs = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.read_to_string(&mut logs).await;
        }
        return Err(ResponseError::new(format!(
            "btrfs send process failed: {code:?} {logs}",
            code = status.code()
        )));
    }

    Ok(vec![])
}

async fn decompress_zstd(body: &[u8]) -> ResponseResult<Vec<u8>> {
    use async_compression::tokio::bufread::ZstdDecoder;

    let mut decoder = ZstdDecoder::new(tokio::io::BufReader::new(body));
    let mut output = Vec::new();
    decoder.read_to_end(&mut output).await.map_err(|e| {
        ResponseError::new(format!("Could not decompress zstd backup stream: {e}"))
    })?;

    Ok(output)
}
