pub mod backup;
pub mod config;
pub mod file;
pub mod handlers;
pub mod info;
pub mod models;
pub mod process;
pub mod transfer;

use std::path::PathBuf;

use crate::{
    cli::{
        EnvKey, Target,
        registry::{PathArgs, PathMap, Scope, required_path},
    },
    common::{
        btrfs::subvolume,
        env::datadir,
        file::{ReadFolderOptions, metadata, read_folder},
        process::execute,
        response::ResponseResult,
    },
};

pub type Path = ();

pub fn register(scope: &mut Scope<Path>) {
    scope
        .env(EnvKey::Datadir)
        .target(Target::Host)
        .endpoint(handlers::list)
        .path_scope_pattern::<item::Path>("container", "[a-z0-9-]{1,32}", item::register);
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
        // Container lifecycle endpoints run on host.
        scope
            .target(Target::Host)
            .env(EnvKey::XnodeManager)
            .env(EnvKey::Datadir)
            .env(EnvKey::Btrfs)
            .env(EnvKey::Systemd)
            .env(EnvKey::Nix)
            .env(EnvKey::BuildBase)
            .env(EnvKey::DefaultPermission)
            .endpoint(super::handlers::create)
            .endpoint(super::handlers::remove);

        // Remaining endpoints execute inside the container.
        scope
            .container_target("container")
            .env(EnvKey::XnodeManager)
            .scope("backup", super::backup::register)
            .scope("config", super::config::register)
            .scope("file", super::file::register)
            .scope("info", super::info::register)
            .scope("process", super::process::register)
            .scope("transfer", super::transfer::register);
    }
}

pub struct Module;

impl Module {
    pub async fn init() -> ResponseResult<()> {
        prepare_module().await
    }
}

/// Per-container directory used to stage command input.
pub fn stdin_dir(container: Option<&str>) -> PathBuf {
    match container {
        Some(container) => datadir().join("container").join(container).join("stdin"),
        None => datadir().join("host").join("stdin"),
    }
}
pub async fn prepare_module() -> ResponseResult<()> {
    let path = datadir().join("container");

    if let Err(e) = metadata(&path).await {
        if let Some(typed) = &e.typed_error
            && matches!(
                typed,
                crate::common::response::TypedResponseError::PathNotFound { .. }
            )
        {
            subvolume::create(&path).await?;
        } else {
            return Err(e);
        }
    }

    let items = read_folder(&path, &ReadFolderOptions::default()).await?;
    for item in items {
        if let Err(e) = execute(
            Some(item.name.clone()),
            format!("container@{}.service", item.name),
            crate::common::process::SystemCtlCommand::Start,
        )
        .await
        {
            log::warn!("Could not start container {}: {e}", item.name);
        }
    }

    Ok(())
}
