use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use super::registry::Route;
use crate::{
    cli::{
        args::ScheduleArgs,
        plan::{Kind, Plan},
        print_error,
    },
    common::response::{ResponseBody, ResponseError, ResponseResult},
};

pub async fn run_route(route: Route, schedule: ScheduleArgs) -> i32 {
    let plan = route.plan.clone();

    if let Err(error) = sleep_for_schedule(&schedule).await {
        return print_error(&error);
    }

    emit_result(&plan, route.dispatch().await).await
}

async fn sleep_for_schedule(schedule: &ScheduleArgs) -> ResponseResult<()> {
    if let Some(value) = &schedule.after_timestamp {
        sleep_until(value).await?;
    }
    Ok(())
}

async fn emit_result(plan: &Plan, result: ResponseResult<ResponseBody>) -> i32 {
    match plan.kind {
        Kind::Get => match result {
            Ok(payload) => {
                let (content_type, content_length, data) = payload.into_data();
                let mut stdout = tokio::io::stdout();
                let mut envelope = serde_json::Map::new();
                envelope.insert("ok".into(), serde_json::Value::Bool(true));
                if let Some(content_type) = content_type {
                    envelope.insert(
                        "content_type".into(),
                        serde_json::Value::String(content_type),
                    );
                }
                if let Some(content_length) = content_length {
                    envelope.insert("content_length".into(), serde_json::json!(content_length));
                }
                let mut line = serde_json::Value::Object(envelope).to_string();
                line.push('\n');
                if let Err(e) = stdout.write_all(line.as_bytes()).await {
                    return print_error(&ResponseError::new(format!(
                        "Could not write stdout: {e}"
                    )));
                }
                match data {
                    crate::common::response::ResponseData::Bytes(bytes) => {
                        if let Err(e) = stdout.write_all(&bytes).await {
                            return print_error(&ResponseError::new(format!(
                                "Could not write stdout: {e}"
                            )));
                        }
                    }
                    crate::common::response::ResponseData::Stream(mut stream) => {
                        while let Some(chunk) = stream.next().await {
                            match chunk {
                                Ok(bytes) => {
                                    if let Err(e) = stdout.write_all(&bytes).await {
                                        return print_error(&ResponseError::new(format!(
                                            "Could not write stdout: {e}"
                                        )));
                                    }
                                }
                                Err(e) => {
                                    return print_error(&ResponseError::new(format!(
                                        "Could not read command output: {e}"
                                    )));
                                }
                            }
                        }
                    }
                }
                let _ = stdout.flush().await;
                0
            }
            Err(error) => {
                let value = serde_json::json!({ "ok": false, "error": error });
                println!("{value}");
                1
            }
        },
        Kind::Post => match result {
            Ok(_) => 0,
            Err(error) => print_error(&error),
        },
    }
}

fn parse_timestamp(value: &str) -> ResponseResult<u64> {
    let raw = value
        .strip_prefix('@')
        .ok_or_else(|| ResponseError::new("--after-timestamp must use systemd @<epoch> format."))?;

    raw.parse::<u64>().map_err(|e| {
        ResponseError::new(format!(
            "Could not parse --after-timestamp {value} as @<epoch>: {e}"
        ))
    })
}

async fn sleep_until(value: &str) -> ResponseResult<()> {
    let seconds = parse_timestamp(value)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    if seconds > now {
        tokio::time::sleep(Duration::from_secs(seconds - now)).await;
    }
    Ok(())
}
