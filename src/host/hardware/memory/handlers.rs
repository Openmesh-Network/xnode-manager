use std::str::FromStr;

use actix_web::{Responder, get};

use crate::{
    cli::{EMPTY, Target, get, get_plan},
    common::{
        file::read_file,
        response::{ResponseError, ResponseResult, json_bytes, raw_response},
    },
};

use super::models::Usage;

// ---------------------------------------------------------------------------
// CLI endpoint
// ---------------------------------------------------------------------------

pub async fn usage_cli() -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-memory", Target::Host, EMPTY),
        ["host", "hardware", "memory", "usage"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoint
// ---------------------------------------------------------------------------

#[get("/usage")]
pub async fn usage_endpoint() -> ResponseResult<impl Responder> {
    usage_cli().await.map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch() -> ResponseResult<Vec<u8>> {
    json_bytes(&usage().await?)
}

pub async fn usage() -> ResponseResult<Usage> {
    let content = read_file("/proc/meminfo").await?;
    String::from_utf8_lossy(&content).parse::<Usage>()
}

impl FromStr for Usage {
    type Err = ResponseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut mem_total = None;
        let mut mem_free = None;
        let mut mem_available = None;

        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(value) = parts.first() {
                    mem_total = Some(value.parse::<u64>().map_err(|e| {
                        ResponseError::new(format!("Could not parse MemTotal in {s} to u64: {e}"))
                    })?)
                }
            }

            if let Some(rest) = line.strip_prefix("MemFree:") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(value) = parts.first() {
                    mem_free = Some(value.parse::<u64>().map_err(|e| {
                        ResponseError::new(format!("Could not parse MemFree in {s} to u64: {e}"))
                    })?)
                }
            }

            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(value) = parts.first() {
                    mem_available = Some(value.parse::<u64>().map_err(|e| {
                        ResponseError::new(format!(
                            "Could not parse MemAvailable in {s} to u64: {e}"
                        ))
                    })?)
                }
            }
        }

        let total =
            mem_total.ok_or_else(|| ResponseError::new(format!("Missing MemTotal in {s}")))?;

        let free = mem_free.ok_or_else(|| ResponseError::new(format!("Missing MemFree in {s}")))?;

        let available = mem_available
            .ok_or_else(|| ResponseError::new(format!("Missing MemAvailable in {s}")))?;

        // convert kB to bytes
        let total_bytes = total * 1024;
        let free_bytes = free * 1024;
        let available_bytes = available * 1024;

        Ok(Usage {
            total: total_bytes,
            free: free_bytes,
            available: available_bytes,
        })
    }
}
