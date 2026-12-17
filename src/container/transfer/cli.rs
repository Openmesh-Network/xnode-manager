use clap::Subcommand;

use crate::{
    cli::{DATADIR_BTRFS, DATADIR_SYSTEMD_BTRFS, Plan, Target, post_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum TransferCommand {
    #[command(subcommand)]
    Backup(TransferBackupCommand),
}

#[derive(Subcommand)]
pub enum TransferBackupCommand {
    Receive(ReceiveArgs),
    Send(SendArgs),
}

#[derive(clap::Args)]
pub struct ReceiveArgs {
    #[arg(long)]
    pub compression: Option<String>,
}

#[derive(clap::Args)]
pub struct SendArgs {
    #[arg(long)]
    pub send: Vec<String>,
    #[arg(long)]
    pub common: Vec<String>,
    #[arg(long)]
    pub receive: String,
    #[arg(long)]
    pub compression: Option<String>,
    #[arg(long)]
    pub compression_level: Option<i32>,
}

impl TransferCommand {
    pub fn plan(&self, name: &str) -> ResponseResult<Plan> {
        let mut plan = match self {
            TransferCommand::Backup(TransferBackupCommand::Receive(_)) => post_plan(
                "container-transfer-receive",
                Target::Host,
                DATADIR_SYSTEMD_BTRFS,
                true,
            ),
            TransferCommand::Backup(TransferBackupCommand::Send(_)) => post_plan(
                "container-transfer-send",
                Target::Host,
                DATADIR_BTRFS,
                false,
            ),
        };
        plan.label = format!("{}-{}", plan.label, name);
        Ok(plan)
    }
}
