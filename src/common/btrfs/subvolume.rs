use std::path::Path;

use tokio::process::Command;

use crate::common::{
    command::execute_command_simple,
    env::btrfs,
    response::{ResponseError, ResponseResult},
};

pub async fn create(path: impl AsRef<Path>) -> ResponseResult<()> {
    let path = path.as_ref();
    let mut command = Command::new(format!("{}btrfs", btrfs()));
    command
        .args(["--quiet", "subvolume", "create", "--parents"])
        .arg(path);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not create subvolume {path}: {e}",
                path = path.display()
            ))
        })
}

pub async fn delete(path: impl AsRef<Path>) -> ResponseResult<()> {
    let path = path.as_ref();
    let mut command = Command::new(format!("{}btrfs", btrfs()));
    command
        .args(["--quiet", "subvolume", "delete", "--recursive"])
        .arg(path);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not delete subvolume {path}: {e}",
                path = path.display()
            ))
        })
}

/// Use readonly: true to take a snapshot, use readonly: false to restore a snapshot
pub async fn snapshot(
    source: impl AsRef<Path>,
    destination: impl AsRef<Path>,
    readonly: bool,
) -> ResponseResult<()> {
    let source = source.as_ref();
    let destination = destination.as_ref();
    let mut command = Command::new(format!("{}btrfs", btrfs()));
    command
        .args(["--quiet", "subvolume", "snapshot"])
        .args([source, destination]);
    if readonly {
        command.arg("-r");
    }

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not snapshot {source} to {destination}: {e}",
                source = source.display(),
                destination = destination.display()
            ))
        })
}

pub async fn is_read_only(path: impl AsRef<Path>) -> ResponseResult<bool> {
    let path = path.as_ref();
    let mut command = Command::new(format!("{}btrfs", btrfs()));
    command
        .args(["property", "get", "-t", "subvolume"])
        .arg(path)
        .arg("ro");

    let output = execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not get read-only property of {}: {e}",
                path.display()
            ))
        })?;
    let output = String::from_utf8(output).map_err(|e| {
        ResponseError::new(format!(
            "Read-only property of {} was not UTF-8: {e}",
            path.display()
        ))
    })?;

    match output.trim() {
        "ro=true" => Ok(true),
        "ro=false" => Ok(false),
        other => Err(ResponseError::new(format!(
            "Unexpected read-only property of {}: {other}",
            path.display()
        ))),
    }
}
