use crate::{
    cli::{EnvKey, registry::Scope},
};

pub mod handlers;
pub mod models;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .env(EnvKey::Nix)
        .endpoint(handlers::eval_handler)
        .scope("flake", flake::register);
}

pub mod flake {
    use super::*;

    pub fn register(scope: &mut Scope<Path>) {
        scope.endpoint(super::handlers::flake_metadata_handler);
    }
}

