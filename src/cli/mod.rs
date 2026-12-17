pub mod args;
mod dispatch;
pub mod plan;
mod wrap;

use std::ffi::OsString;

use args::Cli;
use clap::Parser;

pub use plan::{
    BTRFS_ENV, CONTAINER_CREATE_ENV, DATADIR_BTRFS, DATADIR_ENV, DATADIR_NIX, DATADIR_SYSTEMD,
    DATADIR_SYSTEMD_BTRFS, DATADIR_SYSTEMD_BTRFS_FIND, EMPTY, EnvKey, Kind, NIX_ENV, Plan,
    SYSTEMD_ENV, Target, get_plan, post_plan, schedule_from_after,
};
pub use wrap::{get, post, print_error, wrap};

use crate::common::{command::CommandAfter, response::ResponseError};

pub async fn main(args: Vec<OsString>) -> i32 {
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(e) => {
            if matches!(
                e.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) {
                let _ = e.print();
                return 0;
            }

            return print_error(&ResponseError::new(e.to_string()));
        }
    };
    let argv: Vec<OsString> = args.into_iter().skip(1).collect();

    if cli.runner {
        dispatch::run(cli.command).await
    } else {
        wrap(cli.command, argv, cli.schedule).await
    }
}

/// Translate the legacy HTTP `CommandOptions.after` into CLI schedule args and
/// apply them to a handler-local CLI plan.
pub fn with_after(mut plan: Plan, after: Option<CommandAfter>) -> Plan {
    let schedule = schedule_from_after(after);
    plan = plan.with_schedule(&schedule);
    plan
}
