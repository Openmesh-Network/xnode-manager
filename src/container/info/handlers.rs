use std::path::Path;

use actix_web::{Responder, get, web};

use crate::{
    cli::{DATADIR_NIX, Target, get, get_plan},
    container::info::cli::InfoCommand,
    common::{
        nix::{EvalQuery, FlakeQuery, eval, flake_metadata},
        response::{ResponseResult, json_bytes, raw_response},
    },
};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn flake_metadata_cli(container: &str, flake: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan(
            "container-info-flake-metadata",
            Target::Container(container.to_string()),
            DATADIR_NIX,
        ),
        [
            "container",
            container,
            "info",
            "flake",
            "metadata",
            "--flake",
            flake,
        ],
    )
    .await
}

pub async fn eval_cli(
    container: &str,
    statement: &str,
    config: bool,
) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["container", container, "info", "eval", "--statement", statement];
    if config {
        argv.push("--config");
    }

    get(
        get_plan(
            "container-info-eval",
            Target::Container(container.to_string()),
            DATADIR_NIX,
        ),
        argv,
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("/flake/metadata")]
async fn flake_metadata_endpoint(
    path: web::Path<String>,
    query: web::Query<FlakeQuery>,
) -> ResponseResult<impl Responder> {
    flake_metadata_cli(&path.into_inner(), &query.flake)
        .await
        .map(raw_response)
}

#[get("/eval")]
async fn eval_endpoint(
    path: web::Path<String>,
    query: web::Query<EvalQuery>,
) -> ResponseResult<impl Responder> {
    let query = query.into_inner();
    eval_cli(
        &path.into_inner(),
        &query.statement,
        query.config.unwrap_or(false),
    )
    .await
    .map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(command: &InfoCommand, config_dir: &Path) -> ResponseResult<Vec<u8>> {
    match command {
        InfoCommand::Flake(flake) => match flake {
            crate::container::info::cli::FlakeCommand::Metadata(args) => {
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
