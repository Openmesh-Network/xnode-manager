use clap::{Args, Subcommand};

use crate::{
    cli::{DATADIR_ENV, DATADIR_SYSTEMD_BTRFS, Kind, Plan, Target, get_plan, post_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum PermissionCommand {
    Container(PermissionArgs),
    VirtualMachine(PermissionArgs),
}

#[derive(Args)]
pub struct PermissionArgs {
    #[arg(allow_hyphen_values = true)]
    pub name: String,

    #[command(subcommand)]
    pub action: PermissionAction,
}

#[derive(Subcommand)]
pub enum PermissionAction {
    Get,
    Set(PermissionSetArgs),
}

#[derive(Args)]
pub struct PermissionSetArgs {
    #[arg(long)]
    pub detect_changes: Option<bool>,
    #[arg(long)]
    pub allow_restart: Option<bool>,
}

impl PermissionAction {
    pub fn kind(&self) -> Kind {
        match self {
            PermissionAction::Get => Kind::Get,
            PermissionAction::Set(_) => Kind::Post,
        }
    }
}

impl PermissionCommand {
    pub fn plan(&self) -> ResponseResult<Plan> {
        let (kind, label) = match self {
            PermissionCommand::Container(args) => (args.action.kind(), "container"),
            PermissionCommand::VirtualMachine(args) => (args.action.kind(), "virtual-machine"),
        };

        Ok(match kind {
            Kind::Get => get_plan(
                format!("host-permission-{label}-get"),
                Target::Host,
                DATADIR_ENV,
            ),
            Kind::Post => post_plan(
                format!("host-permission-{label}-set"),
                Target::Host,
                DATADIR_SYSTEMD_BTRFS,
                true,
            ),
        })
    }

    pub async fn dispatch(
        &self,
        body: crate::cli::body::Body,
    ) -> ResponseResult<crate::common::response::ResponseBody> {
        let body = body.into_bytes().await?;
        match self {
            PermissionCommand::Container(args) => {
                crate::host::permission::container::handlers::dispatch(args, &body)
                    .await
                    .map(Into::into)
            }
            PermissionCommand::VirtualMachine(args) => {
                crate::host::permission::virtual_machine::handlers::dispatch(args, &body)
                    .await
                    .map(Into::into)
            }
        }
    }
}
