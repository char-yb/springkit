//! Parse the command line before starting any network or terminal work.
use crate::deps::{Action, Edit};
use std::ffi::OsString;

pub enum Command {
    Init(Vec<OsString>),
    Docker(Vec<OsString>),
    Deps(Action),
    DepsHelp,
    Help,
    InitHelp,
    Version,
}

impl Command {
    pub fn parse(args: &[OsString]) -> Option<Self> {
        match args {
            [] => Some(Self::Help),
            [cmd, rest @ ..] if cmd == "docker" => Some(Self::Docker(rest.to_vec())),
            [arg] => match arg.to_str()? {
                "inspect" => Some(Self::Deps(Action::Inspect)),
                "deps" => Some(Self::DepsHelp),
                "init" => Some(Self::Init(args.to_vec())),
                "help" | "--help" | "-h" => Some(Self::Help),
                "--version" | "-V" => Some(Self::Version),
                _ => None,
            },
            [cmd, flag] if cmd == "init" && (flag == "--help" || flag == "-h") => {
                Some(Self::InitHelp)
            }
            [cmd, first, ..] if cmd == "init" && first.to_str()?.starts_with('-') => {
                Some(Self::Init(args.to_vec()))
            }
            [first, second] => match (first.to_str()?, second.to_str()?) {
                ("help", "docker") => Some(Self::Docker(vec!["--help".into()])),
                ("deps", "updates") => Some(Self::Deps(Action::Updates)),
                ("deps", "check") => Some(Self::Deps(Action::Check(None))),
                ("help", "deps") | ("deps", "--help" | "-h") => Some(Self::DepsHelp),
                ("help", "init") => Some(Self::InitHelp),
                _ => None,
            },
            [cmd, action, value] if cmd == "deps" && (action == "search" || action == "check") => {
                let value = value.to_str()?.trim();
                if value.is_empty() || value.starts_with('-') {
                    return None;
                }
                Some(Self::Deps(if action == "search" {
                    Action::Search(value.into())
                } else {
                    Action::Check(Some(value.into()))
                }))
            }
            [cmd, action, coordinate, rest @ ..]
                if cmd == "deps"
                    && (rest.is_empty() || matches!(rest, [flag] if flag == "--apply")) =>
            {
                Some(Self::Deps(Action::Edit(Edit {
                    add: match action.to_str()? {
                        "add" => true,
                        "remove" => false,
                        _ => return None,
                    },
                    coordinate: coordinate.to_str()?.into(),
                    apply: !rest.is_empty(),
                })))
            }
            _ => None,
        }
    }
}

pub fn closest<'a>(input: &str, choices: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mut best = None;
    let mut limit = if input.len() <= 4 { 1 } else { 2 };
    for choice in choices {
        if input.len().abs_diff(choice.len()) > limit {
            continue;
        }
        let distance = strsim::osa_distance(input, choice);
        if distance == 0 {
            return None;
        }
        if distance <= limit {
            best = Some(choice);
            limit = distance - 1;
        }
    }
    best
}

pub fn suggestion(args: &[OsString]) -> Option<String> {
    let token = |i: usize| args.get(i)?.to_str();
    let first = token(0)?;
    let choice = match first {
        "init" => closest(token(1)?, ["--preset", "--help", "-h"]),
        "deps" => match token(1)? {
            "add" | "remove" => closest(token(3)?, ["--apply"]),
            action => closest(
                action,
                [
                    "search", "check", "updates", "add", "remove", "--help", "-h",
                ],
            ),
        },
        flag if flag.starts_with('-') => closest(flag, ["--version", "--help", "-V", "-h"]),
        _ => {
            let name = if first == "help" { token(1)? } else { first };
            let ops = crate::ops::command();
            let names = ["init", "inspect", "deps", "docker", "help"]
                .into_iter()
                .chain(ops.get_subcommands().map(clap::Command::get_name));
            return closest(name, names).map(str::to_owned);
        }
    };
    choice.map(str::to_owned)
}

pub const GUIDE: &str = "\
SpringKit — Spring development tools

Usage: springkit [command]

Commands:
  init            Create a Spring Boot project interactively
  template        List and preview team templates
  preset          Save, edit and share optional project defaults
  update          Update this installation using its original method
  doctor          Check local tools and ports without running a build
  inspect         List direct dependencies in the current directory
  deps            Search, check or edit project dependencies
  docker          Choose local services and preview a Docker Compose file
  run             Run a local Spring Boot application
  build           Build a JAR or container image
  generate        Preview a Dockerfile or manual GitHub Actions workflow
  deploy          Preview or apply a local Docker or Compose deployment
  status          Read local Spring Boot Actuator health and metrics
  monitor         Watch local Actuator metrics in the terminal
  logs            Read or follow local container logs
  history         List retained local application containers
  rollback        Preview or restore a previous local container
  help [command]  Show this guide or help for a command

Options:
  -h, --help      Show help
  -V, --version   Print the installed version

Get started: springkit init
Update later: springkit update";

pub const INIT_HELP: &str = "\
Usage: springkit init [--preset NAME] [OPTIONS]

  --template NAME      Shared name in .springkit/templates or path like ./team.json
  --from DIR           Reuse settings from a local Maven or Gradle project
  --name NAME          Project name and default artifact ID
  --artifact ID        Override the artifact ID
  --build TYPE         maven, gradle or gradle-kotlin
  --language LANG      java, kotlin or groovy
  --java LTS           Java version
  --boot VERSION       Exact Spring Boot version
  --group ID           Group ID
  --package NAME       Package name
  --dependencies IDS   Comma-separated Initializr IDs replacing preset selections
  --parent DIR         Existing destination folder
  --dry-run            Validate and print settings without downloading a ZIP
  --no-interactive     Generate without opening the TUI
  --accept-warnings    Allow saving after the report with --no-interactive

Load editable defaults saved with springkit preset save NAME.

Create a Spring Boot project using Spring Initializr.
Requires internet access. Interactive mode requires a terminal.

  ↑ ↓     Move through rows or scroll
  ← →     Move between panes, navigate choices or move the text cursor
  Click   Open fields, toggle dependencies or use footer actions
  Wheel   Move through the pane under the pointer
  Ctrl+R  Apply the current edit and open Review from either pane
  G       Generate from Review (Enter also works)
  I       Browse local projects and preview settings
  T       Browse team templates in .springkit/templates
  S       Save reusable settings from Review
  P       Choose the parent folder (default: current directory)
  Tab     Switch panes or browse folders in the folder editor
  /       Search dependencies
  Space   Toggle a dependency
  Enter   Edit a field, review dependencies or confirm generation
  Esc     Go back or cancel";

pub const DEPS_HELP: &str = "\
Run in a directory with one pom.xml, build.gradle or build.gradle.kts.

  springkit deps search <query>                Search by ID, name, category or coordinate
  springkit deps updates                       Check Boot and explicit versions on Maven Central
  springkit deps check                         Review direct declarations
  springkit deps check <id>                    Check an Initializr ID for this Boot version
  springkit deps add <id|group:artifact> [--apply]
  springkit deps remove <group:artifact> [--apply]

Search, check and add by ID query Initializr for the exact Spring Boot version.
ID edits support simple compile-scope Boot starters only. Coordinates work
offline and require an already managed version. Preview first, then use --apply.
No related plugins, BOMs, tests or configuration files are changed.";
