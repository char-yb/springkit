//! Local paths never enter the Initializr form.
use super::{App, Mode, project};
use anyhow::{Context, Result, ensure};
use std::{path::Path, process::Command};

pub(super) fn apply(app: &mut App) {
    let Mode::Folder { from_review } = app.mode else {
        return;
    };
    match resolve(&app.input) {
        Ok(parent) => {
            app.parent = parent;
            app.scroll = 0;
            app.destination_error = project::check_destination(&app.destination())
                .err()
                .map(|e| e.to_string());
            app.mode = if from_review {
                Mode::Review
            } else {
                Mode::Browse
            };
        }
        Err(e) => app.folder_error = Some(e.to_string()),
    }
}

fn resolve(input: &str) -> Result<String> {
    if input.is_empty() {
        return Ok(".".into());
    }
    let path = Path::new(input);
    let parent = if let Ok(rest) = path.strip_prefix("~") {
        std::env::home_dir()
            .context("Home folder unavailable")?
            .join(rest)
    } else {
        path.to_owned()
    };
    let value = parent.to_str().context("Choose a UTF-8 folder name")?;
    ensure!(
        !value.chars().any(char::is_control),
        "Unsupported characters in folder name"
    );
    ensure!(parent.is_dir(), "Choose an existing folder");
    Ok(value.to_owned())
}

#[cfg(target_os = "macos")]
fn dialog() -> Result<std::process::Output> {
    // Keep the script constant. A cancelled dialog returns an empty line.
    Ok(Command::new("/usr/bin/osascript").args(["-e", r#"try
    return POSIX path of (choose folder with prompt "Choose the parent folder for your SpringKit project")
on error number -128
    return ""
end try"#]).output()?)
}

#[cfg(not(target_os = "macos"))]
fn dialog() -> Result<std::process::Output> {
    anyhow::ensure!(
        std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some(),
        "No desktop"
    );
    Ok(Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            "--title=Choose parent folder",
        ])
        .output()
        .or_else(|_| {
            Command::new("kdialog")
                .arg("--getexistingdirectory")
                .output()
        })?)
}

pub(super) fn pick() -> Result<Option<String>> {
    let output = dialog().context("Folder picker unavailable. Type a path instead.")?;
    if output.status.code() == Some(1) && output.stderr.is_empty() {
        return Ok(None);
    }
    ensure!(
        output.status.success(),
        "Folder picker failed. Type a path instead."
    );
    decode(&output.stdout)
}

fn decode(bytes: &[u8]) -> Result<Option<String>> {
    let value = std::str::from_utf8(bytes.strip_suffix(b"\n").unwrap_or(bytes))
        .context("Choose a UTF-8 folder name")?;
    if value.is_empty() {
        return Ok(None);
    }
    ensure!(
        value.starts_with('/') && !value.chars().any(char::is_control),
        "Unsupported folder path"
    );
    Ok(Some(value.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Effect, Key::*};

    #[test]
    fn picker_preserves_spaces_and_handles_cancellation() {
        assert_eq!(decode(b"\n").unwrap(), None);
        assert_eq!(
            decode("/tmp/내 프로젝트 /\n".as_bytes())
                .unwrap()
                .as_deref(),
            Some("/tmp/내 프로젝트 /")
        );
        assert!(decode(b"/tmp/a\nb\n").is_err());
        assert!(decode(b"/tmp/\xff").is_err());
        assert_eq!(resolve("").unwrap(), ".");
        assert_eq!(
            Path::new(&resolve("~").unwrap()),
            std::env::home_dir().unwrap()
        );
    }

    #[test]
    fn review_validates_and_publishes_only_in_the_chosen_folder() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("내 프로젝트");
        let dest = parent.join("demo");
        let mut app = App::new(
            crate::initializr::parse(include_bytes!("../../tests/fixtures/0.json")).unwrap(),
        );
        app.compatible(1, Default::default());
        let form = app.draft.form();
        app.key(Tab);
        app.key(Enter);
        app.key(Char('p'));
        assert_eq!(app.key(Tab), Effect::PickFolder);
        app.set_folder_input(parent.to_str().unwrap().into());
        assert_eq!(app.key(Enter), Effect::ApplyFolder);
        apply(&mut app);
        assert!(app.folder_error.is_some());
        assert_eq!(app.parent, ".");
        std::fs::create_dir(&parent).unwrap();
        apply(&mut app);
        assert_eq!(app.mode, Mode::Review);
        assert_eq!(app.destination(), dest);
        assert_eq!(app.draft.form(), form);
        assert!(!dest.exists());
        let stage = tempfile::tempdir_in(&parent).unwrap();
        std::fs::write(stage.path().join("pom.xml"), "test").unwrap();
        project::publish(stage, &app.destination()).unwrap();
        assert!(dest.join("pom.xml").is_file());
        app.key(Char('p'));
        apply(&mut app);
        assert!(app.destination_error.is_some());
        assert_eq!(app.key(Enter), Effect::None);
        app.key(Char('p'));
        app.key(Clear);
        apply(&mut app);
        assert_eq!(app.parent, ".");
    }
}
