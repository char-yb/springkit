use super::{Action, Block, Entry, valid};
use crate::initializr::{Api, Catalog, Dependency};
use anyhow::{Context, Result, ensure};
use std::time::Duration;

pub(super) fn boot_version(block: &Block) -> Result<&str> {
    let message = "Expected a literal Spring Boot version (X.Y.Z) in the Maven starter parent or Gradle plugins block";
    let version = block.boot.as_deref().context(message)?;
    let mut components = version.split('.');
    ensure!(
        components.clone().count() == 3
            && components.all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        message
    );
    Ok(version)
}

fn load(version: &str) -> Result<(Api, Catalog)> {
    println!("Spring Boot {version} · Initializr catalog");
    fetch(version)
}

pub(super) fn fetch(version: &str) -> Result<(Api, Catalog)> {
    let api = Api::new("https://start.spring.io".into(), Duration::from_secs(15))?;
    let catalog = api
        .catalog(version)
        .context("Cannot verify this Spring Boot version. No fallback version was used")?;
    Ok((api, catalog))
}

impl Dependency {
    pub(super) fn coordinate(&self) -> String {
        format!("{}:{}", self.group_id, self.artifact_id)
    }

    fn simple_starter(&self) -> bool {
        self.group_id == "org.springframework.boot"
            && self.artifact_id.starts_with("spring-boot-starter-")
            && self.scope == "compile"
            && self.bom.is_none()
            && self.repository.is_none()
            && self.version.is_none()
    }
}

fn lookup<'a>(catalog: &'a Catalog, id: &str) -> Result<&'a Dependency> {
    catalog.dependencies.get(id).context(
        "ID not offered for this Spring Boot version. Check spelling with springkit deps search",
    )
}

pub(super) fn resolve(block: &Block, id: &str) -> Result<String> {
    ensure!(valid(id), "Expected an Initializr ID or group:artifact");
    let version = boot_version(block)?;
    ensure!(
        block.managed,
        "ID editing requires the Boot starter parent or the Gradle dependency management plugin"
    );
    let (_, catalog) = load(version)?;
    let dep = lookup(&catalog, id)?;
    ensure!(
        dep.simple_starter(),
        "Only simple compile-scope Boot starters support ID editing. Review scope, BOM and plugin requirements with springkit deps check"
    );
    println!(
        "Adding the main starter only. Review test dependencies and configuration separately."
    );
    Ok(dep.coordinate())
}

fn review(entry: &Entry, catalog: &Catalog) -> String {
    let Some((id, dep)) = catalog
        .dependencies
        .iter()
        .find(|(_, d)| d.coordinate() == entry.coordinate)
    else {
        return "not in catalog · unverified".into();
    };
    if let Some(pin) = &entry.version {
        if !valid(pin) || !pin.starts_with(|c: char| c.is_ascii_digit()) {
            return format!("{id} · explicit version unverified");
        }
        let expected = if dep.simple_starter() {
            Some(&catalog.boot_version)
        } else {
            dep.version.as_ref()
        };
        return match expected {
            Some(v) if pin != v => format!(
                "{id} · version differs: {} vs {}",
                pin.escape_default(),
                v.escape_default()
            ),
            Some(_) => format!("{id} · version matches"),
            None => format!("{id} · explicit version unverified"),
        };
    }
    if dep.simple_starter() {
        return format!(
            "{id} · offered · expected {} (resolution unverified)",
            catalog.boot_version
        );
    }
    format!("{id} · offered · resolved version unverified")
}

fn matches_query(name: &str, coordinate: &str, query: &str) -> bool {
    name.to_lowercase().contains(query) || coordinate.to_lowercase().contains(query)
}

