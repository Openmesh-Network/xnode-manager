use crate::cli::registry::Scope;

pub mod handlers;

pub type Path = crate::container::item::Path;

pub fn register(scope: &mut Scope<Path>) {
    scope
        .endpoint(handlers::metadata)
        .endpoint(handlers::size)
        .endpoint(handlers::read_file)
        .endpoint(handlers::read_folder)
        .endpoint(handlers::read_link)
        .endpoint(handlers::r#move)
        .endpoint(handlers::copy)
        .endpoint(handlers::write_link)
        .endpoint(handlers::remove)
        .endpoint(handlers::create_folder)
        .endpoint(handlers::write_file);
}

