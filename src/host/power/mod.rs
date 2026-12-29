use crate::cli::{EnvKey, registry::Scope};

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Systemd)
        .endpoint(handlers::off)
        .endpoint(handlers::reboot);
}
