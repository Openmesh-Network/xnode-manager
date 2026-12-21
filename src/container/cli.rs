use clap::{Args, Subcommand};

use crate::{
    cli::{
        CONTAINER_CREATE_ENV, DATADIR_ENV, DATADIR_SYSTEMD_BTRFS, Plan, Target, get_plan, post_plan,
    },
    common::response::{ResponseError, ResponseResult},
};

#[derive(Args)]
pub struct ContainerRoot {
    /// Container name. Omit to list containers.
    #[arg(allow_hyphen_values = true)]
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
        self.name
            .as_deref()
            .ok_or_else(|| ResponseError::new("A container name is required for this command."))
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

    pub async fn dispatch(
        &self,
        body: crate::cli::body::Body,
    ) -> ResponseResult<crate::common::response::ResponseBody> {
        let Some(command) = &self.command else {
            return crate::container::handlers::list().await.map(Into::into);
        };

        let name = self.name()?;

        match command {
            ContainerCommand::Create => {
                crate::container::handlers::create(name).await?;
                Ok(crate::common::response::ResponseBody::empty())
            }
            ContainerCommand::Remove => {
                crate::container::handlers::remove(name).await?;
                Ok(crate::common::response::ResponseBody::empty())
            }
            ContainerCommand::Backup(backup) => {
                crate::container::backup::handlers::dispatch(backup, name)
                    .await
                    .map(Into::into)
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
            ContainerCommand::File(file) => {
                crate::container::file::handlers::dispatch(file, body).await
            }
            ContainerCommand::Info(info) => {
                crate::container::info::handlers::dispatch(info, std::path::Path::new("/config"))
                    .await
                    .map(Into::into)
            }
            ContainerCommand::Process(process) => {
                crate::container::process::handlers::dispatch(process)
                    .await
                    .map(Into::into)
            }
            ContainerCommand::Transfer(transfer) => match transfer {
                crate::container::transfer::cli::TransferCommand::Backup(backup) => {
                    crate::container::transfer::backup::handlers::dispatch(name, backup, body).await
                }
            },
        }
    }
}
