//! Local Docker only. Stopped containers retain the exact image and launch settings.
use super::{Endpoint, actuator, invoke, validate_image};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, Write},
    net::TcpStream,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .output()
        .context("Cannot start Docker. Check that the Docker CLI is installed")?;
    ensure!(
        out.status.success(),
        "Docker: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?.trim().to_string())
}

pub(super) fn local_host() -> Result<String> {
    let host = if let Ok(host) = env::var("DOCKER_HOST")
        && env::var_os("DOCKER_CONTEXT").is_none()
    {
        host
    } else {
        output(Command::new("docker").args([
            "context",
            "inspect",
            "--format",
            "{{.Endpoints.docker.Host}}",
        ]))?
    };
    ensure!(
        host.starts_with("unix:///"),
        "Only a local Docker Unix socket is supported"
    );
    Ok(host)
}

pub(super) fn docker() -> Result<Command> {
    let mut cmd = Command::new("docker");
    cmd.env_remove("DOCKER_CONTEXT")
        .env("DOCKER_HOST", local_host()?);
    Ok(cmd)
}

fn prompt(label: &str) -> Result<String> {
    print!("{label} ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

pub(super) fn choose() -> Result<()> {
    println!("SpringKit · Local deployment\n  1  Docker image\n  2  Docker Compose");
    match prompt("Choose 1 or 2 (Enter cancels)")?.as_str() {
        "1" => {
            let image = prompt("Local image (example: demo:v1)")?;
            if image.is_empty() {
                return Ok(());
            }
            let port = prompt("Host port [8080]")?;
            let port = if port.is_empty() {
                8080
            } else {
                port.parse::<u16>()
                    .ok()
                    .filter(|p| *p > 0)
                    .context("Expected port 1 to 65535")?
            };
            let profile = prompt("Spring profile [use image settings]")?;
            let profile = (!profile.is_empty()).then_some(profile);
            let health = prompt("Require Actuator health? [y/N]")?.eq_ignore_ascii_case("y");
            deploy(&image, port, 8080, profile.clone(), health, false)?;
            if prompt("Deploy? [y/N]")?.eq_ignore_ascii_case("y") {
                deploy(&image, port, 8080, profile, health, true)?;
            }
        }
        "2" => {
            let file = prompt("Compose file (example: compose.springkit.yaml)")?;
            if file.is_empty() {
                return Ok(());
            }
            compose(PathBuf::from(&file), false)?;
            if prompt("Start this Compose project? [y/N]")?.eq_ignore_ascii_case("y") {
                compose(file.into(), true)?;
            }
        }
        "" => (),
        _ => bail!("Choose 1 or 2"),
    }
    Ok(())
}

pub(super) fn compose(file: PathBuf, apply: bool) -> Result<()> {
    ensure!(file.is_file(), "Choose an existing local Compose file");
    let mut cmd = if apply {
        docker()?
    } else {
        Command::new("docker")
    };
    invoke(
        cmd.args(["compose", "-f"])
            .arg(file)
            .args(["up", "-d", "--wait"]),
        !apply,
    )
}

struct Container {
    id: String,
    previous: String,
    running: bool,
    port: u16,
    health: bool,
    description: String,
}

fn project() -> Result<String> {
    let mut hasher = DefaultHasher::new();
    env::current_dir()?.hash(&mut hasher);
    Ok(format!("springkit.project={:016x}", hasher.finish()))
}

fn containers() -> Result<Vec<Container>> {
    let format = r#"{{.ID}}|{{.State}}|{{.Label "springkit.port"}}|{{.Label "springkit.health"}}|{{.Label "springkit.previous"}}|{{.CreatedAt}}  {{.Image}}  {{.Status}}"#;
    let data = output(docker()?.args([
        "ps",
        "-a",
        "--filter",
        &format!("label={}", project()?),
        "--format",
        format,
    ]))?;
    let mut list = vec![];
    for row in data.lines() {
        let fields: Vec<_> = row.splitn(6, '|').collect();
        ensure!(fields.len() == 6, "Cannot parse Docker container list");
        list.push(Container {
            id: fields[0].into(),
            running: fields[1] == "running",
            port: fields[2].parse()?,
            health: fields[3].parse()?,
            previous: fields[4].into(),
            description: fields[5].into(),
        });
    }
    Ok(list)
}

fn active(list: &[Container]) -> Result<Option<&Container>> {
    let mut running = list.iter().filter(|c| c.running);
    let first = running.next();
    ensure!(
        running.next().is_none(),
        "Multiple SpringKit containers running for this directory. Check docker ps"
    );
    Ok(first)
}

pub(super) fn history() -> Result<()> {
    let list = containers()?;
    if list.is_empty() {
        println!("No retained SpringKit deployments in this directory.");
    }
    for c in list {
        println!(
            "{}  {}  127.0.0.1:{}  {}",
            if c.running { "*" } else { " " },
            c.id,
            c.port,
            c.description
        );
    }
    Ok(())
}

fn ready(id: &str, port: u16, health: bool) -> Result<()> {
    let endpoint = Endpoint {
        port,
        path: "/actuator".into(),
    };
    let client = actuator::client()?;
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        ensure!(
            output(docker()?.args(["inspect", "-f", "{{.State.Running}}", id]))? == "true",
            "Container {id} exited during startup"
        );
        let ok = if health {
            actuator::health(&client, &endpoint).is_ok_and(|h| h["status"] == "UP")
        } else {
            TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300))
                .is_ok()
        };
        if ok {
            return Ok(());
        }
        ensure!(
            Instant::now() < deadline,
            "Container {id} did not become ready on port {port}"
        );
        thread::sleep(Duration::from_millis(500));
    }
}

