use crate::{
    cli::registry::StreamBody,
    common::{
        file::{PathQuery, ReadFolderQuery, SourceDestinationQuery, handlers as file_handlers},
        response::{ResponseBody, ResponseResult},
    },
};

use super::Path as ModulePath;

#[xnode_manager_macros::get("metadata")]
pub async fn metadata(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::metadata_response(&query.path).await
}

#[xnode_manager_macros::get("size")]
pub async fn size(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::size_response(&query.path).await
}

#[xnode_manager_macros::get("read_file")]
pub async fn read_file(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::read_file_response(&query.path).await
}

#[xnode_manager_macros::get("read_folder")]
pub async fn read_folder(path: ModulePath, query: ReadFolderQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::read_folder_response(&query).await
}

#[xnode_manager_macros::get("read_link")]
pub async fn read_link(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::read_link_response(&query.path).await
}

#[xnode_manager_macros::post("move")]
pub async fn r#move(
    path: ModulePath,
    query: SourceDestinationQuery,
) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::move_response(&query).await
}

#[xnode_manager_macros::post("copy")]
pub async fn copy(path: ModulePath, query: SourceDestinationQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::copy_response(&query).await
}

#[xnode_manager_macros::post("write_link")]
pub async fn write_link(
    path: ModulePath,
    query: SourceDestinationQuery,
) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::write_link_response(&query).await
}

#[xnode_manager_macros::post("remove")]
pub async fn remove(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::remove_response(&query.path).await
}

#[xnode_manager_macros::post("create_folder")]
pub async fn create_folder(path: ModulePath, query: PathQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::create_folder_response(&query.path).await
}

#[xnode_manager_macros::post("write_file")]
pub async fn write_file(
    path: ModulePath,
    query: PathQuery,
    body: StreamBody,
) -> ResponseResult<ResponseBody> {
    let _ = path;
    file_handlers::write_file_response(&query.path, body).await
}
