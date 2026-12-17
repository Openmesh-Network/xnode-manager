use std::{
    ffi::OsString,
    io::Write,
    path::PathBuf,
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::{io::AsyncReadExt, process::Command as TokioCommand};

use crate::{
    cli::{
        args::{Command, ScheduleArgs},
        plan::{Kind, Plan, Target},
    },
    common::{
        command::{ResponseCommand, add_env, gate_commands},
        env::{coreutils, systemd, xnode_manager},
        response::{ResponseError, ResponseResult},
    },
    container,
};

pub async fn get(
    plan: Plan,
    argv: impl IntoIterator<Item = impl Into<OsString>>,
) -> ResponseResult<Vec<u8>> {
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    get_payload(&plan, &argv).await
}

pub async fn post(
    plan: Plan,
    body: Option<Vec<u8>>,
    argv: impl IntoIterator<Item = impl Into<OsString>>,
) -> ResponseResult<String> {
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    post_unit(&plan, &argv, body).await
}

fn unique_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos();
    let pid = std::process::id();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);

    format!("{nanos:x}{pid:x}{counter:x}")
}

fn host_manager() -> PathBuf {
    let shared = PathBuf::from(format!("{}xnode-manager", xnode_manager()));

    if shared.exists() {
        shared
    } else {
        std::env::current_exe().unwrap_or(shared)
    }
}

fn runner_path(target: &Target) -> PathBuf {
    match target {
        Target::Host => host_manager(),
        Target::Container(_) => container::manager_path(),
    }
}

fn timestamp(value: &str) -> ResponseResult<u64> {
    let raw = value.strip_prefix('@').ok_or_else(|| {
        ResponseError::new("--after-timestamp must use systemd @<epoch> format.")
    })?;

    raw.parse::<u64>().map_err(|e| {
        ResponseError::new(format!(
            "Could not parse --after-timestamp {value} as @<epoch>: {e}"
        ))
    })
}

pub async fn wrap(command: Command, argv: Vec<OsString>, schedule: ScheduleArgs) -> i32 {
    let mut plan = match plan_for_command(&command) {
        Ok(plan) => plan,
        Err(error) => return print_error(&error),
    };

    match plan.kind {
        Kind::Get => {
            if !schedule.is_empty() {
                return print_error(&ResponseError::new(
                    "Scheduling options are only available on POST commands.",
                ));
            }

            wrap_get(plan, argv).await
        }
        Kind::Post => {
            plan = plan.with_schedule(&schedule);
            wrap_post(plan, argv).await
        }
    }
}

fn plan_for_command(command: &Command) -> ResponseResult<Plan> {
    match command {
        Command::Host(host) => host.plan(),
        Command::Container(root) => root.plan(),
    }
}

