use actix_web::{Responder, get, post, web};
use futures::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    cli::{body::Body, get, post as cli_post},
    common::{
        file::{
            PathQuery, ReadFolderOptions, SourceDestinationData, copy, create_folder, metadata,
            r#move, open_file, read_folder, read_link, remove, size, write_file_stream, write_link,
        },
        response::{
            ResponseBody, ResponseResult, command_response, json_body, json_bytes,
            raw_body_response,
        },
    },
    host::file::cli::FileCommand,
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn metadata_cli(path: &str) -> ResponseResult<ResponseBody> {
    get([
        "host".to_string(),
        "file".to_string(),
        "metadata".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn size_cli(path: &str) -> ResponseResult<ResponseBody> {
    get([
        "host".to_string(),
        "file".to_string(),
        "size".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_file_cli(path: &str) -> ResponseResult<ResponseBody> {
    get([
        "host".to_string(),
        "file".to_string(),
        "read-file".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_link_cli(path: &str) -> ResponseResult<ResponseBody> {
    get([
        "host".to_string(),
        "file".to_string(),
        "read-link".to_string(),
        format!("--path={path}"),
    ])
    .await
}

pub async fn read_folder_cli(
    path: &str,
    options: &ReadFolderOptions,
) -> ResponseResult<ResponseBody> {
    let mut argv = vec![
        "host".to_string(),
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

pub async fn move_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "host".to_string(),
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

pub async fn copy_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "host".to_string(),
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

pub async fn write_link_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "host".to_string(),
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

pub async fn remove_cli(path: &str) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "host".to_string(),
            "file".to_string(),
            "remove".to_string(),
            format!("--path={path}"),
        ],
        Default::default(),
    )
    .await
}

pub async fn create_folder_cli(path: &str) -> ResponseResult<String> {
    cli_post(
        Body::None,
        [
            "host".to_string(),
            "file".to_string(),
            "create-folder".to_string(),
            format!("--path={path}"),
        ],
        Default::default(),
    )
    .await
}

pub async fn write_file_cli(path: &str, body: Body) -> ResponseResult<String> {
    cli_post(
        body,
        [
            "host".to_string(),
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
async fn metadata_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    metadata_cli(&query.path).await.map(raw_body_response)
}

#[get("/size")]
async fn size_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    size_cli(&query.path).await.map(raw_body_response)
}

#[post("/move")]
async fn move_endpoint(data: web::Json<SourceDestinationData>) -> ResponseResult<impl Responder> {
    move_cli(&data).await.map(command_response)
}

#[post("/remove")]
async fn remove_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    remove_cli(&query.path).await.map(command_response)
}

#[get("/copy")]
async fn copy_endpoint(data: web::Json<SourceDestinationData>) -> ResponseResult<impl Responder> {
    copy_cli(&data).await.map(command_response)
}

#[get("/read_file")]
async fn read_file_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    read_file_cli(&query.path).await.map(raw_body_response)
}

#[post("/write_file")]
async fn write_file_endpoint(
    query: web::Query<PathQuery>,
    payload: web::Payload,
) -> ResponseResult<impl Responder> {
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    let body = Body::Stream(Box::pin(StreamReader::new(stream)));
    write_file_cli(&query.path, body)
        .await
        .map(command_response)
}

#[get("/read_folder")]
async fn read_folder_endpoint(
    query: web::Query<PathQuery>,
    options: web::Query<ReadFolderOptions>,
) -> ResponseResult<impl Responder> {
    read_folder_cli(&query.path, &options)
        .await
        .map(raw_body_response)
}

#[post("/create_folder")]
async fn create_folder_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    create_folder_cli(&query.path).await.map(command_response)
}

#[get("/read_link")]
async fn read_link_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    read_link_cli(&query.path).await.map(raw_body_response)
}

#[get("/write_link")]
async fn write_link_endpoint(
    data: web::Json<SourceDestinationData>,
) -> ResponseResult<impl Responder> {
    write_link_cli(&data).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(command: &FileCommand, body: Body) -> ResponseResult<ResponseBody> {
    match command {
        FileCommand::Metadata(args) => json_body(&metadata(&args.path).await?),
        FileCommand::Size(args) => json_body(&size(&args.path).await?),
        FileCommand::ReadFile(args) => {
            let file = open_file(&args.path).await?;
            Ok(ResponseBody::from_reader(file))
        }
        FileCommand::ReadFolder(args) => {
            let options = ReadFolderOptions {
                metadata: Some(args.metadata),
                size: Some(args.size),
                permissions: Some(args.permissions),
            };
            json_body(&read_folder(&args.path, &options).await?)
        }
        FileCommand::ReadLink(args) => Ok(ResponseBody::Bytes(json_bytes(
            &read_link(&args.path).await?.into_os_string(),
        )?)),
        FileCommand::Move(args) => {
            r#move(&args.source, &args.destination).await?;
            Ok(ResponseBody::empty())
        }
        FileCommand::Copy(args) => {
            copy(&args.source, &args.destination).await?;
            Ok(ResponseBody::empty())
        }
        FileCommand::WriteLink(args) => {
            write_link(&args.source, &args.destination).await?;
            Ok(ResponseBody::empty())
        }
        FileCommand::Remove(args) => {
            remove(&args.path).await?;
            Ok(ResponseBody::empty())
        }
        FileCommand::CreateFolder(args) => {
            create_folder(&args.path).await?;
            Ok(ResponseBody::empty())
        }
        FileCommand::WriteFile(args) => {
            let reader = body.into_reader()?;
            write_file_stream(&args.path, reader).await?;
            Ok(ResponseBody::empty())
        }
    }
}
