use std::path::Path;

use tokio::process::Command;

use crate::common::{
    command::{execute_command_simple, execute_command_simple_machine},
    env::nix,
    response::{ResponseError, ResponseResult},
};

use super::models::{CliFlakeMetadata, FlakeMetadata};

pub async fn flake_metadata(
    flake: &str,
    machine: Option<impl AsRef<str>>,
) -> ResponseResult<FlakeMetadata> {
    let mut command = Command::new(format!("{}nix", nix()));
    command.env("NIX_REMOTE", "daemon").args([
        "flake",
        "metadata",
        flake,
        "--json",
        "--no-write-lock-file",
        "--refresh",
    ]);

    // For error logging
    let machine_str = machine
        .as_ref()
        .map(|m| format!("machine:{m}", m = m.as_ref()))
        .unwrap_or("host".to_string());

    let output = execute_command_simple_machine(command, None::<Vec<u8>>, machine)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not get flake metadata of {flake} on {machine_str}: {e}"
            ))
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

pub async fn eval(statement: &str, machine: Option<impl AsRef<str>>) -> ResponseResult<String> {
    let mut command = Command::new(format!("{}nix", nix()));
    command.env("NIX_REMOTE", "daemon").args([
        "eval",
        statement,
        "--json",
        "--no-write-lock-file",
        "--refresh",
    ]);

    // For error logging
    let machine_str = machine
        .as_ref()
        .map(|m| format!("machine:{m}", m = m.as_ref()))
        .unwrap_or("host".to_string());

    let output = execute_command_simple_machine(command, None::<Vec<u8>>, machine)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not evaluate {statement} on {machine_str}: {e}"
            ))
        })?;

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
