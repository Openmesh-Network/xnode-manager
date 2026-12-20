use clap::{Args, Subcommand};

use crate::{
    cli::{Kind, Plan, SYSTEMD_ENV, Target, get_plan, post_plan},
    common::response::ResponseResult,
};

#[derive(Args)]
pub struct ProcessArgs {
    #[arg(long)]
    pub info: bool,
    #[arg(long)]
    pub status: bool,
    #[arg(long)]
    pub usage: bool,

    #[arg(allow_hyphen_values = true)]
    pub unit: Option<String>,

    #[command(subcommand)]
    pub action: Option<ProcessAction>,
}

#[derive(Subcommand)]
pub enum ProcessAction {
    Info,
    Status,
    Usage,
    Logs(LogsArgs),
    Start,
    Stop,
    Restart,
    Reload,
}

#[derive(Args)]
pub struct LogsArgs {
    #[arg(long)]
    pub level: Option<String>,
    /// Epoch time in microseconds.
    #[arg(long)]
    pub after: Option<u64>,
    #[arg(long)]
    pub max: Option<u64>,
}

impl ProcessArgs {
    pub fn plan(&self, prefix: &str, target: Target) -> ResponseResult<Plan> {
        let (kind, label) = match &self.action {
            None => (Kind::Get, "list"),
            Some(ProcessAction::Info) => (Kind::Get, "info"),
            Some(ProcessAction::Status) => (Kind::Get, "status"),
            Some(ProcessAction::Usage) => (Kind::Get, "usage"),
            Some(ProcessAction::Logs(_)) => (Kind::Get, "logs"),
            Some(ProcessAction::Start) => (Kind::Post, "start"),
            Some(ProcessAction::Stop) => (Kind::Post, "stop"),
            Some(ProcessAction::Restart) => (Kind::Post, "restart"),
            Some(ProcessAction::Reload) => (Kind::Post, "reload"),
        };

        Ok(match kind {
            Kind::Get => get_plan(format!("{prefix}-process-{label}"), target, SYSTEMD_ENV),
            Kind::Post => post_plan(
                format!("{prefix}-process-{label}"),
                target,
                SYSTEMD_ENV,
                false,
            ),
        })
    }
}
