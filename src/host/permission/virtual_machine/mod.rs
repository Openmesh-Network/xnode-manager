use crate::{
    cli::{
        EnvKey,
        registry::{PathArgs, PathMap, Scope, required_path},
    },
    common::response::ResponseResult,
};

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope.path_param::<item::Path>("virtual_machine", "[^/]*", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub virtual_machine: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                virtual_machine: required_path(args, "virtual_machine")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::get)
            .env(EnvKey::Systemd)
            .env(EnvKey::Btrfs)
            .endpoint(super::handlers::set);
    }
}

