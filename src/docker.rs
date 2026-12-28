//! Generate a standalone local Compose file. Never invoke Docker or edit the build.
mod picker;

use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    io::{IsTerminal, Write},
    net::TcpListener,
    path::Path,
};
use tempfile::NamedTempFile;

const FILE: &str = "compose.springkit.yaml";
const HELP: &str = "\
Usage: springkit docker [SERVICE[:HOST_PORT] ...] [--apply]

  springkit docker                         Open the optional service picker
  springkit docker postgres redis          Preview only
  springkit docker --template NAME [--apply] Use shared services
  springkit docker --preset NAME [--apply] Use saved services
  springkit docker postgres:15432 redis --apply

Services: postgres (5432), mysql (3306), redis (6379), mongo (27017)
Select any combination. Ports bind to 127.0.0.1. Development use only.
Creates compose.springkit.yaml only on confirmation. Never starts Docker.";

#[derive(Clone, Copy)]
struct Service {
    name: &'static str,
    image: &'static str,
    port: u16,
    data: &'static str,
    environment: &'static str,
    check: &'static str,
}

const SERVICES: [Service; 4] = [
    Service {
        name: "postgres",
        image: "postgres:17",
        port: 5432,
        data: "/var/lib/postgresql/data",
        environment: r#"    environment:
      POSTGRES_DB: app
      POSTGRES_USER: app
      POSTGRES_PASSWORD: "${SPRINGKIT_POSTGRES_PASSWORD:-localdev}"
"#,
        check: "pg_isready -h 127.0.0.1 -U app -d app",
    },
    Service {
        name: "mysql",
        image: "mysql:8.4",
        port: 3306,
        data: "/var/lib/mysql",
        environment: r#"    environment:
      MYSQL_DATABASE: app
      MYSQL_USER: app
      MYSQL_PASSWORD: "${SPRINGKIT_MYSQL_PASSWORD:-localdev}"
      MYSQL_RANDOM_ROOT_PASSWORD: "yes"
"#,
        check: "mysqladmin ping -h 127.0.0.1 --silent",
    },
    Service {
        name: "redis",
        image: "redis:8-alpine",
        port: 6379,
        data: "/data",
        environment: "",
        check: "redis-cli ping | grep -q PONG",
    },
    Service {
        name: "mongo",
        image: "mongo:7.0",
        port: 27017,
        data: "/data/db",
        environment: r#"    environment:
      MONGO_INITDB_ROOT_USERNAME: app
      MONGO_INITDB_ROOT_PASSWORD: "${SPRINGKIT_MONGO_PASSWORD:-localdev}"
"#,
        check: "mongosh --quiet --eval 'db.adminCommand({ping:1})'",
    },
];

type Selection = [Option<u16>; SERVICES.len()];

fn parse_port(value: &str) -> Result<u16> {
    value
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0 && !value.starts_with('+'))
        .context("Choose a host port from 1 to 65535")
}

fn parse(args: &[impl AsRef<std::ffi::OsStr>]) -> Result<Selection> {
    let mut selected = [None; SERVICES.len()];
    for arg in args {
        let spec = arg
            .as_ref()
            .to_str()
            .context("Expected SERVICE[:HOST_PORT]")?;
        let (name, port) = match spec.split_once(':') {
            Some((name, value)) => (name, Some(parse_port(value)?)),
            None => (spec, None),
        };
        let index = SERVICES
            .iter()
            .position(|s| s.name == name)
            .with_context(|| {
                let suggestion = if name.starts_with('-') {
                    crate::cli::closest(name, ["--apply", "--preset", "--template", "--help", "-h"])
                } else {
                    crate::cli::closest(name, SERVICES.iter().map(|s| s.name))
                };
                match suggestion {
                    Some(hint) => format!(
                        "Unknown service or option. Did you mean '{hint}{}'?",
                        &spec[name.len()..]
                    ),
                    None => "Unknown service or option. Run springkit docker --help".to_owned(),
                }
            })?;
        ensure!(selected[index].is_none(), "Duplicate service: {name}");
        let host = port.unwrap_or(SERVICES[index].port);
        ensure!(
            !selected.contains(&Some(host)),
            "Port {host} selected twice"
        );
        selected[index] = Some(host);
    }
    Ok(selected)
}

