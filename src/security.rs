//! Conservative release policy and advisory checks for generated projects.
mod lifecycle;
pub(crate) use lifecycle::Catalog;
mod manifest;
mod osv;

use anyhow::{Context, Result, ensure};
use reqwest::blocking::{Client, RequestBuilder};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Read, time::Duration};

use crate::domain::{Draft, Setting};

// Oracle Java SE support roadmap. Do not infer future LTS releases by cadence.
pub fn java_status(id: &str) -> &'static str {
    match id.parse::<u32>() {
        Ok(8 | 11 | 17 | 21 | 25) => "LTS",
        Ok(9..=28) => "non-LTS",
        _ => "LTS unknown",
    }
}

pub fn prefer_lts(draft: &mut Draft) {
    let Some(java) = draft
        .fields
        .iter_mut()
        .find(|f| f.key == Setting::JavaVersion)
    else {
        return;
    };
    java.choices.retain(|item| java_status(&item.id) == "LTS");
    if !java.value.is_empty() && java_status(&java.value) != "LTS" {
        java.value = java
            .choices
            .iter()
            .max_by_key(|item| item.id.parse::<u32>().ok())
            .map(|item| item.id.clone())
            .unwrap_or_default();
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Package {
    name: String,
    version: String,
}

fn valid_part(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value.starts_with(|c: char| c.is_ascii_alphanumeric())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Package {
    fn new(name: &str, version: &str) -> Result<Self> {
        let (group, artifact) = name.split_once(':').context("Missing Maven coordinates")?;
        ensure!(
            valid_part(group) && valid_part(artifact) && valid_part(version),
            "Unresolved Maven coordinates"
        );
        Ok(Self {
            name: name.to_owned(),
            version: version.to_owned(),
        })
    }
}

pub(crate) fn request(req: RequestBuilder) -> Result<Vec<u8>> {
    const LIMIT: u64 = 4 << 20;
    let mut bytes = Vec::new();
    req.send()?
        .error_for_status()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "Metadata too large");
    Ok(bytes)
}

#[derive(Deserialize)]
struct Graph {
    nodes: Vec<Node>,
    #[serde(default)]
    error: String,
}
#[derive(Deserialize)]
struct Node {
    #[serde(rename = "versionKey")]
    key: Version,
    #[serde(default)]
    errors: Vec<String>,
}
#[derive(Deserialize)]
struct Version {
    name: String,
    version: String,
}

fn graph(client: &Client, root: &Package) -> Result<Vec<Package>> {
    let url = format!(
        "https://api.deps.dev/v3/systems/maven/packages/{}/versions/{}:dependencies",
        root.name.replace(':', "%3A"),
        root.version
    );
    let data: Graph = serde_json::from_slice(&request(client.get(url))?)?;
    ensure!(
        data.error.is_empty() && !data.nodes.is_empty() && data.nodes.len() <= 1000,
        "Incomplete graph"
    );
    let mut packages = Vec::new();
    for node in data.nodes {
        ensure!(node.errors.is_empty(), "Unresolved graph");
        packages.push(Package::new(&node.key.name, &node.key.version)?);
    }
    ensure!(packages.contains(root), "Wrong dependency graph");
    Ok(packages)
}

// A version found in another graph can still have unexplored children.
// Track expanded nodes separately from the OSV inventory.
fn walk_poms(
    roots: Vec<manifest::Edge>,
    all: &mut BTreeSet<Package>,
    load: impl Fn(&Package) -> Result<Vec<manifest::Edge>> + Sync,
) -> usize {
    const MAX_POMS: usize = 96;
    const PARALLEL: usize = 6;
    let mut queue = std::collections::VecDeque::from(roots);
    let mut seen: BTreeSet<_> = queue.iter().cloned().collect();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut failed = 0;
    let mut remaining = MAX_POMS;
    while !queue.is_empty() && remaining > 0 && std::time::Instant::now() < deadline {
        let count = queue.len().min(PARALLEL).min(remaining);
        remaining -= count;
        std::thread::scope(|scope| {
            let jobs: Vec<_> = queue
                .drain(..count)
                .map(|root| {
                    let load = &load;
                    scope.spawn(move || {
                        let children = load(&root.package)?;
                        Ok::<_, anyhow::Error>((root, children))
                    })
                })
                .collect();
            for job in jobs {
                let Ok(Ok((parent, children))) = job.join() else {
                    failed += 1;
                    continue;
                };
                for mut edge in children {
                    if parent.excludes(&edge.package.name) {
                        continue;
                    }
                    all.insert(edge.package.clone());
                    edge.exclusions.extend(parent.exclusions.iter().cloned());
                    if seen.insert(edge.clone()) {
                        queue.push_back(edge);
                    }
                }
            }
        });
    }
    failed + queue.len()
}

pub fn check(catalog: &Catalog, build: &str, boot: &str) -> Result<Vec<String>> {
    let client = Client::builder()
        .timeout(Duration::from_secs(7))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let mut warnings = Vec::new();
    let direct = manifest::resolve(build, boot, &client, &mut warnings)?;
    let mut all = direct.clone();
    let mut missing = Vec::new();
    // deps.dev resolves each root in isolation. These are candidates, not a
    // build-tool lockfile. Bound concurrency and report every coverage gap.
    // An isolated graph cannot represent exclusions inherited from the project.
    let roots: Vec<_> = manifest::roots(build, &direct)?
        .into_iter()
        .filter(|edge| {
            if edge.exclusions.is_empty() {
                true
            } else {
                missing.push(edge.clone());
                false
            }
        })
        .collect();
    for chunk in roots[..roots.len().min(32)].chunks(6) {
        std::thread::scope(|s| {
            let jobs: Vec<_> = chunk
                .iter()
                .map(|root| s.spawn(|| graph(&client, &root.package)))
                .collect();
            for (root, job) in chunk.iter().zip(jobs) {
                match job.join() {
                    Ok(Ok(packages)) => all.extend(packages),
                    _ => missing.push(root.clone()),
                }
            }
        });
    }
    let gaps = missing.len() + roots.len().saturating_sub(32);
    if gaps > 0 {
        let pending = walk_poms(missing, &mut all, |root| {
            manifest::published_children(&client, root)
        });
        warnings.push(format!(
            "Partial graphs for {gaps} roots. POM fallback checks explicit versions only."
        ));
        if pending > 0 {
            warnings.push(format!(
                "{pending} POMs unavailable or beyond the scan budget."
            ));
        }
    }
    let mut findings = Vec::new();
    let mut checked = 0;
    for batch in all.iter().take(2000).collect::<Vec<_>>().chunks(200) {
        if osv::scan(&client, batch, &mut findings).is_err() {
            findings.push("OSV check incomplete. Some advisories may be missing.".into());
            break;
        }
        checked += batch.len();
    }
    if all.len() > 2000 {
        findings.push("OSV query limit reached.".into());
    }
    if findings.is_empty() {
        findings.push(format!(
            "OSV: no advisories matched {checked} package versions."
        ));
    } else {
        findings.push("Transitive matches are candidates. Verify with the build resolver.".into());
    }
    findings.extend(warnings);
    findings.push("Release status from endoflife.date. Check exceptions before saving.".into());
    findings.extend(direct.iter().map(|p| catalog.describe(p)));
    if all.len() > direct.len() {
        findings.push("Possible transitive dependencies (individual Maven graphs):".into());
        findings.extend(
            all.difference(&direct)
                .take(2000)
                .map(|p| catalog.describe(p)),
        );
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_plugin_dependencies_across_publishers_once() {
        let package = |name, version| Package::new(name, version).unwrap();
        let plugin = package("org.springframework.boot:spring-boot-maven-plugin", "4.2.1");
        let platform = package(
            "org.springframework.boot:spring-boot-buildpack-platform",
            "4.2.1",
        );
        let compress = package("org.apache.commons:commons-compress", "1.27.1");
        let lang = package("org.apache.commons:commons-lang3", "3.16.0");
        let visited = std::sync::Mutex::new(BTreeSet::new());
        let mut all = BTreeSet::from([plugin.clone(), compress.clone()]);
        let result = walk_poms(vec![plugin.clone().into()], &mut all, |p| {
            assert!(visited.lock().unwrap().insert(p.clone()));
            Ok(if p == &plugin {
                vec![platform.clone().into()]
            } else if p == &platform {
                vec![compress.clone().into()]
            } else if p == &compress {
                vec![lang.clone().into()]
            } else {
                vec![platform.clone().into()]
            })
        });
        assert!(all.contains(&lang));
        assert_eq!(result, 0);
    }
}

#[cfg(test)]
mod direct_exclusion_tests {
    use super::*;
    #[test]
    fn project_exclusions_do_not_hide_an_alternate_path() {
        let root = Package::new("org.example:direct", "1").unwrap();
        let shared = Package::new("org.example:shared", "1").unwrap();
        let leaf = Package::new("org.example:leaf", "1").unwrap();
        let xml = r#"<project><dependencies><dependency><groupId>org.example</groupId><artifactId>direct</artifactId><exclusions><exclusion><groupId>org.example</groupId><artifactId>leaf</artifactId></exclusion></exclusions></dependency></dependencies></project>"#;
        let mut roots = manifest::roots(xml, &BTreeSet::from([root.clone()])).unwrap();
        let load = |p: &Package| {
            Ok(if p == &root {
                vec![shared.clone().into()]
            } else if p == &shared {
                vec![leaf.clone().into()]
            } else {
                vec![]
            })
        };
        let mut all = BTreeSet::new();
        walk_poms(roots.clone(), &mut all, load);
        assert!(all.contains(&shared) && !all.contains(&leaf));
        roots.push(shared.clone().into());
        walk_poms(roots, &mut all, load);
        assert!(all.contains(&leaf));
    }
}
