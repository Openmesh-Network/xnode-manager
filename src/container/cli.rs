use clap::{Args, Subcommand};

use crate::{
    cli::{
        CONTAINER_CREATE_ENV, DATADIR_BTRFS, DATADIR_ENV, DATADIR_SYSTEMD_BTRFS,
        DATADIR_SYSTEMD_BTRFS_FIND, Kind, Plan, Target, get_plan, post_plan,
    },
    common::response::{ResponseError, ResponseResult},
};

#[derive(Args)]
pub struct ContainerRoot {
    /// Container name. Omit to list containers.
    pub name: Option<String>,

    #[command(subcommand)]
    pub command: Option<ContainerCommand>,
}

#[derive(Subcommand)]
pub enum ContainerCommand {
    Create,
    Remove,
    Backup(crate::container::backup::cli::BackupArgs),
    #[command(subcommand)]
    Config(crate::container::config::cli::ConfigCommand),
    #[command(subcommand)]
    File(crate::host::file::cli::FileCommand),
    #[command(subcommand)]
    Info(crate::container::info::cli::InfoCommand),
    Process(crate::container::process::cli::ProcessArgs),
    #[command(subcommand)]
    Transfer(crate::container::transfer::cli::TransferCommand),
}

impl ContainerRoot {
    pub fn name(&self) -> ResponseResult<&str> {
        self.name.as_deref().ok_or_else(|| {
            ResponseError::new("A container name is required for this command.")
        })
    }

    pub fn target(&self) -> ResponseResult<Target> {
        Ok(Target::Container(self.name()?.to_string()))
    }

    pub fn plan(&self) -> ResponseResult<Plan> {
        let Some(command) = &self.command else {
            if self.name.is_some() {
                return Err(ResponseError::new(
                    "A container command is required when a container name is provided.",
                ));
            }

            return Ok(get_plan("container-list", Target::Host, DATADIR_ENV));
        };

        match command {
            ContainerCommand::Create => Ok(post_plan(
                "container-create",
                Target::Host,
                CONTAINER_CREATE_ENV,
                false,
            )),
            ContainerCommand::Remove => Ok(post_plan(
                "container-remove",
                Target::Host,
                DATADIR_SYSTEMD_BTRFS,
                false,
            )),
            ContainerCommand::Backup(backup) => backup.plan(self.name()?),
            ContainerCommand::Config(config) => config.plan("container", self.target()?, false),
            ContainerCommand::File(file) => file.plan("container", self.target()?),
            ContainerCommand::Info(info) => info.plan("container", self.target()?),
            ContainerCommand::Process(process) => process.plan("container", self.target()?),
            ContainerCommand::Transfer(transfer) => transfer.plan(self.name()?),
        }
    }

    pub async fn dispatch(&self, body: &[u8]) -> ResponseResult<Vec<u8>> {
        let Some(command) = &self.command else {
            return crate::container::handlers::list().await;
        };

        let name = self.name()?;

        match command {
            ContainerCommand::Create => {
                crate::container::handlers::create(name).await?;
                Ok(vec![])
            }
            ContainerCommand::Remove => {
                crate::container::handlers::remove(name).await?;
                Ok(vec![])
            }
            ContainerCommand::Backup(backup) => {
                crate::container::backup::handlers::dispatch(backup, name).await
            }
            ContainerCommand::Config(config) => {
                crate::container::config::handlers::dispatch(
                    config,
                    std::path::Path::new("/config"),
                    std::path::Path::new("/new-result"),
                    Some(name),
                    body,
                )
                .await
            }
            ContainerCommand::File(file) => crate::container::file::handlers::dispatch(file, body).await,
            ContainerCommand::Info(info) => {
                crate::container::info::handlers::dispatch(info, std::path::Path::new("/config")).await
            }
            ContainerCommand::Process(process) => {
                crate::container::process::handlers::dispatch(process).await
            }
            ContainerCommand::Transfer(transfer) => match transfer {
                crate::container::transfer::cli::TransferCommand::Backup(backup) => {
                    crate::container::transfer::backup::handlers::dispatch(name, backup, body).await
                }
            },
        }
    }
}
