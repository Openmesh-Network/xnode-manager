use clap::{ArgAction, Args, Parser};

pub use crate::container::cli as container_cli;
pub use crate::host::cli as host_cli;

#[derive(Parser)]
#[command(
    name = "xnode-manager",
    version,
    about = "Manage an XNode host and its containers",
    disable_help_subcommand = true,
    disable_help_flag = true
)]
pub struct Cli {
    /// Print help. `-h` stays available for user-supplied values.
    #[arg(long, global = true, action = ArgAction::Help)]
    help: Option<bool>,

    /// Internal: execute the command instead of wrapping it in systemd-run.
    #[arg(long, global = true, hide = true)]
    pub runner: bool,

    #[command(flatten)]
    pub schedule: ScheduleArgs,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(clap::Subcommand)]
pub enum Command {
    #[command(subcommand)]
    Host(host_cli::Command),
    Container(Box<container_cli::ContainerRoot>),
}

#[derive(Clone, Default, Args)]
pub struct ScheduleArgs {
    /// Wait until this job unit has finished (any result).
    #[arg(
        long = "after-unit",
        value_name = "ID",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_unit: Vec<String>,

    /// Wait until this job unit has finished successfully.
    #[arg(
        long = "after-unit-success",
        value_name = "ID",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_unit_success: Vec<String>,

    /// Wait until this epoch timestamp, in systemd @<epoch> form.
    #[arg(
        long = "after-timestamp",
        value_name = "@EPOCH",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_timestamp: Option<String>,
}

impl ScheduleArgs {
    pub fn is_empty(&self) -> bool {
        self.after_unit.is_empty()
            && self.after_unit_success.is_empty()
            && self.after_timestamp.is_none()
    }
}
