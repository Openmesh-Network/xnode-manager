use crate::{
    cli::registry::JsonBody,
    common::response::{ResponseBody, ResponseResult},
};

use super::super::{
    handlers as permission_handlers,
    models::{Permission, SetQuery},
};
use super::item::Path as ItemPath;

#[xnode_manager_macros::get("get")]
pub async fn get(path: ItemPath) -> ResponseResult<ResponseBody> {
    permission_handlers::get_response("container", &path.container).await
}

#[xnode_manager_macros::post("set")]
pub async fn set(
    path: ItemPath,
    query: SetQuery,
    body: JsonBody<Permission>,
) -> ResponseResult<ResponseBody> {
    permission_handlers::set_response(body.0, "container", &path.container, &query).await
}
