use std::{fmt::Display, str::FromStr};

use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Compression {
    Zstd,
}

impl Display for Compression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Compression::Zstd => f.write_str("zstd"),
        }
    }
}

impl FromStr for Compression {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "zstd" => Ok(Compression::Zstd),
            other => Err(format!("Invalid compression {other}")),
        }
    }
}

#[derive(Args, Serialize, Deserialize)]
pub struct ReceiveQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub compression: Option<Compression>,
}

#[derive(Args, Serialize, Deserialize)]
pub struct SendQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub send: Vec<String>,
    #[arg(long, allow_hyphen_values = true)]
    pub common: Vec<String>,
    #[arg(long, allow_hyphen_values = true)]
    pub receive: String,
    #[arg(long, allow_hyphen_values = true)]
    pub compression: Option<Compression>,
    #[arg(long)]
    pub compression_level: Option<i32>,
}
