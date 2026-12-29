use std::{collections::HashSet, ffi::OsString, time::Duration};

use reqwest::Client;
use tokio::time::sleep;
use url::Url;
use uuid::Uuid;

use crate::{
    cli::{args::ScheduleArgs, get_bytes, post},
    common::{
        btrfs::filesystem,
        command::ResponseCommand,
        path::get_scoped_path,
        process::Status,
        response::{ResponseBody, ResponseError, ResponseResult},
    },
    container::backup::models::Backup,
};

use super::{Path as ModulePath, models::MigrateQuery};

const POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Get,
    Post,
}

enum Manager {
    Local,
    Remote { url: Url, client: Client },
}

struct Response {
    body: Vec<u8>,
    unit: Option<String>,
}

impl Manager {
    fn url(&self, segments: &[&str], query: &[(String, String)]) -> ResponseResult<Url> {
        let Manager::Remote { url: base, .. } = self else {
            return Err(ResponseError::new("Local manager does not have a URL"));
        };
        let mut url = base.clone();
        url.set_query(None);
        url.set_fragment(None);
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|_| ResponseError::new("Destination URL cannot be used as a base URL"))?;
            path.pop_if_empty();
            for segment in segments {
                path.push(segment);
            }
        }
        {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        Ok(url)
    }
}

#[xnode_manager_macros::post("")]
pub async fn migrate(path: ModulePath, query: MigrateQuery) -> ResponseResult<ResponseBody> {
    migrate_container(&path.container, &query).await?;
    Ok(ResponseBody::empty())
}

async fn migrate_container(source_container: &str, query: &MigrateQuery) -> ResponseResult<()> {
    let destination = Url::parse(&query.destination)
        .map_err(|e| ResponseError::new(format!("Invalid destination URL: {e}")))?;
    let source = Manager::Local;
    let destination = Manager::Remote {
        url: destination,
        client: Client::new(),
    };

    let source_backups = list_backups(&source, source_container).await?;
    let destination_backups = list_backups(&destination, &query.destination_container).await?;
    let destination_backups: HashSet<String> = destination_backups
        .into_iter()
        .filter(|backup| !backup.partial)
        .map(|backup| backup.id)
        .collect();
    let mut common: Vec<String> = source_backups
        .into_iter()
        .filter(|backup| !backup.partial && destination_backups.contains(&backup.id))
        .map(|backup| backup.id)
        .collect();

    let run_id = Uuid::new_v4().simple().to_string();
    let mut remaining = query.incremental_transfer_times;
    let mut sequence = 0_u64;

    loop {
        if remaining == Some(0) {
            break;
        }

        let started = tokio::time::Instant::now();
        let snapshot = format!("migrate-{run_id}-{sequence}");
        sequence += 1;

        action(
            &source,
            "source_snapshot",
            &[
                "container",
                source_container,
                "backup",
                snapshot.as_str(),
                "create",
            ],
            &[],
        )
        .await?;

        transfer_snapshot(
            &source,
            &destination,
            source_container,
            &query.destination_container,
            &snapshot,
            &common,
            query,
        )
        .await?;
        common.push(snapshot.clone());

        if let Some(remaining) = remaining.as_mut() {
            *remaining -= 1;
        }
        if query
            .incremental_transfer_seconds
            .is_some_and(|seconds| started.elapsed() < Duration::from_secs(seconds))
        {
            break;
        }
        if let Some(threshold) = query.incremental_transfer_size {
            let snapshot_path = get_scoped_path(
                &["container", source_container],
                &["backup", snapshot.as_str()],
            );
            if filesystem::du(snapshot_path).await?.exclusive < threshold {
                break;
            }
        }
    }

    let source_unit = format!("container@{source_container}.service");
    action(
        &source,
        "source_stop",
        &["host", "process", source_unit.as_str(), "stop"],
        &[],
    )
    .await?;

    let final_snapshot = format!("migrate-{run_id}-final");
    action(
        &source,
        "source_snapshot",
        &[
            "container",
            source_container,
            "backup",
            final_snapshot.as_str(),
            "create",
        ],
        &[],
    )
    .await?;
    transfer_snapshot(
        &source,
        &destination,
        source_container,
        &query.destination_container,
        &final_snapshot,
        &common,
        query,
    )
    .await?;
    action(
        &destination,
        "destination_restore",
        &[
            "container",
            query.destination_container.as_str(),
            "backup",
            final_snapshot.as_str(),
            "restore",
        ],
        &[],
    )
    .await?;

    action(
        &source,
        "source_remove",
        &["container", source_container, "remove"],
        &[],
    )
    .await
}

