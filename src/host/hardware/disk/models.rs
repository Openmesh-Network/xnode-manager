use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Args, Serialize, Deserialize, Default)]
pub struct DiskOptions {
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct Disk {
    pub id: String,
    pub usage: Option<Usage>,
}

#[derive(Serialize, Deserialize)]
pub struct Usage {
    pub total: u64,
    pub used: u64,
    pub read: u64,
    pub written: u64,
}
