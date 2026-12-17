use actix_web::{dev::HttpServiceFactory, web};

use crate::common::path::get_scoped_path;

pub mod cli;
pub mod config;
pub mod file;
pub mod handlers;
pub mod hardware;
pub mod info;
pub mod permission;
pub mod power;
pub mod process;

pub fn service() -> impl HttpServiceFactory {
    web::scope("/host")
        .configure(|cfg| {
            cfg.service(config::service());
            cfg.service(file::service());
            cfg.service(hardware::service());
            cfg.service(info::service());
            cfg.service(permission::service());
            cfg.service(power::service());
            cfg.service(process::service());
        })
}

pub fn config_dir() -> std::path::PathBuf {
    let scope = ["host"];
    get_scoped_path(&scope, &["config"])
}
