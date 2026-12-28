use crate::{
    common::{
        nix::{EvalQuery, FlakeQuery},
        response::{ResponseBody, ResponseResult},
    },
};

use super::super::handlers::config_dir;
use super::Path as ModulePath;

#[xnode_manager_macros::get("metadata")]
pub async fn flake_metadata_handler(
    path: ModulePath,
    query: FlakeQuery,
) -> ResponseResult<ResponseBody> {
    let _ = path;
    crate::common::nix::handlers::metadata_response(&query.flake).await
}

#[xnode_manager_macros::get("eval")]
pub async fn eval_handler(path: ModulePath, query: EvalQuery) -> ResponseResult<ResponseBody> {
    let _ = path;
    crate::common::nix::handlers::eval_response(
        &query.statement,
        query.config.unwrap_or(false),
        &config_dir(),
    )
    .await
}
