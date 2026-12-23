//! Read the declarative subset emitted by Initializr. Never run a build tool.
use super::{BTreeSet, Client, Package, request, valid_part};
use anyhow::{Result, ensure};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

type Versions = BTreeMap<String, String>;

fn child<'a>(node: Node<'a, '_>, key: &str) -> &'a str {
    node.children()
        .find(|n| n.has_tag_name(key))
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
}

fn maven(xml: &str) -> Result<Versions> {
    let doc = Document::parse(xml)?;
    let root = doc.root_element();
    let properties = root.children().find(|n| n.has_tag_name("properties"));
    let mut versions = Versions::new();
    for node in root
        .descendants()
        .filter(|n| n.has_tag_name("dependency") || n.has_tag_name("plugin"))
    {
        let name = format!("{}:{}", child(node, "groupId"), child(node, "artifactId"));
        let raw = child(node, "version");
        let version = if let Some(key) = raw.strip_prefix("${").and_then(|s| s.strip_suffix('}')) {
            properties.map(|p| child(p, key)).unwrap_or("")
        } else {
            raw
        };
        versions.insert(name, version.to_owned());
    }
    Ok(versions)
}

fn gradle(source: &str, warnings: &mut Vec<String>) -> Versions {
    let mut versions = Versions::new();
    let mut in_dependencies = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with("dependencies {") {
            in_dependencies = true;
            continue;
        }
        if line == "}" {
            in_dependencies = false;
            continue;
        }
        let quoted: Vec<_> = line.split(['\'', '"']).skip(1).step_by(2).collect();
        if in_dependencies && !line.is_empty() {
            let mut found = false;
            for text in &quoted {
                let mut parts = text.split(':');
                if let (Some(group), Some(artifact)) = (parts.next(), parts.next()) {
                    versions.insert(
                        format!("{group}:{artifact}"),
                        parts.next().unwrap_or_default().to_owned(),
                    );
                    found = true;
                }
            }
            if !found {
                warnings.push("Unresolved Gradle dependency declaration.".into());
            }
        } else if line.contains(" version ")
            && let [id, version, ..] = quoted.as_slice()
        {
            let name = match *id {
                "org.springframework.boot" => "org.springframework.boot:spring-boot-gradle-plugin",
                "io.spring.dependency-management" => {
                    "io.spring.gradle:dependency-management-plugin"
                }
                _ if line.starts_with("kotlin(") || id.starts_with("org.jetbrains.kotlin.") => {
                    "org.jetbrains.kotlin:kotlin-gradle-plugin"
                }
                _ => {
                    warnings.push("Unresolved Gradle plugin.".into());
                    continue;
                }
            };
            versions.insert(name.into(), version.to_string());
        }
    }
    versions
}

fn managed(client: &Client, boot: &str) -> Result<Versions> {
    ensure!(valid_part(boot), "Invalid release identifier");
    let url = format!(
        "https://repo.maven.apache.org/maven2/org/springframework/boot/spring-boot-dependencies/{boot}/spring-boot-dependencies-{boot}.pom"
    );
    maven(std::str::from_utf8(&request(client.get(url))?)?)
}

fn version<'a>(name: &str, boot: &'a str, bom: &'a Versions) -> Option<&'a str> {
    if name.starts_with("org.springframework.boot:") {
        return Some(boot);
    }
    let key = match name {
        "org.jetbrains.kotlin:kotlin-reflect"
        | "org.jetbrains.kotlin:kotlin-test-junit5"
        | "org.jetbrains.kotlin:kotlin-stdlib" => "org.jetbrains.kotlin:kotlin-bom",
        "tools.jackson.module:jackson-module-kotlin" => "tools.jackson:jackson-bom",
        "com.fasterxml.jackson.module:jackson-module-kotlin" => "com.fasterxml.jackson:jackson-bom",
        "org.junit.platform:junit-platform-launcher"
            if bom
                .get("org.junit:junit-bom")
                .is_some_and(|v| v.starts_with("6.")) =>
        {
            "org.junit:junit-bom"
        }
        _ => name,
    };
    bom.get(key).map(String::as_str)
}

pub(super) fn resolve(
    build: &str,
    boot: &str,
    client: &Client,
    warnings: &mut Vec<String>,
) -> Result<BTreeSet<Package>> {
    let mut declared = if build.trim_start().starts_with('<') {
        maven(build)?
    } else {
        gradle(build, warnings)
    };
    if declared.is_empty() {
        warnings.push("No recognized build declarations.".into());
    }
    declared.insert("org.springframework.boot:spring-boot".into(), boot.into());
    let bom = if declared
        .iter()
        .any(|(key, value)| value.is_empty() && !key.starts_with("org.springframework.boot:"))
    {
        managed(client, boot).unwrap_or_default()
    } else {
        Versions::new()
    };
    let mut resolved = BTreeSet::new();
    for (name, explicit) in declared {
        let value = if explicit.is_empty() {
            version(&name, boot, &bom).unwrap_or_default()
        } else {
            &explicit
        };
        match Package::new(&name, value) {
            Ok(p) => {
                resolved.insert(p);
            }
            Err(_) => {
                let label: String = name
                    .chars()
                    .filter(|c| c.is_ascii_graphic())
                    .take(150)
                    .collect();
                warnings.push(format!("Version unresolved: {label}"));
            }
        }
    }
    Ok(resolved)
}

