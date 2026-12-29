use crate::common::{
    command::{CommandAfter, CommandAfterCondition},
    env::datadir,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Get,
    Post,
}

#[derive(Clone)]
pub enum Target {
    Host,
    Container(String),
}

#[derive(Clone)]
pub struct Plan {
    pub kind: Kind,
    pub target: Target,
    pub envs: Vec<EnvKey>,
    pub body: bool,
    pub after_unit: Vec<String>,
    pub after_unit_success: Vec<String>,
    pub after_timestamp: Option<String>,
    pub unit_id: Option<String>,
}

impl Plan {
    pub fn with_schedule(mut self, schedule: &crate::cli::args::ScheduleArgs) -> Self {
        self.after_unit = schedule.after_unit.clone();
        self.after_unit_success = schedule.after_unit_success.clone();
        self.after_timestamp = schedule.after_timestamp.clone();
        self.unit_id = schedule.unit_id.clone();
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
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

pub fn get_plan(target: Target, envs: &[EnvKey]) -> Plan {
    Plan {
        kind: Kind::Get,
        target,
        envs: envs.to_vec(),
        body: false,
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
        unit_id: None,
    }
}

pub fn post_plan(target: Target, envs: &[EnvKey], body: bool) -> Plan {
    Plan {
        kind: Kind::Post,
        target,
        envs: envs.to_vec(),
        body,
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
        unit_id: None,
    }
}

pub fn schedule_from_after(after: Option<CommandAfter>) -> crate::cli::args::ScheduleArgs {
    let mut schedule = crate::cli::args::ScheduleArgs {
        after_unit: Vec::new(),
        after_unit_success: Vec::new(),
        after_timestamp: None,
        unit_id: None,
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
