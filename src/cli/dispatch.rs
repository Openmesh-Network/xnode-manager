use std::io::Write;

use tokio::io::AsyncReadExt;

use crate::{
    cli::{
        args::{Command, ScheduleArgs},
        plan::Kind,
        print_error,
    },
    common::response::{ResponseError, ResponseResult},
};

pub async fn run(command: Command) -> i32 {
    let plan = match plan_for_command(&command) {
        Ok(plan) => plan,
        Err(error) => return print_error(&error),
    };

    let mut body = Vec::new();
    if plan.body
        && let Err(e) = tokio::io::stdin().read_to_end(&mut body).await
    {
        return print_error(&ResponseError::new(format!(
            "Could not read stdin for {label}: {e}",
            label = plan.label
        )));
    }

    let result = dispatch_command(&command, &body).await;

    match plan.kind {
        Kind::Get => match result {
            Ok(payload) => {
                let mut stdout = std::io::stdout();
                let _ = stdout.write_all(b"{\"ok\":true}\n");
                let _ = stdout.write_all(&payload);
                let _ = stdout.flush();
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

fn plan_for_command(command: &Command) -> ResponseResult<crate::cli::Plan> {
    match command {
        Command::Host(host) => host.plan(),
        Command::Container(root) => root.plan(),
    }
}

async fn dispatch_command(command: &Command, body: &[u8]) -> ResponseResult<Vec<u8>> {
    match command {
        Command::Host(host) => host.dispatch(body).await,
        Command::Container(root) => root.dispatch(body).await,
    }
}
