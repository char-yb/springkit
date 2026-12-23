//! Match published release lines by Maven package identity, never by display name.
use super::{Client, Draft, Package, Result, Setting, request};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc, time::Duration};

#[derive(Default, Clone)]
pub(crate) struct Catalog(Arc<BTreeMap<String, Arc<[Release]>>>);

#[derive(Deserialize)]
struct Products {
    result: Vec<Product>,
}
#[derive(Deserialize)]
struct Product {
    identifiers: Vec<Identifier>,
    releases: Vec<Release>,
}
#[derive(Deserialize)]
struct Identifier {
    id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    name: String,
    is_lts: Option<bool>,
    is_eol: Option<bool>,
    is_maintained: Option<bool>,
}

impl Catalog {
    pub fn load() -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(6))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Self::parse(&request(
            client.get("https://endoflife.date/api/v1/products/full"),
        )?)
    }

    fn parse(bytes: &[u8]) -> Result<Self> {
        let products: Products = serde_json::from_slice(bytes)?;
        let mut index = BTreeMap::new();
        for product in products.result {
            let releases: Arc<[_]> = product.releases.into();
            for identifier in product.identifiers {
                if let Some(name) = identifier.id.strip_prefix("pkg:maven/") {
                    index.insert(name.replace('/', ":"), releases.clone());
                }
            }
        }
        Ok(Self(Arc::new(index)))
    }

    fn releases(&self, name: &str) -> Option<&[Release]> {
        let canonical = match name.split_once(':')?.0 {
            "org.springframework.boot" => "org.springframework.boot:spring-boot",
            "org.jetbrains.kotlin" => "org.jetbrains.kotlin:kotlin-stdlib",
            _ => name,
        };
        self.0.get(canonical).map(AsRef::as_ref)
    }

    fn status(&self, name: &str, version: &str) -> &'static str {
        if !version
            .split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        {
            return "LTS unknown";
        }
        let release = self.releases(name).and_then(|releases| {
            releases
                .iter()
                .filter(|r| {
                    version == r.name
                        || version
                            .strip_prefix(&r.name)
                            .is_some_and(|tail| tail.starts_with('.'))
                })
                .max_by_key(|r| r.name.len())
        });
        match release {
            Some(r) if r.is_eol == Some(true) || r.is_maintained == Some(false) => "EOL",
            Some(r)
                if r.is_lts == Some(true)
                    && r.is_eol == Some(false)
                    && r.is_maintained == Some(true) =>
            {
                "LTS"
            }
            Some(r) if r.is_lts == Some(false) => "not marked LTS",
            _ => "LTS unknown",
        }
    }

    pub fn prefer_boot_lts(&self, draft: &mut Draft) {
        if let Some(field) = draft
            .fields
            .iter_mut()
            .find(|f| f.key == Setting::BootVersion)
        {
            let active =
                |id: &str| self.status("org.springframework.boot:spring-boot", id) == "LTS";
            if field.choices.iter().any(|v| active(&v.id)) {
                field.choices.retain(|v| active(&v.id));
                if !field.value.is_empty() && !active(&field.value) {
                    field.value = field
                        .choices
                        .iter()
                        .max_by_key(|v| {
                            v.id.split('.')
                                .filter_map(|s| s.parse::<u32>().ok())
                                .collect::<Vec<_>>()
                        })
                        .map(|v| v.id.clone())
                        .unwrap_or_default();
                }
            }
        }
    }

    pub(super) fn describe(&self, p: &Package) -> String {
        format!(
            "[{}] {} {}",
            self.status(&p.name, &p.version),
            p.name,
            p.version
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_matching_active_release_lines_qualify() {
        let data=br#"{"result":[{"identifiers":[{"id":"pkg:maven/org.springframework.boot/spring-boot"}],"releases":[{"name":"4.1","isLts":true,"isEol":false,"isMaintained":true},{"name":"3.5","isLts":true,"isEol":true}]}]}"#;
        let catalog = Catalog::parse(data).unwrap();
        let name = "org.springframework.boot:spring-boot";
        assert_eq!(catalog.status(name, "4.1.3"), "LTS");
        assert_eq!(catalog.status(name, "4.10.1"), "LTS unknown");
        assert_eq!(catalog.status(name, "4.1.3-SNAPSHOT"), "LTS unknown");
        assert_eq!(catalog.status(name, "3.5.2"), "EOL");
        assert_eq!(
            catalog.status("org.example:spring-boot", "4.1.3"),
            "LTS unknown"
        );
    }
}
