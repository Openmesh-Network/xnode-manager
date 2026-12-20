use std::path::Path;

use actix_web::{Responder, get, web};

use crate::{
    cli::get_bytes,
    host::info::cli::InfoCommand,
    common::{
        nix::{EvalQuery, FlakeQuery, eval, flake_metadata},
        response::{ResponseResult, json_bytes, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn flake_metadata_cli(flake: &str) -> ResponseResult<Vec<u8>> {
    get_bytes([
            "host".to_string(),
            "info".to_string(),
            "flake".to_string(),
            "metadata".to_string(),
            format!("--flake={flake}"),
        ])
    .await
}

pub async fn eval_cli(statement: &str, config: bool) -> ResponseResult<Vec<u8>> {
    let mut argv: Vec<String> = ["host", "info", "eval"]
        .into_iter()
        .map(str::to_string)
        .collect();
    argv.push(format!("--statement={statement}"));
    if config {
        argv.push("--config".to_string());
    }

    get_bytes(argv)
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/flake/metadata")]
async fn flake_metadata_endpoint(query: web::Query<FlakeQuery>) -> ResponseResult<impl Responder> {
    flake_metadata_cli(&query.flake).await.map(raw_response)
}

#[get("/eval")]
async fn eval_endpoint(query: web::Query<EvalQuery>) -> ResponseResult<impl Responder> {
    let query = query.into_inner();
    eval_cli(&query.statement, query.config.unwrap_or(false))
        .await
        .map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(command: &InfoCommand, config_dir: &Path) -> ResponseResult<Vec<u8>> {
    match command {
        InfoCommand::Flake(flake) => match flake {
            crate::host::info::cli::FlakeCommand::Metadata(args) => {
                json_bytes(&flake_metadata(&args.flake, None::<String>).await?)
            }
        },
        InfoCommand::Eval(args) => {
            let statement = if args.config {
                format!(
                    "{}#nixosConfigurations.xnode.{}",
                    config_dir.display(),
                    args.statement
                )
            } else {
                args.statement.clone()
            };

            Ok(eval(&statement, None::<String>).await?.into_bytes())
        }
    }
}
