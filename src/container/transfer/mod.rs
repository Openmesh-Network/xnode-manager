use actix_web::{dev::HttpServiceFactory, web};

pub mod backup;
pub mod cli;

pub fn service() -> impl HttpServiceFactory {
    web::scope("/transfer").service(backup::service())
}
