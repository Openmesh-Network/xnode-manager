use clap::Subcommand;

use crate::{
    cli::{Plan, SYSTEMD_ENV, Target, post_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum PowerCommand {
    Off,
    Reboot,
}

impl PowerCommand {
    pub fn plan(&self) -> ResponseResult<Plan> {
        let label = match self {
            PowerCommand::Off => "off",
            PowerCommand::Reboot => "reboot",
        };

        Ok(post_plan(
            format!("host-power-{label}"),
            Target::Host,
            SYSTEMD_ENV,
            false,
        ))
    }
}
