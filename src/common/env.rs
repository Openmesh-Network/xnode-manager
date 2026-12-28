use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    common::response::{ResponseError, ResponseResult},
    host::permission::models::Permission,
};

fn env_var(id: &str) -> Option<String> {
    std::env::var(id)
        .inspect_err(|e| {
            log::warn!("Could not read env var {}: {}", id, e);
        })
        .ok()
}

pub fn datadir() -> PathBuf {
    env_var("DATADIR")
        .map(|datadir| Path::new(&datadir).to_path_buf())
        .unwrap_or(Path::new("/var/lib/xnode-manager").to_path_buf())
}

pub fn socket() -> PathBuf {
    env_var("SOCKET")
        .map(|socket| Path::new(&socket).to_path_buf())
        .unwrap_or(Path::new("/run/xnode-manager/xnode-manager.sock").to_path_buf())
}

pub fn nix() -> String {
    env_var("NIX").unwrap_or("".to_string())
}

pub fn systemd() -> String {
    env_var("SYSTEMD").unwrap_or("".to_string())
}

pub fn btrfs() -> String {
    env_var("BTRFS").unwrap_or("".to_string())
}

pub fn find() -> String {
    env_var("FIND").unwrap_or("".to_string())
}

pub fn coreutils() -> String {
    env_var("COREUTILS").unwrap_or("".to_string())
}

pub fn xnode_manager() -> String {
    env_var("XNODE_MANAGER").unwrap_or("".to_string())
}

#[derive(Serialize, Deserialize)]
pub struct BuildBase {
    pub container: String,
}
pub fn build_base() -> ResponseResult<BuildBase> {
    let build_base =
        env_var("BUILD_BASE").ok_or_else(|| ResponseError::new("BUILD_BASE is not set."))?;

    serde_json::from_str(&build_base)
        .map_err(|e| ResponseError::new(format!("Invalid BUILD_BASE specified: {e}")))
}

#[derive(Serialize, Deserialize)]
pub struct DefaultPermission {
    pub container: Permission,
    #[serde(rename = "virtual-machine")]
    pub virtual_machine: Permission,
}
pub fn default_permission() -> DefaultPermission {
    env_var("DEFAULT_PERMISSION")
        .and_then(|default_permission| serde_json::from_str(&default_permission).ok())
        .unwrap_or(DefaultPermission {
            container: Permission {
                process: None,
                disk: None,
                bind: None,
                device: None,
                extra_args: Some(vec![
                    "--network-veth".to_string(),
                    "--private-users=pick".to_string(),
                ]),
            },
            virtual_machine: Permission {
                process: None,
                disk: None,
                bind: None,
                device: None,
                extra_args: Some(vec!["--network-tap".to_string()]),
            },
        })
}
