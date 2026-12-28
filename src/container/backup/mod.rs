use crate::{
    cli::{
        EnvKey, Target,
        registry::{PathArgs, PathMap, Scope, required_path},
    },
    common::response::ResponseResult,
};

pub mod handlers;
pub mod models;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .target(Target::Host)
        .env(EnvKey::Datadir)
        .env(EnvKey::Btrfs)
        .env(EnvKey::Systemd)
        .env(EnvKey::Find)
        .endpoint(handlers::list)
        .path_scope::<item::Path>("backup", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub container: String,
        pub backup: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                container: required_path(args, "container")?,
                backup: required_path(args, "backup")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::create)
            .endpoint(super::handlers::restore)
            .endpoint(super::handlers::remove);
    }
}

