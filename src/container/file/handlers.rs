use actix_web::{Responder, get, post, web};

use crate::{
    cli::{EMPTY, Target, get, get_plan, post, post_plan},
    host::file::cli::FileCommand,
    common::{
        file::{PathQuery, ReadFolderOptions, SourceDestinationData},
        response::{ResponseResult, command_response, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

fn target(container: &str) -> Target {
    Target::Container(container.to_string())
}

pub async fn metadata_cli(container: &str, path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-file-metadata", target(container), EMPTY),
        ["container", container, "file", "metadata", "--path", path],
    )
    .await
}

pub async fn size_cli(container: &str, path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-file-size", target(container), EMPTY),
        ["container", container, "file", "size", "--path", path],
    )
    .await
}

pub async fn read_file_cli(container: &str, path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-file-read-file", target(container), EMPTY),
        [
            "container", container, "file", "read-file", "--path", path,
        ],
    )
    .await
}

pub async fn read_link_cli(container: &str, path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-file-read-link", target(container), EMPTY),
        [
            "container", container, "file", "read-link", "--path", path,
        ],
    )
    .await
}

pub async fn read_folder_cli(
    container: &str,
    path: &str,
    options: &ReadFolderOptions,
) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["container", container, "file", "read-folder", "--path", path];
    if options.metadata.unwrap_or(false) {
        argv.push("--metadata");
    }
    if options.size.unwrap_or(false) {
        argv.push("--size");
    }
    if options.permissions.unwrap_or(false) {
        argv.push("--permissions");
    }

    get(
        get_plan("container-file-read-folder", target(container), EMPTY),
        argv,
    )
    .await
}

pub async fn move_cli(
    container: &str,
    data: &SourceDestinationData,
) -> ResponseResult<String> {
    post(
        post_plan("container-file-move", target(container), EMPTY, false),
        None,
        [
            "container",
            container,
            "file",
            "move",
            &data.source,
            &data.destination,
        ],
    )
    .await
}

pub async fn copy_cli(
    container: &str,
    data: &SourceDestinationData,
) -> ResponseResult<String> {
    post(
        post_plan("container-file-copy", target(container), EMPTY, false),
        None,
        [
            "container",
            container,
            "file",
            "copy",
            &data.source,
            &data.destination,
        ],
    )
    .await
}

pub async fn write_link_cli(
    container: &str,
    data: &SourceDestinationData,
) -> ResponseResult<String> {
    post(
        post_plan(
            "container-file-write-link",
            target(container),
            EMPTY,
            false,
        ),
        None,
        [
            "container",
            container,
            "file",
            "write-link",
            &data.source,
            &data.destination,
        ],
    )
    .await
}

pub async fn remove_cli(container: &str, path: &str) -> ResponseResult<String> {
    post(
        post_plan("container-file-remove", target(container), EMPTY, false),
        None,
        ["container", container, "file", "remove", "--path", path],
    )
    .await
}

pub async fn create_folder_cli(container: &str, path: &str) -> ResponseResult<String> {
    post(
        post_plan(
            "container-file-create-folder",
            target(container),
            EMPTY,
            false,
        ),
        None,
        ["container", container, "file", "create-folder", "--path", path],
    )
    .await
}

pub async fn write_file_cli(
    container: &str,
    path: &str,
    body: Vec<u8>,
) -> ResponseResult<String> {
    post(
        post_plan("container-file-write-file", target(container), EMPTY, true),
        Some(body),
        ["container", container, "file", "write-file", "--path", path],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/metadata")]
async fn metadata_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    metadata_cli(&path.into_inner(), &query.path)
        .await
        .map(raw_response)
}

#[get("/size")]
async fn size_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    size_cli(&path.into_inner(), &query.path).await.map(raw_response)
}

#[post("/move")]
async fn move_endpoint(
    path: web::Path<String>,
    data: web::Json<SourceDestinationData>,
) -> ResponseResult<impl Responder> {
    move_cli(&path.into_inner(), &data)
        .await
        .map(command_response)
}

#[post("/remove")]
async fn remove_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    remove_cli(&path.into_inner(), &query.path)
        .await
        .map(command_response)
}

#[get("/copy")]
async fn copy_endpoint(
    path: web::Path<String>,
    data: web::Json<SourceDestinationData>,
) -> ResponseResult<impl Responder> {
    copy_cli(&path.into_inner(), &data)
        .await
        .map(command_response)
}

#[get("/read_file")]
async fn read_file_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    read_file_cli(&path.into_inner(), &query.path)
        .await
        .map(raw_response)
}

#[post("/write_file")]
async fn write_file_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
    data: web::Bytes,
) -> ResponseResult<impl Responder> {
    write_file_cli(&path.into_inner(), &query.path, data.to_vec())
        .await
        .map(command_response)
}

#[get("/read_folder")]
async fn read_folder_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
    options: web::Query<ReadFolderOptions>,
) -> ResponseResult<impl Responder> {
    read_folder_cli(&path.into_inner(), &query.path, &options)
        .await
        .map(raw_response)
}

#[post("/create_folder")]
async fn create_folder_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    create_folder_cli(&path.into_inner(), &query.path)
        .await
        .map(command_response)
}

#[get("/read_link")]
async fn read_link_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    read_link_cli(&path.into_inner(), &query.path)
        .await
        .map(raw_response)
}

#[get("/write_link")]
async fn write_link_endpoint(
    path: web::Path<String>,
    data: web::Json<SourceDestinationData>,
) -> ResponseResult<impl Responder> {
    write_link_cli(&path.into_inner(), &data)
        .await
        .map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(command: &FileCommand, body: &[u8]) -> ResponseResult<Vec<u8>> {
    crate::host::file::handlers::dispatch(command, body).await
}
