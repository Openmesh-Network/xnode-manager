use std::{path::Path, pin::Pin};

use futures::future::join_all;
use tokio::{io::AsyncRead, process::Command};

use crate::{
    cli::body::Body,
    host::config::cli::{SecretAction, SecretArgs},
    common::{
        command::{execute_command_simple_machine, execute_command_simple_machine_stream},
        env::systemd,
        file::{ReadFolderOptions, create_folder, read_folder},
        response::{ResponseBody, ResponseError, ResponseResult, TypedResponseError, json_body},
    },
};

use super::{Secret, SecretOptions};

/// Execute a secret command in the manager process. HTTP endpoints and the
/// systemd-managed CLI runner both reach this through their handler files.
pub async fn dispatch(
    args: &SecretArgs,
    config_dir: impl AsRef<Path>,
    body: Body,
) -> ResponseResult<ResponseBody> {
    let base = config_dir
        .as_ref()
        .join("xnode-config")
        .join("secret");

    match &args.action {
        None => {
            let options = SecretOptions {
                get: Some(args.get),
            };
            json_body(&list(&base, &base, None::<String>, options).await?)
        }
        Some(SecretAction::Get { id }) => Ok(ResponseBody::Bytes(get(base.join(id), None::<String>).await?)),
        Some(SecretAction::Set { id }) => {
            create_folder(&base).await?;
            set(base.join(id), body.into_reader()?, None::<String>).await?;
            Ok(ResponseBody::empty())
        }
    }
}

pub async fn list(
    host_path: impl AsRef<Path>,
    machine_path: impl AsRef<Path>,
    machine: Option<impl AsRef<str>>,
    options: SecretOptions,
) -> ResponseResult<Vec<Secret>> {
    let host_path = host_path.as_ref();
    let machine_path = machine_path.as_ref();

    let secrets = read_folder(host_path, &ReadFolderOptions::default())
        .await
        .map(|items| {
            items
                .into_iter()
                .map(|item| item.name)
                .collect::<Vec<String>>()
        })
        .or_else(|e| {
            if let Some(TypedResponseError::PathNotFound { path: _ }) = e.typed_error {
                return Ok(vec![]);
            }

            Err(e)
        })?;

    let mut items = vec![];

    for secret in secrets {
        let machine = machine.as_ref();

        let get = async move {
            let mut secret_get = None;
            if options.get.unwrap_or(false) {
                secret_get = get(machine_path.join(&secret), machine).await.ok();
            }

            Secret {
                id: secret,
                get: secret_get,
            }
        };

        items.push(get);
    }

    Ok(join_all(items).await)
}

pub async fn get(
    path: impl AsRef<Path>,
    machine: Option<impl AsRef<str>>,
) -> ResponseResult<Vec<u8>> {
    let path = path.as_ref();

    // For error logging
    let machine_str = machine
        .as_ref()
        .map(|m| format!("machine:{m}", m = m.as_ref()))
        .unwrap_or("host".to_string());

    let mut command = Command::new(format!("{}systemd-creds", systemd()));
    command.args(["decrypt"]).arg(path);
    execute_command_simple_machine(command, None::<Vec<u8>>, machine)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not get secret at {path} for {machine_str}: {e}",
                path = path.display()
            ))
        })
}

pub async fn set(
    path: impl AsRef<Path>,
    value: Pin<Box<dyn AsyncRead + Unpin>>,
    machine: Option<impl AsRef<str>>,
) -> ResponseResult<()> {
    let path = path.as_ref();

    // For error logging
    let machine_str = machine
        .as_ref()
        .map(|m| format!("machine:{m}", m = m.as_ref()))
        .unwrap_or("host".to_string());

    let mut command = Command::new(format!("{}systemd-creds", systemd()));
    command.args(["encrypt", "-"]).arg(path);
    execute_command_simple_machine_stream(command, Some(value), machine)
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not set secret at {path} for {machine_str}: {e}",
                path = path.display()
            ))
        })
}
