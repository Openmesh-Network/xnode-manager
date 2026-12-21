use clap::{Args, Subcommand};

use crate::{
    cli::{DATADIR_NIX, Plan, Target, get_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum InfoCommand {
    #[command(subcommand)]
    Flake(FlakeCommand),
    Eval(EvalArgs),
}

#[derive(Subcommand)]
pub enum FlakeCommand {
    Metadata(FlakeMetadataArgs),
}

#[derive(Args)]
pub struct FlakeMetadataArgs {
    #[arg(long, allow_hyphen_values = true)]
    pub flake: String,
}

#[derive(Args)]
pub struct EvalArgs {
    #[arg(long, allow_hyphen_values = true)]
    pub statement: String,
    #[arg(long)]
    pub config: bool,
}

impl InfoCommand {
    pub fn plan(&self, prefix: &str, target: Target) -> ResponseResult<Plan> {
        let label = match self {
            InfoCommand::Flake(FlakeCommand::Metadata(_)) => "flake-metadata",
            InfoCommand::Eval(_) => "eval",
        };

        Ok(get_plan(
            format!("{prefix}-info-{label}"),
            target,
            DATADIR_NIX,
        ))
    }
}
