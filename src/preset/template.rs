//! Explicit team defaults. No parent discovery or writes to the user profile.
use super::{Preset, json, read, token};
use anyhow::{Result, ensure};
use clap::Subcommand;
use std::{fs, path::Path};

#[derive(Subcommand)]
pub enum Action {
    /// List template names in .springkit/templates
    List,
    /// Validate and print a named template or explicit JSON file
    Show { name: String },
}

fn directory() -> Result<&'static Path> {
    let dir = Path::new(".springkit/templates");
    for path in [Path::new(".springkit"), dir] {
        match path.symlink_metadata() {
            Ok(meta) => ensure!(
                meta.is_dir(),
                "Expected a regular directory: {}",
                path.display()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(dir)
}

pub fn load(name: &str) -> Result<Preset> {
    let file = Path::new(name);
    if file.extension().is_some_and(|ext| ext == "json") && file.components().count() > 1 {
        return read(file);
    }
    ensure!(
        token(name),
        "Expected a template name or an explicit path such as ./team.json"
    );
    read(&directory()?.join(format!("{name}.json")))
}

pub fn run(action: Action) -> Result<()> {
    match action {
        Action::Show { name } => print!("{}", json(&load(&name)?)?),
        Action::List => {
            let dir = directory()?;
            let mut names = Vec::new();
            if dir.try_exists()? {
                for entry in fs::read_dir(dir)? {
                    let entry = entry?;
                    if entry.file_type()?.is_file()
                        && let Some(name) = entry
                            .file_name()
                            .to_str()
                            .and_then(|f| f.strip_suffix(".json"))
                            .filter(|s| token(s))
                    {
                        names.push(name.to_owned());
                    }
                }
            }
            if names.is_empty() {
                println!("No templates in {}", dir.display());
            }
            names.sort();
            for name in names {
                println!("{name}");
            }
        }
    }
    Ok(())
}