pub(super) fn query(block: &Block, action: Action) -> Result<()> {
    let (api, catalog) = load(boot_version(block)?)?;
    match action {
        Action::Search(query) => {
            let query = query.to_lowercase();
            let mut found = false;
            for (category, item) in api.metadata()?.catalog {
                let dep = catalog.dependencies.get(&item.id);
                let coordinate = dep.map(Dependency::coordinate).unwrap_or_default();
                let name = format!("{}  {}  [{category}]", item.id, item.name);
                if !matches_query(&name, &coordinate, &query) {
                    continue;
                }
                found = true;
                let status = match dep {
                    Some(d) if d.simple_starter() && block.managed && !block.partial => {
                        "offered · ID edit"
                    }
                    Some(_) => "offered · manual review",
                    None => "not offered",
                };
                println!(
                    "{}  {status}  {}",
                    name.escape_debug(),
                    coordinate.escape_debug()
                );
            }
            if !found {
                println!("No matches.");
            }
        }
        Action::Check(Some(id)) => {
            let dep = lookup(&catalog, &id)?;
            println!(
                "Offered: {}  scope={}",
                dep.coordinate().escape_debug(),
                dep.scope.escape_debug()
            );
            for (label, value) in [
                ("BOM", &dep.bom),
                ("repository", &dep.repository),
                ("version", &dep.version),
            ] {
                if let Some(value) = value {
                    println!("{label}: {}", value.escape_debug());
                }
            }
            if !dep.simple_starter() || !block.managed || block.partial {
                println!("Manual review required. ID editing is unavailable.");
            }
            for entry in block
                .entries
                .iter()
                .filter(|e| e.coordinate == dep.coordinate())
            {
                println!(
                    "Already declared ({}): {}",
                    entry.scope.escape_debug(),
                    review(entry, &catalog)
                );
            }
        }
        Action::Check(None) => {
            for entry in &block.entries {
                println!("{}  {}", entry.coordinate, review(entry, &catalog));
            }
            if block.partial {
                println!("Partial result: unsupported declarations skipped.");
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deps::{gradle, maven};

    fn sample() -> Catalog {
        serde_json::from_str(r#"{
          "bootVersion":"4.2.1",
          "dependencies":{
            "web":{"groupId":"org.springframework.boot","artifactId":"spring-boot-starter-webmvc","scope":"compile"},
            "extra":{"groupId":"org.springframework.boot","artifactId":"spring-boot-starter-extra","scope":"compile","bom":"extra"},
            "driver":{"groupId":"org.example","artifactId":"driver","scope":"runtime"}
          }
        }"#).unwrap()
    }

    #[test]
    fn read_boot_only_from_the_project_parent_or_plugin() {
        let pom = maven("<project><parent><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-parent</artifactId><version>4.2.1</version></parent><version>1.0.0</version>\n<dependencies>\n</dependencies></project>").unwrap();
        assert_eq!(boot_version(&pom).unwrap(), "4.2.1");
        for plugin in [
            "id 'org.springframework.boot' version '4.2.1'",
            "id(\"org.springframework.boot\") version \"4.2.1\"",
        ] {
            let build = format!(
                "plugins {{\n{plugin}\nid 'io.spring.dependency-management' version '1.1.7'\n}}\ndependencies {{\n}}\n"
            );
            let block = gradle(&build).unwrap();
            assert_eq!(boot_version(&block).unwrap(), "4.2.1");
            assert!(block.managed);
            for value in ["4.2", "4.2.1-SNAPSHOT", "4.2.+", "4.2.1' apply false //"] {
                assert!(boot_version(&gradle(&build.replace("4.2.1", value)).unwrap()).is_err());
            }
        }
    }

    #[test]
    fn search_and_edit_policy_distinguish_offered_from_editable() {
        let catalog = sample();
        let web = lookup(&catalog, "web").unwrap();
        for query in ["spring web", "webmvc", "[web]"] {
            assert!(matches_query(
                "web  Spring Web  [Web]",
                &web.coordinate(),
                query
            ));
        }
        assert!(!matches_query("web", &web.coordinate(), "kafka"));
        assert!(web.simple_starter());
        assert!(!lookup(&catalog, "extra").unwrap().simple_starter());
        assert!(!lookup(&catalog, "driver").unwrap().simple_starter());
        assert!(lookup(&catalog, "unknown").is_err());
    }

    #[test]
    fn report_only_comparable_versions_as_matching_or_different() {
        let catalog = sample();
        let mut entry = Entry {
            coordinate: catalog.dependencies["web"].coordinate(),
            scope: "compile".into(),
            version: None,
            removable: None,
        };
        assert!(review(&entry, &catalog).contains("expected 4.2.1"));
        for (version, status) in [
            ("4.2.1", "matches"),
            ("4.1.0", "differs"),
            ("${web.version}", "unverified"),
        ] {
            entry.version = Some(version.into());
            assert!(review(&entry, &catalog).contains(status));
        }
        entry.coordinate = "private:library".into();
        assert!(review(&entry, &catalog).contains("not in catalog"));
    }
}
