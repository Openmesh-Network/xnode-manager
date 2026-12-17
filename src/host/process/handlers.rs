use actix_web::{Responder, get, post, web};

use crate::{
    cli::{SYSTEMD_ENV, Target, get, get_plan, post, post_plan},
    host::process::cli::{ProcessAction, ProcessArgs},
    common::{
        process::{
            LogLevel, LogQuery, ProcessOptions, SystemCtlCommand, execute as process_execute,
            info as process_info, list as process_list, logs as process_logs,
            status as process_status, usage as process_usage,
        },
        response::{ResponseError, ResponseResult, command_response, json_bytes, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli(options: &ProcessOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "process"];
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
        get_plan("host-process-list", Target::Host, SYSTEMD_ENV),
        argv,
    )
    .await
}

pub async fn info_cli(unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-process-info", Target::Host, SYSTEMD_ENV),
        ["host", "process", unit, "info"],
    )
    .await
}

pub async fn status_cli(unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-process-status", Target::Host, SYSTEMD_ENV),
        ["host", "process", unit, "status"],
    )
    .await
}

pub async fn usage_cli(unit: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-process-usage", Target::Host, SYSTEMD_ENV),
        ["host", "process", unit, "usage"],
    )
    .await
}

pub async fn logs_cli(unit: &str, query: &LogQuery) -> ResponseResult<Vec<u8>> {
    let mut argv: Vec<String> = ["host", "process", unit, "logs"]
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
        get_plan("host-process-logs", Target::Host, SYSTEMD_ENV),
        argv,
    )
    .await
}

async fn action_cli(unit: &str, action: &str) -> ResponseResult<String> {
    let label = format!("host-process-{action}");
    post(
        post_plan(label, Target::Host, SYSTEMD_ENV, false),
        None,
        ["host", "process", unit, action],
    )
    .await
}

pub async fn start_cli(unit: &str) -> ResponseResult<String> {
    action_cli(unit, "start").await
}

pub async fn stop_cli(unit: &str) -> ResponseResult<String> {
    action_cli(unit, "stop").await
}

pub async fn restart_cli(unit: &str) -> ResponseResult<String> {
    action_cli(unit, "restart").await
}

pub async fn reload_cli(unit: &str) -> ResponseResult<String> {
    action_cli(unit, "reload").await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn process_endpoint(options: web::Query<ProcessOptions>) -> ResponseResult<impl Responder> {
    list_cli(&options).await.map(raw_response)
}

#[get("/info")]
async fn info_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    info_cli(&path.into_inner()).await.map(raw_response)
}

#[get("/status")]
async fn status_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    status_cli(&path.into_inner()).await.map(raw_response)
}

#[get("/logs")]
async fn logs_endpoint(
    path: web::Path<String>,
    query: web::Query<LogQuery>,
) -> ResponseResult<impl Responder> {
    logs_cli(&path.into_inner(), &query).await.map(raw_response)
}

#[get("/usage")]
async fn usage_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    usage_cli(&path.into_inner()).await.map(raw_response)
}

#[post("/start")]
async fn start_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    start_cli(&path.into_inner()).await.map(command_response)
}

#[post("/stop")]
async fn stop_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    stop_cli(&path.into_inner()).await.map(command_response)
}

#[post("/restart")]
async fn restart_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    restart_cli(&path.into_inner()).await.map(command_response)
}

#[post("/reload")]
async fn reload_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    reload_cli(&path.into_inner()).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &ProcessArgs) -> ResponseResult<Vec<u8>> {
    match &args.action {
        None => json_bytes(&process_list(
            None::<String>,
            ProcessOptions {
                info: Some(args.info),
                status: Some(args.status),
                usage: Some(args.usage),
            },
        ).await?),
        Some(action) => {
            let unit = args.unit.as_deref().ok_or_else(|| {
                ResponseError::new("A process unit is required for this command.")
            })?;

            match action {
                ProcessAction::Info => json_bytes(&process_info(None::<String>, unit).await?),
                ProcessAction::Status => {
                    json_bytes(&process_status(None::<String>, unit).await?)
                }
                ProcessAction::Usage => json_bytes(&process_usage(None::<String>, unit).await?),
                ProcessAction::Logs(args) => {
                    let level = match args.level.as_deref() {
                        Some("error") => Some(LogLevel::Error),
                        Some("warn") => Some(LogLevel::Warn),
                        Some("info") => Some(LogLevel::Info),
                        Some(_) => Some(LogLevel::Unknown),
                        None => None,
                    };
                    let query = LogQuery {
                        level,
                        after: args.after,
                        max: args.max,
                    };
                    json_bytes(&process_logs(None::<String>, unit, &query).await?)
                }
                ProcessAction::Start => {
                    process_execute(None::<String>, unit, SystemCtlCommand::Start).await?;
                    Ok(vec![])
                }
                ProcessAction::Stop => {
                    process_execute(None::<String>, unit, SystemCtlCommand::Stop).await?;
                    Ok(vec![])
                }
                ProcessAction::Restart => {
                    process_execute(None::<String>, unit, SystemCtlCommand::Restart).await?;
                    Ok(vec![])
                }
                ProcessAction::Reload => {
                    process_execute(None::<String>, unit, SystemCtlCommand::ReloadOrRestart).await?;
                    Ok(vec![])
                }
            }
        }
    }
}
