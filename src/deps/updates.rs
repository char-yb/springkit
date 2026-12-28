//! Check published versions only. Never run a resolver or write to a build.
use super::{Block, parts};
use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use roxmltree::Document;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

fn numeric(value: &str) -> Option<Vec<u64>> {
    let mut nums = Vec::new();
    for part in value.split('.') {
        if nums.len() == 4 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        nums.push(part.parse().ok()?);
    }
    while nums.last() == Some(&0) && nums.len() > 1 {
        nums.pop();
    }
    Some(nums)
}

fn latest(xml: &str) -> Result<String> {
    let doc = Document::parse(xml)?;
    let mut node = doc.root_element();
    ensure!(node.has_tag_name("metadata"), "Expected Maven metadata");
    for key in ["versioning", "versions"] {
        node = node
            .children()
            .find(|n| n.has_tag_name(key))
            .context("Missing version list")?;
    }
    node.children()
        .filter(|n| n.has_tag_name("version"))
        .filter_map(|n| n.text().map(str::trim))
        .filter_map(|v| Some((numeric(v)?, v)))
        .max()
        .map(|(_, v)| v.to_owned())
        .context("No numeric releases")
}

fn url(coordinate: &str) -> Result<String> {
    let (group, artifact) = parts(coordinate)?;
    ensure!(
        coordinate.len() <= 400
            && !group.split('.').any(str::is_empty)
            && !matches!(artifact, "." | ".."),
        "Invalid Maven coordinate"
    );
    let path = group.replace('.', "/");
    Ok(format!(
        "https://repo.maven.apache.org/maven2/{path}/{artifact}/maven-metadata.xml"
    ))
}

fn fetch(client: &Client, coordinate: &str) -> Result<String> {
    let bytes = crate::security::request(client.get(url(coordinate)?))?;
    latest(std::str::from_utf8(&bytes)?)
}

pub(super) fn run(block: &Block) -> Result<()> {
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()?;
    let start = Instant::now();
    report(block, |name| {
        ensure!(
            start.elapsed() < Duration::from_secs(45),
            "Lookup time limit reached"
        );
        fetch(&client, name)
    })
}

fn report(block: &Block, mut lookup: impl FnMut(&str) -> Result<String>) -> Result<()> {
    println!("Maven Central · numeric releases only · compatibility unverified");
    if block.partial {
        println!("Partial build parse. Unsupported declarations omitted.");
    }
    let mut targets = BTreeSet::new();
    if let Some(version) = block.boot.as_deref() {
        targets.insert((
            "org.springframework.boot:spring-boot-dependencies",
            Some(version),
        ));
    } else {
        println!("Spring Boot: parent or plugin version unavailable");
    }
    for entry in &block.entries {
        targets.insert((entry.coordinate.as_str(), entry.version.as_deref()));
    }
    let (mut checked, mut newer, mut failed, mut skipped) = (0, 0, 0, 0);
    for (name, version) in targets {
        let Some(version) = version else {
            println!("{name}: no explicit version (check dependency management)");
            skipped += 1;
            continue;
        };
        let Some(current) = numeric(version) else {
            println!("{name}: skipped non-numeric version");
            skipped += 1;
            continue;
        };
        match lookup(name) {
            Ok(candidate) => {
                checked += 1;
                if numeric(&candidate).context("Invalid release")? > current {
                    println!("{name} {version} -> {candidate}");
                    newer += 1;
                } else {
                    println!("{name} {version}: no newer numeric release");
                }
            }
            Err(err) => {
                eprintln!("{name} {version}: unavailable ({err})");
                failed += 1;
            }
        }
    }
    println!("{checked} checked, {newer} newer, {skipped} skipped, {failed} failed");
    ensure!(failed == 0, "Some version checks failed. No changes made.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_preview_versions_and_compares_numbers() {
        let xml = "<metadata><versioning><versions><version>2.9.1</version><version>2.10.0</version><version>3.0.0-RC1</version><version>4-SNAPSHOT</version></versions></versioning></metadata>";
        assert_eq!(latest(xml).unwrap(), "2.10.0");
        assert_eq!(numeric("2.10"), numeric("2.10.0"));
        assert!(latest("<metadata/>").is_err());
        assert!(url("a..b:lib").is_err());
        assert!(url("org.example:..").is_err());
    }

    #[test]
    fn reports_partial_failure_and_checks_each_literal_once() {
        let block=super::super::gradle("plugins {\n id 'org.springframework.boot' version '3.4.1'\n}\ndependencies {\n implementation 'dev:one:1.1'\n testImplementation 'dev:one:1.1'\n implementation 'dev:two'\n}").unwrap();
        let mut seen = Vec::new();
        let result = report(&block, |name| {
            seen.push(name.to_owned());
            ensure!(name != "dev:one", "mock timeout");
            Ok("3.4.2".into())
        });
        assert!(result.is_err());
        assert_eq!(
            seen,
            [
                "dev:one",
                "org.springframework.boot:spring-boot-dependencies"
            ]
        );
    }
}
