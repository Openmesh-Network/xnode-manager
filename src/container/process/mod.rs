use crate::{
    cli::{
        EnvKey,
        registry::{PathArgs, PathMap, Scope, required_path},
    },
    common::response::ResponseResult,
};

pub mod handlers;
pub mod models;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .env(EnvKey::Systemd)
        .env(EnvKey::Btrfs)
        .env(EnvKey::Nix)
        .endpoint(handlers::list)
        .path_scope::<item::Path>("process", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub process: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                process: required_path(args, "process")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::info)
            .endpoint(super::handlers::status)
            .endpoint(super::handlers::usage)
            .endpoint(super::handlers::logs)
            .endpoint(super::handlers::start)
            .endpoint(super::handlers::stop)
            .endpoint(super::handlers::restart)
            .endpoint(super::handlers::reload);
    }
}

