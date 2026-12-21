use clap::{Args, Subcommand};

use crate::{
    cli::{DATADIR_ENV, DATADIR_NIX, DATADIR_SYSTEMD, EMPTY, Kind, Plan, Target},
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
    Secret(SecretArgs),
}

#[derive(Args)]
pub struct UpdateArgs {
    /// Inputs to update. Omit to update all.
    #[arg(allow_hyphen_values = true)]
    pub inputs: Vec<String>,
}

#[derive(Args)]
pub struct ConfigBuildArgs {}

#[derive(Args)]
pub struct ApplyArgs {
    /// now or next-boot.
    #[arg(long, allow_hyphen_values = true)]
    pub when: Option<String>,
}

#[derive(Args)]
pub struct SecretArgs {
    /// Include the decrypted secret values when listing.
    #[arg(long)]
    pub get: bool,

    #[command(subcommand)]
    pub action: Option<SecretAction>,
}

#[derive(Subcommand)]
pub enum SecretAction {
    Get {
        #[arg(allow_hyphen_values = true)]
        id: String,
    },
    Set {
        #[arg(allow_hyphen_values = true)]
        id: String,
    },
}

impl SecretArgs {
    pub fn kind_body(&self) -> (Kind, &'static str, bool) {
        match &self.action {
            None => (Kind::Get, "secret-list", false),
            Some(SecretAction::Get { .. }) => (Kind::Get, "secret-get", false),
            Some(SecretAction::Set { .. }) => (Kind::Post, "secret-set", true),
        }
    }
}

impl ConfigCommand {
    pub fn plan(&self, prefix: &str, target: Target, is_host: bool) -> ResponseResult<Plan> {
        let (kind, envs, label, body) = match self {
            ConfigCommand::Get => (
                Kind::Get,
                if is_host { DATADIR_ENV } else { EMPTY },
                "get",
                false,
            ),
            ConfigCommand::Set => (
                Kind::Post,
                if is_host { DATADIR_ENV } else { EMPTY },
                "set",
                true,
            ),
            ConfigCommand::Version => (
                Kind::Get,
                if is_host { DATADIR_ENV } else { EMPTY },
                "version",
                false,
            ),
            ConfigCommand::Update(_) => (
                Kind::Post,
                if is_host {
                    DATADIR_NIX
                } else {
                    crate::cli::NIX_ENV
                },
                "update",
                false,
            ),
            ConfigCommand::Build(_) => (
                Kind::Post,
                if is_host {
                    DATADIR_NIX
                } else {
                    crate::cli::NIX_ENV
                },
                "build",
                false,
            ),
            ConfigCommand::Apply(_) => (
                Kind::Post,
                if is_host {
                    DATADIR_NIX
                } else {
                    crate::cli::NIX_ENV
                },
                "apply",
                false,
            ),
            ConfigCommand::Secret(secret) => {
                let (kind, label, body) = secret.kind_body();
                (
                    kind,
                    if is_host {
                        DATADIR_SYSTEMD
                    } else {
                        crate::cli::SYSTEMD_ENV
                    },
                    label,
                    body,
                )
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
