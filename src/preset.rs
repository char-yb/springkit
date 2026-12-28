//! Portable, opt-in project defaults. Never store destinations or credentials.
mod editor;
pub mod template;
use crate::domain::{Draft, Setting};
use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Subcommand)]
pub enum Action {
    /// List saved names
    List,
    /// Print the saved JSON
    Show { name: String },
    /// Create a preset. Omit settings to open the editor
    Save(Change),
    /// Update selected settings. Omit settings to open the editor
    Edit(Change),
    /// Preview a shared JSON file, or save it under a new name with --apply
    Import {
        name: String,
        file: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Preview JSON, or write a new file with --apply
    Export {
        name: String,
        file: PathBuf,
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Args)]
pub struct Change {
    name: String,
    #[command(flatten)]
    settings: Preset,
    /// Write the previewed settings
    #[arg(long)]
    apply: bool,
}

#[derive(Args, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Preset {
    /// maven, gradle or gradle-kotlin
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) build: Option<String>,
    /// java, kotlin or groovy
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
    /// Java LTS version
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) java: Option<String>,
    /// Exact Initializr Spring Boot version
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) boot: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) package: Option<String>,
    /// Comma-separated Initializr IDs
    #[arg(long, value_delimiter = ',')]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<String>,
    /// Comma-separated services such as postgres:15432,redis
    #[arg(long, value_delimiter = ',')]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub docker: Vec<String>,
}

fn token(s: &str) -> bool {
    s.len() <= 200
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Preset {
    pub fn overlay(self, settings: Self) -> Self {
        Self {
            build: settings.build.or(self.build),
            language: settings.language.or(self.language),
            java: settings.java.or(self.java),
            boot: settings.boot.or(self.boot),
            group: settings.group.or(self.group),
            package: settings.package.or(self.package),
            dependencies: if settings.dependencies.is_empty() {
                self.dependencies
            } else {
                settings.dependencies
            },
            docker: if settings.docker.is_empty() {
                self.docker
            } else {
                settings.docker
            },
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self != &Self::default(),
            "Choose at least one preset setting"
        );
        if let Some(build) = &self.build {
            ensure!(
                matches!(build.as_str(), "maven" | "gradle" | "gradle-kotlin"),
                "Use maven, gradle or gradle-kotlin"
            );
        }
        if let Some(lang) = &self.language {
            ensure!(
                matches!(lang.as_str(), "java" | "kotlin" | "groovy"),
                "Use java, kotlin or groovy"
            );
        }
        if let Some(java) = &self.java {
            ensure!(
                crate::security::java_status(java) == "LTS",
                "Choose a Java LTS version"
            );
        }
        for value in [&self.boot, &self.group].into_iter().flatten() {
            ensure!(token(value), "Invalid Boot version or group");
        }
        if let Some(package) = &self.package {
            ensure!(
                package.split('.').all(|p| crate::domain::identifier(
                    p,
                    self.language.as_deref().unwrap_or("java")
                )),
                "Invalid package name"
            );
        }
        let mut ids = std::collections::BTreeSet::new();
        for id in &self.dependencies {
            ensure!(
                token(id) && ids.insert(id),
                "Invalid or repeated dependency ID"
            );
        }
        crate::docker::preset_ports(&self.docker)?;
        Ok(())
    }

    pub fn populate(&self, draft: &mut Draft) -> Result<()> {
        use Setting::*;
        let build = self.build.as_deref().map(|b| match b {
            "maven" => "maven-project",
            "gradle" => "gradle-project",
            _ => "gradle-project-kotlin",
        });
        for (key, value) in [
            (Build, build),
            (Language, self.language.as_deref()),
            (JavaVersion, self.java.as_deref()),
            (BootVersion, self.boot.as_deref()),
            (GroupId, self.group.as_deref()),
            (PackageName, self.package.as_deref()),
        ] {
            let Some(value) = value else { continue };
            let field = draft
                .fields
                .iter()
                .find(|f| f.key == key)
                .context("Missing Initializr field")?;
            ensure!(
                field.choices.is_empty() && matches!(key, GroupId | PackageName)
                    || field.choices.iter().any(|item| item.id == value),
                "{} {} is unavailable. Edit the preset with springkit preset edit",
                field.label,
                value
            );
            draft.set(key, value);
        }
        for id in &self.dependencies {
            ensure!(
                draft.catalog.iter().any(|(_, item)| &item.id == id),
                "Unknown dependency {id}. Edit the preset with springkit preset edit"
            );
            draft.selected.insert(id.clone());
        }
        Ok(())
    }
}

fn directory() -> Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|h| h.join(".config")))
        .context("No user configuration directory")?;
    Ok(base.join("springkit/presets"))
}

fn path(name: &str) -> Result<PathBuf> {
    ensure!(
        token(name),
        "Use a preset name starting with a letter or digit, followed by letters, digits, dots, underscores or hyphens"
    );
    Ok(directory()?.join(format!("{name}.json")))
}

fn read(file: &Path) -> Result<Preset> {
    let meta =
        fs::symlink_metadata(file).with_context(|| format!("Cannot read {}", file.display()))?;
    ensure!(
        meta.is_file() && meta.len() <= 65536,
        "Expected a regular JSON file up to 64 KiB"
    );
    let settings: Preset =
        serde_json::from_slice(&fs::read(file)?).context("Invalid preset JSON")?;
    settings.validate()?;
    Ok(settings)
}

pub fn load(name: &str) -> Result<Preset> {
    read(&path(name)?)
}

fn json(settings: &Preset) -> Result<String> {
    settings.validate()?;
    let text = serde_json::to_string_pretty(settings)? + "\n";
    ensure!(text.len() <= 65536, "Preset exceeds 64 KiB");
    Ok(text)
}

