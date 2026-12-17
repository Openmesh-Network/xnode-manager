use actix_web::{Responder, get, post, web};

use crate::{
    common::{
        response::{ResponseResult, command_response, raw_response},
        secret::SecretOptions,
    },
    container::config::handlers::{secret_get_cli, secret_list_cli, secret_set_cli},
};

#[get("")]
async fn secret_endpoint(
    path: web::Path<String>,
    options: web::Query<SecretOptions>,
) -> ResponseResult<impl Responder> {
    secret_list_cli(&path.into_inner(), options.into_inner().get.unwrap_or(false))
        .await
        .map(raw_response)
}

#[get("/get")]
async fn get_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, secret) = path.into_inner();
    secret_get_cli(&container, &secret).await.map(raw_response)
}

#[post("/set")]
async fn set_endpoint(
    path: web::Path<(String, String)>,
    data: web::Bytes,
) -> ResponseResult<impl Responder> {
    let (container, secret) = path.into_inner();
    secret_set_cli(&container, &secret, data.to_vec())
        .await
        .map(command_response)
}
