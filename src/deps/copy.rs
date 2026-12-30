//! Recover literal Initializr settings without evaluating the source project.
use super::{Block, catalog, read_build};
use crate::{initializr::Catalog, preset::Preset};
use anyhow::{Result, ensure};
use std::{fs, path::Path};

fn application(dir: &Path) -> Result<Option<(String, String)>> {
    let mut pending = vec![dir.join("src")];
    let mut found = None;
    let mut budget = 4096;
    while let Some(path) = pending.pop() {
        if !path.exists() || !path.symlink_metadata()?.is_dir() {
            continue;
        }
        for item in fs::read_dir(&path)? {
            ensure!(
                budget > 0,
                "Source tree too large to infer package. Specify --package and --language"
            );
            budget -= 1;
            let item = item?;
            let file = item.path();
            let ty = item.file_type()?;
            if path == dir.join("src") && !file.ends_with("main") {
                continue;
            }
            if ty.is_dir() {
                pending.push(file);
                continue;
            }
            if !ty.is_file() {
                continue;
            }
            let name = item.file_name();
            let name = name.to_string_lossy();
            let Some((_, lang)) = [
                ("Application.kt", "kotlin"),
                ("Application.java", "java"),
                ("Application.groovy", "groovy"),
            ]
            .into_iter()
            .find(|(suffix, _)| name.ends_with(suffix)) else {
                continue;
            };
            if item.metadata()?.len() > 128 * 1024 {
                continue;
            }
            let source = fs::read_to_string(file)?;
            if let Some(pkg) = source
                .lines()
                .find_map(|line| line.trim().strip_prefix("package "))
            {
                ensure!(
                    found.is_none(),
                    "Multiple application classes. Specify --package and --language"
                );
                found = Some((lang.into(), pkg.trim().trim_end_matches(';').into()));
            }
        }
    }
    Ok(found)
}

fn defaults(file: &Path, source: &str) -> Result<Preset> {
    let mut p = Preset::default();
    if file.ends_with("pom.xml") {
        p.build = Some("maven".into());
        let doc = roxmltree::Document::parse(source)?;
        let root = doc.root_element();
        let field = |node: roxmltree::Node, key: &str| {
            node.children()
                .find(|n| n.has_tag_name(key))
                .and_then(|n| n.text())
                .map(|v| v.trim().to_owned())
        };
        p.group = field(root, "groupId");
        p.java = root
            .children()
            .find(|n| n.has_tag_name("properties"))
            .and_then(|n| field(n, "java.version"));
    } else {
        p.build = Some(
            if file.ends_with("build.gradle.kts") {
                "gradle-kotlin"
            } else {
                "gradle"
            }
            .into(),
        );
        for line in source.lines().map(str::trim) {
            if let Some((key, value)) = line.split_once('=') {
                let value = value.trim();
                match key.trim() {
                    "group" => p.group = Some(value.trim_matches(['"', '\'']).into()),
                    "languageVersion" => {
                        p.java = value
                            .strip_prefix("JavaLanguageVersion.of(")
                            .and_then(|v| v.strip_suffix(')'))
                            .map(String::from)
                    }
                    _ => (),
                }
            }
        }
    }
    Ok(p)
}

fn ids(block: &Block, catalog: &Catalog, notes: &mut Vec<String>) -> Vec<String> {
    let mut ids = Vec::new();
    for dep in &block.entries {
        if dep.scope.starts_with("test") {
            continue;
        }
        let mut matches = catalog
            .dependencies
            .iter()
            .filter(|(_, d)| d.coordinate() == dep.coordinate);
        if let Some((id, _)) = matches.next()
            && matches.next().is_none()
        {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        } else {
            notes.push(format!(
                "Skipped {} (no unique Initializr ID)",
                dep.coordinate
            ));
        }
    }
    ids
}

pub fn settings(dir: &Path, overrides: Preset) -> Result<Preset> {
    let lookup = overrides.dependencies.is_empty();
    let (settings, notes) = import(dir, overrides)?;
    if lookup && let Some(version) = &settings.boot {
        println!("Spring Boot {version} · Initializr catalog");
    }
    for note in notes {
        eprintln!("{note}");
    }
    Ok(settings)
}

pub fn import(dir: &Path, overrides: Preset) -> Result<(Preset, Vec<String>)> {
    let mut notes = Vec::new();
    let (file, source, block) = read_build(dir)?;
    let mut p = defaults(&file, &source)?.overlay(overrides);
    if p.boot.is_none() {
        p.boot = Some(catalog::boot_version(&block)?.to_owned());
    }
    if p.language.is_none() || p.package.is_none() {
        if let Some((language, package)) = application(dir)? {
            p.language.get_or_insert(language);
            p.package.get_or_insert(package);
        } else {
            notes.push("Application class not found. Review language and package.".into());
        }
    }
    p.validate()?;
    if p.dependencies.is_empty() {
        let (_, catalog) = catalog::fetch(p.boot.as_deref().unwrap())?;
        p.dependencies = ids(&block, &catalog, &mut notes);
    }
    if block.partial {
        notes.push("Partial build parse. Review the inferred settings.".into());
    }
    Ok((p, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kotlin_dsl_can_configure_java() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("build.gradle.kts"),"plugins {\n id(\"org.springframework.boot\") version \"4.0.0\"\n}\ngroup = \"org.acme\"\n languageVersion = JavaLanguageVersion.of(21)\ndependencies {\n}\n").unwrap();
        let src = dir.path().join("src/main/java/org/acme");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("DemoApplication.java"), "package org.acme;").unwrap();
        let p = settings(
            dir.path(),
            Preset {
                dependencies: vec!["web".into()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(p.build.as_deref(), Some("gradle-kotlin"));
        assert_eq!(p.language.as_deref(), Some("java"));
        assert_eq!(p.package.as_deref(), Some("org.acme"));
        assert_eq!(p.java.as_deref(), Some("21"));
    }

    #[test]
    fn only_unique_main_ids_are_reused() {
        let catalog: Catalog = serde_json::from_str(
            r#"{"bootVersion":"4.0.0","dependencies":{
            "web":{"groupId":"g","artifactId":"web","scope":"compile"},
            "other":{"groupId":"g","artifactId":"other","scope":"compile"}
        }}"#,
        )
        .unwrap();
        let block=super::super::gradle("dependencies {\n implementation 'g:web'\n implementation 'g:web'\n testImplementation 'g:other'\n implementation 'private:library:1'\n}").unwrap();
        assert_eq!(ids(&block, &catalog, &mut Vec::new()), ["web"]);
    }

    #[test]
    fn maven_uses_project_group_and_java_property() {
        let p=defaults(Path::new("pom.xml"),"<project><parent><groupId>parent</groupId></parent><groupId>dev.demo</groupId><properties><java.version>17</java.version></properties></project>").unwrap();
        assert_eq!(p.group.as_deref(), Some("dev.demo"));
        assert_eq!(p.java.as_deref(), Some("17"));
    }
}
