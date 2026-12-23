//! Workers never publish. Only the active request can hand a staged project to the UI thread.
use super::{Api, App, destination, project};
use crate::domain::Setting;
use anyhow::{Context, Result, bail};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use tempfile::TempDir;
pub(super) type Job<T> = Receiver<Result<T>>;

pub(super) fn spawn<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Job<T> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx
}

pub(super) fn completed<T>(job: &Job<T>) -> Option<Result<T>> {
    match job.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("Background task stopped"))),
    }
}

#[derive(Default)]
pub(super) struct Tasks {
    catalog: crate::security::Catalog,
    dependencies: Option<(u64, Job<BTreeSet<String>>)>,
    download: Option<Job<Vec<u8>>>,
    extraction: Option<thread::JoinHandle<Result<(TempDir, String)>>>,
    stage: Option<TempDir>,
    scan: Option<Job<Vec<String>>>,
}

impl Tasks {
    pub(super) fn new(catalog: crate::security::Catalog) -> Self {
        let mut tasks = Self::default();
        tasks.catalog = catalog;
        tasks
    }

    pub(super) fn fetch(&mut self, app: &App, api: &Api) {
        let boot = app.draft.get(Setting::BootVersion).to_owned();
        if boot.is_empty() {
            return;
        }
        let api = api.clone();
        self.dependencies = Some((app.generation, spawn(move || api.dependencies(&boot))));
    }

    pub(super) fn update_dependencies(&mut self, app: &mut App) -> bool {
        let Some((id, job)) = &self.dependencies else {
            return false;
        };
        let Some(result) = completed(job) else {
            return false;
        };
        match result {
            Ok(ids) => app.compatible(*id, ids),
            Err(e) => app.fetch_error = Some(format!("{e:#}")),
        }
        self.dependencies = None;
        true
    }

    pub(super) fn generate(&mut self, app: &App, api: &Api) {
        let api = api.clone();
        let form = app.draft.form();
        let dest = destination(app);
        self.download = Some(spawn(move || {
            project::check_destination(&dest)?;
            api.generate(&form)
        }));
    }

    pub(super) fn update_project(&mut self, app: &mut App) -> Option<Result<()>> {
        if let Some(result) = self.scan.as_ref().and_then(completed) {
            self.scan = None;
            app.finish_check(result.unwrap_or_else(|_| {
                vec!["Dependency check incomplete. LTS and CVEs could not be verified.".into()]
            }));
            return Some(Ok(()));
        }
        if let Some(result) = self.download.as_ref().and_then(completed) {
            self.download = None;
            let bytes = match result {
                Ok(bytes) => bytes,
                Err(e) => return Some(Err(e)),
            };
            let dest = destination(app);
            let build = app.draft.get(Setting::Build).to_owned();
            self.extraction = Some(thread::spawn(move || {
                let file = match build.as_str() {
                    "gradle-project" => "build.gradle",
                    "gradle-project-kotlin" => "build.gradle.kts",
                    "maven-project" => "pom.xml",
                    _ => bail!("Unsupported build type: {build}"),
                };
                let stage = project::prepare(&dest, &bytes, file, project::MAX_EXPANDED)?;
                let path = stage.path().join(file);
                let manifest = read_manifest(&path)?;
                Ok((stage, manifest))
            }));
        }
        if !self.extraction.as_ref()?.is_finished() {
            return None;
        }
        let stage = self
            .extraction
            .take()?
            .join()
            .ok()
            .context("Extraction stopped");
        Some(stage.and_then(|result| {
            let (stage, manifest) = result?;
            self.stage = Some(stage);
            let boot = app.draft.get(Setting::BootVersion).to_owned();
            app.mode = crate::app::Mode::Checking;
            let catalog = self.catalog.clone();
            self.scan = Some(spawn(move || {
                crate::security::check(&catalog, &manifest, &boot)
            }));
            Ok(())
        }))
    }

    pub(super) fn publish(&mut self, app: &App) -> Result<PathBuf> {
        let dest = destination(app);
        project::publish(self.stage.take().context("No staged project")?, &dest)?;
        Ok(dest)
    }

    pub(super) fn cancel(&mut self) {
        // Dropping the receiver discards late HTTP results. Wait for local writes
        // so TempDir cleanup always finishes before the process exits.
        self.download = None;
        self.scan = None;
        self.stage = None;
        if let Some(worker) = self.extraction.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Tasks {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn read_manifest(path: &std::path::Path) -> Result<String> {
    anyhow::ensure!(path.metadata()?.len() <= 1 << 20, "Build file too large");
    Ok(std::fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Effect, Key, Mode};

    #[test]
    fn simulated_advisory_cannot_publish_until_accepted() {
        let root = tempfile::tempdir().unwrap();
        let draft =
            crate::initializr::parse(include_bytes!("../../tests/fixtures/0.json")).unwrap();
        let mut app = App::new(draft);
        let mut tasks = Tasks::default();
        let staged = tempfile::tempdir_in(root.path()).unwrap();
        let path = staged.path().to_owned();
        tasks.stage = Some(staged);
        let (tx, rx) = mpsc::channel();
        tasks.scan = Some(rx);
        app.mode = Mode::Checking;
        tx.send(Ok(vec!["CVE-2099-1234  example:demo 1.0".into()]))
            .unwrap();
        tasks.update_project(&mut app).unwrap().unwrap();
        assert_eq!(app.mode, Mode::Consent);
        assert_eq!(app.key(Key::Enter), Effect::None);
        assert!(path.is_dir());
        assert_eq!(app.key(Key::Esc), Effect::Cancel);
        tasks.cancel();
        assert!(!path.exists());
        assert!(tasks.stage.is_none());
    }

    #[test]
    fn manifest_limit_includes_one_mib() {
        let file = tempfile::NamedTempFile::new().unwrap();
        file.as_file().set_len(1 << 20).unwrap();
        assert_eq!(read_manifest(file.path()).unwrap().len(), 1 << 20);
        file.as_file().set_len((1 << 20) + 1).unwrap();
        assert!(read_manifest(file.path()).is_err());
    }
}
