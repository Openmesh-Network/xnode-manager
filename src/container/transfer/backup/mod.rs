use crate::cli::{EnvKey, registry::Scope};

pub mod handlers;
pub mod models;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .env(EnvKey::Btrfs)
        .env(EnvKey::Systemd)
        .endpoint(handlers::receive_endpoint)
        .endpoint(handlers::send_endpoint);
}

