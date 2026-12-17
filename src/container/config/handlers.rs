use std::path::Path;

use actix_web::{Responder, get, post, web};

use crate::{
    cli::{
        EMPTY, NIX_ENV, SYSTEMD_ENV, Target, get, get_plan, post, post_plan, with_after,
    },
    container::config::cli::{ApplyArgs, ConfigCommand, UpdateArgs},
    common::{
        command::CommandAfter,
        nix::{ApplyQuery, ApplyWhen, UpdateData, apply, build, update},
        response::{ResponseResult, command_response, raw_response},
        secret,
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

fn target(container: &str) -> Target {
    Target::Container(container.to_string())
}

pub async fn get_cli(container: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-config-get", target(container), EMPTY),
        ["container", container, "config", "get"],
    )
    .await
}

pub async fn set_cli(container: &str, body: Vec<u8>) -> ResponseResult<String> {
    post(
        post_plan("container-config-set", target(container), EMPTY, true),
        Some(body),
        ["container", container, "config", "set"],
    )
    .await
}

pub async fn version_cli(container: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-config-version", target(container), EMPTY),
        ["container", container, "config", "version"],
    )
    .await
}

pub async fn update_cli(
    container: &str,
    args: &UpdateArgs,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let mut argv = vec!["container", container, "config", "update"];
    argv.extend(args.inputs.iter().map(String::as_str));

    let plan = with_after(
        post_plan("container-config-update", target(container), NIX_ENV, false),
        after,
    );
    post(plan, None, argv).await
}

pub async fn build_cli(
    container: &str,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let plan = with_after(
        post_plan("container-config-build", target(container), NIX_ENV, false),
        after,
    );
    post(plan, None, ["container", container, "config", "build"]).await
}

pub async fn apply_cli(
    container: &str,
    args: &ApplyArgs,
    after: Option<CommandAfter>,
) -> ResponseResult<String> {
    let mut argv = vec!["container", container, "config", "apply"];
    if let Some(when) = &args.when {
        argv.extend(["--when", when]);
    }

    let plan = with_after(
        post_plan("container-config-apply", target(container), NIX_ENV, false),
        after,
    );
    post(plan, None, argv).await
}

pub async fn secret_list_cli(container: &str, get_values: bool) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["container", container, "config", "secret"];
    if get_values {
        argv.push("--get");
    }

    get(
        get_plan(
            "container-config-secret-list",
            target(container),
            SYSTEMD_ENV,
        ),
        argv,
    )
    .await
}

pub async fn secret_get_cli(container: &str, secret: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan(
            "container-config-secret-get",
            target(container),
            SYSTEMD_ENV,
        ),
        ["container", container, "config", "secret", "get", secret],
    )
    .await
}

pub async fn secret_set_cli(
    container: &str,
    secret: &str,
    body: Vec<u8>,
) -> ResponseResult<String> {
    post(
        post_plan(
            "container-config-secret-set",
            target(container),
            SYSTEMD_ENV,
            true,
        ),
        Some(body),
        ["container", container, "config", "secret", "set", secret],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/get")]
async fn get_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    get_cli(&path.into_inner()).await.map(raw_response)
}

#[post("/set")]
async fn set_endpoint(
    path: web::Path<String>,
    data: web::Bytes,
) -> ResponseResult<impl Responder> {
    set_cli(&path.into_inner(), data.to_vec())
        .await
        .map(command_response)
}

#[get("/version")]
async fn version_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    version_cli(&path.into_inner()).await.map(raw_response)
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
    body: &[u8],
) -> ResponseResult<Vec<u8>> {
    match command {
        ConfigCommand::Get => crate::common::file::read_file(config_dir.join("flake.nix")).await,
        ConfigCommand::Set => {
            crate::common::file::write_file(config_dir.join("flake.nix"), body).await?;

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

            Ok(vec![])
        }
        ConfigCommand::Version => {
            crate::common::file::read_file(config_dir.join("flake.lock")).await
        }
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
