use std::path::Path;

use tokio::process::Command;

use crate::common::{
    cli::registry::StreamBody,
    command::execute_command_simple,
    env::nix,
    file::{read_file_stream, write_file, write_file_stream},
    response::{ResponseBody, ResponseError, ResponseResult},
};

use super::models::{ApplyQuery, ApplyWhen, CliFlakeMetadata, FlakeMetadata, UpdateData};

pub async fn flake_metadata(flake: &str) -> ResponseResult<FlakeMetadata> {
    let mut command = Command::new(format!("{}nix", nix()));
    command.env("NIX_REMOTE", "daemon").args([
        "flake",
        "metadata",
        flake,
        "--json",
        "--no-write-lock-file",
        "--refresh",
    ]);

    let output = execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| {
            ResponseError::new(format!("Could not get flake metadata of {flake}: {e}"))
        })?;
    let output_str = String::from_utf8(output).map_err(|e| {
        ResponseError::new(format!("Flake metadata could not be decoded as UTF8: {e}."))
    })?;

    serde_json::from_str::<CliFlakeMetadata>(&output_str)
        .map(|metadata| FlakeMetadata {
            last_modified: metadata.lastModified,
            revision: metadata.revision,
        })
        .map_err(|e| {
            ResponseError::new(format!(
                "Flake metadata could not be parsed to expected format: {e}. Input: {output_str}"
            ))
        })
}

pub async fn eval(statement: &str) -> ResponseResult<String> {
    let mut command = Command::new(format!("{}nix", nix()));
    command.env("NIX_REMOTE", "daemon").args([
        "eval",
        statement,
        "--json",
        "--no-write-lock-file",
        "--refresh",
    ]);

    let output = execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| ResponseError::new(format!("Could not evaluate {statement}: {e}")))?;

    String::from_utf8(output)
        .map_err(|e| ResponseError::new(format!("Eval result could not be decoded as UTF8: {e}.")))
}

pub async fn update(inputs: &[String], flake: &Path) -> ResponseResult<()> {
    let mut command = Command::new(format!("{}nix", nix()));
    command
        .env("NIX_REMOTE", "daemon")
        .args(["flake", "update"])
        .args(inputs)
        .arg("--flake")
        .arg(flake);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_| ())
        .map_err(|e| ResponseError::new(format!("Could not update {}: {e}", flake.display())))
}

pub async fn build(flake: &Path) -> ResponseResult<()> {
    let out_link = flake.parent().unwrap_or(Path::new("/")).join("new-result");

    let mut command = Command::new(format!("{}nix", nix()));
    command
        .env("NIX_REMOTE", "daemon")
        .arg("build")
        .arg(format!(
            "{}#nixosConfigurations.xnode.config.system.build.toplevel",
            flake.display()
        ))
        .arg("--out-link")
        .arg(out_link);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_| ())
        .map_err(|e| ResponseError::new(format!("Could not build {}: {e}", flake.display())))
}

pub async fn apply(result_link: &Path, when: &str) -> ResponseResult<()> {
    let binary = result_link.join("bin").join("switch-to-configuration");

    let mut command = Command::new(&binary);
    command.arg(when);

    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not apply configuration from {}: {e}",
                result_link.display()
            ))
        })
}

pub async fn copy(source: impl AsRef<Path>, destination: impl AsRef<Path>) -> ResponseResult<()> {
    let source = source.as_ref();
    let destination = destination.as_ref();

    let mut command = Command::new(format!("{}nix", nix()));
    command
        .env("NIX_REMOTE", "daemon")
        .arg("copy")
        .arg(source)
        .arg("--to")
        .arg(destination)
        .args(["--no-require-sigs"]);
    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not copy {source} to nix root {destination}: {e}",
                source = source.display(),
                destination = destination.display(),
            ))
        })
}

pub async fn metadata_response(flake: &str) -> ResponseResult<crate::common::response::ResponseBody> {
    crate::common::response::json_body(&flake_metadata(flake).await?)
}

pub async fn eval_response(
    statement: &str,
    config: bool,
    config_dir: &Path,
) -> ResponseResult<ResponseBody> {
    let statement = if config {
        format!(
            "{}#nixosConfigurations.xnode.{}",
            config_dir.display(),
            statement
        )
    } else {
        statement.to_string()
    };

    Ok(ResponseBody::bytes(
        eval(&statement).await?.into_bytes(),
    )
    .with_content_type("application/json"))
}

pub async fn get_response(config_dir: &Path) -> ResponseResult<ResponseBody> {
    let (file, content_length) = read_file_stream(config_dir.join("flake.nix")).await?;
    let mut body = ResponseBody::from_reader(file).with_content_type("application/octet-stream");
    if let Some(content_length) = content_length {
        body = body.with_content_length(content_length);
    }
    Ok(body)
}

pub async fn set_response(
    config_dir: &Path,
    container_name: Option<&str>,
    body: StreamBody,
) -> ResponseResult<ResponseBody> {
    write_file_stream(config_dir.join("flake.nix"), body.0.into_reader()?).await?;

    if let Some(name) = container_name {
        let xnode_config = config_dir.join("xnode-config");
        write_file(
            xnode_config.join("host-platform"),
            format!("{}-linux", std::env::consts::ARCH),
        )
        .await?;
        write_file(xnode_config.join("name"), name).await?;
        write_file(xnode_config.join("type"), "container").await?;
    }

    Ok(ResponseBody::empty())
}

pub async fn version_response(config_dir: &Path) -> ResponseResult<ResponseBody> {
    let (file, content_length) = read_file_stream(config_dir.join("flake.lock")).await?;
    let mut body = ResponseBody::from_reader(file).with_content_type("application/octet-stream");
    if let Some(content_length) = content_length {
        body = body.with_content_length(content_length);
    }
    Ok(body)
}

pub async fn update_response(data: &UpdateData, config_dir: &Path) -> ResponseResult<ResponseBody> {
    update(&data.inputs, config_dir).await?;
    Ok(ResponseBody::empty())
}

pub async fn build_response(config_dir: &Path) -> ResponseResult<ResponseBody> {
    build(config_dir).await?;
    Ok(ResponseBody::empty())
}

pub async fn apply_response(
    query: &ApplyQuery,
    result_link: &Path,
) -> ResponseResult<ResponseBody> {
    let when = match query.when {
        Some(ApplyWhen::NextBoot) => "boot",
        Some(ApplyWhen::Now) | None => "switch",
    };
    apply(result_link, when).await?;
    Ok(ResponseBody::empty())
}
