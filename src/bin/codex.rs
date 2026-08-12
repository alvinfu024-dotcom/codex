use std::env;
use std::process::Command;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut command = Command::new("cargo");
    command
        .arg("run")
        .arg("--manifest-path")
        .arg("codex-rs/Cargo.toml")
        .arg("--bin")
        .arg("codex")
        .arg("--");
    command.args(env::args_os().skip(1));

    match command.status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("failed to launch codex from codex-rs workspace: {error}");
            ExitCode::FAILURE
        }
    }
}
