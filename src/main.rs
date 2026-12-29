use std::ffi::OsString;

use actix_cors::Cors;
use actix_web::{App, HttpServer};
use common::{cli::CliRegistry, env::socket};

mod common;
mod container;
mod host;

pub use common::cli as cli;

pub struct Registry;

impl CliRegistry for Registry {
    fn register(scope: &mut common::cli::registry::Scope<()>) {
        scope.scope("host", host::register);
        scope.scope("container", container::register);
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::init();

    let args: Vec<OsString> = std::env::args_os().collect();
    if args.len() > 1 {
        std::process::exit(cli::main(args).await);
    }

    cli::registry::init();
    cli::registry::init_modules()
        .await
        .unwrap_or_else(|e| panic!("Could not initialize modules: {e}"));

    // Start server
    HttpServer::new(move || {
        App::new()
            .wrap(Cors::permissive())
            .configure(cli::registry::configure_modules)
    })
    .bind_uds(socket())?
    .run()
    .await
}

