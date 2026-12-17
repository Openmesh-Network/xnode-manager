use crate::common::{
    command::{CommandAfter, CommandAfterCondition},
    env::datadir,
    response::ResponseResult,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Get,
    Post,
}

pub enum Target {
    Host,
    Container(String),
}

pub struct Plan {
    pub kind: Kind,
    pub target: Target,
    pub envs: &'static [EnvKey],
    pub label: String,
    pub body: bool,
    pub after_unit: Vec<String>,
    pub after_unit_success: Vec<String>,
    pub after_timestamp: Option<String>,
}

impl Plan {
    pub fn with_schedule(mut self, schedule: &crate::cli::args::ScheduleArgs) -> Self {
        self.after_unit = schedule.after_unit.clone();
        self.after_unit_success = schedule.after_unit_success.clone();
        self.after_timestamp = schedule.after_timestamp.clone();
        self
    }
}

#[derive(Clone, Copy)]
pub enum EnvKey {
    Datadir,
    Systemd,
    Nix,
    Btrfs,
    Find,
    BuildBase,
    DefaultPermission,
}

impl EnvKey {
    pub fn key(self) -> &'static str {
        match self {
            EnvKey::Datadir => "DATADIR",
            EnvKey::Systemd => "SYSTEMD",
            EnvKey::Nix => "NIX",
            EnvKey::Btrfs => "BTRFS",
            EnvKey::Find => "FIND",
            EnvKey::BuildBase => "BUILD_BASE",
            EnvKey::DefaultPermission => "DEFAULT_PERMISSION",
        }
    }

    pub fn value(self) -> Option<String> {
        match self {
            EnvKey::Datadir => Some(datadir().to_string_lossy().into_owned()),
            other => std::env::var(other.key()).ok(),
        }
    }
}

pub const EMPTY: &[EnvKey] = &[];
pub const DATADIR_ENV: &[EnvKey] = &[EnvKey::Datadir];
pub const DATADIR_NIX: &[EnvKey] = &[EnvKey::Datadir, EnvKey::Nix];
pub const DATADIR_SYSTEMD: &[EnvKey] = &[EnvKey::Datadir, EnvKey::Systemd];
pub const DATADIR_BTRFS: &[EnvKey] = &[EnvKey::Datadir, EnvKey::Btrfs];
pub const DATADIR_SYSTEMD_BTRFS: &[EnvKey] = &[EnvKey::Datadir, EnvKey::Systemd, EnvKey::Btrfs];
pub const DATADIR_SYSTEMD_BTRFS_FIND: &[EnvKey] = &[
    EnvKey::Datadir,
    EnvKey::Systemd,
    EnvKey::Btrfs,
    EnvKey::Find,
];
pub const CONTAINER_CREATE_ENV: &[EnvKey] = &[
    EnvKey::Datadir,
    EnvKey::Btrfs,
    EnvKey::Systemd,
    EnvKey::Nix,
    EnvKey::BuildBase,
    EnvKey::DefaultPermission,
];
pub const NIX_ENV: &[EnvKey] = &[EnvKey::Nix];
pub const SYSTEMD_ENV: &[EnvKey] = &[EnvKey::Systemd];
pub const BTRFS_ENV: &[EnvKey] = &[EnvKey::Btrfs];

pub fn get_plan(
    label: impl Into<String>,
    target: Target,
    envs: &'static [EnvKey],
) -> Plan {
    Plan {
        kind: Kind::Get,
        target,
        envs,
        label: label.into(),
        body: false,
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
    }
}

pub fn post_plan(
    label: impl Into<String>,
    target: Target,
    envs: &'static [EnvKey],
    body: bool,
) -> Plan {
    Plan {
        kind: Kind::Post,
        target,
        envs,
        label: label.into(),
        body,
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
    }
}

pub fn schedule_from_after(after: Option<CommandAfter>) -> crate::cli::args::ScheduleArgs {
    let mut schedule = crate::cli::args::ScheduleArgs {
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
    };

    match after {
        Some(CommandAfter::Command { id, condition }) => match condition {
            Some(CommandAfterCondition::Success) => schedule.after_unit_success.push(id),
            _ => schedule.after_unit.push(id),
        },
        Some(CommandAfter::Date { date }) => schedule.after_timestamp = Some(format!("@{date}")),
        None => {}
    }

    schedule
}
