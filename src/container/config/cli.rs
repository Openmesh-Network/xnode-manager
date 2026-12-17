use clap::{Args, Subcommand};

use crate::{
    cli::{
        EMPTY, Kind, NIX_ENV, Plan, SYSTEMD_ENV, Target, get_plan, post_plan,
    },
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum ConfigCommand {
    Get,
    Set,
    Version,
    Update(UpdateArgs),
    Build(ConfigBuildArgs),
    Apply(ApplyArgs),
    Secret(crate::host::config::cli::SecretArgs),
}

#[derive(Args)]
pub struct UpdateArgs {
    /// Inputs to update. Omit to update all.
    pub inputs: Vec<String>,
}

#[derive(Args)]
pub struct ConfigBuildArgs {}

#[derive(Args)]
pub struct ApplyArgs {
    /// now or next-boot.
    #[arg(long)]
    pub when: Option<String>,
}

impl ConfigCommand {
    pub fn plan(&self, prefix: &str, target: Target, _is_host: bool) -> ResponseResult<Plan> {
        let (kind, envs, label, body) = match self {
            ConfigCommand::Get => (Kind::Get, EMPTY, "get", false),
            ConfigCommand::Set => (Kind::Post, EMPTY, "set", true),
            ConfigCommand::Version => (Kind::Get, EMPTY, "version", false),
            ConfigCommand::Update(_) => (Kind::Post, NIX_ENV, "update", false),
            ConfigCommand::Build(_) => (Kind::Post, NIX_ENV, "build", false),
            ConfigCommand::Apply(_) => (Kind::Post, NIX_ENV, "apply", false),
            ConfigCommand::Secret(secret) => {
                let (kind, label, body) = secret.kind_body();
                (kind, SYSTEMD_ENV, label, body)
            }
        };

        Ok(Plan {
            kind,
            target,
            envs,
            label: format!("{prefix}-config-{label}"),
            body,
            after_unit: Vec::new(),
            after_unit_success: Vec::new(),
            after_timestamp: None,
        })
    }
}
