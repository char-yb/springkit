//! Browse folders locally. Only explicit previews start a catalog lookup.
use super::tasks::{completed, spawn};
use crate::{
    app::{Key::*, Source},
    domain::Draft,
    preset::{Preset, template},
    terminal::{Input, Screen, input},
    ui,
};
use anyhow::Result;
use std::{fs, path::PathBuf};

pub enum Outcome {
    Cancel,
    Quit,
    Apply(Draft, Vec<String>),
}

pub enum Row {
    Current,
    Folder(PathBuf),
    Template(String),
}

pub struct Browser {
    pub kind: Source,
    pub root: PathBuf,
    pub rows: Vec<Row>,
    pub index: usize,
    pub notice: String,
}

impl Browser {
    fn open(kind: Source, root: PathBuf) -> Result<Self> {
        let mut rows = Vec::new();
        let mut notice = String::new();
        match kind {
            Source::Project => rows.push(Row::Current),
            Source::Templates => match template::names(&root) {
                Ok(names) if names.is_empty() => {
                    notice = "No templates in .springkit/templates. Open another folder.".into()
                }
                Ok(names) => rows.extend(names.into_iter().map(Row::Template)),
                Err(e) => notice = e.to_string(),
            },
        }
        if let Some(parent) = root.parent() {
            rows.push(Row::Folder(parent.to_owned()));
        }
        let mut dirs = Vec::new();
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            if entry.file_type()?.is_dir()
                && entry
                    .file_name()
                    .to_str()
                    .is_some_and(|s| !s.chars().any(char::is_control))
            {
                dirs.push(entry.path());
            }
        }
        dirs.sort();
        rows.extend(dirs.into_iter().map(Row::Folder));
        Ok(Self {
            kind,
            root,
            rows,
            index: 0,
            notice,
        })
    }

    fn navigate(&mut self, kind: Source, path: PathBuf) {
        match Self::open(kind, path) {
            Ok(new) => *self = new,
            Err(e) => self.notice = e.to_string(),
        }
    }
}

pub struct Preview {
    pub draft: Draft,
    pub docker: Vec<String>,
    pub notes: Vec<String>,
}

fn prepare(
    mut draft: Draft,
    kind: Source,
    settings: Preset,
    notes: Vec<String>,
) -> Result<Preview> {
    if kind == Source::Project || !settings.dependencies.is_empty() {
        draft.selected.clear();
    }
    settings.populate(&mut draft)?;
    Ok(Preview {
        draft,
        docker: settings.docker,
        notes,
    })
}

