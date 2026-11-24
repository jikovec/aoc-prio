use super::{Result, cargo, process};
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const TOOLS: [&str; 6] = [
    "perf",
    "perf-record",
    "callgrind",
    "massif",
    "heaptrack",
    "time",
];

pub(super) fn run(root: &Path, bin: &str, tool: &str, arguments: &[OsString]) -> Result<u8> {
    if !cfg!(target_os = "linux") && tool != "time" {
        return Err(
            format!("{tool} profiling requires Linux; try GNU time where available").into(),
        );
    }
    let executable = match tool {
        "perf-record" => "perf",
        "callgrind" | "massif" => "valgrind",
        _ => tool,
    };
    let version = Command::new(executable).arg("--version").output().map_err(|error| {
        format!("{executable} unavailable ({error}); use the optional Nix profiling shell or install the tool separately")
    })?;
    if !version.status.success() {
        return Err(
            format!("{executable} --version failed; GNU time is required for --tool time").into(),
        );
    }
    let parent = root.join("profiles");
    if fs::symlink_metadata(&parent).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err("profiles/ must be a real directory inside the repository".into());
    }
    fs::create_dir_all(&parent)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = parent.join(format!("{bin}-{tool}-{stamp}-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let target = parent.join(".build");
    let rustc = super::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let compiler = Command::new(rustc).arg("-vV").output()?;
    if !compiler.status.success() {
        return Err("rustc -vV failed".into());
    }
    let compiler = String::from_utf8(compiler.stdout)?;
    let host = compiler
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .ok_or("rustc -vV did not report its host target")?;
    let profile = "profiling";
    let code = process(
        cargo()
            .current_dir(root)
            .args([
                "build",
                "--locked",
                "--offline",
                "--profile",
                profile,
                "--bin",
                bin,
                "--target",
                host,
                "--target-dir",
            ])
            .arg(&target),
    )?;
    if code != 0 {
        return Ok(code);
    }
    let binary = target
        .join(host)
        .join(profile)
        .join(format!("{bin}{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(executable);
    command.current_dir(root).stdout(Stdio::null());
    match tool {
        "perf" => {
            command
                .args(["stat", "--json-output", "-o"])
                .arg(dir.join("perf-stat.json"))
                .arg("--");
        }
        "perf-record" => {
            command
                .args(["record", "--call-graph", "dwarf", "-o"])
                .arg(dir.join("perf.data"))
                .arg("--");
        }
        "callgrind" => {
            command.arg("--tool=callgrind").arg(prefixed(
                "--callgrind-out-file=",
                &dir.join("callgrind.out"),
            ));
        }
        "massif" => {
            command
                .arg("--tool=massif")
                .arg(prefixed("--massif-out-file=", &dir.join("massif.out")));
        }
        "heaptrack" => {
            command
                .args(["--record-only", "-o"])
                .arg(dir.join("heaptrack"));
        }
        "time" => {
            command
                .args(["-v", "-o"])
                .arg(dir.join("time.txt"))
                .arg("--");
        }
        _ => return Err(format!("unknown profiling tool {tool:?}").into()),
    }
    let status = process(command.arg(binary).args(arguments))?;
    if status != 0 {
        eprintln!(
            "{tool} exited with status {status}; check the tool diagnostic, selected implementation and host capabilities"
        );
    }
    eprintln!("Local profiling directory {}", dir.display());
    Ok(status)
}

fn prefixed(prefix: &str, path: &Path) -> OsString {
    let mut argument = OsString::from(prefix);
    argument.push(path);
    argument
}
