//! crustpack.store: turning a package name into somewhere to fetch it from.
//!
//! The index is one JSON file listing every published package, its repository
//! and its release tags. It holds no code — a package lives in its author's
//! own repository — so all this does is look a name up and hand back the Git
//! URL and tag that `crust pkg add` writes into `crust.yaml`.
//!
//! Nothing else needs it: once the entry is in the manifest, `crust pkg get`
//! and every build after it go straight to Git. A registry that is down can
//! stop you finding a new package; it can never stop a project building.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

/// Where the index lives when nothing says otherwise. It is a file in the
/// framework's own repository, so there is no server to keep running.
pub const DEFAULT_REGISTRY: &str =
    "https://raw.githubusercontent.com/MSatyam-Mishra/crust/master/crustpack.store/app/web/index.json";

/// How long a downloaded index is reused before asking again.
const FRESH_FOR: Duration = Duration::from_secs(60 * 60);

#[derive(Deserialize, Debug)]
pub struct Index {
    #[allow(dead_code)]
    pub version: u32,
    #[serde(default)]
    pub packages: Vec<Package>,
}

#[derive(Deserialize, Debug, Clone)]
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
}

#[derive(Deserialize, Debug, Clone)]
pub struct Release {
    pub version: String,
    /// What Cargo checks out. `None` only for a package inside the SDK.
    #[serde(default)]
    pub tag: Option<String>,
}

impl Package {
    /// The newest release, or the one asked for by version.
    pub fn release(&self, wanted: Option<&str>) -> Option<&Release> {
        match wanted {
            // A constraint like `^0.2.0` is a Cargo idea, not a tag; only an
            // exact version picks a particular release out of the index.
            Some(version) => self.versions.iter().find(|r| r.version == version.trim_start_matches('=')),
            None => self.versions.iter().find(|r| r.version == self.latest).or_else(|| self.versions.first()),
        }
    }

    /// The URL Cargo clones from — the repository, with the `.git` Cargo wants.
    pub fn git_url(&self) -> String {
        let url = self.repository.trim_end_matches('/');
        if url.ends_with(".git") {
            url.to_string()
        } else {
            format!("{url}.git")
        }
    }

    /// What goes under this package's name in `crust.yaml`.
    pub fn manifest_entry(&self, release: &Release) -> String {
        if self.sdk {
            return "\n    sdk: crust".to_string();
        }
        let tag = release.tag.as_deref().unwrap_or(&release.version);
        format!("\n    git: {}\n    tag: {}", self.git_url(), tag)
    }

    /// How this package is written in a search result.
    pub fn summary(&self) -> String {
        let mut line = format!("{} {}", self.name, self.latest);
        if self.sdk {
            line.push_str(" (ships with the SDK)");
        }
        line
    }
}

/// The index URL: `CRUSTPACK_REGISTRY` if it is set, the default otherwise.
/// A `file://` URL, or a plain path, reads from disk — which is how a fork or
/// a company's own index is used, and how the tests run without a network.
pub fn url() -> String {
    std::env::var("CRUSTPACK_REGISTRY").unwrap_or_else(|_| DEFAULT_REGISTRY.to_string())
}

/// Where the downloaded copy is kept, so a second `crust pkg add` in the same
/// hour costs nothing.
fn cache_path() -> PathBuf {
    let name = "crustpack-index.json";
    if let Some(sdk) = crate::manifest::sdk_path() {
        // crates/crust -> crates -> the SDK root, where bin/cache already is.
        if let Some(root) = sdk.parent().and_then(|p| p.parent()) {
            let cache = root.join("bin").join("cache");
            if cache.is_dir() {
                return cache.join(name);
            }
        }
    }
    std::env::temp_dir().join(name)
}

fn read_local(url: &str) -> Option<Result<String>> {
    let path = url.strip_prefix("file://").map(|rest| {
        // file:///C:/x on Windows, file:///srv/x elsewhere.
        let trimmed = rest.trim_start_matches('/');
        if trimmed.chars().nth(1) == Some(':') {
            PathBuf::from(trimmed)
        } else {
            PathBuf::from(rest)
        }
    });
    let path = match path {
        Some(path) => path,
        None if url.starts_with("http://") || url.starts_with("https://") => return None,
        None => PathBuf::from(url),
    };
    Some(std::fs::read_to_string(&path).with_context(|| format!("could not read the index at {}", path.display())))
}

fn download(url: &str) -> Result<String> {
    let response = ureq::get(url).call().with_context(|| format!("could not reach {url}"))?;
    let status = response.status();
    if !status.is_success() {
        bail!("{url} answered {status}");
    }
    response.into_body().read_to_string().context("the index did not come back as text")
}

