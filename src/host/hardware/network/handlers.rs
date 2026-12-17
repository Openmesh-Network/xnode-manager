use std::{
    net::{Ipv4Addr, Ipv6Addr},
    path::Path,
};

use actix_web::{Responder, get, web};
use tokio::process::Command;

use crate::{
    cli::{SYSTEMD_ENV, Target, get, get_plan},
    host::hardware::cli::{IdAction, IdArgs},
    common::{
        command::execute_command_simple,
        env::systemd,
        file::{ReadFolderOptions, read_file, read_folder},
        response::{ResponseError, ResponseResult, json_bytes, raw_response},
        string::escaped_utf8_from_bytes,
    },
};

use super::models::{Address, Info, Network, NetworkCtlStatus, NetworkOptions, Usage};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli(options: &NetworkOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "hardware", "network"];
    if options.info.unwrap_or(false) {
        argv.push("--info");
    }
    if options.usage.unwrap_or(false) {
        argv.push("--usage");
    }

    get(
        get_plan("host-hardware-network", Target::Host, SYSTEMD_ENV),
        argv,
    )
    .await
}

pub async fn info_cli(network: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-network", Target::Host, SYSTEMD_ENV),
        ["host", "hardware", "network", network, "info"],
    )
    .await
}

pub async fn usage_cli(network: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-network", Target::Host, SYSTEMD_ENV),
        ["host", "hardware", "network", network, "usage"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
pub async fn network_endpoint(options: web::Query<NetworkOptions>) -> ResponseResult<impl Responder> {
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
            let items = read_folder("/sys/class/net", &ReadFolderOptions::default())
                .await?
                .into_iter()
                .map(|item| item.name)
                .collect::<Vec<_>>();

            let mut networks = Vec::new();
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

                networks.push(Network { id, info, usage });
            }

            json_bytes(&networks)
        }
        None => json_bytes(&Some(
            info(args.id.as_deref().unwrap_or_default()).await?,
        )),
        Some(IdAction::Info) => {
            let id = args.id.as_deref().ok_or_else(|| {
                ResponseError::new("A network id is required for info.")
            })?;
            json_bytes(&info(id).await?)
        }
        Some(IdAction::Usage) => {
            let id = args.id.as_deref().ok_or_else(|| {
                ResponseError::new("A network id is required for usage.")
            })?;
            json_bytes(&usage(id).await?)
        }
    }
}

pub async fn info(network: impl AsRef<str>) -> ResponseResult<Info> {
    let network = network.as_ref();

    let mut command = Command::new(format!("{}networkctl", systemd()));
    command.args(["status", network, "--json", "short"]);

    let output = execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| ResponseError::new(format!("Could not get info of {network}: {e}")))?;
    let output_str = String::from_utf8(output).map_err(|e| {
        ResponseError::new(format!(
            "Info of {network} could not be decoded as UTF8: {e}."
        ))
    })?;

    let info = serde_json::from_str::<NetworkCtlStatus>(&output_str).map_err(|e| {
        ResponseError::new(format!(
            "Info of {network} could not be parsed to expected format: {e}. Input: {output_str}"
        ))
    })?;

    Ok(Info {
        mac: info
            .HardwareAddress
            .into_iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(":"),
        addresses: info
            .Addresses
            .iter()
            .filter_map(|address| match address.Family {
                2 => {
                    if let Ok(octets) = address.HardwareAddress.clone().try_into() {
                        Some(Address::IPv4(Ipv4Addr::from_octets(octets).to_string()))
                    } else {
                        log::warn!(
                            "Could not parse ipv4 address {address:?}",
                            address = address.HardwareAddress
                        );
                        None
                    }
                }
                10 => {
                    if let Ok(octets) = address.HardwareAddress.clone().try_into() {
                        Some(Address::IPv4(Ipv6Addr::from_octets(octets).to_string()))
                    } else {
                        log::warn!(
                            "Could not parse ipv6 address {address:?}",
                            address = address.HardwareAddress
                        );
                        None
                    }
                }
                _ => None,
            })
            .collect(),
    })
}

pub async fn usage(network: impl AsRef<str>) -> ResponseResult<Usage> {
    let network = network.as_ref();

    let path = Path::new("/sys/class/net").join(network).join("statistics");

    let rx = read_file(path.join("rx_bytes"))
        .await
        .map(escaped_utf8_from_bytes)?
        .trim()
        .parse::<u64>()
        .map_err(|e| ResponseError::new(format!("Could not parse rx_bytes for {network}: {e}")))?;

    let tx = read_file(path.join("tx_bytes"))
        .await
        .map(escaped_utf8_from_bytes)?
        .trim()
        .parse::<u64>()
        .map_err(|e| ResponseError::new(format!("Could not parse tx_bytes for {network}: {e}")))?;

    Ok(Usage {
        received: rx,
        transmitted: tx,
    })
}
