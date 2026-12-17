use actix_web::{Responder, post};
use tokio::process::Command;

use crate::{
    cli::{SYSTEMD_ENV, Target, post as cli_post, post_plan},
    host::power::cli::PowerCommand,
    common::{
        command::execute_command_simple,
        env::systemd,
        response::{ResponseError, ResponseResult, command_response},
    },
};

pub async fn off_cli() -> ResponseResult<String> {
    cli_post(
        post_plan("host-power-off", Target::Host, SYSTEMD_ENV, false),
        None,
        ["host", "power", "off"],
    )
    .await
}

pub async fn reboot_cli() -> ResponseResult<String> {
    cli_post(
        post_plan("host-power-reboot", Target::Host, SYSTEMD_ENV, false),
        None,
        ["host", "power", "reboot"],
    )
    .await
}

#[post("/off")]
async fn off_endpoint() -> ResponseResult<impl Responder> {
    off_cli().await.map(command_response)
}

#[post("/reboot")]
async fn reboot_endpoint() -> ResponseResult<impl Responder> {
    reboot_cli().await.map(command_response)
}

pub async fn dispatch(power: &PowerCommand) -> ResponseResult<Vec<u8>> {
    let mut command = Command::new(format!("{}systemctl", systemd()));
    command.arg(match power {
        PowerCommand::Off => "poweroff",
        PowerCommand::Reboot => "reboot",
    });

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| ResponseError::new(format!("Could not change power state: {e}")))?;

    Ok(vec![])
}
