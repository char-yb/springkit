//! Explicit local operations. Existing generation and inspection never call these.
mod actuator;
mod build;
mod deploy;
mod doctor;
mod update;

use anyhow::{Context, Result, ensure};
use clap::{Args, CommandFactory, Parser, ValueEnum};
use std::{
    ffi::OsString,
    io::{self, IsTerminal},
    path::PathBuf,
    process::{Command, ExitCode},
};

#[derive(Parser)]
#[command(name = "springkit", disable_help_subcommand = true)]
enum Operation {
    /// Update this installation using Homebrew, Cargo or the verified curl release
    Update {
        /// Show the installation method and path without downloading or updating
        #[arg(long)]
        dry_run: bool,
    },
    /// Manage personal presets and portable JSON files
    #[command(subcommand)]
    Preset(crate::preset::Action),
    /// Browse shared project templates
    #[command(subcommand)]
    Template(crate::preset::template::Action),
    /// Diagnose local tools and loopback ports without running project code
    Doctor(doctor::Options),
    /// Run bootRun or spring-boot:run in this trusted project
    Run {
        #[arg(long)]
        profile: Option<String>,
        #[arg(long, value_parser=port())]
        port: Option<u16>,
        /// Print the command without executing it
        #[arg(long)]
        dry_run: bool,
    },
    /// Build an executable JAR, or use Buildpacks with --image NAME:TAG
    Build {
        #[arg(long)]
        image: Option<String>,
        /// Build the JAR and use this Dockerfile instead of Buildpacks
        #[arg(long, requires = "image")]
        dockerfile: Option<PathBuf>,
        /// Print the command without executing it
        #[arg(long)]
        dry_run: bool,
    },
    /// Preview a new file. Existing files are never replaced
    Generate {
        kind: Template,
        #[arg(long, default_value="21",value_parser=["17","21","25"])]
        java: String,
        /// Confirm the previewed change
        #[arg(long)]
        apply: bool,
    },
    /// Deploy an existing local image or start an explicit local Compose file
    Deploy {
        #[arg(long, required_unless_present = "compose", conflicts_with = "compose")]
        image: Option<String>,
        #[arg(long)]
        compose: Option<PathBuf>,
        /// Host port on 127.0.0.1
        #[arg(long,default_value="8080",value_parser=port(),conflicts_with="compose")]
        port: u16,
        /// Port where the app listens inside its container
        #[arg(long,default_value="8080",value_parser=port(),conflicts_with="compose")]
        container_port: u16,
        #[arg(long, conflicts_with = "compose")]
        profile: Option<String>,
        /// Require /actuator/health to report UP instead of just checking TCP
        #[arg(long, conflicts_with = "compose")]
        health: bool,
        /// Confirm the previewed change
        #[arg(long)]
        apply: bool,
    },
    /// Show local Actuator health and available metrics once
    Status(Endpoint),
    /// Watch local Actuator. Press q or Esc to quit
    Monitor(Endpoint),
    /// Print local app logs or logs for a selected Compose file
    Logs {
        #[arg(long)]
        compose: Option<PathBuf>,
        #[arg(long, short)]
        follow: bool,
        /// Match the first standard level token on each log line
        #[arg(long,ignore_case=true,value_parser=["trace","debug","info","warn","error"])]
        level: Option<String>,
        #[arg(long, default_value = "100")]
        tail: usize,
    },
    /// Show retained local image deployments for this directory
    History,
    /// Restart the previous deployment, or a retained container by ID
    Rollback {
        #[arg(long)]
        to: Option<String>,
        /// Confirm the previewed change
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Clone, ValueEnum)]
enum Template {
    Dockerfile,
    Actions,
}

#[derive(Args)]
struct Endpoint {
    /// Actuator port on 127.0.0.1
    #[arg(long, default_value="8080",value_parser=port())]
    port: u16,
    /// Actuator base path
    #[arg(long, default_value = "/actuator")]
    path: String,
}

fn port() -> clap::builder::RangedI64ValueParser<u16> {
    clap::value_parser!(u16).range(1..)
}

pub fn command() -> clap::Command {
    Operation::command()
}

pub fn dispatch(args: &[OsString]) -> Option<Result<ExitCode>> {
    if matches!(args,[name] if name=="deploy")
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
    {
        return Some(deploy::choose().map(|_| ExitCode::SUCCESS));
    }
    let mut args = args.to_vec();
    if matches!(args.as_slice(),[help,_] if help=="help") {
        args.remove(0);
        args.push("--help".into());
    }
    command().find_subcommand(args.first()?.to_str()?)?;
    let op =
        match Operation::try_parse_from(std::iter::once(OsString::from("springkit")).chain(args)) {
            Ok(op) => op,
            Err(e) => {
                return Some(
                    e.print()
                        .map(|_| ExitCode::from(e.exit_code() as u8))
                        .map_err(Into::into),
                );
            }
        };
    Some(execute(op).map(|_| ExitCode::SUCCESS))
}

fn execute(op: Operation) -> Result<()> {
    match op {
        Operation::Update { dry_run } => update::run(dry_run),
        Operation::Preset(action) => crate::preset::run(action),
        Operation::Template(action) => crate::preset::template::run(action),
        Operation::Doctor(options) => doctor::run(options),
        Operation::Run {
            profile,
            port,
            dry_run,
        } => build::run(profile, port, dry_run),
        Operation::Build {
            image,
            dockerfile,
            dry_run,
        } => build::build(image, dockerfile, dry_run),
        Operation::Generate { kind, java, apply } => build::generate(kind, &java, apply),
        Operation::Deploy {
            image,
            compose,
            port,
            container_port,
            profile,
            health,
            apply,
        } => {
            if let Some(file) = compose {
                deploy::compose(file, apply)
            } else {
                deploy::deploy(
                    &image.context("Missing image")?,
                    port,
                    container_port,
                    profile,
                    health,
                    apply,
                )
            }
        }
        Operation::Status(endpoint) => actuator::show(endpoint, false),
        Operation::Monitor(endpoint) => actuator::show(endpoint, true),
        Operation::Logs {
            compose,
            follow,
            level,
            tail,
        } => deploy::logs(compose, follow, level, tail),
        Operation::History => deploy::history(),
        Operation::Rollback { to, apply } => deploy::rollback(to, apply),
    }
}

fn invoke(command: &mut Command, preview: bool) -> Result<()> {
    if preview {
        println!("Preview: {command:?}");
    } else {
        let status = command
            .status()
            .with_context(|| format!("Cannot start {:?}", command.get_program()))?;
        ensure!(
            status.success(),
            "{:?} exited with {status}",
            command.get_program()
        );
    }
    Ok(())
}

fn validate_image(image: &str) -> Result<()> {
    ensure!(
        image.starts_with(|c: char| c.is_ascii_alphanumeric())
            && image
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/:._-@".contains(&b)),
        "Expected a local Docker image name such as demo:v1"
    );
    Ok(())
}
