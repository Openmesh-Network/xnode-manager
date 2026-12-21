use std::path::Path;

use actix_web::{Responder, get, post, web};
use futures::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    cli::{args::ScheduleArgs, body::Body, get, post as cli_post, schedule_from_after},
    common::{
        command::CommandAfter,
        file::{open_file, write_file_stream},
        nix::{ApplyQuery, ApplyWhen, UpdateData, apply, build, update},
        response::{ResponseBody, ResponseResult, command_response, raw_body_response},
        secret,
    },
    host::config::cli::{ApplyArgs, ConfigCommand, UpdateArgs},
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn get_cli() -> ResponseResult<ResponseBody> {
    get(["host", "config", "get"]).await
}

pub async fn set_cli(body: Body) -> ResponseResult<String> {
    cli_post(body, ["host", "config", "set"], Default::default()).await
}

pub async fn version_cli() -> ResponseResult<ResponseBody> {
    get(["host", "config", "version"]).await
}

pub async fn update_cli(args: &UpdateArgs, after: Option<CommandAfter>) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["host", "config", "update"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if !args.inputs.is_empty() {
        argv.push("--".to_string());
        argv.extend(args.inputs.iter().cloned());
    }
    cli_post(Body::None, argv, schedule_from_after(after)).await
}

pub async fn build_cli(after: Option<CommandAfter>) -> ResponseResult<String> {
    cli_post(
        Body::None,
        ["host", "config", "build"],
        schedule_from_after(after),
    )
    .await
}

pub async fn apply_cli(args: &ApplyArgs, after: Option<CommandAfter>) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["host", "config", "apply"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if let Some(when) = &args.when {
        argv.push(format!("--when={when}"));
    }
    cli_post(Body::None, argv, schedule_from_after(after)).await
}

pub async fn secret_list_cli(get_values: bool) -> ResponseResult<ResponseBody> {
    let mut argv = vec!["host", "config", "secret"];
    if get_values {
        argv.push("--get");
    }
    get(argv).await
}

pub async fn secret_get_cli(secret: &str) -> ResponseResult<ResponseBody> {
    get([
        "host".to_string(),
        "config".to_string(),
        "secret".to_string(),
        "get".to_string(),
        "--".to_string(),
        secret.to_string(),
    ])
    .await
}

pub async fn secret_set_cli(secret: &str, body: Body) -> ResponseResult<String> {
    cli_post(
        body,
        [
            "host".to_string(),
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
async fn get_endpoint() -> ResponseResult<impl Responder> {
    get_cli().await.map(raw_body_response)
}

#[post("/set")]
async fn set_endpoint(payload: web::Payload) -> ResponseResult<impl Responder> {
    let stream = payload.map(|chunk| {
        chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
    });
    set_cli(Body::Stream(Box::pin(StreamReader::new(stream))))
        .await
        .map(command_response)
}

#[get("/version")]
async fn version_endpoint() -> ResponseResult<impl Responder> {
    version_cli().await.map(raw_body_response)
}

#[post("/update")]
async fn update_endpoint(
    data: web::Json<UpdateData>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    let data = data.into_inner();
    let args = UpdateArgs {
        inputs: data.inputs,
    };
    update_cli(&args, options.into_inner().after)
        .await
        .map(command_response)
}

#[post("/build")]
async fn build_endpoint(
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    build_cli(options.into_inner().after)
        .await
        .map(command_response)
}

#[post("/apply")]
async fn apply_endpoint(
    query: web::Query<ApplyQuery>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    let when = match query.into_inner().when {
        Some(ApplyWhen::NextBoot) => Some("next-boot".to_string()),
        Some(ApplyWhen::Now) | None => None,
    };
    let args = ApplyArgs { when };
    apply_cli(&args, options.into_inner().after)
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
    match command {
        ConfigCommand::Get => Ok(ResponseBody::from_reader(
            open_file(config_dir.join("flake.nix")).await?,
        )),
        ConfigCommand::Set => {
            let reader = body.into_reader()?;
            write_file_stream(config_dir.join("flake.nix"), reader).await?;

            if let Some(name) = container_name {
                let xnode_config = config_dir.join("xnode-config");
                crate::common::file::write_file(
                    xnode_config.join("host-platform"),
                    format!("{}-linux", std::env::consts::ARCH),
                )
                .await?;
                crate::common::file::write_file(xnode_config.join("name"), name).await?;
                crate::common::file::write_file(xnode_config.join("type"), "container").await?;
            }

            Ok(ResponseBody::empty())
        }
        ConfigCommand::Version => Ok(ResponseBody::from_reader(
            open_file(config_dir.join("flake.lock")).await?,
        )),
        ConfigCommand::Update(args) => {
            update(&args.inputs, config_dir).await?;
            Ok(ResponseBody::empty())
        }
        ConfigCommand::Build(_) => {
            build(config_dir).await?;
            Ok(ResponseBody::empty())
        }
        ConfigCommand::Apply(args) => {
            let when = match args.when.as_deref() {
                Some("next-boot") | Some("boot") => "boot",
                _ => "switch",
            };
            apply(result_link, when).await?;
            Ok(ResponseBody::empty())
        }
        ConfigCommand::Secret(args) => secret::dispatch(args, config_dir, body).await,
    }
}