async fn get_payload(plan: &Plan, argv: &[OsString]) -> ResponseResult<Vec<u8>> {
    let mut command = TokioCommand::new(format!("{}systemd-run", systemd()));
    command.args([
        "--pipe",
        "--wait",
        "--quiet",
        "--collect",
        "--property=NoNewPrivileges=yes",
    ]);

    if let Target::Container(name) = &plan.target {
        command.args(["--machine", &format!("{name}.container")]);
    }

    add_env(
        &mut command,
        plan.envs.iter().map(|env| (env.key(), env.value())),
    );
    command
        .arg("--")
        .arg(runner_path(&plan.target))
        .args(argv)
        .arg("--runner");
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = command.output().await.map_err(|e| {
        ResponseError::new(format!("Could not start systemd-run: {e}"))
    })?;

    let Some(newline) = output.stdout.iter().position(|byte| *byte == b'\n') else {
        return Err(ResponseError::new(format!(
            "Could not run {label}: no response envelope. {stderr}",
            label = plan.label,
            stderr = String::from_utf8_lossy(&output.stderr).trim()
        )));
    };

    let (envelope, payload) = output.stdout.split_at(newline);
    let payload = &payload[1..];

    let envelope: serde_json::Value = serde_json::from_slice(envelope).map_err(|e| {
        ResponseError::new(format!(
            "Could not parse response envelope of {label}: {e}. {stderr}",
            label = plan.label,
            stderr = String::from_utf8_lossy(&output.stderr).trim()
        ))
    })?;

    if envelope.get("ok").and_then(|ok| ok.as_bool()) == Some(true) {
        if output.status.success() {
            Ok(payload.to_vec())
        } else {
            Err(ResponseError::new(format!(
                "Could not run {label}. {stderr}",
                label = plan.label,
                stderr = String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    } else {
        let error = envelope
            .get("error")
            .ok_or_else(|| ResponseError::new("Unknown error"))?;

        match serde_json::from_value::<ResponseError>(error.clone()) {
            Ok(parsed) => Err(parsed),
            Err(_) => Err(ResponseError::new(error.to_string())),
        }
    }
}

async fn wrap_get(plan: Plan, argv: Vec<OsString>) -> i32 {
    match get_payload(&plan, &argv).await {
        Ok(payload) => {
            let _ = std::io::stdout().write_all(&payload);
            let _ = std::io::stdout().flush();
            0
        }
        Err(error) => print_error(&error),
    }
}

async fn post_unit(
    plan: &Plan,
    argv: &[OsString],
    body: Option<Vec<u8>>,
) -> ResponseResult<String> {
    let id = format!("{}-{}", plan.label, unique_id());
    let unit = format!("{id}.service");

    let mut command = TokioCommand::new(format!("{}systemd-run", systemd()));
    command.arg("--quiet");
    command.arg(format!("--unit={unit}"));
    command.arg("--no-block");
    command.arg("--collect");

    command.args([
        "--property=Type=oneshot",
        "--property=RemainAfterExit=yes",
        "--property=TimeoutStartSec=infinity",
        "--property=NoNewPrivileges=yes",
    ]);

    for dependency in &plan.after_unit {
        command.arg(format!("--property=After={dependency}"));
    }
    for dependency in &plan.after_unit_success {
        command.arg(format!("--property=After={dependency}"));
    }

    if let Some(value) = &plan.after_timestamp {
        let seconds = timestamp(value)?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs();

        if seconds > now {
            command.arg(format!(
                "--property=ExecStartPre={} {}",
                format!("{}sleep", coreutils()),
                seconds - now
            ));
        }
    }

    for gate in gate_commands(&plan.after_unit, &plan.after_unit_success) {
        command.arg(format!("--property=ExecStartPre={gate}"));
    }

    let mut stdin_path: Option<PathBuf> = None;
    if plan.body {
        let content = body.ok_or_else(|| {
            ResponseError::new(format!("Missing request body for {unit}."))
        })?;

        let container = match &plan.target {
            Target::Host => None,
            Target::Container(name) => Some(name.as_str()),
        };
        let stdin_dir = container::stdin_dir(container);
        tokio::fs::create_dir_all(&stdin_dir).await.map_err(|e| {
            ResponseError::new(format!(
                "Could not create stdin directory {stdin_dir}: {e}",
                stdin_dir = stdin_dir.display()
            ))
        })?;
        let path = stdin_dir.join(&id);
        tokio::fs::write(&path, &content).await.map_err(|e| {
            ResponseError::new(format!(
                "Could not write stdin spool {path}: {e}",
                path = path.display()
            ))
        })?;

        let rm = format!("{}rm", coreutils());
        command.arg(format!("--property=StandardInput=file:{}", path.display()));
        command.arg(format!(
            "--property=ExecStartPost={rm} -f {}",
            path.display()
        ));
        command.arg(format!(
            "--property=ExecStopPost={rm} -f {}",
            path.display()
        ));
        stdin_path = Some(path);
    }

    match &plan.target {
        Target::Host => {
            add_env(
                &mut command,
                plan.envs.iter().map(|env| (env.key(), env.value())),
            );
            command
                .arg("--")
                .arg(runner_path(&plan.target))
                .args(argv)
                .arg("--runner");
        }
        Target::Container(name) => {
            command
                .arg("--")
                .arg(format!("{}systemd-run", systemd()))
                .args([
                    "--machine",
                    &format!("{name}.container"),
                    "--pipe",
                    "--wait",
                    "--quiet",
                    "--collect",
                    "--property=NoNewPrivileges=yes",
                ]);
            add_env(
                &mut command,
                plan.envs.iter().map(|env| (env.key(), env.value())),
            );
            command
                .arg("--")
                .arg(container::manager_path())
                .args(argv)
                .arg("--runner");
        }
    }

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = command.output().await.map_err(|e| {
        ResponseError::new(format!("Could not start systemd-run for {unit}: {e}"))
    })?;

    if !output.status.success() {
        if let Some(spool) = &stdin_path {
            let _ = tokio::fs::remove_file(spool).await;
        }
        return Err(ResponseError::new(format!(
            "Could not start {unit}: {stderr}",
            stderr = String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    Ok(unit)
}

async fn wrap_post(plan: Plan, argv: Vec<OsString>) -> i32 {
    let body = if plan.body {
        let mut content = Vec::new();
        if let Err(e) = tokio::io::stdin().read_to_end(&mut content).await {
            return print_error(&ResponseError::new(format!(
                "Could not read stdin for {}: {e}",
                plan.label
            )));
        }
        Some(content)
    } else {
        None
    };

    match post_unit(&plan, &argv, body).await {
        Ok(unit) => print_command(unit),
        Err(error) => print_error(&error),
    }
}

pub fn print_command(unit: String) -> i32 {
    match serde_json::to_string(&ResponseCommand { id: unit }) {
        Ok(json) => {
            println!("{json}");
            0
        }
        Err(e) => print_error(&ResponseError::new(format!(
            "Could not serialize command response: {e}"
        ))),
    }
}

pub fn print_error(error: &ResponseError) -> i32 {
    match serde_json::to_string(error) {
        Ok(json) => println!("{json}"),
        Err(_) => println!("{{\"error\":\"Could not serialize error\",\"typed_error\":null}}"),
    }

    1
}
