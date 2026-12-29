use crate::cli::{EnvKey, Target, registry::Scope};

pub mod handlers;
pub mod models;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .target(Target::Host)
        .env(EnvKey::Datadir)
        .env(EnvKey::Btrfs)
        .env(EnvKey::Systemd)
        .env(EnvKey::Find)
        .endpoint(handlers::migrate);
}
