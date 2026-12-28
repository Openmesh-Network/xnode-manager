use crate::cli::registry::{PathArgs, PathMap, Scope, required_path};
use crate::cli::EnvKey;
use crate::common::response::ResponseResult;

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Btrfs)
        .endpoint(handlers::list)
        .path_scope::<item::Path>("disk", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub disk: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                disk: required_path(args, "disk")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope.endpoint(super::handlers::usage);
    }
}

