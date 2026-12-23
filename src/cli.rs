//! Parse the command line before starting any network or terminal work.
use std::ffi::OsString;

pub enum Command {
    Init,
    Help,
    InitHelp,
    Version,
}

impl Command {
    pub fn parse(args: &[OsString]) -> Option<Self> {
        match args {
            [] => Some(Self::Help),
            [arg] => match arg.to_str()? {
                "init" => Some(Self::Init),
                "help" | "--help" | "-h" => Some(Self::Help),
                "--version" | "-V" => Some(Self::Version),
                _ => None,
            },
            [first, second] => match (first.to_str()?, second.to_str()?) {
                ("help", "init") | ("init", "--help" | "-h") => Some(Self::InitHelp),
                _ => None,
            },
            _ => None,
        }
    }
}

pub const GUIDE: &str = "\
SpringKit — Spring development tools

Usage: springkit [command]

Commands:
  init            Create a Spring Boot project interactively
  help [command]  Show this guide or help for a command

Options:
  -h, --help      Show help
  -V, --version   Print the installed version

Get started: springkit init";

pub const INIT_HELP: &str = "\
Usage: springkit init

Create a Spring Boot project using Spring Initializr.
Requires an interactive terminal and internet access.

  P       Choose the parent folder (default: current directory)
  Tab     Switch panes or browse folders in the folder editor
  /       Search dependencies
  Space   Toggle a dependency
  Enter   Edit a field, review dependencies or confirm generation
  Esc     Go back or cancel";
