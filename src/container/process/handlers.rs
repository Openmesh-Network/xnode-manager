use actix_web::{Responder, get, post, web};

use crate::{
    cli::{SYSTEMD_ENV, Target, get, get_plan, post, post_plan},
    common::{
        process::{LogLevel, LogQuery, ProcessOptions},
        response::{ResponseResult, command_response, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

fn target(container: &str) -> Target {
    Target::Container(container.to_string())
}

pub async fn list_cli(container: &str, options: &ProcessOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["container", container, "process"];
    if options.info.unwrap_or(false) {
        argv.push("--info");
    }
    if options.status.unwrap_or(false) {
        argv.push("--status");
    }
    if options.usage.unwrap_or(false) {
        argv.push("--usage");
    }

    get(
        get_plan("container-process-list", target(container), SYSTEMD_ENV),
        argv,
    )
    .await
}

pub async fn info_cli(container: &str, unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-process-info", target(container), SYSTEMD_ENV),
        ["container", container, "process", unit, "info"],
    )
    .await
}

pub async fn status_cli(container: &str, unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-process-status", target(container), SYSTEMD_ENV),
        ["container", container, "process", unit, "status"],
    )
    .await
}

pub async fn usage_cli(container: &str, unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("container-process-usage", target(container), SYSTEMD_ENV),
        ["container", container, "process", unit, "usage"],
    )
    .await
}

pub async fn logs_cli(
    container: &str,
    unit: &str,
    query: &LogQuery,
) -> ResponseResult<Vec<u8>> {
    let mut argv: Vec<String> = ["container", container, "process", unit, "logs"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if let Some(level) = &query.level {
        argv.push("--level".to_string());
        argv.push(
            match level {
                LogLevel::Error => "error",
                LogLevel::Warn => "warn",
                LogLevel::Info => "info",
                LogLevel::Unknown => "unknown",
            }
            .to_string(),
        );
    }
    if let Some(after) = query.after {
        argv.push("--after".to_string());
        argv.push(after.to_string());
    }
    if let Some(max) = query.max {
        argv.push("--max".to_string());
        argv.push(max.to_string());
    }

    get(
        get_plan("container-process-logs", target(container), SYSTEMD_ENV),
        argv,
    )
    .await
}

async fn action_cli(container: &str, unit: &str, action: &str) -> ResponseResult<String> {
    let label = format!("container-process-{action}");
    post(
        post_plan(label, target(container), SYSTEMD_ENV, false),
        None,
        ["container", container, "process", unit, action],
    )
    .await
}

pub async fn start_cli(container: &str, unit: &str) -> ResponseResult<String> {
    action_cli(container, unit, "start").await
}

pub async fn stop_cli(container: &str, unit: &str) -> ResponseResult<String> {
    action_cli(container, unit, "stop").await
}

pub async fn restart_cli(container: &str, unit: &str) -> ResponseResult<String> {
    action_cli(container, unit, "restart").await
}

pub async fn reload_cli(container: &str, unit: &str) -> ResponseResult<String> {
    action_cli(container, unit, "reload").await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn process_endpoint(
    path: web::Path<String>,
    options: web::Query<ProcessOptions>,
) -> ResponseResult<impl Responder> {
    list_cli(&path.into_inner(), &options).await.map(raw_response)
}

#[get("/info")]
async fn info_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    info_cli(&container, &unit).await.map(raw_response)
}

#[get("/status")]
async fn status_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    status_cli(&container, &unit).await.map(raw_response)
}

#[get("/logs")]
async fn logs_endpoint(
    path: web::Path<(String, String)>,
    query: web::Query<LogQuery>,
) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    logs_cli(&container, &unit, &query).await.map(raw_response)
}

#[get("/usage")]
async fn usage_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    usage_cli(&container, &unit).await.map(raw_response)
}

#[post("/start")]
async fn start_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    start_cli(&container, &unit).await.map(command_response)
}

#[post("/stop")]
async fn stop_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    stop_cli(&container, &unit).await.map(command_response)
}

#[post("/restart")]
async fn restart_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    restart_cli(&container, &unit).await.map(command_response)
}

#[post("/reload")]
async fn reload_endpoint(path: web::Path<(String, String)>) -> ResponseResult<impl Responder> {
    let (container, unit) = path.into_inner();
    reload_cli(&container, &unit).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(command: &crate::container::process::cli::ProcessArgs) -> ResponseResult<Vec<u8>> {
    crate::host::process::handlers::dispatch(command).await
}
