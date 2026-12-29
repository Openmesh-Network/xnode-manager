use std::{path::Path, pin::Pin};

use futures::future::join_all;
use tokio::{io::AsyncRead, process::Command};

use crate::common::{
    command::{execute_command_simple, execute_command_simple_stream},
    env::systemd,
    file::{ReadFolderOptions, read_folder},
    response::{ResponseError, ResponseResult, TypedResponseError},
};

use super::{Secret, SecretOptions};

pub async fn list(
    dir: impl AsRef<Path>,
    options: SecretOptions,
) -> ResponseResult<Vec<Secret>> {
    let dir = dir.as_ref();

    let secrets = read_folder(dir, &ReadFolderOptions::default())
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
        let get = async move {
            let mut secret_get = None;
            if options.get.unwrap_or(false) {
                secret_get = get(dir.join(&secret)).await.ok();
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

pub async fn get(path: impl AsRef<Path>) -> ResponseResult<Vec<u8>> {
    let path = path.as_ref();

    let mut command = Command::new(format!("{}systemd-creds", systemd()));
    command.args(["decrypt"]).arg(path);
    execute_command_simple(command, None::<Vec<u8>>)
        .await
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not get secret at {path}: {e}",
                path = path.display()
            ))
        })
}

pub async fn set(
    path: impl AsRef<Path>,
    value: Pin<Box<dyn AsyncRead + Unpin>>,
) -> ResponseResult<()> {
    let path = path.as_ref();

    let mut command = Command::new(format!("{}systemd-creds", systemd()));
    command.args(["encrypt", "-"]).arg(path);
    execute_command_simple_stream(command, Some(value))
        .await
        .map(|_output| ())
        .map_err(|e| {
            ResponseError::new(format!(
                "Could not set secret at {path}: {e}",
                path = path.display()
            ))
        })
}

pub async fn list_response(
    base: impl AsRef<Path>,
    options: SecretOptions,
) -> ResponseResult<crate::common::response::ResponseBody> {
    crate::common::response::json_body(&list(base, options).await?)
}

pub async fn get_response(
    path: impl AsRef<Path>,
) -> ResponseResult<crate::common::response::ResponseBody> {
    Ok(crate::common::response::ResponseBody::bytes(
        get(path).await?,
    )
    .with_content_type("application/octet-stream"))
}

pub async fn set_response(
    path: impl AsRef<Path>,
    body: crate::cli::body::Body,
) -> ResponseResult<crate::common::response::ResponseBody> {
    crate::common::file::create_folder(path.as_ref().parent().unwrap_or(path.as_ref())).await?;
    set(path, body.into_reader()?).await?;
    Ok(crate::common::response::ResponseBody::empty())
}
