use std::{
    ffi::OsString,
    path::PathBuf,
    pin::Pin,
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    task::{Context, Poll},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use clap::Parser;
use tokio::{
    fs::OpenOptions,
    io::{self, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader, ReadBuf},
    process::{ChildStdout, Command as TokioCommand},
};

use crate::{
    cli::{
        args::{Cli, Command, ScheduleArgs},
        body::Body,
        plan::{Kind, Plan, Target},
    },
    common::{
        command::{ResponseCommand, add_env, gate_commands},
        env::{coreutils, systemd, xnode_manager},
        response::{ResponseBody, ResponseError, ResponseResult},
    },
    container,
};

type ChildWait =
    futures::future::Shared<Pin<Box<dyn futures::Future<Output = Result<bool, String>> + Send>>>;

struct ChildPayload {
    inner: Pin<Box<dyn AsyncRead + Send + Unpin>>,
    wait: ChildWait,
    label: String,
    done: bool,
}

impl AsyncRead for ChildPayload {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.done {
            return Poll::Ready(Ok(()));
        }

        let before = buf.filled().len();
        match self.inner.as_mut().poll_read(cx, buf) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
            Poll::Ready(Ok(())) => {
                if buf.filled().len() > before {
                    return Poll::Ready(Ok(()));
                }

                // EOF from stdout; wait for process status.
                match Pin::new(&mut self.wait).poll(cx) {
                    Poll::Pending => Poll::Pending,
                    Poll::Ready(Ok(true)) => {
                        self.done = true;
                        Poll::Ready(Ok(()))
                    }
                    Poll::Ready(Ok(false)) => {
                        self.done = true;
                        Poll::Ready(Err(io::Error::other(format!(
                            "Command {} exited unsuccessfully",
                            self.label
                        ))))
                    }
                    Poll::Ready(Err(e)) => {
                        self.done = true;
                        Poll::Ready(Err(io::Error::other(e)))
                    }
                }
            }
        }
    }
}

fn plan_from_argv(argv: &[OsString]) -> ResponseResult<Plan> {
    let mut cli = vec![OsString::from("xnode-manager")];
    cli.extend_from_slice(argv);
    let cli = Cli::try_parse_from(cli).map_err(|e| ResponseError::new(e.to_string()))?;
    plan_for_command(&cli.command)
}

pub async fn get(
    argv: impl IntoIterator<Item = impl Into<OsString>>,
) -> ResponseResult<ResponseBody> {
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    let plan = plan_from_argv(&argv)?;
    get_payload(&plan, &argv).await
}

pub async fn get_bytes(
    argv: impl IntoIterator<Item = impl Into<OsString>>,
) -> ResponseResult<Vec<u8>> {
    let body = get(argv).await?;
    match body {
        ResponseBody::Bytes(bytes) => Ok(bytes),
        ResponseBody::Stream(mut stream) => {
            use futures::StreamExt;
            let mut out = Vec::new();
            while let Some(chunk) = stream.next().await {
                out.extend_from_slice(&chunk.map_err(|e| {
                    ResponseError::new(format!("Could not read command output: {e}"))
                })?);
            }
            Ok(out)
        }
    }
}

