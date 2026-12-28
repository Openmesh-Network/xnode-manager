use crate::{
    cli::registry::StreamBody,
    common::{
        response::{ResponseBody, ResponseResult},
        secret::{self, SecretOptions},
    },
};

use super::super::super::handlers::config_dir;
use super::{Path as ModulePath, item::Path as ItemPath};

fn base() -> std::path::PathBuf {
    config_dir().join("xnode-config").join("secret")
}

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: SecretOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    secret::list_response(base(), query).await
}

#[xnode_manager_macros::get("get")]
pub async fn get(path: ItemPath) -> ResponseResult<ResponseBody> {
    secret::get_response(base().join(&path.secret)).await
}

#[xnode_manager_macros::post("set")]
pub async fn set(path: ItemPath, body: StreamBody) -> ResponseResult<ResponseBody> {
    secret::set_response(base().join(&path.secret), body.0).await
}
