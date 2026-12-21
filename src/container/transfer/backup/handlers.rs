use std::pin::Pin;

use actix_web::{Responder, post, web};
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::{
    cli::{body::Body, post as cli_post},
    common::{
        btrfs::{receive as btrfs_receive, send as btrfs_send},
        file::{create_folder, shift},
        path::get_scoped_path,
        response::{ResponseBody, ResponseError, ResponseResult, command_response},
    },
    container::transfer::cli::{ReceiveArgs, SendArgs},
    container::{
        handlers::ensure_initialized,
        transfer::backup::models::{Compression, ReceiveQuery, SendData, SendQuery},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn receive_cli(
    container: &str,
    args: &ReceiveArgs,
    body: Body,
) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["container", container, "transfer", "backup", "receive"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if let Some(compression) = &args.compression {
        argv.push(format!("--compression={compression}"));
    }

    cli_post(body, argv, Default::default()).await
}

pub async fn send_cli(container: &str, args: &SendArgs) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["container", container, "transfer", "backup", "send"]
        .into_iter()
        .map(str::to_string)
        .collect();
    for backup in &args.send {
        argv.push(format!("--send={backup}"));
    }
    for backup in &args.common {
        argv.push(format!("--common={backup}"));
    }
    argv.push(format!("--receive={}", args.receive));
    if let Some(compression) = &args.compression {
        argv.push(format!("--compression={compression}"));
    }
    if let Some(level) = args.compression_level {
        argv.push(format!("--compression-level={level}"));
    }

    cli_post(Body::None, argv, Default::default()).await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[post("/receive")]
async fn receive_endpoint(
    path: web::Path<String>,
    query: web::Query<ReceiveQuery>,
    payload: web::Payload,
) -> ResponseResult<impl Responder> {
    let container = path.into_inner();
    let args = ReceiveArgs {
        compression: query
            .into_inner()
            .compression
            .map(|compression| match compression {
                Compression::Zstd => "zstd".to_string(),
            }),
    };

    use futures::StreamExt;
    use tokio_util::io::StreamReader;
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    let body = Body::Stream(Box::pin(StreamReader::new(stream)));

    receive_cli(&container, &args, body)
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
    body: Body,
) -> ResponseResult<ResponseBody> {
    match command {
        crate::container::transfer::cli::TransferBackupCommand::Receive(args) => {
            receive(container, args, body).await?;
            Ok(ResponseBody::empty())
        }
        crate::container::transfer::cli::TransferBackupCommand::Send(args) => {
            send(container, args).await?;
            Ok(ResponseBody::empty())
        }
    }
}

async fn receive(name: &str, args: &ReceiveArgs, body: Body) -> ResponseResult<()> {
    ensure_initialized(name).await?;

    let path = get_scoped_path(&["container", name], &["backup"]);
    create_folder(&path).await?;
    shift(&path, "foreign").await?;

    let reader = body.into_reader()?;
    let received: Pin<Box<dyn AsyncRead + Unpin>> = match args.compression.as_deref() {
        Some("zstd") => Box::pin(async_compression::tokio::bufread::ZstdDecoder::new(
            tokio::io::BufReader::new(reader),
        )),
        Some(other) => {
            return Err(ResponseError::new(format!(
                "Unknown compression {other}. Supported: zstd."
            )));
        }
        None => Box::pin(reader),
    };

    use futures::StreamExt;
    use tokio_util::io::ReaderStream;
    let stream = ReaderStream::new(received)
        .map(|chunk| chunk.map(|bytes| bytes).map_err(|e| e.to_string()));
    btrfs_receive(&path, stream).await?;
    Ok(())
}

async fn send(name: &str, args: &SendArgs) -> ResponseResult<()> {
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
    let response_body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(ResponseError::new(format!(
            "Receive endpoint {} returned {status}: {response_body}",
            args.receive
        )));
    }

    let receive_job: crate::common::command::ResponseCommand =
        serde_json::from_str(&response_body).map_err(|e| {
            ResponseError::new(format!(
                "Receive endpoint {} returned success but response was not a command id: {e}: {response_body}",
                args.receive
            ))
        })?;
    // Stable marker for clients: poll source logs for this line, then poll the
    // destination receive job for real transfer/apply progress and outcome.
    log::info!("destination_receive_job={}", receive_job.id);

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

    Ok(())
}
