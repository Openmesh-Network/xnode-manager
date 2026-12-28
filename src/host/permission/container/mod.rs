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
    scope.path_scope::<item::Path>("container", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub container: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                container: required_path(args, "container")?,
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