pub(super) fn pick(screen: &mut Screen, kind: Source, draft: &Draft) -> Result<Outcome> {
    let mut browser = Browser {
        kind,
        root: std::env::current_dir()?,
        rows: Vec::new(),
        index: 0,
        notice: String::new(),
    };
    browser.navigate(kind, browser.root.clone());
    let mut targets = ui::Targets::default();
    let mut worker = None;
    let mut preview = None;
    let mut scroll = 0;
    let mut redraw = true;
    loop {
        if let Some(result) = worker.as_ref().and_then(completed) {
            worker = None;
            match result {
                Ok(data) => preview = Some(data),
                Err(e) => browser.notice = format!("{e:#}"),
            }
            redraw = true;
        }
        if redraw {
            screen.draw(|f| {
                scroll = ui::source::draw(
                    f,
                    &mut targets,
                    &browser,
                    worker.is_some(),
                    preview.as_ref(),
                    scroll,
                )
            })?;
            redraw = false;
        }
        let key = match input(&targets)? {
            Input::Quit => return Ok(Outcome::Quit),
            Input::Resize => {
                redraw = true;
                continue;
            }
            Input::Key(key)
                if !ui::small((ratatui::layout::Position::ORIGIN, screen.size()?).into()) =>
            {
                key
            }
            _ => continue,
        };
        redraw = true;
        if worker.is_some() {
            if key == Esc {
                worker = None;
            }
            continue;
        }
        if let Some(data) = preview.as_ref() {
            match key {
                Esc | Left => preview = None,
                Up => scroll = scroll.saturating_sub(1),
                Down => scroll += 1,
                Enter => return Ok(Outcome::Apply(data.draft.clone(), data.docker.clone())),
                _ => {}
            }
            continue;
        }
        let count = browser.rows.len();
        match key {
            Esc => return Ok(Outcome::Cancel),
            Left | Right | Tab | Char('i' | 't') => {
                let kind = match key {
                    Char('i') => Source::Project,
                    Char('t') => Source::Templates,
                    _ if browser.kind == Source::Project => Source::Templates,
                    _ => Source::Project,
                };
                browser.navigate(kind, browser.root.clone());
            }
            Up => browser.index = browser.index.saturating_sub(1),
            Down => browser.index = (browser.index + 1).min(count.saturating_sub(1)),
            Home => browser.index = 0,
            End => browser.index = count.saturating_sub(1),
            Enter | Choice(_) => {
                if let Choice(i) = key {
                    browser.index = i;
                }
                let Some(row) = browser.rows.get(browser.index) else {
                    continue;
                };
                let name = match row {
                    Row::Folder(path) => {
                        browser.navigate(browser.kind, path.clone());
                        continue;
                    }
                    Row::Current => None,
                    Row::Template(name) => Some(name.clone()),
                };
                let dir = browser.root.clone();
                let kind = browser.kind;
                let draft = draft.clone();
                browser.notice.clear();
                scroll = 0;
                worker = Some(spawn(move || {
                    let (settings, notes) = match name {
                        Some(name) => (template::named(&dir, &name)?, Vec::new()),
                        None => crate::deps::import(&dir, Preset::default())?,
                    };
                    prepare(draft, kind, settings, notes)
                }));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::App, domain::Setting, initializr::parse};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn template_preview_is_isolated_and_apply_invalidates_compatibility() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(".springkit/templates");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("api.json"),
            r#"{"group":"org.team","dependencies":["web"],"docker":["redis"]}"#,
        )
        .unwrap();
        fs::write(dir.join("broken.json"), r#"{"script":"never"}"#).unwrap();
        let browser = Browser::open(Source::Templates, root.path().into()).unwrap();
        assert!(matches!(&browser.rows[0],Row::Template(name) if name=="api"));
        assert!(template::named(&browser.root, "broken").is_err());
        let settings = template::named(&browser.root, "api").unwrap();
        let mut app = App::new(parse(include_bytes!("../../tests/fixtures/0.json")).unwrap());
        app.draft.selected.insert("data-jpa".into());
        app.draft.set(Setting::ArtifactId, "payment");
        app.parent = "dest".into();
        app.query = "jpa".into();
        app.compatible(1, ["data-jpa".into()].into());
        let before = app.draft.form();
        let preview = prepare(app.draft.clone(), browser.kind, settings, vec![]).unwrap();
        assert_eq!(app.draft.form(), before);
        assert_eq!(preview.docker, ["redis"]);
        app.apply_source(preview.draft);
        assert_eq!(app.draft.get(Setting::GroupId), "org.team");
        assert_eq!(app.draft.get(Setting::PackageName), "org.team.payment");
        assert_eq!(app.destination(), PathBuf::from("dest/payment"));
        assert_eq!(app.draft.selected, ["web".into()].into());
        assert!(app.query.is_empty());
        app.compatible(1, ["web".into()].into());
        assert!(app.allowed.is_none());
    }

    #[test]
    fn click_and_wheel_targets_follow_scroll_and_preview() {
        let root = tempfile::tempdir().unwrap();
        for i in 0..12 {
            fs::create_dir(root.path().join(format!("module{i}"))).unwrap();
        }
        let mut browser = Browser::open(Source::Project, root.path().into()).unwrap();
        browser.index = browser.rows.len() - 1;
        let mut t = Terminal::new(TestBackend::new(40, 12)).unwrap();
        let mut targets = ui::Targets::default();
        t.draw(|f| {
            ui::source::draw(f, &mut targets, &browser, false, None, 0);
        })
        .unwrap();
        assert_eq!(targets.click((23, 0).into()), Some(Char('t')));
        assert_eq!(targets.scroll((5, 4).into(), true), Some(Down));
        assert_eq!(targets.click((4, 7).into()), Some(Choice(browser.index)));
        let data = Preview {
            draft: Draft::default(),
            notes: vec![],
            docker: vec![],
        };
        t.draw(|f| {
            ui::source::draw(f, &mut targets, &browser, false, Some(&data), 0);
        })
        .unwrap();
        assert_eq!(targets.click((4, 7).into()), None);
        assert_eq!(targets.click((4, 11).into()), Some(Enter));
        assert_eq!(targets.click((30, 11).into()), Some(Esc));
    }
}
