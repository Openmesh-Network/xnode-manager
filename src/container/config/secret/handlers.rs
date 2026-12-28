use std::path::PathBuf;

use crate::{
    cli::registry::StreamBody,
    common::{
        response::{ResponseBody, ResponseResult},
        secret::{self, SecretOptions},
    },
};

use super::{Path as ModulePath, item::Path as ItemPath};

fn base() -> PathBuf {
    PathBuf::from("/config/xnode-config/secret")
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