fn switch(old: Option<&Container>, id: &str, port: u16, health: bool) -> Result<()> {
    if let Some(c) = old {
        output(docker()?.args(["stop", &c.id]))?;
    }
    let result = output(docker()?.args(["start", id])).and_then(|_| ready(id, port, health));
    if let Err(err) = result {
        // Even if the failed candidate disappeared, still try to restore the prior app.
        if let Err(stop) = output(docker()?.args(["stop", id])) {
            eprintln!("Could not stop candidate {id}: {stop}");
        }
        if let Some(c) = old {
            output(docker()?.args(["start", &c.id]))
                .with_context(|| format!("{err}. Cannot restart {}", c.id))?;
            ready(&c.id, c.port, c.health)
                .with_context(|| format!("{err}. Check restored container {}", c.id))?;
            eprintln!("Restored {}", c.id);
        }
        return Err(err);
    }
    println!("Running {id:.12} on 127.0.0.1:{port}");
    Ok(())
}

pub(super) fn deploy(
    image: &str,
    port: u16,
    container_port: u16,
    profile: Option<String>,
    health: bool,
    apply: bool,
) -> Result<()> {
    validate_image(image)?;
    println!(
        "{image}  127.0.0.1:{port} -> {container_port}  readiness: {}",
        if health { "Actuator" } else { "TCP" }
    );
    if let Some(profile) = &profile {
        println!("Profile: {}", profile.escape_debug());
    }
    if !apply {
        println!(
            "Preview only. --apply stops the current SpringKit app in this directory and retains it for rollback."
        );
        return Ok(());
    }
    let list = containers()?;
    let old = active(&list)?;
    let mut cmd = docker()?;
    cmd.args([
        "create",
        "--pull=never",
        "--label",
        &project()?,
        "--label",
        &format!("springkit.port={port}"),
        "--label",
        &format!("springkit.health={health}"),
        "--publish",
        &format!("127.0.0.1:{port}:{container_port}"),
    ]);
    if let Some(c) = old {
        cmd.args(["--label", &format!("springkit.previous={}", c.id)]);
    }
    if let Some(p) = profile {
        cmd.args(["--env", &format!("SPRING_PROFILES_ACTIVE={p}")]);
    }
    let id = output(cmd.arg(image))?;
    if let Err(err) = switch(old, &id, port, health) {
        eprintln!("Startup failed. Inspect with docker logs {id}");
        return Err(err);
    }
    Ok(())
}

pub(super) fn rollback(to: Option<String>, apply: bool) -> Result<()> {
    let list = containers()?;
    let old = active(&list)?;
    let id = to
        .as_deref()
        .or_else(|| old.map(|c| c.previous.as_str()))
        .unwrap_or_default();
    let target = list
        .iter()
        .find(|c| c.id == id && !c.running)
        .context("No matching previous deployment. Use springkit history and --to ID")?;
    println!("Restore {}  {}", target.id, target.description);
    if !apply {
        println!("Preview only. Append --apply to switch containers.");
        return Ok(());
    }
    switch(old, &target.id, target.port, target.health)
}

pub(super) fn logs(
    file: Option<PathBuf>,
    follow: bool,
    level: Option<String>,
    tail: usize,
) -> Result<()> {
    let mut cmd = docker()?;
    let id = if let Some(file) = file {
        ensure!(file.is_file(), "Choose an existing local Compose file");
        cmd.args(["compose", "-f"])
            .arg(file)
            .args(["logs", "--no-color"]);
        None
    } else {
        cmd.arg("logs");
        let list = containers()?;
        Some(
            active(&list)?
                .context("No running SpringKit deployment for this directory")?
                .id
                .clone(),
        )
    };
    cmd.arg("--tail").arg(tail.to_string());
    if follow {
        cmd.arg("--follow");
    }
    cmd.args(id);
    let Some(level) = level else {
        return invoke(&mut cmd, false);
    };
    let (rx, tx) = io::pipe()?;
    let mut child = cmd.stdout(tx.try_clone()?).stderr(tx).spawn()?;
    drop(cmd);
    for line in io::BufReader::new(rx).split(b'\n') {
        let bytes = line?;
        let line = String::from_utf8_lossy(&bytes);
        if line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find(|word| {
                ["TRACE", "DEBUG", "INFO", "WARN", "ERROR"]
                    .iter()
                    .any(|l| word.eq_ignore_ascii_case(l))
            })
            .is_some_and(|word| word.eq_ignore_ascii_case(&level))
        {
            println!("{line}");
        }
    }
    if !child.wait()?.success() {
        bail!("Docker logs failed. Retry without --level for diagnostics");
    }
    Ok(())
}
