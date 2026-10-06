//! The index the site reads, and the two requests it makes.
//!
//! `index.json` sits beside the page, so the whole site is one static folder.
//! A README comes from the author's own repository at the tag of the release
//! being shown, which is why the page and the version people install never
//! disagree.

use crust::widgets::*;
use serde::Deserialize;

/// Where the index is, relative to the page. A browser resolves that against
/// whatever the site is served from, so the same build works on a laptop and
/// on the real domain.
pub const INDEX_URL: &str = "index.json";

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Index {
    #[serde(default)]
    pub packages: Vec<Package>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Package {
    pub name: String,
    pub description: String,
    pub repository: String,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// True for a package the SDK already carries, which is added by name
    /// rather than cloned.
    #[serde(default)]
    pub sdk: bool,
    pub latest: String,
    #[serde(default)]
    pub versions: Vec<Release>,
    pub readme_url: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub tag: Option<String>,
}

impl Package {
    /// Whether this package answers to `query` — the same three places
    /// `crust pkg search` looks.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(&query)
            || self.description.to_lowercase().contains(&query)
            || self.tags.iter().any(|tag| tag.to_lowercase().contains(&query))
    }

    /// What `crust pkg add` will put in the reader's `crust.yaml`.
    pub fn manifest_entry(&self) -> String {
        if self.sdk {
            return format!("dependencies:\n  {}:\n    sdk: crust", self.name);
        }
        let tag = self
            .versions
            .first()
            .and_then(|release| release.tag.clone())
            .unwrap_or_else(|| format!("v{}", self.latest));
        let url = self.repository.trim_end_matches('/').trim_end_matches(".git");
        format!("dependencies:\n  {}:\n    git: {url}.git\n    tag: {tag}", self.name)
    }

    /// Everything before the file name, so a relative link in a README can be
    /// resolved against the repository it came from.
    pub fn readme_base(&self) -> String {
        match self.readme_url.rfind('/') {
            Some(at) => self.readme_url[..=at].to_string(),
            None => String::new(),
        }
    }
}

/// Reads the index. The error is the one to show, not one to log.
pub fn load() -> Task<Result<Index, String>> {
    Task::new(async {
        let response = Http::new().get(INDEX_URL).await.map_err(|e: HttpException| e.to_string())?;
        response.data_as::<Index>().map_err(|e| format!("the index could not be read: {e}"))
    })
}

/// Reads one package's README, straight from its repository.
pub fn readme(url: String) -> Task<Result<String, String>> {
    Task::new(async move {
        let response = Http::new()
            .get(url)
            .response_type(ResponseType::Plain)
            .await
            .map_err(|e: HttpException| e.to_string())?;
        if response.status_code >= 400 {
            return Err(format!("its repository answered {}", response.status_code));
        }
        Ok(response.text())
    })
}
