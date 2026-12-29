use clap::Args;

#[derive(Clone, Default, Args)]
pub struct ScheduleArgs {
    /// Wait until this job unit has finished (any result).
    #[arg(
        long = "after-unit",
        value_name = "ID",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_unit: Vec<String>,

    /// Wait until this job unit has finished successfully.
    #[arg(
        long = "after-unit-success",
        value_name = "ID",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_unit_success: Vec<String>,

    /// Wait until this epoch timestamp, in systemd @<epoch> form.
    #[arg(
        long = "after-timestamp",
        value_name = "@EPOCH",
        global = true,
        allow_hyphen_values = true
    )]
    pub after_timestamp: Option<String>,

    /// Custom unit id for a POST command. Must contain only [A-Za-z0-9_-].
    #[arg(
        long = "unit-id",
        value_name = "ID",
        global = true,
        allow_hyphen_values = true
    )]
    pub unit_id: Option<String>,
}

impl ScheduleArgs {
    pub fn is_empty(&self) -> bool {
        self.after_unit.is_empty()
            && self.after_unit_success.is_empty()
            && self.after_timestamp.is_none()
            && self.unit_id.is_none()
    }
}