// Maven exclusions are inherited by descendants of one edge only.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Edge {
    pub package: Package,
    pub exclusions: BTreeSet<(String, String)>,
}

impl From<Package> for Edge {
    fn from(package: Package) -> Self {
        Self {
            package,
            exclusions: BTreeSet::new(),
        }
    }
}

impl Edge {
    fn read_exclusions(&mut self, node: Node<'_, '_>) {
        for exclusion in node
            .children()
            .filter(|n| n.has_tag_name("exclusions"))
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name("exclusion"))
        {
            self.exclusions.insert((
                child(exclusion, "groupId").into(),
                child(exclusion, "artifactId").into(),
            ));
        }
    }

    pub fn excludes(&self, name: &str) -> bool {
        let Some((group, artifact)) = name.split_once(':') else {
            return false;
        };
        self.exclusions
            .iter()
            .any(|(g, a)| (g == "*" || g == group) && (a == "*" || a == artifact))
    }
}

pub(super) fn roots(build: &str, direct: &BTreeSet<Package>) -> Result<Vec<Edge>> {
    let mut roots: Vec<_> = direct.iter().cloned().map(Edge::from).collect();
    if build.trim_start().starts_with('<') {
        let doc = Document::parse(build)?;
        for node in doc
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("dependencies"))
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name("dependency"))
        {
            let name = format!("{}:{}", child(node, "groupId"), child(node, "artifactId"));
            if let Some(edge) = roots.iter_mut().find(|e| e.package.name == name) {
                edge.read_exclusions(node);
            }
        }
    }
    Ok(roots)
}

// A newly published starter may be on Maven Central before deps.dev indexes
// its graph. Only use explicit runtime coordinates, never inherit a guessed version.
pub(super) fn published_children(client: &Client, root: &Package) -> Result<Vec<Edge>> {
    let (group, artifact) = root.name.split_once(':').expect("validated coordinates");
    let group = group.replace('.', "/");
    let version = &root.version;
    let url = format!(
        "https://repo.maven.apache.org/maven2/{group}/{artifact}/{version}/{artifact}-{version}.pom"
    );
    let bytes = request(client.get(url))?;
    children(std::str::from_utf8(&bytes)?)
}

fn children(xml: &str) -> Result<Vec<Edge>> {
    let doc = Document::parse(xml)?;
    let mut packages = Vec::new();
    for node in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("dependencies"))
        .flat_map(|n| n.children())
        .filter(|n| n.has_tag_name("dependency"))
    {
        if !matches!(child(node, "scope"), "" | "compile" | "runtime")
            || child(node, "optional") == "true"
        {
            continue;
        }
        let name = format!("{}:{}", child(node, "groupId"), child(node, "artifactId"));
        if let Ok(p) = Package::new(&name, child(node, "version")) {
            let mut edge = Edge::from(p);
            edge.read_exclusions(node);
            packages.push(edge);
        }
    }
    Ok(packages)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_bom_properties_and_gradle_coordinates() {
        let bom=maven(r#"<project><properties><demo.version>1.2.3</demo.version></properties><dependencyManagement><dependencies><dependency><groupId>org.demo</groupId><artifactId>api</artifactId><version>${demo.version}</version></dependency></dependencies></dependencyManagement></project>"#).unwrap();
        assert_eq!(version("org.demo:api", "4.0", &bom), Some("1.2.3"));
        let mut warnings = vec![];
        let deps = gradle(
            "dependencies {\nimplementation(\"org.demo:api\")\ntestImplementation 'org.demo:test:2'\n}",
            &mut warnings,
        );
        assert_eq!(deps["org.demo:test"], "2");
        assert!(deps["org.demo:api"].is_empty());
        assert!(warnings.is_empty());
    }
    #[test]
    fn fallback_only_uses_published_runtime_versions() {
        let xml = r#"<project><dependencies>
 <dependency><groupId>org.example</groupId><artifactId>lib</artifactId><version>1.2</version></dependency>
 <dependency><groupId>org.example</groupId><artifactId>test</artifactId><version>1.2</version><scope>test</scope></dependency>
 <dependency><groupId>org.example</groupId><artifactId>managed</artifactId></dependency>
 </dependencies></project>"#;
        assert_eq!(
            children(xml).unwrap(),
            [Edge::from(Package::new("org.example:lib", "1.2").unwrap())]
        );
    }
}

#[cfg(test)]
mod exclusion_tests {
    use super::*;
    #[test]
    fn exclusions_apply_only_to_the_declaring_path() {
        let xml = r#"<project><dependencies><dependency>
          <groupId>org.example</groupId><artifactId>intermediate</artifactId><version>1.0</version>
          <exclusions><exclusion><groupId>org.codehaus.plexus</groupId><artifactId>plexus-utils</artifactId></exclusion></exclusions>
        </dependency></dependencies></project>"#;
        let edge = children(xml).unwrap().pop().unwrap();
        assert!(edge.excludes("org.codehaus.plexus:plexus-utils"));
        assert!(!edge.excludes("org.apache.commons:commons-lang3"));
    }
}
