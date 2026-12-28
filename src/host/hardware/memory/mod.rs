use crate::cli::registry::Scope;

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope.endpoint(handlers::usage);
}

