use super::{Client, Package, request, valid_part};
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Batch {
    results: Vec<Matches>,
}
#[derive(Deserialize)]
struct Matches {
    #[serde(default)]
    vulns: Vec<Advisory>,
    next_page_token: Option<String>,
}
#[derive(Deserialize)]
struct Advisory {
    id: String,
    #[serde(default)]
    aliases: Vec<String>,
}

fn report(
    data: &[u8],
    packages: &[&Package],
    findings: &mut Vec<String>,
    mut lookup: impl FnMut(&str) -> Result<Advisory>,
) -> Result<()> {
    let batch: Batch = serde_json::from_slice(data)?;
    ensure!(batch.results.len() == packages.len(), "Missing OSV results");
    let mut remaining = 20;
    for (package, result) in packages.iter().zip(batch.results) {
        if result.next_page_token.is_some() {
            findings.push(format!("Additional advisories for {}", package.name));
        }
        for advisory in result.vulns {
            ensure!(valid_part(&advisory.id), "Invalid advisory");
            let mut ids = advisory.id.clone();
            if remaining > 0 && !ids.starts_with("CVE-") {
                remaining -= 1;
                if let Ok(detail) = lookup(&ids)
                    && detail.id == ids
                {
                    for alias in detail
                        .aliases
                        .iter()
                        .filter(|a| a.starts_with("CVE-") && valid_part(a))
                    {
                        ids.push_str(" / ");
                        ids.push_str(alias);
                    }
                }
            }
            findings.push(format!("{ids}  {} {}", package.name, package.version));
        }
    }
    Ok(())
}

pub(super) fn scan(
    client: &Client,
    packages: &[&Package],
    findings: &mut Vec<String>,
) -> Result<()> {
    let queries: Vec<_> = packages
        .iter()
        .map(|p| json!({"package":{"name":p.name,"ecosystem":"Maven"},"version":p.version}))
        .collect();
    let bytes = request(
        client
            .post("https://api.osv.dev/v1/querybatch")
            .header("Content-Type", "application/json")
            .body(json!({"queries":queries}).to_string()),
    )?;
    report(&bytes, packages, findings, |id| {
        Ok(serde_json::from_slice(&request(
            client.get(format!("https://api.osv.dev/v1/vulns/{id}")),
        )?)?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_coordinates_and_cve_aliases() {
        let p = Package::new("example:lib", "1.0").unwrap();
        let mut lines = vec![];
        report(
            br#"{"results":[{"vulns":[{"id":"GHSA-demo"}]}]}"#,
            &[&p],
            &mut lines,
            |id| {
                Ok(Advisory {
                    id: id.into(),
                    aliases: vec!["CVE-2099-1234".into()],
                })
            },
        )
        .unwrap();
        assert_eq!(lines, ["GHSA-demo / CVE-2099-1234  example:lib 1.0"]);
        assert!(report(br#"{"results":[]}"#, &[&p], &mut lines, |_| unreachable!()).is_err());
    }
}
