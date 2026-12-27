#![forbid(unsafe_code)]
mod app;
mod cli;
mod deps;
mod docker;
mod domain;
mod initializr;
mod ops;
mod preset;
mod project;
mod runtime;
mod security;
mod terminal;
#[cfg(test)]
mod tests;
mod ui;

use cli::Command;
use std::process::ExitCode;

fn main() -> anyhow::Result<ExitCode> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(command) = Command::parse(&args) else {
        if let Some(result) = ops::dispatch(&args) {
            return result;
        }
        eprintln!("Invalid command or arguments. Run springkit --help for usage.");
        if let Some(candidate) = cli::suggestion(&args) {
            eprintln!("Did you mean '{candidate}'?");
        }
        return Ok(ExitCode::from(2));
    };
    match command {
        Command::Help => println!("{}", cli::GUIDE),
        Command::Docker(args) => docker::run(&args)?,
        Command::Deps(action) => deps::run(action)?,
        Command::DepsHelp => println!("{}", cli::DEPS_HELP),
        Command::InitHelp => println!("{}", cli::INIT_HELP),
        Command::Version => println!("springkit {}", env!("CARGO_PKG_VERSION")),
        Command::Init(name) => {
            if let Some(dest) = runtime::run(name.as_deref().map(preset::load).transpose()?)? {
                println!("Created {}", dest.display());
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
