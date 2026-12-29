use crate::cli::EnvKey;
use crate::cli::registry::{PathArgs, PathMap, Scope, required_path};
use crate::common::response::ResponseResult;

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Systemd)
        .endpoint(handlers::list)
        .path_scope::<item::Path>("network", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub network: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                network: required_path(args, "network")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::info)
            .endpoint(super::handlers::usage);
    }
}
