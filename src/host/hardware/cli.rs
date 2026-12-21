use clap::{Args, Subcommand};

use crate::{
    cli::{BTRFS_ENV, EMPTY, Plan, SYSTEMD_ENV, Target, get_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum HardwareCommand {
    Cpu(IdArgs),
    Disk(IdArgs),
    #[command(subcommand)]
    Gpu(GpuCommand),
    #[command(subcommand)]
    Memory(MemoryCommand),
    Network(IdArgs),
}

#[derive(Args)]
pub struct IdArgs {
    #[arg(long)]
    pub info: bool,
    #[arg(long)]
    pub usage: bool,

    #[arg(allow_hyphen_values = true)]
    pub id: Option<String>,

    #[command(subcommand)]
    pub action: Option<IdAction>,
}

#[derive(Subcommand)]
pub enum IdAction {
    Info,
    Usage,
}

#[derive(Subcommand)]
pub enum GpuCommand {
    Nvidia(IdArgs),
}

#[derive(Subcommand)]
pub enum MemoryCommand {
    Usage,
}

impl HardwareCommand {
    pub fn plan(&self) -> ResponseResult<Plan> {
        let (label, envs) = match self {
            HardwareCommand::Cpu(_) => ("cpu", EMPTY),
            HardwareCommand::Disk(_) => ("disk", BTRFS_ENV),
            HardwareCommand::Gpu(_) => ("gpu-nvidia", EMPTY),
            HardwareCommand::Memory(_) => ("memory", EMPTY),
            HardwareCommand::Network(_) => ("network", SYSTEMD_ENV),
        };

        Ok(get_plan(
            format!("host-hardware-{label}"),
            Target::Host,
            envs,
        ))
    }

    pub async fn dispatch(&self) -> ResponseResult<Vec<u8>> {
        match self {
            HardwareCommand::Cpu(args) => {
                crate::host::hardware::cpu::handlers::dispatch(args).await
            }
            HardwareCommand::Disk(args) => {
                crate::host::hardware::disk::handlers::dispatch(args).await
            }
            HardwareCommand::Gpu(GpuCommand::Nvidia(args)) => {
                crate::host::hardware::gpu::nvidia::handlers::dispatch(args).await
            }
            HardwareCommand::Memory(_) => crate::host::hardware::memory::handlers::dispatch().await,
            HardwareCommand::Network(args) => {
                crate::host::hardware::network::handlers::dispatch(args).await
            }
        }
    }
}
