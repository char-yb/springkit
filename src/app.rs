mod dependencies;
mod editor;
use crate::domain::{Draft, Form, Setting};
use Key::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Tab,
    Enter,
    Esc,
    Char(char),
    Backspace,
    Delete,
    Home,
    End,
    Clear,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Mode {
    Browse,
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

#[derive(Debug, PartialEq)]
pub enum Effect {
    None,
    Fetch,
    PickFolder,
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
        if field.value == value {
            return Effect::None;
        }
        let key = field.key;
        self.draft.set(key, &value);
        if key == Setting::ArtifactId {
            self.destination_error = None;
        }
        if key == Setting::BootVersion {
            return self.refresh();
        }
        Effect::None
    }

    fn refresh(&mut self) -> Effect {
        self.generation += 1;
        self.allowed = None;
        self.fetch_error = None;
        self.hit = 0;
        Effect::Fetch
    }

    pub fn key(&mut self, k: Key) -> Effect {
        if matches!(self.mode, Mode::Browse | Mode::Review) && matches!(k, Char('p' | 'P')) {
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
                Esc => self.mode = Mode::Browse,
                _ => {}
            },
            Mode::Consent => match k {
                Char('y' | 'Y') => {
                    self.mode = Mode::Generating;
                    return Effect::Publish;
                }
                Esc | Char('n' | 'N') => {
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
                Esc => self.mode = Mode::Browse,
                Enter if self.blocker().is_none() => {
                    self.mode = Mode::Generating;
                    return Effect::Generate;
                }
                Up => self.scroll = self.scroll.saturating_sub(1),
                Down => self.scroll += 1,
                _ => {}
            },
            Mode::Search => {
                match k {
                    Esc => {
                        self.query.clear();
                        self.mode = Mode::Browse;
                    }
                    Enter => self.mode = Mode::Browse,
                    Char(c) => self.query.push(c),
                    Backspace => {
                        self.query.pop();
                    }
                    _ => {}
                }
                self.hit = 0;
            }
            Mode::Edit => return self.edit(k),
            Mode::Choose => {
                let opts = &self.draft.fields[self.row].choices;
                match k {
                    Esc => self.mode = Mode::Browse,
                    Enter => return self.commit(opts[self.choice].id.clone()),
                    Up | Left => self.choice = (self.choice + opts.len() - 1) % opts.len(),
                    Down | Right => self.choice = (self.choice + 1) % opts.len(),
                    _ => {}
                }
            }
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
            Tab => self.dependencies_focused = !self.dependencies_focused,
            Char('/') => {
                self.dependencies_focused = true;
                self.mode = Mode::Search;
                self.query.clear();
                self.hit = 0;
            }
            Char('r' | 'R') if self.fetch_error.is_some() => return self.refresh(),
            _ if self.dependencies_focused => {
                self.dependency_key(k);
            }
            Up => self.row = self.row.saturating_sub(1),
            Down => self.row = (self.row + 1).min(self.draft.fields.len() - 1),
            Char('r' | 'R') => self.draft.reset(self.draft.fields[self.row].key),
            Enter | Left | Right => {
                let field = &self.draft.fields[self.row];
                let n = field.choices.len();
                if n == 0 && field.key == Setting::JavaVersion {
                    return Effect::None;
                }
                if n == 0 {
                    if k == Enter {
                        self.mode = Mode::Edit;
                        self.input = field.value.clone();
                        self.cursor = self.input.len();
                    }
                } else {
                    let index = field.choices.iter().position(|v| v.id == field.value);
                    if k == Enter {
                        self.mode = Mode::Choose;
                        self.choice = index.unwrap_or(0);
                    } else {
                        let i = if k == Left {
                            (index.unwrap_or(0) + n - 1) % n
                        } else {
                            (index.unwrap_or(n - 1) + 1) % n
                        };
                        return self.commit(field.choices[i].id.clone());
                    }
                }
            }
            _ => {}
        }
        Effect::None
    }
}
