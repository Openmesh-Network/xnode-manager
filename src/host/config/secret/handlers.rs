use actix_web::{Responder, get, post, web};

use crate::{
    common::{
        response::{ResponseResult, command_response, raw_response},
        secret::SecretOptions,
    },
    host::config::handlers::{secret_get_cli, secret_list_cli, secret_set_cli},
};

#[get("")]
async fn secret_endpoint(options: web::Query<SecretOptions>) -> ResponseResult<impl Responder> {
    secret_list_cli(options.into_inner().get.unwrap_or(false))
        .await
        .map(raw_response)
}

#[get("/get")]
async fn get_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    secret_get_cli(&path.into_inner()).await.map(raw_response)
}

#[post("/set")]
async fn set_endpoint(path: web::Path<String>, data: web::Bytes) -> ResponseResult<impl Responder> {
    secret_set_cli(&path.into_inner(), data.to_vec())
        .await
        .map(command_response)
}
