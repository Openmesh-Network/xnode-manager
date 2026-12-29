use crate::cli::registry::{PathArgs, PathMap, Scope, required_path};
use crate::common::response::ResponseResult;

pub mod handlers;
pub mod models;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .endpoint(handlers::list)
        .path_scope::<item::Path>("nvidia", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub gpu: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                gpu: required_path(args, "gpu")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::info)
            .endpoint(super::handlers::usage);
    }
}
