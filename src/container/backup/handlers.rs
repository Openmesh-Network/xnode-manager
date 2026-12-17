use std::time::{Duration, SystemTime, UNIX_EPOCH};

use actix_web::{Responder, get, post, web};
use tokio::process::Command;

use crate::{
    cli::{
        DATADIR_BTRFS, DATADIR_SYSTEMD_BTRFS, DATADIR_SYSTEMD_BTRFS_FIND, Target, get, get_plan,
        post, post_plan,
    },
    container::backup::cli::{BackupAction, BackupArgs},
    common::{
        btrfs::subvolume,
        command::execute_command_simple,
        env::find,
        file::{ReadFolderOptions, create_folder, read_folder, r#move, shift},
        path::get_scoped_path,
        process::{SystemCtlCommand, execute},
        response::{ResponseError, ResponseResult, command_response, json_bytes, raw_response},
    },
    container::{
        backup::models::Backup,
        handlers::ensure_initialized,
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

fn label(base: &str, container: &str, backup: Option<&str>) -> String {
    if backup.is_some() {
        format!("{base}-{container}")
    } else {
        base.to_string()
    }
}

pub async fn list_cli(container: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan(label("container-backup-list", container, None), Target::Host, DATADIR_BTRFS),
        ["container", container, "backup"],
    )
    .await
}

async fn action_cli(
    container: &str,
    backup: &str,
    action: &str,
    envs: &'static [crate::cli::EnvKey],
    body: bool,
) -> ResponseResult<String> {
    let base = format!("container-backup-{action}");
    let plan = post_plan(label(&base, container, Some(backup)), Target::Host, envs, body);
    post(
        plan,
        None,
        ["container", container, "backup", backup, action],
    )
    .await
}

pub async fn create_cli(container: &str, backup: &str) -> ResponseResult<String> {
    action_cli(
        container,
        backup,
        "create",
        DATADIR_SYSTEMD_BTRFS,
        false,
    )
    .await
}

pub async fn restore_cli(container: &str, backup: &str) -> ResponseResult<String> {
    action_cli(
        container,
        backup,
        "restore",
        DATADIR_SYSTEMD_BTRFS_FIND,
        false,
    )
    .await
}

pub async fn remove_cli(container: &str, backup: &str) -> ResponseResult<String> {
    action_cli(container, backup, "remove", DATADIR_BTRFS, false).await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn backup_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    list_cli(&path.into_inner()).await.map(raw_response)
}

#[post("/create")]
async fn create_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, backup) = path.into_inner();
    create_cli(&container, &backup).await.map(command_response)
}

#[post("/restore")]
async fn restore_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, backup) = path.into_inner();
    restore_cli(&container, &backup).await.map(command_response)
}

#[post("/remove")]
async fn remove_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, backup) = path.into_inner();
    remove_cli(&container, &backup).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &BackupArgs, name: &str) -> ResponseResult<Vec<u8>> {
    ensure_initialized(name).await?;

    let scope = ["container", name];

    match &args.action {
        None => {
            let path = get_scoped_path(&scope, &["backup"]);
            let items = read_folder(path, &ReadFolderOptions::default()).await?;
            json_bytes(
                &items
                    .into_iter()
                    .map(|item| Backup { id: item.name })
                    .collect::<Vec<_>>(),
            )
        }
        Some(BackupAction::Create) => {
            let backup = args.backup.as_deref().ok_or_else(|| {
                ResponseError::new("A backup name is required to create a backup.")
            })?;
            let root = get_scoped_path(&scope, &["data"]);
            let snapshot = get_scoped_path(&scope, &["backup", backup]);
            let parent = get_scoped_path(&scope, &["backup"]);

            create_folder(&parent).await?;
            shift(&parent, "foreign").await?;
            subvolume::snapshot(&root, &snapshot, true).await?;
            Ok(vec![])
        }
        Some(BackupAction::Restore) => {
            let backup = args.backup.as_deref().ok_or_else(|| {
                ResponseError::new("A backup name is required to restore a backup.")
            })?;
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
            .await?;

            Ok(vec![])
        }
        Some(BackupAction::Remove) => {
            let backup = args.backup.as_deref().ok_or_else(|| {
                ResponseError::new("A backup name is required to remove a backup.")
            })?;
            let path = get_scoped_path(&scope, &["backup", backup]);
            subvolume::delete(&path).await?;
            Ok(vec![])
        }
    }
}
