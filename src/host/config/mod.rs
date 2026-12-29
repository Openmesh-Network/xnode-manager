use crate::cli::{EnvKey, registry::Scope};

pub mod handlers;
pub mod secret;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .env(EnvKey::Systemd)
        .endpoint(handlers::get)
        .endpoint(handlers::set)
        .endpoint(handlers::version)
        .env(EnvKey::Nix)
        .endpoint(handlers::update)
        .endpoint(handlers::build)
        .endpoint(handlers::apply)
        .scope("secret", secret::register);
}

