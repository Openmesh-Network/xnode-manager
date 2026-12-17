pub mod cli;
pub mod cpu;
pub mod disk;
pub mod gpu;
pub mod memory;
pub mod network;

use actix_web::{dev::HttpServiceFactory, web};

pub fn service() -> impl HttpServiceFactory {
    web::scope("/hardware").configure(|cfg| {
        cfg.service(cpu::service());
        cfg.service(disk::service());
        cfg.service(gpu::service());
        cfg.service(memory::service());
        cfg.service(network::service());
    })
}
