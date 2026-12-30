//! Inspect and edit direct dependencies without evaluating build scripts.
mod catalog;
mod copy;
mod updates;
pub use copy::{import, settings};

pub enum Action {
    Inspect,
    Updates,
    Search(String),
    Check(Option<String>),
    Edit(Edit),
}
use anyhow::{Context, Result, ensure};
use roxmltree::Document;
use std::{fs, io::Write, ops::Range, path::Path};

pub struct Edit {
    pub add: bool,
    pub coordinate: String,
    pub apply: bool,
}

struct Entry {
    coordinate: String,
    scope: String,
    version: Option<String>,
    removable: Option<Range<usize>>,
}

#[derive(Default)]
struct Block {
    entries: Vec<Entry>,
    boot: Option<String>,
    managed: bool,
    insert: usize,
    indent: String,
    partial: bool,
}

fn valid(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}

fn parts(value: &str) -> Result<(&str, &str)> {
    value
        .split_once(':')
        .filter(|(g, a)| valid(g) && valid(a))
        .context("Expected group:artifact without a version")
}

fn maven(source: &str) -> Result<Block> {
    let doc = Document::parse(source)?;
    let root = doc.root_element();
    ensure!(root.has_tag_name("project"), "Expected a Maven project");
    let mut blocks = root.children().filter(|n| n.has_tag_name("dependencies"));
    let block = blocks.next().context("Missing top-level <dependencies>")?;
    ensure!(blocks.next().is_none(), "Multiple dependency blocks");
    let mut out = Block::default();
    let mut parents = root.children().filter(|n| n.has_tag_name("parent"));
    if let Some(parent) = parents.next()
        && parents.next().is_none()
    {
        let get = |name: &str| {
            parent
                .children()
                .find(|n| n.has_tag_name(name))
                .and_then(|n| n.text())
                .map(str::trim)
        };
        if get("groupId") == Some("org.springframework.boot")
            && get("artifactId") == Some("spring-boot-starter-parent")
        {
            out.boot = get("version").map(String::from);
            out.managed = true;
        }
    }
    let close = source[block.range()]
        .strip_suffix("</dependencies>")
        .map(|body| block.range().start + body.len());
    if let Some(pos) = close {
        out.insert = source[..pos].rfind('\n').map_or(0, |i| i + 1);
        let indent = &source[out.insert..pos];
        out.partial =
            !indent.trim().is_empty() || !source[block.range()].starts_with("<dependencies>");
        out.indent = indent.to_owned();
    } else {
        out.partial = true;
    }
    for dep in block.children().filter(|n| n.is_element()) {
        let field = |key: &str| {
            dep.children()
                .find(|n| n.has_tag_name(key))
                .and_then(|n| n.text())
                .map(str::trim)
        };
        let coordinate = format!(
            "{}:{}",
            field("groupId").unwrap_or(""),
            field("artifactId").unwrap_or("")
        );
        if !dep.has_tag_name("dependency") || parts(&coordinate).is_err() {
            out.partial = true;
            continue;
        }
        let range = dep.range();
        let start = source[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let end = source[range.end..]
            .find('\n')
            .map_or(source.len(), |i| range.end + i + 1);
        let plain = dep.attributes().len() == 0
            && dep.children().filter(|n| n.is_element()).count() == 2
            && !dep.descendants().any(|n| n.is_comment() || n.is_pi())
            && source[start..range.start].trim().is_empty()
            && source[range.end..end].trim().is_empty();
        out.entries.push(Entry {
            coordinate,
            version: field("version").map(String::from),
            scope: field("scope").unwrap_or("compile").into(),
            removable: plain.then_some(start..end),
        });
    }
    Ok(out)
}

fn gradle(source: &str) -> Result<Block> {
    let mut out = Block::default();
    let mut inside = false;
    let mut offset = 0;
    let mut depth = 0i32;
    let mut plugins = false;
    let mut boot_plugins = 0;
    for line in source.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let text = line.trim();
        let code = text.split("//").next().unwrap_or_default();
        let top_level = depth == 0;
        depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
        if top_level && text == "plugins {" {
            plugins = true;
        } else if plugins && depth == 0 {
            plugins = false;
        } else if plugins && depth == 1 {
            let line = code.trim().replace(['(', ')', '"', '\''], " ");
            let words: Vec<_> = line.split_whitespace().collect();
            match words.as_slice() {
                ["id", "org.springframework.boot", "version", version] => {
                    boot_plugins += 1;
                    out.boot = Some(version.to_string());
                }
                ["id", "io.spring.dependency-management", "version", _] => out.managed = true,
                _ => (),
            }
        }
        if text.starts_with("dependencies") {
            ensure!(
                top_level
                    && !inside
                    && out.insert == 0
                    && line.starts_with("dependencies {")
                    && text == "dependencies {",
                "Expected one top-level dependencies block"
            );
            inside = true;
            continue;
        }
        if !inside || text.is_empty() || text.starts_with("//") {
            continue;
        }
        if text == "}" {
            out.insert = start;
            inside = false;
            continue;
        }
        let Some((scope, raw)) = text.split_once(['(', ' ']) else {
            out.partial = true;
            continue;
        };
        let raw = if text.as_bytes()[scope.len()] == b'(' {
            raw.strip_suffix(')').unwrap_or_default()
        } else {
            raw.trim()
        };
        let value = raw.trim_matches(['\'', '"']);
        let fields: Vec<_> = value.split(':').collect();
        if !valid(scope)
            || !(2..=3).contains(&fields.len())
            || !fields.iter().all(|s| valid(s))
            || !(raw == format!("'{value}'") || raw == format!("\"{value}\""))
        {
            out.partial = true;
            continue;
        }
        if out.indent.is_empty() {
            out.indent = line[..line.len() - line.trim_start().len()].into();
        }
        out.entries.push(Entry {
            coordinate: fields[..2].join(":"),
            scope: scope.into(),
            version: fields.get(2).map(|s| s.to_string()),
            removable: (scope == "implementation" && fields.len() == 2).then_some(start..offset),
        });
    }
    ensure!(
        !inside && out.insert > 0,
        "Missing complete top-level dependencies block"
    );
    let ambiguous =
        depth != 0 || source.contains("/*") || source.contains("\"\"\"") || source.contains("'''");
    out.partial |= ambiguous;
    if boot_plugins != 1 || ambiguous {
        out.boot = None;
    }
    Ok(out)
}

