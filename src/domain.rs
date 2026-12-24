//! Project settings, derived values and language-specific validation.
use std::collections::{BTreeMap, BTreeSet};

/// The wire names are defined once, independently of UI labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Build,
    Language,
    BootVersion,
    JavaVersion,
    Packaging,
    ConfigurationFileFormat,
    GroupId,
    ArtifactId,
    Name,
    Description,
    Version,
    PackageName,
}
impl Setting {
    fn parameter(self) -> &'static str {
        match self {
            Self::Build => "type",
            Self::Language => "language",
            Self::BootVersion => "bootVersion",
            Self::JavaVersion => "javaVersion",
            Self::Packaging => "packaging",
            Self::ConfigurationFileFormat => "configurationFileFormat",
            Self::GroupId => "groupId",
            Self::ArtifactId => "artifactId",
            Self::Name => "name",
            Self::Description => "description",
            Self::Version => "version",
            Self::PackageName => "packageName",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub key: Setting,
    pub label: &'static str,
    pub value: String,
    pub choices: Vec<Item>,
    pub manual: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Draft {
    pub fields: Vec<Field>,
    pub catalog: Vec<(String, Item)>,
    pub selected: BTreeSet<String>,
}

pub type Form = BTreeMap<&'static str, String>;

impl Draft {
    // Metadata parsing guarantees that the required fields exist, even when
    // the server omits a default. Optional fields are accessed by iteration.
    fn field(&self, key: Setting) -> &Field {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .expect("required field missing from parsed draft")
    }

    fn field_mut(&mut self, key: Setting) -> &mut Field {
        self.fields
            .iter_mut()
            .find(|field| field.key == key)
            .expect("required field missing from parsed draft")
    }

    pub fn get(&self, key: Setting) -> &str {
        &self.field(key).value
    }

    pub fn reset(&mut self, key: Setting) {
        let artifact = self.get(Setting::ArtifactId);
        let value = match key {
            Setting::PackageName => format!(
                "{}.{}",
                self.get(Setting::GroupId),
                artifact.replace(['-', '_'], "").to_ascii_lowercase()
            ),
            Setting::Name => artifact.to_owned(),
            _ => return,
        };
        let f = self.field_mut(key);
        f.manual = false;
        f.value = value;
    }

    pub fn set(&mut self, key: Setting, value: &str) {
        let f = self.field_mut(key);
        f.value = value.to_owned();
        f.manual = true;
        for k in [Setting::Name, Setting::PackageName] {
            if (key == Setting::ArtifactId
                || (key == Setting::GroupId && k == Setting::PackageName))
                && !self.field(k).manual
            {
                self.reset(k);
            }
        }
    }

    pub fn error(&self, f: &Field) -> Option<&'static str> {
        let s = &f.value;
        match f.key {
            _ if !f.choices.is_empty() && s.is_empty() => Some("Choose a value"),
            Setting::GroupId | Setting::Name | Setting::ArtifactId if s.trim().is_empty() => {
                Some("Required")
            }
            Setting::ArtifactId
                if !s.starts_with(|c: char| c.is_ascii_alphanumeric())
                    || s.ends_with('.')
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) =>
            {
                Some("Start with a letter or digit. Use A-Z, 0-9, . _ - and no final dot")
            }
            Setting::PackageName
                if !s
                    .split('.')
                    .all(|p| identifier(p, self.get(Setting::Language))) =>
            {
                Some("Use valid, non-reserved package identifiers")
            }
            _ => None,
        }
    }

    pub fn problem(&self) -> Option<String> {
        self.fields
            .iter()
            .find_map(|f| self.error(f).map(|e| format!("{}: {e}", f.label)))
    }

    pub fn form(&self) -> Form {
        let mut form: Form = self
            .fields
            .iter()
            .map(|f| (f.key.parameter(), f.value.clone()))
            .collect();
        if !self.selected.is_empty() {
            form.insert(
                "dependencies",
                self.selected.iter().cloned().collect::<Vec<_>>().join(","),
            );
        }
        form
    }
}

pub fn identifier(s: &str, language: &str) -> bool {
    const JAVA: &str = "abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while true false null _";
    const KOTLIN: &str = "as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while";
    let reserved = |words: &str| words.split_whitespace().any(|w| w == s);
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
        && match language {
            "kotlin" => !reserved(KOTLIN) && !s.bytes().all(|c| c == b'_'),
            "groovy" => {
                !reserved(JAVA)
                    && !reserved("as def in trait var threadsafe yield record sealed permits")
            }
            _ => !reserved(JAVA),
        }
}
