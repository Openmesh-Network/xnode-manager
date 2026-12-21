use clap::{Args, Subcommand};

use crate::{
    cli::{
        DATADIR_BTRFS, DATADIR_SYSTEMD_BTRFS, DATADIR_SYSTEMD_BTRFS_FIND, Plan, Target, get_plan,
        post_plan,
    },
    common::response::ResponseResult,
};

#[derive(Args)]
pub struct BackupArgs {
    #[arg(allow_hyphen_values = true)]
    pub backup: Option<String>,

    #[command(subcommand)]
    pub action: Option<BackupAction>,
}

#[derive(Subcommand)]
pub enum BackupAction {
    Create,
    Restore,
    Remove,
}

impl BackupArgs {
    pub fn plan(&self, name: &str) -> ResponseResult<Plan> {
        match &self.action {
            None => Ok(get_plan(
                "container-backup-list",
                Target::Host,
                DATADIR_BTRFS,
            )),
            Some(BackupAction::Create) => Ok(post_plan(
                "container-backup-create",
                Target::Host,
                DATADIR_SYSTEMD_BTRFS,
                false,
            )),
            Some(BackupAction::Restore) => Ok(post_plan(
                "container-backup-restore",
                Target::Host,
                DATADIR_SYSTEMD_BTRFS_FIND,
                false,
            )),
            Some(BackupAction::Remove) => Ok(post_plan(
                "container-backup-remove",
                Target::Host,
                DATADIR_BTRFS,
                false,
            )),
        }
        .map(|mut plan| {
            if self.backup.is_some() {
                plan.label = format!("{}-{}", plan.label, name);
            }
            plan
        })
    }
}
