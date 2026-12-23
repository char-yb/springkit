#![forbid(unsafe_code)]
mod app;
mod cli;
mod domain;
mod initializr;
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
        eprintln!("Invalid command or arguments. Run springkit --help for usage.");
        return Ok(ExitCode::from(2));
    };
    match command {
        Command::Help => println!("{}", cli::GUIDE),
        Command::InitHelp => println!("{}", cli::INIT_HELP),
        Command::Version => println!("springkit {}", env!("CARGO_PKG_VERSION")),
        Command::Init => {
            if let Some(dest) = runtime::run()? {
                println!("Created {}", dest.display());
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
