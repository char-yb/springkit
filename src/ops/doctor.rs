//! Local diagnostics. Never run a project wrapper or contact a remote Docker host.
use anyhow::Result;
use clap::Args;
use std::{
    collections::BTreeSet,
    env,
    io::{Read, Seek, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Args)]
pub(super) struct Options {
    /// Check a loopback host port (repeatable). Defaults to 8080
    #[arg(long,value_parser=super::port())]
    port: Vec<u16>,
    /// Also check the Docker host ports saved in this preset
    #[arg(long)]
    preset: Option<String>,
    /// Send PING to a local Redis port and expect PONG
    #[arg(long,value_parser=super::port())]
    redis: Option<u16>,
    /// Return a nonzero exit status on warnings
    #[arg(long)]
    strict: bool,
}

type Check = std::result::Result<String, &'static str>;

fn probe(dir: &Path, cmd: &mut Command, timeout: Duration) -> Check {
    // A child can leave a pipe open in a descendant. Read a bounded sample from
    // a private file after exit so a probe never waits for that descendant.
    let mut output = tempfile::tempfile_in(dir).map_err(|_| "cannot capture output")?;
    let stdout = output.try_clone().map_err(|_| "cannot capture output")?;
    let stderr = output.try_clone().map_err(|_| "cannot capture output")?;
    let mut child = cmd
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "not found"
            } else {
                "cannot start"
            }
        })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err("check failed"),
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timed out");
            }
        }
    }
    let mut data = Vec::new();
    output
        .rewind()
        .and_then(|_| output.take(8192).read_to_end(&mut data))
        .map_err(|_| "cannot read output")?;
    Ok(String::from_utf8_lossy(&data).trim().to_owned())
}

fn version(output: String) -> Check {
    let line = output
        .lines()
        .map(str::trim)
        .find(|s| !s.contains("Picked up ") && s.chars().any(|c| c.is_ascii_digit()))
        .ok_or("no version reported")?;
    Ok(line.chars().filter(|c| !c.is_control()).take(120).collect())
}

fn docker(dir: &Path) -> Check {
    let host = if let Ok(host) = env::var("DOCKER_HOST")
        && env::var_os("DOCKER_CONTEXT").is_none()
    {
        host
    } else {
        probe(
            dir,
            Command::new("docker").args([
                "context",
                "inspect",
                "--format",
                "{{.Endpoints.docker.Host}}",
            ]),
            Duration::from_secs(3),
        )?
    };
    if !host.starts_with("unix:///") || host.chars().any(char::is_control) {
        return Err("local Docker socket required");
    }
    probe(
        dir,
        Command::new("docker")
            .env_remove("DOCKER_CONTEXT")
            .env("DOCKER_HOST", host)
            .args(["version", "--format", "{{.Server.Version}}"]),
        Duration::from_secs(3),
    )
    .and_then(version)
}

fn redis(port: u16) -> Check {
    let limit = Duration::from_millis(500);
    let mut stream = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), limit)
        .map_err(|_| "connection failed")?;
    let mut response = [0; 7];
    stream
        .set_read_timeout(Some(limit))
        .and_then(|_| stream.set_write_timeout(Some(limit)))
        .and_then(|_| stream.write_all(b"PING\r\n"))
        .and_then(|_| stream.read_exact(&mut response))
        .map_err(|_| "no response")?;
    if &response == b"+PONG\r\n" {
        Ok("PONG".into())
    } else {
        Err("expected PONG")
    }
}

fn available(port: u16) -> Check {
    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Ok("available".into()),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Err("already in use"),
        Err(_) => Err("cannot bind"),
    }
}

pub(super) fn run(options: Options) -> Result<()> {
    let mut ports: BTreeSet<_> = options.port.into_iter().collect();
    if ports.is_empty() {
        ports.insert(8080);
    }
    let mut conflicts = BTreeSet::new();
    if let Some(name) = options.preset {
        for port in crate::docker::preset_ports(&crate::preset::load(&name)?.docker)? {
            if !ports.insert(port) {
                conflicts.insert(port);
            }
        }
    }
    let dir = tempfile::tempdir()?;
    let mut warnings = 0;
    let mut passed = 0;
    let mut report = |name: &str, result: Check, tip: &str| match result {
        Ok(detail) => {
            passed += 1;
            println!("[v] {name:<15} {detail}");
        }
        Err(reason) => {
            warnings += 1;
            println!("[!] {name:<15} {reason} · {tip}");
        }
    };
    println!("SpringKit · Local environment");
    thread::scope(|scope| {
        let tools = [
            ("Java", "java", "-version", "Check JAVA_HOME and PATH"),
            (
                "JDK compiler",
                "javac",
                "-version",
                "Install a JDK and check PATH",
            ),
            (
                "Gradle",
                "gradle",
                "--version",
                "Use ./gradlew or install Gradle if needed",
            ),
            (
                "Maven",
                "mvn",
                "--version",
                "Use ./mvnw or install Maven if needed",
            ),
            ("Git", "git", "--version", "Install Git or check PATH"),
        ];
        let checks = tools.map(|(label, tool, flag, tip)| {
            let path = dir.path();
            (
                label,
                scope.spawn(move || {
                    probe(path, Command::new(tool).arg(flag), Duration::from_secs(4))
                        .and_then(version)
                }),
                tip,
            )
        });
        let engine = scope.spawn(|| docker(dir.path()));
        for (label, job, tip) in checks {
            report(label, job.join().unwrap(), tip);
        }
        report(
            "Docker engine",
            engine.join().unwrap(),
            "Check the Docker CLI and local daemon if needed",
        );
    });
    for port in ports {
        report(
            &format!("Port {port}"),
            if conflicts.contains(&port) {
                Err("requested by both the app and Docker")
            } else {
                available(port)
            },
            "Choose another host port",
        );
    }
    if let Some(port) = options.redis {
        report(
            &format!("Redis {port}"),
            redis(port),
            "Check the local port, Redis and authentication",
        );
    }
    println!("\n{passed} passed · {warnings} warnings");
    anyhow::ensure!(!options.strict || warnings == 0, "Doctor found warnings");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_and_noisy_tools_are_bounded() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            probe(
                d.path(),
                Command::new("sleep").arg("5"),
                Duration::from_millis(40)
            ),
            Err("timed out")
        );
        let data = probe(
            d.path(),
            Command::new("head").args(["-c", "65536", "/dev/zero"]),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(data.len(), 8192);
    }
}
