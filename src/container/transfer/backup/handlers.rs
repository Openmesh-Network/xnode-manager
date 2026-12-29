use std::pin::Pin;


use tokio::io::{AsyncRead, AsyncReadExt};

use crate::{
    cli::{body::Body, registry::StreamBody},
    common::{
        btrfs::{receive as btrfs_receive, send as btrfs_send},
        file::{create_folder, shift},
        path::get_scoped_path,
        response::{ResponseBody, ResponseError, ResponseResult},
    },
};

use super::super::super::handlers::ensure_initialized;
use super::{
    Path as ModulePath,
    models::{Compression, ReceiveQuery, SendQuery},
};

#[xnode_manager_macros::post("receive")]
pub async fn receive_endpoint(
    path: ModulePath,
    query: ReceiveQuery,
    body: StreamBody,
) -> ResponseResult<ResponseBody> {
    receive(&path.container, &query, body.0).await?;
    Ok(ResponseBody::empty())
}

#[xnode_manager_macros::post("send")]
pub async fn send_endpoint(
    path: ModulePath,
    query: SendQuery,
) -> ResponseResult<ResponseBody> {
    send(&path.container, &query).await?;
    Ok(ResponseBody::empty())
}


async fn receive(name: &str, args: &ReceiveQuery, body: Body) -> ResponseResult<()> {
    ensure_initialized(name).await?;

    let path = get_scoped_path(&["container", name], &["backup"]);
    create_folder(&path).await?;
    shift(&path, "foreign").await?;

    let reader = body.into_reader()?;
    let received: Pin<Box<dyn AsyncRead + Unpin>> = match args.compression {
        Some(Compression::Zstd) => {
            Box::pin(async_compression::tokio::bufread::ZstdDecoder::new(
                tokio::io::BufReader::new(reader),
            ))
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

async fn send(name: &str, args: &SendQuery) -> ResponseResult<()> {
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

    let body = match args.compression {
        Some(Compression::Zstd) => {
            let encoder = match args.compression_level {
                Some(level) => {
                    ZstdEncoder::with_quality(StreamReader::new(stream), Level::Precise(level))
                }
                None => ZstdEncoder::new(StreamReader::new(stream)),
            };
            Body::wrap_stream(ReaderStream::new(encoder))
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