/// The package index, downloaded or taken from the last copy.
///
/// `refresh` asks again even if the copy on disk is recent. A failed download
/// falls back to that copy with a word about it, because a flaky network is a
/// worse reason to stop than a slightly old list of packages.
pub fn fetch(refresh: bool) -> Result<Index> {
    let url = url();
    if let Some(local) = read_local(&url) {
        return parse(&local?);
    }

    let cache = cache_path();
    if !refresh {
        if let Ok(meta) = std::fs::metadata(&cache) {
            let fresh = meta.modified().ok().and_then(|at| SystemTime::now().duration_since(at).ok());
            if fresh.is_some_and(|age| age < FRESH_FOR) {
                if let Ok(text) = std::fs::read_to_string(&cache) {
                    if let Ok(index) = parse(&text) {
                        return Ok(index);
                    }
                }
            }
        }
    }

    match download(&url) {
        Ok(text) => {
            let index = parse(&text)?;
            let _ = std::fs::create_dir_all(cache.parent().unwrap_or(&cache));
            let _ = std::fs::write(&cache, &text);
            Ok(index)
        }
        Err(error) => match std::fs::read_to_string(&cache).ok().and_then(|t| parse(&t).ok()) {
            Some(index) => {
                println!("crustpack.store could not be reached ({error}); using the copy from last time.");
                Ok(index)
            }
            None => Err(error),
        },
    }
}

fn parse(text: &str) -> Result<Index> {
    let index: Index = serde_json::from_str(text).context("the package index is not valid JSON")?;
    Ok(index)
}

/// Looks one package up by name. `Ok(None)` means the index was read and has
/// no such package, which is different from not being able to read it.
pub fn find(name: &str) -> Result<Option<Package>> {
    Ok(fetch(false)?.packages.into_iter().find(|p| p.name == name))
}

/// Everything whose name, description or tags mention `query`, best first.
pub fn search(query: &str) -> Result<Vec<Package>> {
    let query = query.trim().to_lowercase();
    let mut hits: Vec<(u8, Package)> = fetch(false)?
        .packages
        .into_iter()
        .filter_map(|package| {
            let rank = if package.name == query {
                0
            } else if package.name.contains(&query) {
                1
            } else if package.tags.iter().any(|t| t.to_lowercase() == query) {
                2
            } else if package.description.to_lowercase().contains(&query) {
                3
            } else if package.tags.iter().any(|t| t.to_lowercase().contains(&query)) {
                4
            } else {
                return None;
            };
            Some((rank, package))
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    Ok(hits.into_iter().map(|(_, package)| package).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = r#"{
      "version": 1,
      "generated": "2026-01-01T00:00:00Z",
      "packages": [
        {
          "name": "crust_charts",
          "description": "Charts for Crust: line, bar and pie.",
          "repository": "https://github.com/someone/crust_charts",
          "license": "MIT",
          "tags": ["charts", "dataviz"],
          "sdk": false,
          "latest": "0.2.1",
          "versions": [
            {"version": "0.2.1", "tag": "v0.2.1"},
            {"version": "0.2.0", "tag": "v0.2.0"}
          ],
          "readme_url": "https://example.invalid/README.md"
        },
        {
          "name": "shadcn_ui",
          "description": "shadcn/ui for Crust.",
          "repository": "https://github.com/MSatyam-Mishra/crust",
          "tags": ["ui", "design-system"],
          "sdk": true,
          "latest": "0.1.0",
          "versions": [{"version": "0.1.0", "tag": null}],
          "readme_url": "https://example.invalid/README.md"
        }
      ]
    }"#;

    fn index() -> Index {
        parse(INDEX).expect("the index parses")
    }

    fn charts() -> Package {
        index().packages.into_iter().find(|p| p.name == "crust_charts").unwrap()
    }

    #[test]
    fn a_package_becomes_a_git_entry_at_its_newest_tag() {
        let package = charts();
        let release = package.release(None).expect("a newest release");
        assert_eq!(release.version, "0.2.1");
        assert_eq!(
            package.manifest_entry(release),
            "\n    git: https://github.com/someone/crust_charts.git\n    tag: v0.2.1"
        );
    }

    #[test]
    fn an_older_version_can_be_asked_for_by_name() {
        let package = charts();
        let release = package.release(Some("0.2.0")).expect("the older release");
        assert_eq!(release.tag.as_deref(), Some("v0.2.0"));
        // A version that was never published is not silently the newest one.
        assert!(package.release(Some("9.9.9")).is_none());
    }

    #[test]
    fn a_package_that_ships_with_the_sdk_is_added_by_name_not_cloned() {
        let package = index().packages.into_iter().find(|p| p.name == "shadcn_ui").unwrap();
        let release = package.release(None).unwrap();
        assert_eq!(package.manifest_entry(release), "\n    sdk: crust");
    }

    #[test]
    fn the_git_url_gets_the_suffix_cargo_wants_and_keeps_one_it_has() {
        assert_eq!(charts().git_url(), "https://github.com/someone/crust_charts.git");
        let mut already = charts();
        already.repository = "https://github.com/someone/crust_charts.git".into();
        assert_eq!(already.git_url(), "https://github.com/someone/crust_charts.git");
    }

    #[test]
    fn a_file_url_reads_the_index_from_disk() {
        // This is how a fork, a company index, or a test uses its own list.
        let dir = std::env::temp_dir().join(format!("crustpack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index.json");
        std::fs::write(&path, INDEX).unwrap();
        let text = read_local(&format!("file:///{}", path.display().to_string().replace('\\', "/")))
            .expect("a file URL is local")
            .expect("and readable");
        assert!(text.contains("crust_charts"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_http_url_is_not_treated_as_a_path() {
        assert!(read_local("https://example.invalid/index.json").is_none());
        assert!(read_local("http://example.invalid/index.json").is_none());
    }
}
