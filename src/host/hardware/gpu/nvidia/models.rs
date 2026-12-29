use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Args, Serialize, Deserialize, Default)]
pub struct GpuOptions {
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub info: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct Gpu {
    pub id: String,
    pub info: Option<Info>,
    pub usage: Option<Usage>,
}

#[derive(Serialize, Deserialize)]
pub struct Info {
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct MemoryUsage {
    pub total: u64,
    pub available: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Usage {
    /// In percent
    pub compute: u32,
    pub memory: MemoryUsage,
    /// In milliwatts
    pub power: Option<u32>,
}
