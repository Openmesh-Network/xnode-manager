use std::{
    net::{Ipv4Addr, Ipv6Addr},
    path::Path as FsPath,
};

use tokio::process::Command;

use crate::{
    cli::registry::NoQuery,
    common::{
        command::execute_command_simple,
        env::systemd,
        file::{ReadFolderOptions, read_file, read_folder},
        response::{ResponseBody, ResponseError, ResponseResult, json_body},
        string::escaped_utf8_from_bytes,
    },
};

use super::{
    Path as ModulePath,
    item::Path as ItemPath,
    models::{Address, Info, Network, NetworkCtlStatus, NetworkOptions, Usage},
};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: NetworkOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    let mut networks = Vec::new();
    for id in list_network_ids().await? {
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
        networks.push(Network {
            id,
            info: info_value,
            usage: usage_value,
        });
    }
    json_body(&networks)
}

#[xnode_manager_macros::get("info")]
pub async fn info(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    json_body(&read_info(&path.network).await?)
}

#[xnode_manager_macros::get("usage")]
pub async fn usage(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    json_body(&read_usage(&path.network).await?)
}

pub async fn read_info(network: impl AsRef<str>) -> ResponseResult<Info> {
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

    let status = serde_json::from_str::<NetworkCtlStatus>(&output_str).map_err(|e| {
        ResponseError::new(format!(
            "Info of {network} could not be parsed to expected format: {e}. Input: {output_str}"
        ))
    })?;

    Ok(Info {
        mac: status
            .HardwareAddress
            .into_iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(":"),
        addresses: status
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

pub async fn read_usage(network: impl AsRef<str>) -> ResponseResult<Usage> {
    let network = network.as_ref();

    let path = FsPath::new("/sys/class/net")
        .join(network)
        .join("statistics");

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

async fn list_network_ids() -> ResponseResult<Vec<String>> {
    Ok(read_folder("/sys/class/net", &ReadFolderOptions::default())
        .await?
        .into_iter()
        .map(|item| item.name)
        .collect())
}
