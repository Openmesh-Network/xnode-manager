use actix_web::{Responder, get, post, web};

use crate::{
    cli::{EMPTY, Target, get, get_plan, post, post_plan},
    host::file::cli::FileCommand,
    common::{
        file::{
            PathQuery, ReadFolderOptions, SourceDestinationData, copy, create_folder, metadata,
            r#move, read_file, read_folder, read_link, remove, size, write_file, write_link,
        },
        response::{ResponseResult, command_response, json_bytes, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn metadata_cli(path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-file-metadata", Target::Host, EMPTY),
        ["host", "file", "metadata", "--path", path],
    )
    .await
}

pub async fn size_cli(path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-file-size", Target::Host, EMPTY),
        ["host", "file", "size", "--path", path],
    )
    .await
}

pub async fn read_file_cli(path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-file-read-file", Target::Host, EMPTY),
        ["host", "file", "read-file", "--path", path],
    )
    .await
}

pub async fn read_link_cli(path: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-file-read-link", Target::Host, EMPTY),
        ["host", "file", "read-link", "--path", path],
    )
    .await
}

pub async fn read_folder_cli(
    path: &str,
    options: &ReadFolderOptions,
) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "file", "read-folder", "--path", path];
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
        get_plan("host-file-read-folder", Target::Host, EMPTY),
        argv,
    )
    .await
}

pub async fn move_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    post(
        post_plan("host-file-move", Target::Host, EMPTY, false),
        None,
        ["host", "file", "move", &data.source, &data.destination],
    )
    .await
}

pub async fn copy_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    post(
        post_plan("host-file-copy", Target::Host, EMPTY, false),
        None,
        ["host", "file", "copy", &data.source, &data.destination],
    )
    .await
}

pub async fn write_link_cli(data: &SourceDestinationData) -> ResponseResult<String> {
    post(
        post_plan("host-file-write-link", Target::Host, EMPTY, false),
        None,
        [
            "host",
            "file",
            "write-link",
            &data.source,
            &data.destination,
        ],
    )
    .await
}

pub async fn remove_cli(path: &str) -> ResponseResult<String> {
    post(
        post_plan("host-file-remove", Target::Host, EMPTY, false),
        None,
        ["host", "file", "remove", "--path", path],
    )
    .await
}

pub async fn create_folder_cli(path: &str) -> ResponseResult<String> {
    post(
        post_plan("host-file-create-folder", Target::Host, EMPTY, false),
        None,
        ["host", "file", "create-folder", "--path", path],
    )
    .await
}

pub async fn write_file_cli(path: &str, body: Vec<u8>) -> ResponseResult<String> {
    post(
        post_plan("host-file-write-file", Target::Host, EMPTY, true),
        Some(body),
        ["host", "file", "write-file", "--path", path],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/metadata")]
async fn metadata_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    metadata_cli(&query.path).await.map(raw_response)
}

#[get("/size")]
async fn size_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    size_cli(&query.path).await.map(raw_response)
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
    read_file_cli(&query.path).await.map(raw_response)
}

#[post("/write_file")]
async fn write_file_endpoint(
    query: web::Query<PathQuery>,
    data: web::Bytes,
) -> ResponseResult<impl Responder> {
    write_file_cli(&query.path, data.to_vec())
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
        .map(raw_response)
}

#[post("/create_folder")]
async fn create_folder_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    create_folder_cli(&query.path).await.map(command_response)
}

#[get("/read_link")]
async fn read_link_endpoint(query: web::Query<PathQuery>) -> ResponseResult<impl Responder> {
    read_link_cli(&query.path).await.map(raw_response)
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

pub async fn dispatch(command: &FileCommand, body: &[u8]) -> ResponseResult<Vec<u8>> {
    match command {
        FileCommand::Metadata(args) => json_bytes(&metadata(&args.path).await?),
        FileCommand::Size(args) => json_bytes(&size(&args.path).await?),
        FileCommand::ReadFile(args) => read_file(&args.path).await,
        FileCommand::ReadFolder(args) => {
            let options = ReadFolderOptions {
                metadata: Some(args.metadata),
                size: Some(args.size),
                permissions: Some(args.permissions),
            };
            json_bytes(&read_folder(&args.path, &options).await?)
        }
        FileCommand::ReadLink(args) => {
            json_bytes(&read_link(&args.path).await?.into_os_string())
        }
        FileCommand::Move(args) => {
            r#move(&args.source, &args.destination).await?;
            Ok(vec![])
        }
        FileCommand::Copy(args) => {
            copy(&args.source, &args.destination).await?;
            Ok(vec![])
        }
        FileCommand::WriteLink(args) => {
            write_link(&args.source, &args.destination).await?;
            Ok(vec![])
        }
        FileCommand::Remove(args) => {
            remove(&args.path).await?;
            Ok(vec![])
        }
        FileCommand::CreateFolder(args) => {
            create_folder(&args.path).await?;
            Ok(vec![])
        }
        FileCommand::WriteFile(args) => {
            write_file(&args.path, body).await?;
            Ok(vec![])
        }
    }
}
