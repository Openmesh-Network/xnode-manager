pub mod args;
pub mod body;
mod dispatch;
pub mod plan;
mod wrap;

use std::ffi::OsString;

use args::Cli;
use clap::Parser;

pub use plan::{
    BTRFS_ENV, CONTAINER_CREATE_ENV, DATADIR_BTRFS, DATADIR_ENV, DATADIR_NIX, DATADIR_SYSTEMD,
    DATADIR_SYSTEMD_BTRFS, DATADIR_SYSTEMD_BTRFS_FIND, EMPTY, Kind, NIX_ENV, Plan, SYSTEMD_ENV,
    Target, get_plan, post_plan, schedule_from_after,
};
pub use wrap::{get, get_bytes, post, print_error, wrap};

use crate::common::response::ResponseError;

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
        dispatch::run(cli.command, cli.schedule).await
    } else {
        wrap(cli.command, argv, cli.schedule).await
    }
}
