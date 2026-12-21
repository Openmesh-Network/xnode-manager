use actix_web::{Responder, get, post, web};
use futures::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    cli::body::Body,
    common::{
        response::{ResponseResult, command_response, raw_body_response},
        secret::SecretOptions,
    },
    host::config::handlers::{secret_get_cli, secret_list_cli, secret_set_cli},
};

#[get("")]
async fn secret_endpoint(options: web::Query<SecretOptions>) -> ResponseResult<impl Responder> {
    secret_list_cli(options.into_inner().get.unwrap_or(false))
        .await
        .map(raw_body_response)
}

#[get("/get")]
async fn get_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    secret_get_cli(&path.into_inner())
        .await
        .map(raw_body_response)
}

#[post("/set")]
async fn set_endpoint(
    path: web::Path<String>,
    payload: web::Payload,
) -> ResponseResult<impl Responder> {
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    let body = Body::Stream(Box::pin(StreamReader::new(stream)));
    secret_set_cli(&path.into_inner(), body)
        .await
        .map(command_response)
}
