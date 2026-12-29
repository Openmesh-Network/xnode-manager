use crate::cli::{Target, registry::Scope};

pub mod backup;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .target(Target::Host)
        .scope("backup", backup::register);
}

