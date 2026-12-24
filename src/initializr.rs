mod metadata;
use crate::domain::{Draft, Form};
use anyhow::{Context, Result, bail, ensure};
pub(crate) use metadata::parse;
use reqwest::blocking::{Client, RequestBuilder};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    time::Duration,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub group_id: String,
    pub artifact_id: String,
    pub scope: String,
    pub bom: Option<String>,
    pub version: Option<String>,
    pub repository: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub boot_version: String,
    pub dependencies: BTreeMap<String, Dependency>,
}

#[derive(Clone)]
pub struct Api {
    base: String,
    client: Client,
}

impl Api {
    pub fn new(base: String, timeout: Duration) -> Result<Self> {
        Ok(Self {
            base,
            client: Client::builder()
                .timeout(timeout)
                .connect_timeout(Duration::from_secs(8))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("SpringKit/", env!("CARGO_PKG_VERSION")))
                .build()?,
        })
    }

    fn read(request: RequestBuilder, max: u64) -> Result<Vec<u8>> {
        let response = request.send().map_err(|e| {
            if e.is_timeout() {
                anyhow::anyhow!("Request timed out")
            } else {
                anyhow::anyhow!("Connection failed: {e:#}")
            }
        })?;
        let status = response.status();
        let mut bytes = Vec::new();
        response
            .take(if status.is_success() { max + 1 } else { 8192 })
            .read_to_end(&mut bytes)
            .context("Download interrupted")?;
        ensure!(bytes.len() as u64 <= max, "Download too large");
        if !status.is_success() {
            let json = serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            let message = json["message"]
                .as_str()
                .or_else(|| json["detail"].as_str())
                .unwrap_or(&text);
            let safe: String = message
                .chars()
                .filter(|c| !c.is_control())
                .take(240)
                .collect();
            bail!("HTTP {status}: {safe}");
        }
        Ok(bytes)
    }

    pub fn metadata(&self) -> Result<Draft> {
        parse(&Self::read(
            self.client
                .get(format!("{}/", self.base))
                .header("Accept", "application/vnd.initializr.v2.3+json"),
            4 << 20,
        )?)
    }

    fn dependency_data(&self, boot: &str) -> Result<Vec<u8>> {
        Self::read(
            self.client
                .get(format!("{}/dependencies", self.base))
                .query(&[("bootVersion", boot)]),
            4 << 20,
        )
    }

    pub fn catalog(&self, boot: &str) -> Result<Catalog> {
        let catalog: Catalog = serde_json::from_slice(&self.dependency_data(boot)?)
            .context("Invalid Initializr catalog")?;
        ensure!(
            catalog.boot_version == boot && !catalog.dependencies.is_empty(),
            "Missing catalog for the requested Spring Boot version"
        );
        Ok(catalog)
    }

    pub fn dependencies(&self, boot: &str) -> Result<BTreeSet<String>> {
        #[derive(Deserialize)]
        struct Map {
            dependencies: BTreeMap<String, serde::de::IgnoredAny>,
        }
        let bytes = self.dependency_data(boot)?;
        Ok(serde_json::from_slice::<Map>(&bytes)
            .context("Invalid dependency data")?
            .dependencies
            .into_keys()
            .collect())
    }

    pub fn generate(&self, form: &Form) -> Result<Vec<u8>> {
        Self::read(
            self.client
                .post(format!("{}/starter.zip", self.base))
                .form(form),
            32 << 20,
        )
    }
}
