mod dependencies;
mod editor;
use crate::domain::{Draft, Form, Setting};
use Key::*;
pub use editor::edit_text;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Tab,
    Review,
    Enter,
    Esc,
    Char(char),
    Backspace,
    Delete,
    Home,
    End,
    Clear,
    Field(usize),
    Dependency(usize),
    Choice(usize),
    Cursor(usize),
    Service(usize),
    Port(usize),
    PaneScroll { dependencies: bool, down: bool },
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Mode {
    Browse,
    Sources(Source),
    Edit,
    Folder { from_review: bool },
    Choose,
    Search,
    Review,
    Generating,
    Checking,
    Consent,
    Failed,
    Discard,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Source {
    Project,
    Templates,
}

#[derive(Debug, PartialEq)]
pub enum Effect {
    Open(Source),
    None,
    Fetch,
    PickFolder,
    SavePreset,
    ApplyFolder,
    Generate,
    Publish,
    Cancel,
    Quit,
}

pub struct App {
    pub draft: Draft,
    pub mode: Mode,
    pub dependencies_focused: bool,
    pub row: usize,
    pub hit: usize,
    pub query: String,
    pub input: String,
    pub cursor: usize,
    pub choice: usize,
    pub generation: u64,
    pub allowed: Option<BTreeSet<String>>,
    pub fetch_error: Option<String>,
    pub warnings: Vec<String>,
    pub failure: String,
    pub parent: String,
    pub folder_error: Option<String>,
    pub destination_error: Option<String>,
    pub scroll: usize,
    pub preset_notice: Option<String>,
    initial: Form,
}

impl App {
    pub fn new(mut draft: Draft) -> Self {
        crate::security::prefer_lts(&mut draft);
        Self {
            initial: draft.form(),
            draft,
            mode: Mode::Browse,
            dependencies_focused: false,
            row: 0,
            hit: 0,
            query: String::new(),
            input: String::new(),
            cursor: 0,
            choice: 0,
            generation: 1,
            allowed: None,
            fetch_error: None,
            warnings: vec![],
            failure: String::new(),
            parent: ".".into(),
            folder_error: None,
            destination_error: None,
            scroll: 0,
            preset_notice: None,
        }
    }

    pub fn destination(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.parent).join(self.draft.get(Setting::ArtifactId))
    }

    pub fn set_folder_input(&mut self, value: String) {
        self.input = value;
        self.cursor = self.input.len();
        self.folder_error = None;
    }

    pub fn finish_check(&mut self, warnings: Vec<String>) {
        self.scroll = 0;
        self.warnings = warnings;
        self.mode = Mode::Consent;
    }

    pub fn blocker(&self) -> Option<String> {
        if crate::security::java_status(self.draft.get(Setting::JavaVersion)) != "LTS" {
            return Some(
                if self
                    .draft
                    .fields
                    .iter()
                    .any(|field| field.key == Setting::JavaVersion && field.choices.is_empty())
                {
                    "No Java LTS available from Initializr"
                } else {
                    "Select an available Java LTS release"
                }
                .into(),
            );
        }
        if let Some(e) = self.draft.problem() {
            return Some(e);
        }
        if let Some(e) = &self.fetch_error {
            return Some(format!("{e} · R retry"));
        }
        self.allowed.as_ref().map_or_else(
            || Some("Checking dependencies...".into()),
            |_| {
                self.draft
                    .selected
                    .iter()
                    .find(|id| self.incompatible(id))
                    .map(|id| {
                        format!(
                            "{id} unavailable for Boot {} · Space to remove",
                            self.draft.get(Setting::BootVersion)
                        )
                    })
                    .or_else(|| self.destination_error.clone())
            },
        )
    }

    fn commit(&mut self, value: String) -> Effect {
        self.mode = Mode::Browse;
        let field = &self.draft.fields[self.row];
        let key = field.key;
        if field.value != value {
            self.draft.set(key, &value);
            match key {
                Setting::ArtifactId => self.destination_error = None,
                Setting::BootVersion => return self.refresh(),
                _ => {}
            }
        }
        if key == Setting::PackageName {
            self.dependencies_focused = self.draft.error(&self.draft.fields[self.row]).is_none();
        }
        Effect::None
    }

    pub fn apply_source(&mut self, draft: Draft) {
        self.draft = draft;
        self.mode = Mode::Browse;
        self.row = 0;
        self.scroll = 0;
        self.query.clear();
        self.dependencies_focused = false;
        self.destination_error = None;
        self.refresh();
    }

    fn refresh(&mut self) -> Effect {
        self.generation += 1;
        self.allowed = None;
        self.fetch_error = None;
        self.hit = 0;
        Effect::Fetch
    }

    pub fn key(&mut self, k: Key) -> Effect {
        self.preset_notice = None;
        if matches!(self.mode, Mode::Browse | Mode::Sources(_) | Mode::Review) {
            match k {
                Char('i' | 'I') => return Effect::Open(Source::Project),
                Char('t' | 'T') => return Effect::Open(Source::Templates),
                _ => {}
            }
        }
        if k == Review {
            let effect = match self.mode {
                Mode::Browse | Mode::Sources(_) | Mode::Search => Effect::None,
                Mode::Choose | Mode::Edit => self.key(Enter),
                Mode::Folder { .. } => return Effect::ApplyFolder,
                _ => return Effect::None,
            };
            self.scroll = 0;
            self.mode = Mode::Review;
            return effect;
        }
        if self.mode == Mode::Review && matches!(k, Char('s' | 'S')) {
            return Effect::SavePreset;
        }
        if matches!(self.mode, Mode::Browse | Mode::Sources(_) | Mode::Review)
            && matches!(k, Char('p' | 'P'))
        {
            self.mode = Mode::Folder {
                from_review: self.mode == Mode::Review,
            };
            self.set_folder_input(if self.parent == "." {
                String::new()
            } else {
                self.parent.clone()
            });
            return Effect::None;
        }
        match self.mode {
            Mode::Folder { from_review } => match k {
                Esc => {
                    self.mode = if from_review {
                        Mode::Review
                    } else {
                        Mode::Browse
                    }
                }
                Tab => return Effect::PickFolder,
                Enter => return Effect::ApplyFolder,
                _ => {
                    self.folder_error = None;
                    return self.edit(k);
                }
            },
            Mode::Discard => match k {
                Enter => return Effect::Quit,
                Esc | Left => self.mode = Mode::Browse,
                _ => {}
            },
            Mode::Consent => match k {
                Char('y' | 'Y') => {
                    self.mode = Mode::Generating;
                    return Effect::Publish;
                }
                Esc | Left | Char('n' | 'N') => {
                    self.mode = Mode::Review;
                    self.scroll = 0;
                    self.warnings.clear();
                    return Effect::Cancel;
                }
                Up => self.scroll = self.scroll.saturating_sub(1),
                Down => self.scroll += 1,
                _ => {}
            },
            Mode::Checking | Mode::Generating => {
                if k == Esc {
                    self.mode = Mode::Review;
                    return Effect::Cancel;
                }
            }
            Mode::Review | Mode::Failed => match k {
                Char('r' | 'R') if self.fetch_error.is_some() => return self.refresh(),
                Esc | Left => self.mode = Mode::Browse,
                Char('g' | 'G') if self.mode == Mode::Review => return self.key(Enter),
                Enter if self.blocker().is_none() => {
                    self.mode = Mode::Generating;
                    return Effect::Generate;
                }
                Up => self.scroll = self.scroll.saturating_sub(1),
                Down => self.scroll += 1,
                _ => {}
            },
            Mode::Search if matches!(k, Dependency(_) | Field(_) | Tab | PaneScroll { .. }) => {
                self.mode = Mode::Browse;
                return self.browse(k);
            }
            Mode::Search => {
                match k {
                    Esc => {
                        self.query.clear();
                        self.mode = Mode::Browse;
                    }
                    Enter | Down => self.mode = Mode::Browse,
                    _ => edit_text(&mut self.query, &mut self.cursor, k),
                }
                self.hit = 0;
            }
            Mode::Edit => return self.edit(k),
            Mode::Choose => {
                let opts = &self.draft.fields[self.row].choices;
                match k {
                    Esc => self.mode = Mode::Browse,
                    Choice(i) => return self.commit(opts[i].id.clone()),
                    Enter => return self.commit(opts[self.choice].id.clone()),
                    Up | Left => self.choice = (self.choice + opts.len() - 1) % opts.len(),
                    Down | Right => self.choice = (self.choice + 1) % opts.len(),
                    _ => {}
                }
            }
            Mode::Sources(source) => match k {
                Left => self.mode = Mode::Sources(Source::Project),
                Right => self.mode = Mode::Sources(Source::Templates),
                Enter => return Effect::Open(source),
                Up | Esc => self.mode = Mode::Browse,
                Down => {}
                _ => {
                    self.mode = Mode::Browse;
                    return self.browse(k);
                }
            },
            Mode::Browse => return self.browse(k),
        }
        Effect::None
    }

    fn browse(&mut self, k: Key) -> Effect {
        match k {
            Esc if self.dependencies_focused && !self.query.is_empty() => {
                self.query.clear();
                self.hit = 0;
            }
            Esc if self.parent != "." || self.initial != self.draft.form() => {
                self.mode = Mode::Discard
            }
            Esc => return Effect::Quit,
            Field(i) => {
                self.dependencies_focused = false;
                self.row = i;
                return self.browse(Enter);
            }
            Dependency(i) => {
                self.dependencies_focused = true;
                self.hit = i;
                self.dependency_key(Char(' '));
            }
            PaneScroll { dependencies, down } => {
                self.dependencies_focused = dependencies;
                if !down && dependencies && self.hit == 0 {
                    return Effect::None;
                }
                return self.browse(if down { Down } else { Up });
            }
            Up if self.dependencies_focused && self.hit == 0 => {
                self.cursor = self.query.len();
                self.mode = Mode::Search;
            }
            Left => self.dependencies_focused = false,
            Right | Enter if self.dependencies_focused => return self.key(Review),
            Right => self.dependencies_focused = true,
            Tab => self.dependencies_focused = !self.dependencies_focused,
            Char('/') => {
                self.dependencies_focused = true;
                self.mode = Mode::Search;
                self.cursor = 0;
                self.query.clear();
                self.hit = 0;
            }
            Char('r' | 'R') if self.fetch_error.is_some() => return self.refresh(),
            _ if self.dependencies_focused => {
                self.dependency_key(k);
            }
            Up => self.row = self.row.saturating_sub(1),
            Down if self.row + 1 == self.draft.fields.len() => {
                self.mode = Mode::Sources(Source::Project)
            }
            Down => self.row += 1,
            Char('r' | 'R') => self.draft.reset(self.draft.fields[self.row].key),
            Enter => {
                let field = &self.draft.fields[self.row];
                if !field.choices.is_empty() {
                    self.mode = Mode::Choose;
                    self.choice = field
                        .choices
                        .iter()
                        .position(|v| v.id == field.value)
                        .unwrap_or(0);
                } else if field.key != Setting::JavaVersion {
                    self.mode = Mode::Edit;
                    self.input = field.value.clone();
                    self.cursor = self.input.len();
                }
            }
            _ => {}
        }
        Effect::None
    }
}
