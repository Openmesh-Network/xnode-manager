use crate::{
    cli::{
        EnvKey,
        registry::{PathArgs, PathMap, Scope, required_path},
    },
    common::response::ResponseResult,
};

pub mod handlers;
pub mod models;

pub type Path = crate::container::config::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Systemd)
        .endpoint(handlers::list)
        .path_scope("secret", item::register);
}

pub mod item {
    use super::*;

    #[derive(Clone)]
    pub struct Path {
        pub secret: String,
    }

    impl PathArgs for Path {
        fn from_path_args(args: &PathMap) -> ResponseResult<Self> {
            Ok(Self {
                secret: required_path(args, "secret")?,
            })
        }
    }

    pub fn register(scope: &mut Scope<Path>) {
        scope
            .endpoint(super::handlers::get)
            .endpoint(super::handlers::set);
    }
}
