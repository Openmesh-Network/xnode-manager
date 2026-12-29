use std::fmt::Display;

use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};

#[derive(Args, Serialize, Deserialize, Default)]
pub struct ProcessOptions {
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub info: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct SystemCtlProcess {
    pub unit: String,
    pub description: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Process {
    pub id: String,
    pub info: Option<Info>,
    pub status: Option<Status>,
    pub usage: Option<Usage>,
}

#[derive(Serialize, Deserialize)]
pub struct Info {
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Status {
    Pending,
    Running,
    Success,
    Error { exit_code: Option<i32> },
}

#[derive(Args, Serialize, Deserialize)]
pub struct LogQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub level: Option<LogLevel>,
    /// Epoch time in microseconds
    #[arg(long)]
    pub after: Option<u64>,
    #[arg(long)]
    pub max: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum JournalCtlLogMessage {
    String(String),
    Raw(Vec<u8>),
}
#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct JournalCtlLog {
    pub __REALTIME_TIMESTAMP: String,
    pub MESSAGE: JournalCtlLogMessage,
    pub PRIORITY: String,
}

#[derive(Serialize, Deserialize)]
pub struct Log {
    /// Epoch time in microseconds
    pub timestamp: u64,
    pub message: String,
    pub level: LogLevel,
}

#[derive(Clone, ValueEnum, Serialize, Deserialize, PartialEq, Eq)]
pub enum LogLevel {
    #[value(name = "Error")]
    Error,
    #[value(name = "Warn")]
    Warn,
    #[value(name = "Info")]
    Info,
    #[value(name = "Unknown")]
    Unknown,
}

#[derive(Serialize, Deserialize)]
pub struct Usage {
    pub cpu: Option<u64>,
    pub memory: Option<u64>,
    pub network_ingress: Option<u64>,
    pub network_egress: Option<u64>,
    pub disk_read: Option<u64>,
    pub disk_write: Option<u64>,
}

pub enum SystemCtlCommand {
    Start,
    Stop,
    Restart,
    ReloadOrRestart,
}
impl Display for SystemCtlCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                SystemCtlCommand::Start => "start",
                SystemCtlCommand::Stop => "stop",
                SystemCtlCommand::Restart => "restart",
                SystemCtlCommand::ReloadOrRestart => "reload-or-restart",
            }
        )
    }
}
