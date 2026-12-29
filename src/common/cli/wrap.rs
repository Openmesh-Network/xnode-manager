use std::{
    ffi::OsString,
    io::ErrorKind,
    path::PathBuf,
    pin::Pin,
    process::Stdio,
    task::{Context, Poll},
};

use actix_web::http::StatusCode;
use tokio::{
    fs::OpenOptions,
    io::{self, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader, ReadBuf},
    process::{ChildStdout, Command as TokioCommand},
};
use uuid::Uuid;

use crate::{
    cli::{
        args::ScheduleArgs,
        body::Body,
        plan::{Kind, Plan, Target},
        registry::{self, Route},
    },
    common::{
        command::{ResponseCommand, add_env, gate_commands},
        env::{coreutils, systemd},
        response::{ResponseBody, ResponseError, ResponseResult},
    },
    container,
};

type ChildWait =
    futures::future::Shared<Pin<Box<dyn futures::Future<Output = Result<bool, String>> + Send>>>;

struct ChildPayload {
    inner: Pin<Box<dyn AsyncRead + Send + Unpin>>,
    wait: ChildWait,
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
                        Poll::Ready(Err(io::Error::other("Command exited unsuccessfully")))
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

fn runner_binary() -> OsString {
    std::env::current_exe()
        .map(OsString::from)
        .unwrap_or_else(|_| OsString::from("/run/xnode-shared/xnode-manager-pkg/bin/xnode-manager"))
}

fn plan_from_argv(argv: &[OsString]) -> ResponseResult<Plan> {
    let mut cli = vec![runner_binary()];
    cli.extend_from_slice(argv);
    let matches = registry::parse(&cli).map_err(|e| ResponseError::new(e.to_string()))?;
    match registry::resolve_route(&matches)? {
        Some(route) => Ok(route.plan),
        None => Err(ResponseError::new("Unknown command.")),
    }
}

pub async fn wrap_route(route: Route, argv: Vec<OsString>, schedule: ScheduleArgs) -> i32 {
    let mut plan = route.plan;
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
    get(argv).await?.into_bytes().await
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
    Uuid::new_v4().simple().to_string()
}

fn unit_id(plan: &Plan) -> ResponseResult<String> {
    match &plan.unit_id {
        Some(value) => {
            if value.is_empty()
                || value.len() > 64
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err(ResponseError::new(format!(
                    "Invalid unit id {value:?}: expected 1-64 characters of [A-Za-z0-9_-]."
                ))
                .set_status(StatusCode::BAD_REQUEST));
            }
            Ok(value.clone())
        }
        None => Ok(unique_id()),
    }
}

fn unit_conflict(unit: &str) -> ResponseError {
    ResponseError::new(format!("Unit {unit} already exists.")).set_status(StatusCode::CONFLICT)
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
    command.arg("--");
    command.arg(runner_binary());
    command.arg("--runner").args(argv);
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
            "Could not run command: no response envelope. {stderr}",
            stderr = err.trim()
        )));
    }

    let value: serde_json::Value = serde_json::from_str(envelope.trim_end())
        .map_err(|e| ResponseError::new(format!("Could not parse response envelope: {e}")))?;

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
        let wait_future: Pin<Box<dyn futures::Future<Output = Result<bool, String>> + Send>> =
            Box::pin(async move {
                match child.wait().await {
                    Ok(status) => Ok(status.success()),
                    Err(e) => Err(format!("Could not wait for command: {e}")),
                }
            });
        let wait: ChildWait = wait_future.shared();
        let mut body = ResponseBody::from_reader(ChildPayload {
            inner,
            wait,
            done: false,
        });
        if let Some(content_type) = value.get("content_type").and_then(|v| v.as_str()) {
            body = body.with_content_type(content_type);
        }
        if let Some(content_length) = value.get("content_length").and_then(|v| v.as_u64()) {
            body = body.with_content_length(content_length);
        }
        return Ok(body);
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
            let (_, _, data) = body.into_data();
            match data {
                crate::common::response::ResponseData::Bytes(bytes) => {
                    if let Err(e) = stdout.write_all(&bytes).await {
                        return print_error(&ResponseError::new(format!(
                            "Could not write stdout: {e}"
                        )));
                    }
                }
                crate::common::response::ResponseData::Stream(mut stream) => {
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
    let id = unit_id(plan)?;
    let unit = format!("xm-{id}.service");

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
        use std::os::unix::fs::PermissionsExt;
        let _ =
            tokio::fs::set_permissions(&stdin_dir, std::fs::Permissions::from_mode(0o700)).await;

        let path = stdin_dir.join(&id);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .await
            .map_err(|e| {
                if e.kind() == ErrorKind::AlreadyExists {
                    return unit_conflict(&unit);
                }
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
        let _ = tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).await;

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
                .arg(runner_binary())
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
                .arg(runner_binary())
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
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        if stderr.contains(&unit)
            && (stderr.contains("already loaded")
                || stderr.contains("already exists")
                || stderr.contains("UnitExists"))
        {
            return Err(unit_conflict(&unit));
        }
        return Err(ResponseError::new(format!(
            "Could not start {unit}: {stderr}"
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::plan::post_plan;

    fn plan_with_id(unit_id: Option<&str>) -> Plan {
        let mut schedule = ScheduleArgs::default();
        schedule.unit_id = unit_id.map(str::to_string);
        post_plan(Target::Host, &[], false).with_schedule(&schedule)
    }

    #[test]
    fn generated_unit_id_is_uuid_hex() {
        let id = unit_id(&plan_with_id(None)).unwrap();
        assert_eq!(id.len(), 32);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    #[test]
    fn custom_unit_id_rejects_dots_slashes_and_oversized_values() {
        assert_eq!(
            unit_id(&plan_with_id(Some("my_job-1"))).unwrap(),
            "my_job-1"
        );
        assert_eq!(
            unit_id(&plan_with_id(Some(&"a".repeat(64)))).unwrap().len(),
            64
        );
        for invalid in [
            "",
            "foo.service",
            "foo.bar",
            "foo/bar",
            "../x",
            &"a".repeat(65),
        ] {
            assert!(
                unit_id(&plan_with_id(Some(invalid))).is_err(),
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn response_error_status_override_keeps_wire_format() {
        use actix_web::ResponseError as _;

        let error = ResponseError::new("Unit xm-foo.service already exists.")
            .set_status(StatusCode::CONFLICT);
        assert_eq!(error.status_code(), StatusCode::CONFLICT);
        assert_eq!(error.error_response().status(), StatusCode::CONFLICT);
        assert_eq!(
            serde_json::to_string(&error).unwrap(),
            r#"{"error":"Unit xm-foo.service already exists.","typed_error":null}"#
        );
        assert_eq!(
            ResponseError::new("plain").status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
