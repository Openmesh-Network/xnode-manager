use clap::Subcommand;

use crate::{
    cli::{Kind, Plan, Target},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum Command {
    #[command(subcommand)]
    Config(crate::host::config::cli::ConfigCommand),
    #[command(subcommand)]
    File(crate::host::file::cli::FileCommand),
    #[command(subcommand)]
    Hardware(crate::host::hardware::cli::HardwareCommand),
    #[command(subcommand)]
    Info(crate::host::info::cli::InfoCommand),
    #[command(subcommand)]
    Permission(crate::host::permission::cli::PermissionCommand),
    #[command(subcommand)]
    Power(crate::host::power::cli::PowerCommand),
    Process(crate::host::process::cli::ProcessArgs),
}

impl Command {
    pub fn plan(&self) -> ResponseResult<Plan> {
        match self {
            Command::Config(config) => config.plan("host", Target::Host, true),
            Command::File(file) => file.plan("host", Target::Host),
            Command::Hardware(hardware) => hardware.plan(),
            Command::Info(info) => info.plan("host", Target::Host),
            Command::Permission(permission) => permission.plan(),
            Command::Power(power) => power.plan(),
            Command::Process(process) => process.plan("host", Target::Host),
        }
    }

    pub async fn dispatch(&self, body: &[u8]) -> ResponseResult<Vec<u8>> {
        let config_dir = crate::host::handlers::config_dir();
        let result_link = crate::common::path::get_scoped_path(&["host"], &["new-result"]);

        match self {
            Command::Config(config) => {
                crate::host::config::handlers::dispatch(config, &config_dir, &result_link, None, body)
                    .await
            }
            Command::File(file) => crate::host::file::handlers::dispatch(file, body).await,
            Command::Hardware(hardware) => hardware.dispatch().await,
            Command::Info(info) => crate::host::info::handlers::dispatch(info, &config_dir).await,
            Command::Permission(permission) => permission.dispatch(body).await,
            Command::Power(power) => crate::host::power::handlers::dispatch(power).await,
            Command::Process(process) => crate::host::process::handlers::dispatch(process).await,
        }
    }
}