async fn transfer_snapshot(
    source: &Manager,
    destination: &Manager,
    source_container: &str,
    destination_container: &str,
    snapshot: &str,
    common: &[String],
    query: &MigrateQuery,
) -> ResponseResult<()> {
    let receive_id = format!("migrate-receive-{}", Uuid::new_v4().simple());
    let receive_unit = format!("xm-{receive_id}.service");
    let mut receive_query = vec![("unit_id".to_string(), receive_id.clone())];
    if let Some(compression) = &query.compression {
        receive_query.push(("compression".to_string(), compression.to_string()));
    }
    let receive_url = destination.url(
        &[
            "container",
            destination_container,
            "transfer",
            "backup",
            "receive",
        ],
        &receive_query,
    )?;

    let mut send_query = vec![
        ("send".to_string(), snapshot.to_string()),
        ("receive".to_string(), receive_url.to_string()),
    ];
    for parent in common {
        send_query.push(("common".to_string(), parent.clone()));
    }
    if let Some(compression) = &query.compression {
        send_query.push(("compression".to_string(), compression.to_string()));
    }
    if let Some(level) = query.compression_level {
        send_query.push(("compression_level".to_string(), level.to_string()));
    }

    action(
        source,
        "source_send",
        &["container", source_container, "transfer", "backup", "send"],
        &send_query,
    )
    .await?;
    println!("destination_receive={receive_unit}");
    wait(destination, &receive_unit).await
}

async fn action(
    manager: &Manager,
    name: &str,
    segments: &[&str],
    query: &[(String, String)],
) -> ResponseResult<()> {
    let response = request(manager, Method::Post, segments, query, None).await?;
    let unit = response
        .unit
        .ok_or_else(|| ResponseError::new(format!("Action {name} did not return a unit ID")))?;
    println!("{name}={unit}");
    wait(manager, &unit).await
}

async fn wait(manager: &Manager, unit: &str) -> ResponseResult<()> {
    loop {
        let response = request(
            manager,
            Method::Get,
            &["host", "process", unit, "status"],
            &[],
            None,
        )
        .await?;
        let status: Status = serde_json::from_slice(&response.body)
            .map_err(|e| ResponseError::new(format!("Could not parse status of {unit}: {e}")))?;
        match status {
            Status::Success => return Ok(()),
            Status::Error { exit_code } => {
                return Err(ResponseError::new(format!(
                    "Unit {unit} failed with exit code {exit_code:?}"
                )));
            }
            Status::Pending | Status::Running => sleep(POLL_INTERVAL).await,
        }
    }
}

async fn list_backups(manager: &Manager, container: &str) -> ResponseResult<Vec<Backup>> {
    let response = request(
        manager,
        Method::Get,
        &["container", container, "backup"],
        &[],
        None,
    )
    .await?;
    serde_json::from_slice(&response.body)
        .map_err(|e| ResponseError::new(format!("Could not parse backup list of {container}: {e}")))
}

async fn request(
    manager: &Manager,
    method: Method,
    segments: &[&str],
    query: &[(String, String)],
    body: Option<Vec<u8>>,
) -> ResponseResult<Response> {
    match manager {
        Manager::Local => {
            let mut argv: Vec<OsString> = segments
                .iter()
                .map(|segment| OsString::from(*segment))
                .collect();
            let mut schedule = ScheduleArgs::default();
            for (key, value) in query {
                if key == "unit_id" {
                    schedule.unit_id = Some(value.clone());
                } else {
                    argv.push(OsString::from(format!(
                        "--{}={value}",
                        key.replace('_', "-")
                    )));
                }
            }

            match method {
                Method::Get => Ok(Response {
                    body: get_bytes(argv).await?,
                    unit: None,
                }),
                Method::Post => Ok(Response {
                    body: Vec::new(),
                    unit: Some(post(body, argv, schedule).await?),
                }),
            }
        }
        Manager::Remote { client, .. } => {
            let url = manager.url(segments, query)?;
            let request = match method {
                Method::Get => client.get(url.clone()),
                Method::Post => client.post(url.clone()),
            };
            let request = match method {
                Method::Get => request,
                Method::Post => request.body(body.unwrap_or_default()),
            };
            let response = request.send().await.map_err(|e| {
                ResponseError::new(format!("Request to destination {url} failed: {e}"))
            })?;
            let status = response.status();
            let body = response.bytes().await.map_err(|e| {
                ResponseError::new(format!(
                    "Could not read response from destination {url}: {e}"
                ))
            })?;
            if !status.is_success() {
                return Err(ResponseError::new(format!(
                    "Destination {url} returned {status}: {}",
                    String::from_utf8_lossy(&body)
                )));
            }

            let body = body.to_vec();
            let unit = match method {
                Method::Get => None,
                Method::Post => Some(
                    serde_json::from_slice::<ResponseCommand>(&body)
                        .map_err(|e| {
                            ResponseError::new(format!(
                                "Could not parse command response from {url}: {e}"
                            ))
                        })?
                        .id,
                ),
            };
            Ok(Response { body, unit })
        }
    }
}
