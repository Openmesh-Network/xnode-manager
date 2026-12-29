use std::str::FromStr;

use crate::{
    cli::registry::NoQuery,
    common::{
        file::{ReadFolderOptions, read_file, read_folder},
        response::{ResponseBody, ResponseError, ResponseResult, json_body},
        string::escaped_utf8_from_bytes,
    },
};

use super::{
    Path as ModulePath,
    item::Path as ItemPath,
    models::{Cpu, CpuOptions, Info, Usage},
};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: CpuOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    let mut cpus = Vec::new();
    for id in list_cpu_ids().await? {
        let info_value = if query.info.unwrap_or(false) {
            read_info(&id).await.ok()
        } else {
            None
        };
        let usage_value = if query.usage.unwrap_or(false) {
            read_usage(&id).await.ok()
        } else {
            None
        };
        cpus.push(Cpu {
            id,
            info: info_value,
            usage: usage_value,
        });
    }
    json_body(&cpus)
}

#[xnode_manager_macros::get("info")]
pub async fn info(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    json_body(&read_info(&path.cpu).await?)
}

#[xnode_manager_macros::get("usage")]
pub async fn usage(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    json_body(&read_usage(&path.cpu).await?)
}

pub async fn read_info(cpu: impl AsRef<str>) -> ResponseResult<Info> {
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

pub async fn read_usage(cpu: impl AsRef<str>) -> ResponseResult<Usage> {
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

async fn list_cpu_ids() -> ResponseResult<Vec<String>> {
    Ok(
        read_folder("/sys/devices/system/cpu", &ReadFolderOptions::default())
            .await?
            .into_iter()
            .map(|item| item.name)
            .filter(|name| {
                name.strip_prefix("cpu")
                    .map(|rest| rest.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(false)
            })
            .map(|name| name.replace("cpu", ""))
            .collect(),
    )
}
