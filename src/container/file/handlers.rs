use actix_web::{Responder, get, post, web};
use futures::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    cli::{body::Body, get, post as cli_post},
    common::{
        file::{PathQuery, ReadFolderOptions, SourceDestinationData},
        response::{ResponseBody, ResponseResult, command_response, raw_body_response},
    },
    host::file::cli::FileCommand,
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn metadata_cli(container: &str, path: &str) -> ResponseResult<ResponseBody> {
    get([
        "container".to_string(),
        container.to_string(),
        "file".to_string(),
        "metadata".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn size_cli(container: &str, path: &str) -> ResponseResult<ResponseBody> {
    get([
        "container".to_string(),
        container.to_string(),
        "file".to_string(),
        "size".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_file_cli(container: &str, path: &str) -> ResponseResult<ResponseBody> {
    get(vec![
        "container".to_string(),
        container.to_string(),
        "file".to_string(),
        "read-file".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_link_cli(container: &str, path: &str) -> ResponseResult<ResponseBody> {
    get(vec![
        "container".to_string(),
        container.to_string(),
        "file".to_string(),
        "read-link".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_folder_cli(
    container: &str,
    path: &str,
    options: &ReadFolderOptions,
) -> ResponseResult<ResponseBody> {
    let mut argv = vec![
        "container".to_string(),
        container.to_string(),
        "file".to_string(),
        "read-folder".to_string(),
        format!("--path={path}"),
    ];
    if options.metadata.unwrap_or(false) {
        argv.push("--metadata".to_string());
    }
    if options.size.unwrap_or(false) {
        argv.push("--size".to_string());
    }
    if options.permissions.unwrap_or(false) {
        argv.push("--permissions".to_string());
    }
    get(argv).await
}

pub async fn move_cli(container: &str, data: &SourceDestinationData) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "move".to_string(),
            "--".to_string(),
            data.source.clone(),
            data.destination.clone(),
        ],
        Default::default(),
    )
    .await
}

pub async fn copy_cli(container: &str, data: &SourceDestinationData) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "copy".to_string(),
            "--".to_string(),
            data.source.clone(),
            data.destination.clone(),
        ],
        Default::default(),
    )
    .await
}

pub async fn write_link_cli(
    container: &str,
    data: &SourceDestinationData,
) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "write-link".to_string(),
            "--".to_string(),
            data.source.clone(),
            data.destination.clone(),
        ],
        Default::default(),
    )
    .await
}

pub async fn remove_cli(container: &str, path: &str) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "remove".to_string(),
            format!("--path={path}"),
        ],
        Default::default(),
    )
    .await
}

pub async fn create_folder_cli(container: &str, path: &str) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "create-folder".to_string(),
            format!("--path={path}"),
        ],
        Default::default(),
    )
    .await
}

pub async fn write_file_cli(container: &str, path: &str, body: Body) -> ResponseResult<String> {
    cli_post(
        body,
        [
            "container".to_string(),
            container.to_string(),
            "file".to_string(),
            "write-file".to_string(),
            format!("--path={path}"),
        ],
        Default::default(),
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
        .map(raw_body_response)
}

#[get("/size")]
async fn size_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
) -> ResponseResult<impl Responder> {
    size_cli(&path.into_inner(), &query.path)
        .await
        .map(raw_body_response)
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
        .map(raw_body_response)
}

#[post("/write_file")]
async fn write_file_endpoint(
    path: web::Path<String>,
    query: web::Query<PathQuery>,
    payload: web::Payload,
) -> ResponseResult<impl Responder> {
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    let body = Body::Stream(Box::pin(StreamReader::new(stream)));
    write_file_cli(&path.into_inner(), &query.path, body)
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
        .map(raw_body_response)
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
        .map(raw_body_response)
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

pub async fn dispatch(command: &FileCommand, body: Body) -> ResponseResult<ResponseBody> {
    crate::host::file::handlers::dispatch(command, body).await
}