#[derive(Clone, Copy, PartialEq)]
enum Destination {
    New,
    Edit,
    Export,
}

fn save(file: &Path, settings: &Preset, apply: bool, destination: Destination) -> Result<()> {
    if apply {
        write(file, settings, destination)?;
        println!("Saved {}", file.display());
    } else {
        ensure!(
            destination == Destination::Edit || !file.try_exists()?,
            "{} already exists",
            file.display()
        );
        print!("{}", json(settings)?);
        eprintln!("Preview only. Append --apply to write {}", file.display());
    }
    Ok(())
}

fn write(file: &Path, settings: &Preset, destination: Destination) -> Result<()> {
    let text = json(settings)?;
    let dir = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if destination != Destination::Export {
        fs::create_dir_all(dir)?;
    }
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(text.as_bytes())?;
    if destination == Destination::Edit {
        temp.persist(file)?;
    } else {
        temp.persist_noclobber(file)?;
    }

    Ok(())
}

pub fn capture(
    screen: &mut crate::terminal::Screen,
    draft: &Draft,
    docker: Vec<String>,
) -> Result<Option<String>> {
    use Setting::*;
    let value = |key| Some(draft.get(key).to_owned()).filter(|s| !s.is_empty());
    let settings = Preset {
        build: match draft.get(Build) {
            "maven-project" => Some("maven".into()),
            "gradle-project" => Some("gradle".into()),
            "gradle-project-kotlin" => Some("gradle-kotlin".into()),
            _ => None,
        },
        language: value(Language),
        java: value(JavaVersion),
        boot: value(BootVersion),
        group: value(GroupId),
        package: draft
            .fields
            .iter()
            .find(|f| f.key == PackageName && f.manual)
            .and_then(|_| value(PackageName)),
        dependencies: draft.selected.iter().cloned().collect(),
        docker,
    };
    editor::run(screen, None, settings, Destination::New)
}

pub fn run(action: Action) -> Result<()> {
    match action {
        Action::List => {
            let dir = directory()?;
            let mut names = Vec::new();
            if dir.try_exists()? {
                for entry in fs::read_dir(dir)? {
                    let entry = entry?;
                    let p = entry.path();
                    if entry.file_type()?.is_file()
                        && p.extension().is_some_and(|e| e == "json")
                        && let Some(name) =
                            p.file_stem().and_then(|s| s.to_str()).filter(|s| token(s))
                    {
                        names.push(name.to_string());
                    }
                }
            }
            names.sort();
            if names.is_empty() {
                println!("No presets. Try springkit preset save NAME");
            }
            for name in names {
                println!("{name}");
            }
            Ok(())
        }
        Action::Show { name } => {
            print!("{}", json(&load(&name)?)?);
            Ok(())
        }
        Action::Import { name, file, apply } => {
            save(&path(&name)?, &read(&file)?, apply, Destination::New)
        }
        Action::Export { name, file, apply } => {
            save(&file, &load(&name)?, apply, Destination::Export)
        }
        Action::Save(change) => change_settings(change, Destination::New),
        Action::Edit(change) => change_settings(change, Destination::Edit),
    }
}

fn change_settings(change: Change, destination: Destination) -> Result<()> {
    let Change {
        name,
        settings,
        apply,
    } = change;
    let file = path(&name)?;
    let mut base = if destination == Destination::Edit {
        load(&name)?
    } else {
        ensure!(
            !file.try_exists()?,
            "Preset already exists. Use springkit preset edit {name}"
        );
        Preset::default()
    };
    if settings == Preset::default() {
        ensure!(
            !apply && io::stdin().is_terminal() && io::stdout().is_terminal(),
            "Pass preset settings or use an interactive terminal. See springkit preset save --help"
        );
        let saved = {
            let (_guard, mut screen) = crate::terminal::Session::enter()?;
            editor::run(&mut screen, Some(&name), base, destination)?
        };
        if let Some(message) = saved {
            println!("{message}");
        }
        return Ok(());
    }
    base = base.overlay(settings);
    save(&file, &base, apply, destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Effect, Key, Mode};

    fn sample() -> Draft {
        crate::initializr::parse(include_bytes!("../tests/fixtures/0.json")).unwrap()
    }

    #[test]
    fn project_defaults_are_editable_and_compatibility_still_blocks_generation() {
        let p:Preset=serde_json::from_str(r#"{"language":"kotlin","build":"gradle-kotlin","group":"dev.team","dependencies":["web"],"docker":["redis"]}"#).unwrap();
        p.validate().unwrap();
        let mut draft = sample();
        p.populate(&mut draft).unwrap();
        assert_eq!(draft.get(Setting::Build), "gradle-project-kotlin");
        assert_eq!(draft.get(Setting::Language), "kotlin");
        assert_eq!(draft.get(Setting::BootVersion), "A");
        draft.set(Setting::ArtifactId, "order-api");
        assert_eq!(draft.get(Setting::PackageName), "dev.team.orderapi");
        assert!(!draft.form().contains_key("docker"));
        let mut app = App::new(draft);
        app.compatible(1, Default::default());
        app.mode = Mode::Review;
        assert!(app.blocker().unwrap().contains("web"));
        assert_eq!(app.key(Key::Enter), Effect::None);
        assert_eq!(app.key(Key::Char('s')), Effect::SavePreset);
        assert_eq!(app.mode, Mode::Review);
    }

    #[test]
    fn unavailable_values_fail_before_generation() {
        for raw in [
            r#"{"boot":"removed"}"#,
            r#"{"dependencies":["missing"]}"#,
            r#"{"build":"gradle"}"#,
        ] {
            let p: Preset = serde_json::from_str(raw).unwrap();
            assert!(p.populate(&mut sample()).is_err());
        }
    }
}
