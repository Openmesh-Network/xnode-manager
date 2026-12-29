use crate::cli::registry::Scope;

pub mod cpu;
pub mod disk;
pub mod gpu;
pub mod memory;
pub mod network;

pub type Path = super::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .scope("cpu", cpu::register)
        .scope("disk", disk::register)
        .scope("gpu", gpu::register)
        .scope("memory", memory::register)
        .scope("network", network::register);
}

