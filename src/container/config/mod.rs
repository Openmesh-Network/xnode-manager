use crate::{
    cli::{EnvKey, registry::Scope},
};

pub mod handlers;
pub mod secret;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .env(EnvKey::Systemd)
        .env(EnvKey::Nix)
        .endpoint(handlers::get)
        .endpoint(handlers::set)
        .endpoint(handlers::version)
        .endpoint(handlers::update)
        .endpoint(handlers::build)
        .endpoint(handlers::apply)
        .scope("secret", secret::register);
}

