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

fn directory(root: &Path) -> Result<std::path::PathBuf> {
    let base = root.join(".springkit");
    let dir = base.join("templates");
    for path in [&base, &dir] {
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
    named(Path::new(""), name)
}

pub(crate) fn named(root: &Path, name: &str) -> Result<Preset> {
    ensure!(
        token(name),
        "Expected a template name or an explicit path such as ./team.json"
    );
    read(&directory(root)?.join(format!("{name}.json")))
}

pub fn run(action: Action) -> Result<()> {
    match action {
        Action::Show { name } => print!("{}", json(&load(&name)?)?),
        Action::List => {
            let names = names(Path::new(""))?;
            if names.is_empty() {
                println!("No templates in .springkit/templates");
            }

            for name in names {
                println!("{name}");
            }
        }
    }
    Ok(())
}

pub(crate) fn names(root: &Path) -> Result<Vec<String>> {
    let dir = directory(root)?;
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
    names.sort();
    Ok(names)
}
