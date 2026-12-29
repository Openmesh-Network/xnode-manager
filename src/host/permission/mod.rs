use crate::cli::{EnvKey, registry::Scope};

pub mod container;
pub mod handlers;
pub mod models;
pub mod virtual_machine;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .scope("container", container::register)
        .scope("virtual-machine", virtual_machine::register);
}

