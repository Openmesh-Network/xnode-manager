use crate::{
    cli::registry::{NoBody, NoQuery},
    common::{
        process::{LogQuery, ProcessOptions, SystemCtlCommand, handlers as process_handlers},
        response::{ResponseBody, ResponseResult},
    },
};

use super::{Path as ModulePath, item::Path as ItemPath};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: ProcessOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    process_handlers::list_response(query).await
}

#[xnode_manager_macros::get("info")]
pub async fn info(path: ItemPath, _query: NoQuery) -> ResponseResult<ResponseBody> {
    process_handlers::info_response(&path.process).await
}

#[xnode_manager_macros::get("status")]
pub async fn status(path: ItemPath, _query: NoQuery) -> ResponseResult<ResponseBody> {
    process_handlers::status_response(&path.process).await
}

#[xnode_manager_macros::get("usage")]
pub async fn usage(path: ItemPath, _query: NoQuery) -> ResponseResult<ResponseBody> {
    process_handlers::usage_response(&path.process).await
}

#[xnode_manager_macros::get("logs")]
pub async fn logs(path: ItemPath, query: LogQuery) -> ResponseResult<ResponseBody> {
    process_handlers::logs_response(&path.process, &query).await
}

#[xnode_manager_macros::post("start")]
pub async fn start(path: ItemPath, _body: NoBody) -> ResponseResult<ResponseBody> {
    process_handlers::execute_response(&path.process, SystemCtlCommand::Start).await
}

#[xnode_manager_macros::post("stop")]
pub async fn stop(path: ItemPath, _body: NoBody) -> ResponseResult<ResponseBody> {
    process_handlers::execute_response(&path.process, SystemCtlCommand::Stop).await
}

#[xnode_manager_macros::post("restart")]
pub async fn restart(path: ItemPath, _body: NoBody) -> ResponseResult<ResponseBody> {
    process_handlers::execute_response(&path.process, SystemCtlCommand::Restart).await
}

#[xnode_manager_macros::post("reload")]
pub async fn reload(path: ItemPath, _body: NoBody) -> ResponseResult<ResponseBody> {
    process_handlers::execute_response(&path.process, SystemCtlCommand::ReloadOrRestart).await
}
