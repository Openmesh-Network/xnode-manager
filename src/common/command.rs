use std::{ffi::OsStr, fmt::Display, io::Error, pin::Pin, process::Stdio};

use serde::{Deserialize, Serialize};
use tokio::{io::AsyncRead, process::Command};

use crate::common::{env::systemd, string::escaped_utf8_from_bytes};

#[derive(Serialize, Deserialize)]
pub struct ResponseCommand {
    pub id: String,
}

#[derive(Serialize, Deserialize)]
pub enum CommandAfterCondition {
    Always,
    Success,
}

#[derive(Serialize, Deserialize)]
pub enum CommandAfter {
    Command {
        id: String,
        condition: Option<CommandAfterCondition>,
    },
    Date {
        /// Epoch time in seconds
        date: u64,
    },
}

#[derive(Serialize, Deserialize)]
pub struct CommandOptions {
    pub after: Option<CommandAfter>,
}

impl AsRef<CommandOptions> for CommandOptions {
    fn as_ref(&self) -> &Self {
        self
    }
}

pub enum SimpleCommandError {
    OutputError { output: Vec<u8> },
    CommandError { e: Error },
}
impl Display for SimpleCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                SimpleCommandError::OutputError { output } => {
                    escaped_utf8_from_bytes(output)
                }
                SimpleCommandError::CommandError { e } => e.to_string(),
            }
        )
    }
}

pub type SimpleCommandResult = Result<Vec<u8>, SimpleCommandError>;
pub async fn execute_command_simple(
    mut command: Command,
    stdin: Option<impl AsRef<[u8]>>,
) -> SimpleCommandResult {
    log::info!("Executing command: {:?}", command);

    if stdin.is_some() {
        command.stdin(Stdio::piped());
    }
    command.stderr(Stdio::piped());
    command.stdout(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|e| SimpleCommandError::CommandError { e })?;

    if let Some(content) = stdin
        && let Some(mut stdin) = child.stdin.take()
    {
        tokio::io::AsyncWriteExt::write_all(&mut stdin, content.as_ref())
            .await
            .map_err(|e| SimpleCommandError::CommandError { e })?;
        drop(stdin);
    }

    match child.wait_with_output().await {
        Ok(output_raw) => {
            if !output_raw.status.success() {
                return Err(SimpleCommandError::OutputError {
                    output: output_raw.stderr,
                });
            }

            Ok(output_raw.stdout)
        }
        Err(e) => Err(SimpleCommandError::CommandError { e }),
    }
}

/// Add `--setenv=KEY=value` arguments for the given environment values.
pub fn add_env<'a>(
    command: &mut Command,
    envs: impl IntoIterator<Item = (&'a str, Option<String>)>,
) {
    for (key, value) in envs {
        if let Some(value) = value {
            command.arg(format!("--setenv={key}={value}"));
        }
    }
}

/// Build `ExecStartPre` commands that wait for dependency units to finish.
pub fn gate_commands(
    after_unit: &[String],
    after_unit_success: &[String],
) -> Vec<String> {
    if after_unit.is_empty() && after_unit_success.is_empty() {
        return Vec::new();
    }

    let systemctl = format!("{}systemctl", systemd());
    let mut commands = Vec::new();

    for id in after_unit {
        let not_found = gate_error(id, "not found.");
        let not_finished = gate_error(id, "has not finished.");
        let script = format!(
            "set -e; u=$1; \
             l=$({systemctl} show -p LoadState --value \"$u\"); \
             if [ \"$l\" = not-found ]; then printf '%s\\n' {}; exit 1; fi; \
             a=$({systemctl} show -p ActiveState --value \"$u\"); \
             s=$({systemctl} show -p SubState --value \"$u\"); \
             if [ \"$a/$s\" != active/exited ] && [ \"$a\" != failed ]; then printf '%s\\n' {}; exit 1; fi",
            quote_arg(&not_found),
            quote_arg(&not_finished)
        );

        commands.push(format!(
            "/bin/sh -c {} gate {}",
            quote_arg(&script),
            quote_arg(id)
        ));
    }

    for id in after_unit_success {
        let not_found = gate_error(id, "not found.");
        let did_not_succeed = gate_error(id, "did not succeed.");
        let script = format!(
            "set -e; u=$1; \
             l=$({systemctl} show -p LoadState --value \"$u\"); \
             if [ \"$l\" = not-found ]; then printf '%s\\n' {}; exit 1; fi; \
             a=$({systemctl} show -p ActiveState --value \"$u\"); \
             s=$({systemctl} show -p SubState --value \"$u\"); \
             r=$({systemctl} show -p Result --value \"$u\"); \
             if [ \"$a/$s\" != active/exited ] || [ \"$r\" != success ]; then printf '%s\\n' {}; exit 1; fi",
            quote_arg(&not_found),
            quote_arg(&did_not_succeed)
        );

        commands.push(format!(
            "/bin/sh -c {} gate {}",
            quote_arg(&script),
            quote_arg(id)
        ));
    }

    commands
}