fn read_build(dir: &Path) -> Result<(std::path::PathBuf, String, Block)> {
    let mut files = Vec::new();
    for name in ["pom.xml", "build.gradle", "build.gradle.kts"] {
        let path = dir.join(name);
        match path.symlink_metadata() {
            Ok(meta) => {
                ensure!(
                    meta.is_file() && meta.len() <= 4 << 20,
                    "Expected a regular build file up to 4 MiB"
                );
                files.push(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    ensure!(
        files.len() == 1,
        "Expected exactly one pom.xml, build.gradle or build.gradle.kts in the project directory"
    );
    let file = files.remove(0);
    let source = fs::read_to_string(&file)?;
    let block = if file.ends_with("pom.xml") {
        maven(&source)?
    } else {
        gradle(&source)?
    };
    Ok((file, source, block))
}

pub fn run(action: Action) -> Result<()> {
    let (path, source, block) = read_build(Path::new(""))?;
    let file = path.as_path();
    println!("{} (direct declarations only)", file.display());
    if matches!(action, Action::Inspect) {
        for entry in block.entries {
            println!("{} {}", entry.scope.escape_default(), entry.coordinate);
        }
        if block.partial {
            println!("Partial result: unsupported syntax or layout. Editing disabled.");
        }
        return Ok(());
    }
    let mut edit = match action {
        Action::Updates => return updates::run(&block),
        Action::Edit(edit) => edit,
        query => return catalog::query(&block, query),
    };
    ensure!(
        !block.partial,
        "Unsupported syntax or layout. No changes made."
    );
    if edit.add && !edit.coordinate.contains(':') {
        edit.coordinate = catalog::resolve(&block, &edit.coordinate)?;
    }
    let (group, artifact) = parts(&edit.coordinate)?;
    let matches: Vec<_> = block
        .entries
        .iter()
        .filter(|e| e.coordinate == edit.coordinate)
        .collect();
    let mut updated = source.clone();
    if edit.add {
        ensure!(matches.is_empty(), "Dependency already declared");
        let nl = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let indent = if block.indent.is_empty() {
            "\t"
        } else {
            &block.indent
        };
        let coord = &edit.coordinate;
        let declaration = match file.to_str().unwrap() {
            "pom.xml" => format!(
                "{pad}<dependency>{nl}\
                 {pad}{indent}<groupId>{group}</groupId>{nl}\
                 {pad}{indent}<artifactId>{artifact}</artifactId>{nl}\
                 {pad}</dependency>{nl}",
                pad = indent.repeat(2)
            ),
            "build.gradle" => format!("{indent}implementation '{coord}'{nl}"),
            _ => format!("{indent}implementation(\"{coord}\"){nl}"),
        };
        println!("Requires an already managed version.");
        for line in declaration.lines() {
            println!("+ {line}");
        }
        updated.insert_str(block.insert, &declaration);
    } else {
        ensure!(
            matches.len() == 1,
            "Expected one matching direct dependency"
        );
        let range = matches[0].removable.clone().context(
            "Only plain versionless compile or implementation declarations can be removed",
        )?;
        for line in source[range.clone()].lines() {
            println!(
                "- {}",
                line.replace(|c: char| c.is_control() && c != '\t', "?")
            );
        }
        updated.replace_range(range, "");
    }
    if edit.apply {
        let mut temp = tempfile::NamedTempFile::new_in(".")?;
        temp.write_all(updated.as_bytes())?;
        temp.as_file()
            .set_permissions(file.metadata()?.permissions())?;
        ensure!(
            fs::read_to_string(file)? == source,
            "Build file changed during edit"
        );
        temp.persist(file)?;
        println!("Saved {}", file.display());
    } else {
        println!("Preview only. Use --apply to save.");
    }
    Ok(())
}
