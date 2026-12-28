use crate::cli::registry::Scope;

pub mod nvidia;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope.scope("nvidia", nvidia::register);
}

