
use crate::{
    cli::registry::{JsonBody, OptionsBody, StreamBody},
    common::{
        nix::{ApplyQuery, UpdateData, handlers as nix_handlers},
        response::{ResponseBody, ResponseResult},
    },
};

use super::super::handlers::{config_dir, result_link};
use super::Path as ModulePath;

#[xnode_manager_macros::get("get")]
pub async fn get(path: ModulePath) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::get_response(&config_dir()).await
}

#[xnode_manager_macros::post("set")]
pub async fn set(path: ModulePath, body: StreamBody) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::set_response(&config_dir(), None, body).await
}

#[xnode_manager_macros::get("version")]
pub async fn version(path: ModulePath) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::version_response(&config_dir()).await
}

#[xnode_manager_macros::post("update")]
pub async fn update(path: ModulePath, body: JsonBody<UpdateData>) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::update_response(&body.0, &config_dir()).await
}

#[xnode_manager_macros::post("build")]
pub async fn build(path: ModulePath, _body: OptionsBody) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::build_response(&config_dir()).await
}

#[xnode_manager_macros::post("apply")]
pub async fn apply(
    path: ModulePath,
    query: ApplyQuery,
    _body: OptionsBody,
) -> ResponseResult<ResponseBody> {
    let _ = path;
    nix_handlers::apply_response(&query, &result_link()).await
}