pub async fn post(
    body: impl Into<Body>,
    argv: impl IntoIterator<Item = impl Into<OsString>>,
    schedule: ScheduleArgs,
) -> ResponseResult<String> {
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    let plan = plan_from_argv(&argv)?.with_schedule(&schedule);
    post_unit(&plan, &argv, body.into()).await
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

async fn get_payload(plan: &Plan, argv: &[OsString]) -> ResponseResult<ResponseBody> {
    let mut command = TokioCommand::new(format!("{}systemd-run", systemd()));
    command.args([
        "--pipe",
        "--wait",
        "--quiet",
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
        .arg("--runner")
        .args(argv);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|e| ResponseError::new(format!("Could not start systemd-run: {e}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ResponseError::new("systemd-run did not provide stdout"))?;
    let stderr_pipe = child.stderr.take();

    let mut reader = BufReader::new(stdout);
    let mut envelope = String::new();
    let read = reader
        .read_line(&mut envelope)
        .await
        .map_err(|e| ResponseError::new(format!("Could not read response envelope: {e}")))?;

    if read == 0 {
        let mut err = String::new();
        if let Some(mut stderr) = stderr_pipe {
            let _ = stderr.read_to_string(&mut err).await;
        }
        let _ = child.wait().await;
        return Err(ResponseError::new(format!(
            "Could not run {label}: no response envelope. {stderr}",
            label = plan.label,
            stderr = err.trim()
        )));
    }

    let value: serde_json::Value = serde_json::from_str(envelope.trim_end()).map_err(|e| {
        ResponseError::new(format!(
            "Could not parse response envelope of {label}: {e}",
            label = plan.label
        ))
    })?;

    if value.get("ok").and_then(|ok| ok.as_bool()) == Some(true) {
        let buffered = reader.buffer().to_vec();
        let stdout: ChildStdout = reader.into_inner();
        let inner: Pin<Box<dyn AsyncRead + Send + Unpin>> =
            Box::pin(std::io::Cursor::new(buffered).chain(stdout));

        // Drain stderr so a noisy runner cannot block on a full pipe.
        if let Some(mut stderr) = stderr_pipe {
            tokio::spawn(async move {
                let mut discarded = Vec::new();
                let _ = stderr.read_to_end(&mut discarded).await;
            });
        }

        use futures::FutureExt;
        let wait_label = plan.label.clone();
        let wait_future: Pin<Box<dyn futures::Future<Output = Result<bool, String>> + Send>> =
            Box::pin(async move {
                match child.wait().await {
                    Ok(status) => Ok(status.success()),
                    Err(e) => Err(format!("Could not wait for command {wait_label}: {e}")),
                }
            });
        let wait: ChildWait = wait_future.shared();
        return Ok(ResponseBody::from_reader(ChildPayload {
            inner,
            wait,
            label: plan.label.clone(),
            done: false,
        }));
    }

    // Error path.
    let mut err = String::new();
    if let Some(mut stderr) = stderr_pipe {
        let _ = stderr.read_to_string(&mut err).await;
    }
    let _ = child.wait().await;
    let error = value
        .get("error")
        .ok_or_else(|| ResponseError::new(format!("Unknown error. {err}")))?;
    match serde_json::from_value::<ResponseError>(error.clone()) {
        Ok(parsed) => Err(parsed),
        Err(_) => Err(ResponseError::new(error.to_string())),
    }
}

async fn wrap_get(plan: Plan, argv: Vec<OsString>) -> i32 {
    match get_payload(&plan, &argv).await {
        Ok(body) => {
            let mut stdout = tokio::io::stdout();
            match body {
                ResponseBody::Bytes(bytes) => {
                    if let Err(e) = stdout.write_all(&bytes).await {
                        return print_error(&ResponseError::new(format!(
                            "Could not write stdout: {e}"
                        )));
                    }
                }
                ResponseBody::Stream(mut stream) => {
                    use futures::StreamExt;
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
        Err(error) => print_error(&error),
    }
}

async fn post_unit(plan: &Plan, argv: &[OsString], body: Body) -> ResponseResult<String> {
    let id = format!("{}-{}", plan.label, unique_id());
    let unit = format!("{id}.service");

    let mut command = TokioCommand::new(format!("{}systemd-run", systemd()));
    command.arg("--quiet");
    command.arg(format!("--unit={unit}"));
    command.arg("--no-block");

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

    for gate in gate_commands(&plan.after_unit, &plan.after_unit_success) {
        command.arg(format!("--property=ExecStartPre={gate}"));
    }

    let mut stdin_path: Option<PathBuf> = None;
    if plan.body {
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = tokio::fs::set_permissions(&stdin_dir, std::fs::Permissions::from_mode(0o700))
                .await;
        }

        let path = stdin_dir.join(&id);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .await
            .map_err(|e| {
                ResponseError::new(format!(
                    "Could not create stdin spool {path}: {e}",
                    path = path.display()
                ))
            })?;

        match body {
            Body::None => {
                return Err(ResponseError::new(format!(
                    "Missing request body for {unit}."
                )));
            }
            Body::Bytes(content) => {
                file.write_all(&content).await.map_err(|e| {
                    ResponseError::new(format!(
                        "Could not write stdin spool {path}: {e}",
                        path = path.display()
                    ))
                })?;
            }
            Body::Stream(mut reader) => {
                tokio::io::copy(&mut reader, &mut file).await.map_err(|e| {
                    ResponseError::new(format!(
                        "Could not write stdin spool {path}: {e}",
                        path = path.display()
                    ))
                })?;
            }
        }
        file.flush().await.map_err(|e| {
            ResponseError::new(format!(
                "Could not flush stdin spool {path}: {e}",
                path = path.display()
            ))
        })?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).await;
        }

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

    let mut runner_argv = argv.to_vec();
    if let Some(after_timestamp) = &plan.after_timestamp {
        if !runner_argv
            .iter()
            .any(|arg| arg.to_string_lossy().starts_with("--after-timestamp="))
        {
            runner_argv.push(OsString::from(format!(
                "--after-timestamp={after_timestamp}"
            )));
        }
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
                .arg("--runner")
                .args(runner_argv);
        }
        Target::Container(name) => {
            command
                .arg("--")
                .arg(format!("{}systemd-run", systemd()))
                .args([
                    "--machine",
                    &format!("{name}.container"),
                    "--pipe",
                    "--quiet",
                    "--property=NoNewPrivileges=yes",
                ]);
            add_env(
                &mut command,
                plan.envs.iter().map(|env| (env.key(), env.value())),
            );
            command
                .arg("--")
                .arg(container::manager_path())
                .arg("--runner")
                .args(runner_argv);
        }
    }

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = command
        .output()
        .await
        .map_err(|e| ResponseError::new(format!("Could not start systemd-run for {unit}: {e}")))?;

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
        Body::Stream(Box::pin(tokio::io::stdin()))
    } else {
        Body::None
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
