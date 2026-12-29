use std::{fmt::Display, str::FromStr};

use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Clone, Args, Serialize, Deserialize)]
pub struct UpdateData {
    #[arg(allow_hyphen_values = true)]
    pub inputs: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ApplyWhen {
    Now,
    NextBoot,
}

impl Display for ApplyWhen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplyWhen::Now => f.write_str("now"),
            ApplyWhen::NextBoot => f.write_str("next-boot"),
        }
    }
}

impl FromStr for ApplyWhen {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "now" => Ok(ApplyWhen::Now),
            "next-boot" => Ok(ApplyWhen::NextBoot),
            other => Err(format!(
                "Invalid apply time {other}; expected now or next-boot"
            )),
        }
    }
}

#[derive(Args, Serialize, Deserialize)]
pub struct ApplyQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub when: Option<ApplyWhen>,
}

#[derive(Args, Serialize, Deserialize)]
pub struct FlakeQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub flake: String,
}

#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct CliFlakeMetadata {
    pub lastModified: u64,
    pub revision: String,
}

#[derive(Serialize, Deserialize)]
pub struct FlakeMetadata {
    pub last_modified: u64,
    pub revision: String,
}

#[derive(Args, Serialize, Deserialize)]
pub struct EvalQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub statement: String,
    /// statement is a suffix for /flake#nixosConfiguration.xnode.
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<bool>,
}
