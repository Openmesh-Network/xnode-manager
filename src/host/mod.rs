use crate::cli::{EnvKey, registry::Scope};

pub mod config;
pub mod file;
pub mod handlers;
pub mod hardware;
pub mod info;
pub mod permission;
pub mod power;
pub mod process;

pub type Path = ();

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::XnodeManager)
        .scope("config", config::register)
        .scope("power", power::register)
        .scope("file", file::register)
        .scope("hardware", hardware::register)
        .scope("info", info::register)
        .scope("permission", permission::register)
        .scope("process", process::register);
}

