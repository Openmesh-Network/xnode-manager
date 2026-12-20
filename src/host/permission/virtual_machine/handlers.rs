use actix_web::{Responder, get, post, web};

use crate::{
    cli::{get_bytes, post},
    host::permission::cli::{PermissionArgs, PermissionSetArgs},
    common::response::{ResponseError, ResponseResult, command_response, raw_response},
    host::permission::{
        handlers::dispatch as permission_dispatch,
        models::{Permission, SetQuery},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn get_cli(name: &str) -> ResponseResult<Vec<u8>> {
    get_bytes(["host", "permission", "virtual-machine", name, "get"])
    .await
}

pub async fn set_cli(
    name: &str,
    options: &PermissionSetArgs,
    body: Vec<u8>,
) -> ResponseResult<String> {
    let mut argv: Vec<String> = ["host", "permission", "virtual-machine", name, "set"]
        .into_iter()
        .map(str::to_string)
        .collect();
    if let Some(detect_changes) = options.detect_changes {
        argv.push(format!("--detect-changes={detect_changes}"));
    }
    if let Some(allow_restart) = options.allow_restart {
        argv.push(format!("--allow-restart={allow_restart}"));
    }

    post(Some(body), argv, Default::default())
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/get")]
async fn get_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    get_cli(&path.into_inner()).await.map(raw_response)
}

#[post("/set")]
async fn set_endpoint(
    path: web::Path<String>,
    query: web::Query<SetQuery>,
    data: web::Json<Permission>,
) -> ResponseResult<impl Responder> {
    let name = path.into_inner();
    let query = query.into_inner();
    let options = PermissionSetArgs {
        detect_changes: query.detect_changes,
        allow_restart: query.allow_restart,
    };
    let body = serde_json::to_vec(&data.into_inner())
        .map_err(|e| ResponseError::new(e.to_string()))?;

    set_cli(&name, &options, body).await.map(command_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &PermissionArgs, body: &[u8]) -> ResponseResult<Vec<u8>> {
    permission_dispatch("virtual-machine", args, body).await
}
