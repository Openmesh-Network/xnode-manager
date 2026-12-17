use actix_web::{Responder, get, post, web};
use tokio::process::Command;

use crate::{
    cli::{
        CONTAINER_CREATE_ENV, DATADIR_ENV, DATADIR_SYSTEMD_BTRFS, Target, get, get_plan, post,
        post_plan,
    },
    common::{
        btrfs::{quota, subvolume},
        command::execute_command_simple,
        env::{build_base, datadir, default_permission, systemd},
        file::{ReadFolderOptions, metadata, read_folder, write_link},
        nix::copy as nix_copy,
        path::get_scope_root,
        process::{SystemCtlCommand, execute},
        response::{ResponseError, ResponseResult, TypedResponseError, command_response, json_bytes, raw_response},
    },
    container::models::Container,
    host::permission::handlers::{get_permission, set_permission},
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli() -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-list", Target::Host, DATADIR_ENV),
        ["container"],
    )
    .await
}

pub async fn create_cli(container: &str) -> ResponseResult<String> {
    post(
        post_plan(
            "container-create",
            Target::Host,
            CONTAINER_CREATE_ENV,
            false,
        ),
        None,
        ["container", container, "create"],
    )
    .await
}

pub async fn remove_cli(container: &str) -> ResponseResult<String> {
    post(
        post_plan(
            "container-remove",
            Target::Host,
            DATADIR_SYSTEMD_BTRFS,
            false,
        ),
        None,
        ["container", container, "remove"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn container_endpoint() -> ResponseResult<impl Responder> {
    list_cli().await.map(raw_response)
}

#[post("/create")]
async fn create_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    create_cli(&path.into_inner()).await.map(command_response)
}

#[post("/remove")]
async fn remove_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    remove_cli(&path.into_inner()).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn list() -> ResponseResult<Vec<u8>> {
    let path = datadir().join("container");
    let items = read_folder(path, &ReadFolderOptions::default()).await?;

    json_bytes(
        &items
            .into_iter()
            .map(|item| Container { id: item.name })
            .collect::<Vec<_>>(),
    )
}

pub async fn create(name: &str) -> ResponseResult<()> {
    let kind = "container";
    let scope = [kind, name];
    let root = get_scope_root(&scope);
    let data_root = root.join("data");

    subvolume::create(&root).await?;
    quota::enable(&root).await?;
    subvolume::create(&data_root).await?;

    let permission = get_permission(kind, name).await.or_else(|e| {
        if let Some(TypedResponseError::PathNotFound { path: _path }) = &e.typed_error {
            return Ok(default_permission().container);
        }

        Err(e)
    })?;
    set_permission(permission, kind, name, false, false).await?;

    let build_base = build_base()?.container;
    nix_copy(&build_base, &data_root).await?;
    write_link(&build_base, data_root.join("new-result")).await?;

    let mut command = Command::new(format!("{}systemd-run", systemd()));
    command.args([
        "--pipe",
        "--quiet",
        "--collect",
        "--property",
        "Type=oneshot",
        "--root-directory",
    ]);
    command.arg(&data_root).arg("/new-result/first-install");
    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| ResponseError::new(format!("Could not perform first install: {e}")))?;

    crate::common::file::shift(&root, "foreign").await?;

    execute(
        None::<String>,
        format!("container@{name}.service"),
        SystemCtlCommand::Start,
    )
    .await
}

pub async fn remove(name: &str) -> ResponseResult<()> {
    ensure_initialized(name).await?;

    let root = get_scope_root(&["container", name]);

    execute(
        None::<String>,
        format!("container@{name}.service"),
        SystemCtlCommand::Stop,
    )
    .await?;
    subvolume::delete(&root).await
}

pub async fn ensure_initialized(container: impl AsRef<str>) -> ResponseResult<()> {
    let container = container.as_ref();
    let scope = ["container", container];

    metadata(get_scope_root(&scope))
        .await
        .map(|_metadata| ())
        .map_err(|e| {
            if let Some(TypedResponseError::PathNotFound { path: _path }) = &e.typed_error {
                ResponseError::new(format!("Container {container} hasn't been created yet."))
            } else {
                e
            }
        })
}