pub fn preset_ports(services: &[String]) -> Result<Vec<u16>> {
    Ok(parse(services)?.into_iter().flatten().collect())
}

fn compose(selected: &Selection) -> Result<String> {
    ensure!(
        selected.iter().any(Option::is_some),
        "Select at least one service"
    );
    let dir = std::env::current_dir()?;
    let project: String = dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    let project = if project.is_empty() {
        "local"
    } else {
        &project
    };
    let mut yaml = format!("# Local development only\nname: springkit-{project}\nservices:\n");
    let mut volumes = String::from("volumes:\n");
    for (i, service) in SERVICES.iter().enumerate() {
        let Some(host) = selected[i] else { continue };
        ensure!(
            !selected[..i].contains(&Some(host)),
            "Port {host} selected twice"
        );
        let Service {
            name,
            image,
            port,
            data,
            environment,
            check,
        } = service;
        yaml.push_str(&format!(
            r#"  {name}:
    image: {image}
{environment}    ports:
      - "127.0.0.1:{host}:{port}"
    volumes:
      - {name}-data:{data}
    healthcheck:
      test: ["CMD-SHELL", "{check}"]
      interval: 5s
      timeout: 4s
      retries: 20
"#
        ));
        volumes.push_str(&format!("  {name}-data:\n"));
    }
    yaml.push_str(&volumes);
    Ok(yaml)
}

fn save(selected: &Selection, yaml: &str) -> Result<()> {
    for port in selected.iter().flatten() {
        TcpListener::bind(("127.0.0.1", *port))
            .with_context(|| format!("Port {port} unavailable. Try another port"))?;
    }
    let mut temp = NamedTempFile::new_in(".")?;
    temp.write_all(yaml.as_bytes())?;
    temp.persist_noclobber(FILE)
        .context("Cannot create compose.springkit.yaml")?;
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    if matches!(args,[flag] if flag == "-h" || flag == "--help")
        || (args.is_empty() && !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()))
    {
        println!("{HELP}");
        return Ok(());
    }
    let existing = [
        "compose.yaml",
        "compose.yml",
        "docker-compose.yaml",
        "docker-compose.yml",
    ]
    .into_iter()
    .find(|name| Path::new(name).symlink_metadata().is_ok());
    let apply = args.last().is_some_and(|arg| arg == "--apply");
    if args.is_empty() || apply {
        ensure!(
            Path::new(FILE).symlink_metadata().is_err(),
            "{FILE} already exists. Edit it directly or move it before regenerating."
        );
    }
    if args.is_empty() {
        if !picker::run(existing)? {
            return Ok(());
        }
    } else {
        if let Some(name) = existing {
            eprintln!("Found {name}. Keeping {FILE} separate. Check for overlapping services.");
        }
        let specs = &args[..args.len() - usize::from(apply)];
        let selected = match specs {
            [flag, _, extra, ..] if flag == "--preset" || flag == "--template" => {
                if let Some(hint) = extra
                    .to_str()
                    .and_then(|arg| crate::cli::closest(arg, ["--apply"]))
                {
                    anyhow::bail!("Unexpected argument after preset. Did you mean '{hint}'?");
                }
                anyhow::bail!("Unexpected argument after preset. Run springkit docker --help");
            }
            [flag, name] if flag == "--preset" || flag == "--template" => {
                let name = name.to_str().context("Invalid preset or template name")?;
                let preset = if flag == "--template" {
                    crate::preset::template::load(name)?
                } else {
                    crate::preset::load(name)?
                };
                ensure!(
                    !preset.docker.is_empty(),
                    "No Docker services in this preset"
                );
                parse(&preset.docker)?
            }
            _ => parse(specs)?,
        };
        let yaml = compose(&selected)?;
        print!("{yaml}");
        if !apply {
            eprintln!("Preview only. Append --apply to create {FILE}.");
            return Ok(());
        }
        save(&selected, &yaml)?;
    }
    println!(
        "Created {FILE}. No containers started.\n  docker compose -f {FILE} up -d --wait\n  docker compose -f {FILE} down"
    );
    Ok(())
}
