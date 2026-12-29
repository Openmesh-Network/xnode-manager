use tokio::process::Command;
use crate::{
    common::{
        btrfs::{quota, subvolume},
        command::execute_command_simple,
        env::{build_base, default_permission, systemd},
        file::{metadata, write_link},
        nix::copy as nix_copy,
        path::get_scope_root,
        process::{SystemCtlCommand, execute},
        response::{ResponseBody, ResponseError, ResponseResult, TypedResponseError, json_body},
    },
    host::permission::handlers::{get_permission, set_permission},
};

use super::{Path as ModulePath, item::Path as ItemPath};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath) -> ResponseResult<ResponseBody> {
    let _ = path;
    let items = crate::common::file::read_folder(
        crate::common::env::datadir().join("container"),
        &crate::common::file::ReadFolderOptions::default(),
    )
    .await?;
    json_body(
        &items
            .into_iter()
            .map(|item| super::models::Container { id: item.name })
            .collect::<Vec<_>>(),
    )
}

#[xnode_manager_macros::post("create")]
pub async fn create(path: ItemPath) -> ResponseResult<ResponseBody> {
    create_impl(&path.container).await?;
    Ok(ResponseBody::empty())
}

#[xnode_manager_macros::post("remove")]
pub async fn remove(path: ItemPath) -> ResponseResult<ResponseBody> {
    remove_impl(&path.container).await?;
    Ok(ResponseBody::empty())
}


pub async fn create_impl(name: &str) -> ResponseResult<()> {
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

pub async fn remove_impl(name: &str) -> ResponseResult<()> {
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