fn gate_error(id: &str, message: &str) -> String {
    serde_json::json!({
        "error": format!("Dependency {id} {message}"),
        "typed_error": null,
    })
    .to_string()
}

fn quote_arg(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub async fn execute_command_simple_machine(
    command: Command,
    stdin: Option<impl AsRef<[u8]>>,
    machine: Option<impl AsRef<str>>,
) -> SimpleCommandResult {
    let mut base_command = command.into_std();

    let mut command = Command::new(format!("{}systemd-run", systemd()));
    command.args(["--pipe", "--quiet"]);

    if let Some(machine) = &machine {
        command.args(["--machine", machine.as_ref()]);
    }

    for (key, value) in base_command.get_envs() {
        if let Some(value) = value {
            command
                .arg("--setenv")
                .arg([key, value].join(OsStr::new("=")));
        }
    }
    base_command.env_clear();

    let program = base_command.get_program();
    command.arg(program).args(base_command.get_args());

    execute_command_simple(command, stdin).await
}

/// Like [`execute_command_simple`], but streams stdin from an async reader
/// instead of buffering it in memory first.
pub async fn execute_command_simple_stream(
    mut command: Command,
    stdin: Option<Pin<Box<dyn AsyncRead + Unpin>>>,
) -> SimpleCommandResult {
    log::info!("Executing command: {:?}", command);

    if stdin.is_some() {
        command.stdin(Stdio::piped());
    }
    command.stderr(Stdio::piped());
    command.stdout(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|e| SimpleCommandError::CommandError { e })?;

    if let Some(mut reader) = stdin
        && let Some(mut writer) = child.stdin.take()
    {
        tokio::io::copy(&mut reader, &mut writer)
            .await
            .map_err(|e| SimpleCommandError::CommandError { e })?;
    }

    match child.wait_with_output().await {
        Ok(output_raw) => {
            if !output_raw.status.success() {
                return Err(SimpleCommandError::OutputError {
                    output: output_raw.stderr,
                });
            }

            Ok(output_raw.stdout)
        }
        Err(e) => Err(SimpleCommandError::CommandError { e }),
    }
}

/// Like [`execute_command_simple_machine`], but streams stdin from an async
/// reader instead of buffering it in memory first.
pub async fn execute_command_simple_machine_stream(
    command: Command,
    stdin: Option<Pin<Box<dyn AsyncRead + Unpin>>>,
    machine: Option<impl AsRef<str>>,
) -> SimpleCommandResult {
    let mut base_command = command.into_std();

    let mut command = Command::new(format!("{}systemd-run", systemd()));
    command.args(["--pipe", "--quiet"]);

    if let Some(machine) = &machine {
        command.args(["--machine", machine.as_ref()]);
    }

    for (key, value) in base_command.get_envs() {
        if let Some(value) = value {
            command
                .arg("--setenv")
                .arg([key, value].join(OsStr::new("=")));
        }
    }
    base_command.env_clear();

    let program = base_command.get_program();
    command.arg(program).args(base_command.get_args());

    execute_command_simple_stream(command, stdin).await
}
