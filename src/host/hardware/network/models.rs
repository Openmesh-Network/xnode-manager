use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Args, Serialize, Deserialize, Default)]
pub struct NetworkOptions {
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub info: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct Network {
    pub id: String,
    pub info: Option<Info>,
    pub usage: Option<Usage>,
}

#[derive(Serialize, Deserialize)]
pub enum Address {
    IPv4(String),
    IPv6(String),
}

#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct NetworkCtlAddress {
    pub Family: u8,
    pub HardwareAddress: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct NetworkCtlStatus {
    pub HardwareAddress: Vec<u8>,
    pub Addresses: Vec<NetworkCtlAddress>,
}

#[derive(Serialize, Deserialize)]
pub struct Info {
    pub mac: String,
    pub addresses: Vec<Address>,
}

#[derive(Serialize, Deserialize)]
pub struct Usage {
    pub received: u64,
    pub transmitted: u64,
}
