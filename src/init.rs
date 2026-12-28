//! Apply explicit overrides to server defaults for both interactive and scripted use.
use crate::{
    app::App,
    domain::{Draft, Setting},
    initializr::Api,
    preset::{self, Preset},
    project, runtime, security,
};
use anyhow::{Result, ensure};
use clap::Parser;
use std::{ffi::OsString, path::PathBuf, time::Duration};

#[derive(Parser)]
#[command(name = "springkit init", disable_help_flag = true)]
pub struct Options {
    #[arg(long)]
    preset: Option<String>,
    #[arg(long, conflicts_with = "preset")]
    from: Option<PathBuf>,
    #[arg(long, conflicts_with_all=["preset","from"])]
    template: Option<String>,
    #[command(flatten)]
    pub settings: Preset,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    artifact: Option<String>,
    #[arg(long, default_value = ".")]
    pub parent: String,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    no_interactive: bool,
    #[arg(long, requires = "no_interactive", conflicts_with = "dry_run")]
    accept_warnings: bool,
}

impl Options {
    fn resolve(mut self) -> Result<Self> {
        ensure!(
            self.settings.docker.is_empty(),
            "Use springkit docker for local services"
        );
        if let Some(name) = &self.preset {
            self.settings = preset::load(name)?.overlay(self.settings);
        }
        if let Some(name) = &self.template {
            self.settings = preset::template::load(name)?.overlay(self.settings);
        }
        if let Some(dir) = &self.from {
            self.settings = crate::deps::settings(dir, self.settings)?;
        }
        if self.settings != Preset::default() {
            self.settings.validate()?;
        }
        if let Some(id) = self.artifact.as_ref().or(self.name.as_ref()) {
            ensure!(
                crate::domain::valid_artifact(id),
                "Invalid artifact ID. Use --artifact for a separate ID"
            );
        }
        ensure!(
            !self.parent.is_empty()
                && !self.parent.chars().any(char::is_control)
                && self
                    .name
                    .as_deref()
                    .is_none_or(|n| !n.trim().is_empty() && !n.chars().any(char::is_control)),
            "Invalid parent or name"
        );
        Ok(self)
    }

    pub fn configure(&self, draft: &mut Draft) -> Result<()> {
        self.settings.populate(draft)?;
        if let Some(id) = self.artifact.as_ref().or(self.name.as_ref()) {
            draft.set(Setting::ArtifactId, id);
        }
        if let Some(name) = &self.name {
            draft.set(Setting::Name, name);
        }
        Ok(())
    }
}

pub fn run(args: Vec<OsString>) -> Result<Option<PathBuf>> {
    let options = Options::parse_from(args).resolve()?;
    if !options.no_interactive && !options.dry_run {
        return runtime::run(&options);
    }
    let api = Api::new("https://start.spring.io".into(), Duration::from_secs(30))?;
    let mut draft = api.metadata()?;
    let catalog = security::Catalog::load().unwrap_or_default();
    catalog.prefer_boot_lts(&mut draft);
    options.configure(&mut draft)?;
    let mut app = App::new(draft);
    app.parent = options.parent;
    if let Some(problem) = app.draft.problem() {
        anyhow::bail!("{problem}");
    }
    let boot = app.draft.get(Setting::BootVersion).to_owned();
    app.compatible(1, api.dependencies(&boot)?);
    if let Some(reason) = app.blocker() {
        anyhow::bail!("{reason}");
    }
    let dest = app.destination();
    project::check_destination(&dest)?;
    let form = app.draft.form();
    println!("Destination: {}", dest.display());
    for (key, value) in &form {
        println!("{key}: {value}");
    }
    if options.dry_run {
        return Ok(None);
    }
    let bytes = api.generate(&form)?;
    let (stage, manifest) = runtime::tasks::extract(&dest, &bytes, app.draft.get(Setting::Build))?;
    let report = security::check(&catalog, &manifest, &boot)?;
    for line in report {
        eprintln!("{line}");
    }
    ensure!(
        options.accept_warnings,
        "Nothing saved. Review the report and rerun with --accept-warnings to accept the risks"
    );
    project::publish(stage, &dest)?;
    Ok(Some(dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_are_applied_before_deriving_the_package() {
        let mut options = Options::try_parse_from([
            "init",
            "--name",
            "order-api",
            "--dependencies",
            "data-jpa",
            "--dry-run",
        ])
        .unwrap();
        let base:Preset=serde_json::from_str(r#"{"language":"kotlin","build":"gradle-kotlin","group":"dev.team","dependencies":["web"]}"#).unwrap();
        options.settings = base.overlay(options.settings);
        let mut draft =
            crate::initializr::parse(include_bytes!("../tests/fixtures/0.json")).unwrap();
        options.resolve().unwrap().configure(&mut draft).unwrap();
        let form = draft.form();
        assert_eq!(form["packageName"], "dev.team.orderapi");
        assert_eq!(form["dependencies"], "data-jpa");
        assert_eq!(form["type"], "gradle-project-kotlin");
        assert_eq!(form["language"], "kotlin");
        assert_eq!(form["name"], "order-api");
    }
}
