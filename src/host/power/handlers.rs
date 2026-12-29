use tokio::process::Command;

use crate::{
    common::{
        command::execute_command_simple,
        env::systemd,
        response::{ResponseError, ResponseBody, ResponseResult},
    },
};

use super::Path as ModulePath;

#[xnode_manager_macros::post("off")]
pub async fn off(path: ModulePath) -> ResponseResult<ResponseBody> {
    let _ = path;
    run("poweroff").await
}

#[xnode_manager_macros::post("reboot")]
pub async fn reboot(path: ModulePath) -> ResponseResult<ResponseBody> {
    let _ = path;
    run("reboot").await
}

async fn run(action: &str) -> ResponseResult<ResponseBody> {
    let mut command = Command::new(format!("{}systemctl", systemd()));
    command.arg(action);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| ResponseError::new(format!("Could not change power state: {e}")))?;

    Ok(ResponseBody::empty())
}
