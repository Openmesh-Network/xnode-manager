use clap::Args;
use serde::{Deserialize, Serialize};

use crate::container::transfer::backup::models::Compression;

#[derive(Args, Serialize, Deserialize)]
pub struct MigrateQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub destination: String,
    #[arg(long, allow_hyphen_values = true)]
    pub destination_container: String,
    #[arg(
        long,
        required_unless_present_any = ["incremental_transfer_times", "incremental_transfer_size"]
    )]
    pub incremental_transfer_seconds: Option<u64>,
    #[arg(
        long,
        required_unless_present_any = ["incremental_transfer_seconds", "incremental_transfer_size"]
    )]
    pub incremental_transfer_times: Option<u64>,
    #[arg(
        long,
        required_unless_present_any = ["incremental_transfer_seconds", "incremental_transfer_times"]
    )]
    pub incremental_transfer_size: Option<u64>,
    #[arg(long, allow_hyphen_values = true)]
    pub compression: Option<Compression>,
    #[arg(long)]
    pub compression_level: Option<i32>,
}
