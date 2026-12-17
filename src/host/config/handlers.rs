use std::path::Path;

use actix_web::{Responder, get, post, web};

use crate::{
    cli::{
        DATADIR_ENV, DATADIR_NIX, DATADIR_SYSTEMD, Target, get, get_plan, post, post_plan,
        with_after,
    },
    host::config::cli::{ApplyArgs, ConfigCommand, UpdateArgs},
    common::{
        command::CommandAfter,
        file::{read_file, write_file},
        nix::{ApplyQuery, ApplyWhen, UpdateData, apply, build, update},
        response::{ResponseResult, command_response, raw_response},
        secret,
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn get_cli() -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-config-get", Target::Host, DATADIR_ENV),
        ["host", "config", "get"],
    )
    .await
}

pub async fn set_cli(body: Vec<u8>) -> ResponseResult<String> {
    post(
        post_plan("host-config-set", Target::Host, DATADIR_ENV, true),
        Some(body),
        ["host", "config", "set"],
    )
    .await
}

pub async fn version_cli() -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-config-version", Target::Host, DATADIR_ENV),
        ["host", "config", "version"],
    )
    .await
}

pub async fn update_cli(args: &UpdateArgs, after: Option<CommandAfter>) -> ResponseResult<String> {
    let mut argv = vec!["host", "config", "update"];
    argv.extend(args.inputs.iter().map(String::as_str));

    let plan = with_after(
        post_plan("host-config-update", Target::Host, DATADIR_NIX, false),
        after,
    );
    post(plan, None, argv).await
}

pub async fn build_cli(after: Option<CommandAfter>) -> ResponseResult<String> {
    let plan = with_after(
        post_plan("host-config-build", Target::Host, DATADIR_NIX, false),
        after,
    );
    post(plan, None, ["host", "config", "build"]).await
}

pub async fn apply_cli(
    args: &ApplyArgs,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let mut argv = vec!["host", "config", "apply"];
    if let Some(when) = &args.when {
        argv.extend(["--when", when]);
    }

    let plan = with_after(
        post_plan("host-config-apply", Target::Host, DATADIR_NIX, false),
        after,
    );
    post(plan, None, argv).await
}

pub async fn secret_list_cli(get_values: bool) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "config", "secret"];
    if get_values {
        argv.push("--get");
    }

    get(
        get_plan("host-config-secret-list", Target::Host, DATADIR_SYSTEMD),
        argv,
    )
    .await
}

pub async fn secret_get_cli(secret: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-config-secret-get", Target::Host, DATADIR_SYSTEMD),
        ["host", "config", "secret", "get", secret],
    )
    .await
}

pub async fn secret_set_cli(secret: &str, body: Vec<u8>) -> ResponseResult<String> {
    post(
        post_plan(
            "host-config-secret-set",
            Target::Host,
            DATADIR_SYSTEMD,
            true,
        ),
        Some(body),
        ["host", "config", "secret", "set", secret],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/get")]
async fn get_endpoint() -> ResponseResult<impl Responder> {
    get_cli().await.map(raw_response)
}

#[post("/set")]
async fn set_endpoint(data: web::Bytes) -> ResponseResult<impl Responder> {
    set_cli(data.to_vec()).await.map(command_response)
}

#[get("/version")]
async fn version_endpoint() -> ResponseResult<impl Responder> {
    version_cli().await.map(raw_response)
}

#[post("/update")]
async fn update_endpoint(
    data: web::Json<UpdateData>,
    options: web::Json<crate::common::command::CommandOptions>,
) -> ResponseResult<impl Responder> {
    let data = data.into_inner();
    let args = UpdateArgs { inputs: data.inputs };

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
    body: &[u8],
) -> ResponseResult<Vec<u8>> {
    match command {
        ConfigCommand::Get => read_file(config_dir.join("flake.nix")).await,
        ConfigCommand::Set => {
            write_file(config_dir.join("flake.nix"), body).await?;

            if let Some(name) = container_name {
                let xnode_config = config_dir.join("xnode-config");
                write_file(
                    xnode_config.join("host-platform"),
                    format!("{}-linux", std::env::consts::ARCH),
                )
                .await?;
                write_file(xnode_config.join("name"), name).await?;
                write_file(xnode_config.join("type"), "container").await?;
            }

            Ok(vec![])
        }
        ConfigCommand::Version => read_file(config_dir.join("flake.lock")).await,
        ConfigCommand::Update(args) => {
            update(&args.inputs, config_dir).await?;
            Ok(vec![])
        }
        ConfigCommand::Build(_) => {
            build(config_dir).await?;
            Ok(vec![])
        }
        ConfigCommand::Apply(args) => {
            let when = match args.when.as_deref() {
                Some("next-boot") | Some("boot") => "boot",
                _ => "switch",
            };
            apply(result_link, when).await?;
            Ok(vec![])
        }
        ConfigCommand::Secret(args) => secret::dispatch(args, config_dir, body).await,
    }
}
