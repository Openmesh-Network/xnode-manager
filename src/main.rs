use std::ffi::OsString;

use actix_cors::Cors;
use actix_web::{App, HttpServer};
use common::env::socket;

mod cli;
mod common;
mod container;
mod host;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::init();

    let args: Vec<OsString> = std::env::args_os().collect();
    if args.len() > 1 {
        std::process::exit(cli::main(args).await);
    }

    container::prepare_module()
        .await
        .unwrap_or_else(|e| panic!("Could not prepare container module: {e}"));

    // Start server
    HttpServer::new(move || {
        App::new()
            .wrap(Cors::permissive())
            .service(host::service())
            .service(container::service())
    })
    .bind_uds(socket())?
    .run()
    .await
}
