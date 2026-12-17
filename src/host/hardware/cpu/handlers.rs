use std::str::FromStr;

use actix_web::{Responder, get, web};

use crate::{
    cli::{EMPTY, Target, get, get_plan},
    host::hardware::cli::{IdAction, IdArgs},
    common::{
        file::{ReadFolderOptions, read_file, read_folder},
        response::{ResponseError, ResponseResult, json_bytes, raw_response},
        string::escaped_utf8_from_bytes,
    },
};

use super::models::{Cpu, CpuOptions, Info, Usage};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli(options: &CpuOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "hardware", "cpu"];
    if options.info.unwrap_or(false) {
        argv.push("--info");
    }
    if options.usage.unwrap_or(false) {
        argv.push("--usage");
    }

    get(
        get_plan("host-hardware-cpu", Target::Host, EMPTY),
        argv,
    )
    .await
}

pub async fn info_cli(cpu: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-cpu", Target::Host, EMPTY),
        ["host", "hardware", "cpu", cpu, "info"],
    )
    .await
}

pub async fn usage_cli(cpu: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-cpu", Target::Host, EMPTY),
        ["host", "hardware", "cpu", cpu, "usage"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn cpu_endpoint(options: web::Query<CpuOptions>) -> ResponseResult<impl Responder> {
    list_cli(&options).await.map(raw_response)
}

#[get("/info")]
async fn info_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    info_cli(&path.into_inner()).await.map(raw_response)
}

#[get("/usage")]
async fn usage_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    usage_cli(&path.into_inner()).await.map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &IdArgs) -> ResponseResult<Vec<u8>> {
    match &args.action {
        None if args.id.is_none() => {
            let items = read_folder("/sys/devices/system/cpu", &ReadFolderOptions::default())
                .await?
                .into_iter()
                .map(|item| item.name)
                .filter(|name| {
                    name.strip_prefix("cpu")
                        .map(|rest| rest.chars().all(|c| c.is_ascii_digit()))
                        .unwrap_or(false)
                })
                .map(|name| name.replace("cpu", ""))
                .collect::<Vec<_>>();

            let mut cpus = Vec::new();
            for id in items {
                let info = if args.info {
                    info(&id).await.ok()
                } else {
                    None
                };
                let usage = if args.usage {
                    usage(&id).await.ok()
                } else {
                    None
                };

                cpus.push(Cpu { id, info, usage });
            }

            json_bytes(&cpus)
        }
        None => json_bytes(&Some(
            info(args.id.as_deref().unwrap_or_default()).await?,
        )),
        Some(IdAction::Info) => {
            let id = args.id.as_deref().ok_or_else(|| {
                ResponseError::new("A CPU id is required for info.")
            })?;
            json_bytes(&info(id).await?)
        }
        Some(IdAction::Usage) => {
            let id = args.id.as_deref().ok_or_else(|| {
                ResponseError::new("A CPU id is required for usage.")
            })?;
            json_bytes(&usage(id).await?)
        }
    }
}

pub async fn info(cpu: impl AsRef<str>) -> ResponseResult<Info> {
    let cpu = cpu.as_ref();

    let path = "/proc/cpuinfo";

    let file_content = read_file(&path).await.map(escaped_utf8_from_bytes)?;

    file_content
        .split("\n\n")
        .find(|block| {
            block.lines().any(|line| {
                if let Some((key, value)) = line.split_once(':')
                    && key.trim() == "processor"
                {
                    value.trim() == cpu
                } else {
                    false
                }
            })
        })
        .ok_or_else(|| ResponseError::new(format!("Cpu {cpu} not found in {path}.")))
        .and_then(Info::from_str)
}

pub async fn usage(cpu: impl AsRef<str>) -> ResponseResult<Usage> {
    let cpu = cpu.as_ref();

    let path = "/proc/stat";

    let file_content = read_file(&path).await.map(escaped_utf8_from_bytes)?;

    file_content
        .lines()
        .find(|line| line.starts_with(&format!("cpu{cpu} ")))
        .ok_or_else(|| ResponseError::new(format!("Cpu {cpu} not found in {path}.")))
        .and_then(Usage::from_str)
}

impl FromStr for Info {
    type Err = ResponseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut name = None;
        let mut flags = None;

        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("model name")
                && let Some((_, value)) = rest.split_once(':')
            {
                name = Some(value.trim().to_string());
            }

            if let Some(rest) = line.strip_prefix("flags")
                && let Some((_, value)) = rest.split_once(':')
            {
                flags = Some(
                    value
                        .split_whitespace()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>(),
                );
            }
        }

        let name = name.ok_or_else(|| ResponseError::new(format!("Missing model name in {s}")))?;
        let flags = flags.ok_or_else(|| ResponseError::new(format!("Missing flags in {s}")))?;

        Ok(Info { name, flags })
    }
}

impl FromStr for Usage {
    type Err = ResponseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut iter = s.split_whitespace().skip(1);

        macro_rules! next_u64 {
            () => {
                iter.next()
                    .ok_or_else(|| ResponseError::new(format!("Missing CPU usage field in {s}")))?
                    .parse::<u64>()
                    .map_err(|e| {
                        ResponseError::new(format!("Could not parse CPU usage value in {s}: {e}"))
                    })?
            };
        }

        Ok(Usage {
            user: next_u64!(),
            nice: next_u64!(),
            system: next_u64!(),
            idle: next_u64!(),
            iowait: next_u64!(),
            irq: next_u64!(),
            softirq: next_u64!(),
            steal: next_u64!(),
            guest: next_u64!(),
            guest_nice: next_u64!(),
        })
    }
}
