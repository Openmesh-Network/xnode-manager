use actix_web::{dev::HttpServiceFactory, web};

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
