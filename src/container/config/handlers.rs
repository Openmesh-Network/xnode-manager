use std::path::Path;

use actix_web::{Responder, get, post, web};
use futures::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    cli::{args::ScheduleArgs, body::Body, get, post as cli_post, schedule_from_after},
    common::{
        command::CommandAfter,
        nix::{ApplyQuery, ApplyWhen, UpdateData},
        response::{ResponseBody, ResponseResult, command_response, raw_body_response},
    },
    container::config::cli::{ApplyArgs, UpdateArgs},
    host::config::cli::ConfigCommand,
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn get_cli(container: &str) -> ResponseResult<ResponseBody> {
    get(["container", container, "config", "get"]).await
}

pub async fn set_cli(container: &str, body: Body) -> ResponseResult<String> {
    cli_post(
        body,
        ["container", container, "config", "set"],
        Default::default(),
    )
    .await
}

pub async fn version_cli(container: &str) -> ResponseResult<ResponseBody> {
    get(["container", container, "config", "version"]).await
}

pub async fn update_cli(
    container: &str,
    args: &UpdateArgs,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["container", container, "config", "update"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if !args.inputs.is_empty() {
        argv.push("--".to_string());
        argv.extend(args.inputs.iter().cloned());
    }
    cli_post(Body::None, argv, schedule_from_after(after)).await
}

pub async fn build_cli(container: &str, after: Option<CommandAfter>) -> ResponseResult<String> {
    cli_post(
        Body::None,
        ["container", container, "config", "build"],
        schedule_from_after(after),
    )
    .await
}

pub async fn apply_cli(
    container: &str,
    args: &ApplyArgs,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["container", container, "config", "apply"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if let Some(when) = &args.when {
        argv.push(format!("--when={when}"));
    }
    cli_post(Body::None, argv, schedule_from_after(after)).await
}

pub async fn secret_list_cli(container: &str, get_values: bool) -> ResponseResult<ResponseBody> {
    let mut argv = vec!["container", container, "config", "secret"];
    if get_values {
        argv.push("--get");
    }
    get(argv).await
}

pub async fn secret_get_cli(container: &str, secret: &str) -> ResponseResult<ResponseBody> {
    get([
        "container".to_string(),
        container.to_string(),
        "config".to_string(),
        "secret".to_string(),
        "get".to_string(),
        "--".to_string(),
        secret.to_string(),
    ])
    .await
}

pub async fn secret_set_cli(container: &str, secret: &str, body: Body) -> ResponseResult<String> {
    cli_post(
        body,
        [
            "container".to_string(),
            container.to_string(),
            "config".to_string(),
            "secret".to_string(),
            "set".to_string(),
            "--".to_string(),
            secret.to_string(),
        ],
        ScheduleArgs::default(),
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/get")]
async fn get_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    get_cli(&path.into_inner()).await.map(raw_body_response)
}

#[post("/set")]
async fn set_endpoint(
    path: web::Path<String>,
    payload: web::Payload,
) -> ResponseResult<impl Responder> {
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    set_cli(
        &path.into_inner(),
        Body::Stream(Box::pin(StreamReader::new(stream))),
    )
    .await
    .map(command_response)
}

#[get("/version")]
async fn version_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    version_cli(&path.into_inner()).await.map(raw_body_response)
}

#[post("/update")]
async fn update_endpoint(
    path: web::Path<String>,
    data: web::Json<UpdateData>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    let container = path.into_inner();
    let data = data.into_inner();
    let args = UpdateArgs {
        inputs: data.inputs,
    };
    update_cli(&container, &args, options.into_inner().after)
        .await
        .map(command_response)
}

#[post("/build")]
async fn build_endpoint(
    path: web::Path<String>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    build_cli(&path.into_inner(), options.into_inner().after)
        .await
        .map(command_response)
}

#[post("/apply")]
async fn apply_endpoint(
    path: web::Path<String>,
    query: web::Query<ApplyQuery>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    let container = path.into_inner();
    let when = match query.into_inner().when {
        Some(ApplyWhen::NextBoot) => Some("next-boot".to_string()),
        Some(ApplyWhen::Now) | None => None,
    };
    let args = ApplyArgs { when };
    apply_cli(&container, &args, options.into_inner().after)
        .await
        .map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(
    command: &ConfigCommand,
    config_dir: &Path,
    result_link: &Path,
    container_name: Option<&str>,
    body: Body,
) -> ResponseResult<ResponseBody> {
    crate::host::config::handlers::dispatch(command, config_dir, result_link, container_name, body)
        .await
}
