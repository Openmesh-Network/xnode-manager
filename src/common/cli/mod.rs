pub mod args;
pub mod body;
mod dispatch;
pub mod plan;
pub mod registry;
mod wrap;

use std::ffi::OsString;

use clap::FromArgMatches;

pub use plan::{
    EnvKey, Kind, Plan, Target, get_plan, post_plan, schedule_from_after,
};
pub use registry::CliRegistry;
pub use wrap::{get, get_bytes, post, print_error};

use crate::common::response::ResponseError;

pub async fn main(args: Vec<OsString>) -> i32 {
    let matches = match registry::parse(&args) {
        Ok(matches) => matches,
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

    let schedule = match args::ScheduleArgs::from_arg_matches(&matches) {
        Ok(schedule) => schedule,
        Err(e) => return print_error(&ResponseError::new(e.to_string())),
    };
    let argv: Vec<OsString> = args.into_iter().skip(1).collect();
    let runner = matches.get_flag("runner");

    match registry::resolve_route(&matches) {
        Ok(Some(route)) => {
            if runner {
                dispatch::run_route(route, schedule).await
            } else {
                wrap::wrap_route(route, argv, schedule).await
            }
        }
        Ok(None) => print_error(&ResponseError::new("Unknown command.")),
        Err(error) => print_error(&error),
    }
}
