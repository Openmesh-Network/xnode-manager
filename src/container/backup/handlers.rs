use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::process::Command;

use crate::{
    common::{
        btrfs::subvolume,
        command::execute_command_simple,
        env::find,
        file::{ReadFolderOptions, create_folder, r#move, read_folder, shift},
        path::get_scoped_path,
        process::{SystemCtlCommand, execute},
        response::{ResponseBody, ResponseError, ResponseResult, json_bytes},
    },
};

use super::super::handlers::ensure_initialized;
use super::{Path as ModulePath, item::Path as ItemPath, models::Backup};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath) -> ResponseResult<ResponseBody> {
    Ok(ResponseBody::bytes(list_bytes(&path.container).await?)
        .with_content_type("application/json"))
}

#[xnode_manager_macros::post("create")]
pub async fn create(path: ItemPath) -> ResponseResult<ResponseBody> {
    create_backup(&path.container, &path.backup).await?;
    Ok(ResponseBody::empty())
}

#[xnode_manager_macros::post("restore")]
pub async fn restore(path: ItemPath) -> ResponseResult<ResponseBody> {
    restore_backup(&path.container, &path.backup).await?;
    Ok(ResponseBody::empty())
}

#[xnode_manager_macros::post("remove")]
pub async fn remove(path: ItemPath) -> ResponseResult<ResponseBody> {
    remove_backup(&path.container, &path.backup).await?;
    Ok(ResponseBody::empty())
}

 async fn list_bytes(name: &str) -> ResponseResult<Vec<u8>> {
    ensure_initialized(name).await?;
    let scope = ["container", name];
    let path = get_scoped_path(&scope, &["backup"]);
    let items = read_folder(path, &ReadFolderOptions::default()).await?;
    json_bytes(
        &items
            .into_iter()
            .map(|item| Backup { id: item.name })
            .collect::<Vec<_>>(),
    )
}

async fn create_backup(name: &str, backup: &str) -> ResponseResult<()> {
    ensure_initialized(name).await?;
    let scope = ["container", name];
    let root = get_scoped_path(&scope, &["data"]);
    let snapshot = get_scoped_path(&scope, &["backup", backup]);
    let parent = get_scoped_path(&scope, &["backup"]);

    create_folder(&parent).await?;
    shift(&parent, "foreign").await?;
    subvolume::snapshot(&root, &snapshot, true).await
}

async fn restore_backup(name: &str, backup: &str) -> ResponseResult<()> {
    ensure_initialized(name).await?;
    let scope = ["container", name];
    let root = get_scoped_path(&scope, &["data"]);
    let snapshot = get_scoped_path(&scope, &["backup", backup]);

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();

    r#move(
        &root,
        get_scoped_path(&scope, &["backup", &format!("pre-restore-{timestamp}")]),
    )
    .await?;
    subvolume::snapshot(&snapshot, &root, false).await?;

    let mut command = Command::new(format!("{}find", find()));
    command
        .arg(&root)
        .args(["-mindepth", "1", "-inum", "2", "-empty", "-delete"]);
    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not remove empty subvolume mount folders in {}: {e}",
                root.display()
            ))
        })?;

    execute(
        None::<String>,
        format!("container@{name}.service"),
        SystemCtlCommand::Restart,
    )
    .await
}

async fn remove_backup(name: &str, backup: &str) -> ResponseResult<()> {
    ensure_initialized(name).await?;
    let path = get_scoped_path(&["container", name], &["backup", backup]);
    subvolume::delete(&path).await
}
