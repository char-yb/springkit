use crate::domain::{Draft, Field, Item, Setting};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
struct OptionDto {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    action: String,
    #[serde(default)]
    tags: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Attribute {
    #[serde(default)]
    default: Option<String>,
    #[serde(default)]
    values: Vec<OptionDto>,
}

#[derive(Deserialize)]
struct Category {
    name: String,
    values: Vec<OptionDto>,
}

#[derive(Deserialize)]
struct Groups {
    values: Vec<Category>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    dependencies: Groups,
    #[serde(rename = "type")]
    build: Attribute,
    language: Attribute,
    boot_version: Attribute,
    java_version: Attribute,
    packaging: Attribute,
    configuration_file_format: Option<Attribute>,
    group_id: Attribute,
    artifact_id: Attribute,
    name: Attribute,
    description: Attribute,
    version: Attribute,
    package_name: Attribute,
}

pub fn parse(bytes: &[u8]) -> Result<Draft> {
    let meta: Metadata = serde_json::from_slice(bytes).context("Invalid Initializr metadata")?;
    let mut draft = Draft::default();
    for (key, label, attribute) in [
        (Setting::Build, "Build", Some(meta.build)),
        (Setting::Language, "Language", Some(meta.language)),
        (Setting::BootVersion, "Spring Boot", Some(meta.boot_version)),
        (Setting::JavaVersion, "Java", Some(meta.java_version)),
        (Setting::Packaging, "Packaging", Some(meta.packaging)),
        (
            Setting::ConfigurationFileFormat,
            "Config",
            meta.configuration_file_format,
        ),
        (Setting::GroupId, "Group", Some(meta.group_id)),
        (Setting::ArtifactId, "Artifact", Some(meta.artifact_id)),
        (Setting::Name, "Name", Some(meta.name)),
        (Setting::Description, "Description", Some(meta.description)),
        (Setting::Version, "Version", Some(meta.version)),
        (Setting::PackageName, "Package", Some(meta.package_name)),
    ] {
        let Some(mut attr) = attribute else {
            continue;
        };
        if key == Setting::Build {
            attr.values.retain(|v| {
                v.action == "/starter.zip" && v.tags.get("format").is_some_and(|t| t == "project")
            });
        }
        let mut value = attr.default.unwrap_or_default();
        if matches!(
            key,
            Setting::Build
                | Setting::Language
                | Setting::BootVersion
                | Setting::JavaVersion
                | Setting::Packaging
                | Setting::ConfigurationFileFormat
        ) {
            ensure!(!attr.values.is_empty(), "No available options for {label}");
            if !attr.values.iter().any(|v| v.id == value) {
                value.clear();
            }
        }
        draft.fields.push(Field {
            key,
            label,
            value,
            choices: attr.values.into_iter().map(Item::from).collect(),
            manual: false,
        });
    }
    for k in [Setting::Name, Setting::PackageName] {
        if draft.get(k).is_empty() {
            draft.reset(k);
        }
    }
    for category in meta.dependencies.values {
        for item in category.values {
            draft.catalog.push((category.name.clone(), item.into()));
        }
    }
    Ok(draft)
}

impl From<OptionDto> for Item {
    fn from(v: OptionDto) -> Self {
        Self {
            id: v.id,
            name: v.name,
            description: v.description,
        }
    }
}
