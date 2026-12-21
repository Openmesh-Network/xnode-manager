use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::{
    cli::{
        args::{Command, ScheduleArgs},
        body::Body,
        plan::Kind,
        print_error,
    },
    common::response::{ResponseBody, ResponseError, ResponseResult},
};

pub async fn run(command: Command, schedule: ScheduleArgs) -> i32 {
    let plan = match plan_for_command(&command) {
        Ok(plan) => plan,
        Err(error) => return print_error(&error),
    };

    if let Some(value) = &schedule.after_timestamp {
        if let Err(error) = sleep_until(value).await {
            return print_error(&error);
        }
    }

    let body = if plan.body {
        Body::Stream(Box::pin(tokio::io::stdin()))
    } else {
        Body::None
    };

    let result = dispatch_command(&command, body).await;

    match plan.kind {
        Kind::Get => match result {
            Ok(payload) => {
                let mut stdout = tokio::io::stdout();
                if let Err(e) = stdout.write_all(b"{\"ok\":true}\n").await {
                    return print_error(&ResponseError::new(format!(
                        "Could not write stdout: {e}"
                    )));
                }
                match payload {
                    ResponseBody::Bytes(bytes) => {
                        if let Err(e) = stdout.write_all(&bytes).await {
                            return print_error(&ResponseError::new(format!(
                                "Could not write stdout: {e}"
                            )));
                        }
                    }
                    ResponseBody::Stream(mut stream) => {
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

fn plan_for_command(command: &Command) -> ResponseResult<crate::cli::Plan> {
    match command {
        Command::Host(host) => host.plan(),
        Command::Container(root) => root.plan(),
    }
}

async fn dispatch_command(command: &Command, body: Body) -> ResponseResult<ResponseBody> {
    match command {
        Command::Host(host) => host.dispatch(body).await,
        Command::Container(root) => root.dispatch(body).await,
    }
}
