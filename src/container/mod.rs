pub mod backup;
pub mod cli;
pub mod config;
pub mod file;
pub mod handlers;
pub mod info;
pub mod models;
pub mod process;
pub mod transfer;

use std::path::PathBuf;

use actix_web::{dev::HttpServiceFactory, web};

use crate::common::{
    btrfs::subvolume,
    env::{datadir, xnode_manager as manager_prefix},
    file::{ReadFolderOptions, metadata, read_folder},
    process::execute,
    response::{ResponseError, ResponseResult, TypedResponseError},
};

/// Manager executable as seen from inside a container or virtual machine.
pub fn manager_path() -> PathBuf {
    PathBuf::from(format!("{}xnode-manager", manager_prefix()))
}

/// Per-container directory used to stage command input.
pub fn stdin_dir(container: Option<&str>) -> PathBuf {
    match container {
        Some(container) => datadir()
            .join("container")
            .join(container)
            .join("stdin"),
        None => datadir().join("host").join("stdin"),
    }
}

pub fn service() -> impl HttpServiceFactory {
    web::scope("/container").configure(|cfg| {
        cfg.service(handlers::container_endpoint);
        cfg.service(
            web::scope("/{container:[a-z0-9-]{1,32}}")
                .configure(|cfg| {
                    cfg.service(handlers::create_endpoint);
                    cfg.service(handlers::remove_endpoint);
                })
                .service(backup::service())
                .service(config::service())
                .service(file::service())
                .service(info::service())
                .service(process::service())
                .service(transfer::service()),
        );
    })
}

pub async fn prepare_module() -> ResponseResult<()> {
    let path = datadir().join("container");

    if let Err(e) = metadata(&path).await {
        if let Some(typed) = &e.typed_error
            && matches!(typed, crate::common::response::TypedResponseError::PathNotFound { .. })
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
