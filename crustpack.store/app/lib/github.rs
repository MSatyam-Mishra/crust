//! Signing in to GitHub from the browser, and submitting a package from it.
//!
//! This is the same thing `crust pkg login` and `crust pkg publish --submit`
//! do, for someone who would rather not install the command first: the index
//! is a file in a git repository, so submitting is a fork, a commit and a pull
//! request, and all three can be made from a page.
//!
//! **Why the device flow and not a "Sign in with GitHub" redirect.** A redirect
//! comes back with `?code=` in the URL, and a Crust web app cannot read the
//! page's URL yet — so there would be nothing to read the code out of. The
//! device flow needs no redirect at all: the page shows a code, you type it
//! into github.com, and the page asks for the token. It also needs no client
//! secret, so nothing has to be kept anywhere.
//!
//! **Why there is a proxy at all.** github.com's two sign-in endpoints send no
//! CORS headers, so a browser will not let a page read their answers. One
//! serverless function ([`api/github.mjs`](../../api/github.mjs)) forwards those
//! two requests and nothing else. The API itself (`api.github.com`) does send
//! CORS headers, so everything after the sign-in goes straight from the page.

use shadcn_ui::*;

/// The serverless function that forwards the two sign-in requests.
pub const PROXY: &str = "/api/github";
pub const API: &str = "https://api.github.com";

/// The index this submits to, and where in it an entry goes. These match
/// `crates/crust_cli/src/github.rs`; both have to change together.
pub const UPSTREAM_OWNER: &str = "MSatyam-Mishra";
pub const UPSTREAM_REPO: &str = "crust";
pub const UPSTREAM_BRANCH: &str = "master";
pub const PACKAGES_DIR: &str = "crustpack.store/packages";

/// The code to type into github.com, and what to type it into.
#[derive(Clone, Debug)]
pub struct Device {
    pub user_code: String,
    pub verification_uri: String,
    device_code: String,
    interval: u64,
}

/// Who signed in, and what to act as them with.
#[derive(Clone, Debug)]
pub struct Session {
    pub login: String,
    pub token: String,
}

/// Any status at all comes back as a response rather than an error: GitHub puts
/// the reason a request failed in the body, and that is the only thing worth
/// showing someone whose submission just failed.
fn any_status() -> Options {
    Options::new().validate_status(|_| true)
}

async fn post_json(url: &str, body: serde_json::Value) -> Result<(u16, serde_json::Value), String> {
    let response = Http::new()
        .post(url.to_string())
        .options(any_status())
        .header("Accept", "application/json")
        .json(&body)
        .await
        .map_err(|e: HttpException| e.to_string())?;
    Ok((response.status_code, response.data.clone()))
}

async fn api(token: &str, method: &str, path: &str, body: Option<serde_json::Value>) -> Result<(u16, serde_json::Value), String> {
    let http = Http::new();
    let url = format!("{API}{path}");
    let request = match method {
        "GET" => http.get(url),
        "POST" => http.post(url),
        "PUT" => http.put(url),
        other => return Err(format!("unsupported method {other}")),
    };
    let request = request
        .options(any_status())
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("Authorization", format!("Bearer {token}"));
    let request = match body {
        Some(body) => request.json(&body),
        None => request,
    };
    let response = request.await.map_err(|e: HttpException| e.to_string())?;
    Ok((response.status_code, response.data.clone()))
}

/// What GitHub said went wrong, as a sentence worth showing.
fn why(status: u16, body: &serde_json::Value) -> String {
    let message = body.get("message").and_then(|m| m.as_str()).unwrap_or("no reason given");
    match status {
        401 => format!("{message} — the sign-in has expired; sign in again"),
        403 => format!("{message} — this sign-in may not be allowed to open pull requests"),
        404 => format!("{message} — or the index is not public yet"),
        _ => format!("{message} (HTTP {status})"),
    }
}

/// Signs in: asks for a code, hands it to `show_code`, waits for it to be
/// approved, and reports the outcome to `done`.
///
/// It reports through callbacks rather than handing back a [`Task`] because
/// there are two things to report at two different times, and because the
/// second one has to *change* what the page shows. A `FutureBuilder` could
/// only render the result, and asking for a rebuild from inside one is a
/// rebuild in the middle of a rebuild, which never arrives.
///
/// Nothing needs to be kept alive for this to finish: a spawned future lives
/// on the runtime, not on its handle.
pub fn sign_in(show_code: impl Fn(Device) + 'static, done: impl Fn(Result<Session, String>) + 'static) {
    crust::runtime::spawn(async move {
        done(sign_in_inner(show_code).await);
    });
}

async fn sign_in_inner(show_code: impl Fn(Device) + 'static) -> Result<Session, String> {
    {
        let (status, start) = post_json(&format!("{PROXY}?action=device"), serde_json::json!({})).await?;
        if status != 200 {
            let error = start.get("error_description").or_else(|| start.get("error")).and_then(|e| e.as_str());
            return Err(match error {
                Some(error) => format!("GitHub would not start the sign-in: {error}"),
                // The one the site's own operator sees: the function has no
                // client id, so there is no app to sign in to.
                None if status == 501 => {
                    "this site is not set up to sign in to GitHub yet — publish with `crust pkg publish --submit`, \
                     or add the entry by hand."
                        .to_string()
                }
                None => format!("GitHub would not start the sign-in (HTTP {status})"),
            });
        }
        let device = Device {
            user_code: start["user_code"].as_str().unwrap_or_default().to_string(),
            verification_uri: start["verification_uri"]
                .as_str()
                .unwrap_or("https://github.com/login/device")
                .to_string(),
            device_code: start["device_code"].as_str().ok_or("GitHub sent no device code")?.to_string(),
            interval: start["interval"].as_u64().unwrap_or(5).max(1),
        };
        show_code(device.clone());

        let mut interval = device.interval;
        // GitHub's codes last fifteen minutes; stop there rather than polling
        // a tab someone walked away from forever.
        let deadline = 15 * 60 / interval.max(1);
        for _ in 0..deadline {
            crust::runtime::delayed(std::time::Duration::from_secs(interval)).await;
            let (_, body) = post_json(
                &format!("{PROXY}?action=token"),
                serde_json::json!({ "device_code": device.device_code }),
            )
            .await?;
            if let Some(token) = body["access_token"].as_str() {
                let login = account(token).await?;
                return Ok(Session { login, token: token.to_string() });
            }
            match body["error"].as_str().unwrap_or("") {
                "authorization_pending" => continue,
                // GitHub asking to be polled less often.
                "slow_down" => interval += body["interval"].as_u64().unwrap_or(5).max(1),
                "expired_token" => return Err("the code expired before it was approved — start again".into()),
                "access_denied" => return Err("the sign-in was refused".into()),
                other if !other.is_empty() => return Err(format!("GitHub refused the sign-in: {other}")),
                _ => continue,
            }
        }
        Err("the code expired before it was approved — start again".into())
    }
}

/// The account a token belongs to.
pub async fn account(token: &str) -> Result<String, String> {
    let (status, body) = api(token, "GET", "/user", None).await?;
    if status != 200 {
        return Err(format!("GitHub would not say who this is: {}", why(status, &body)));
    }
    Ok(body["login"].as_str().unwrap_or_default().to_string())
}

/// Where a submission ended up.
#[derive(Clone, Debug)]
pub struct Submission {
    pub url: String,
    /// True when this updated an entry that was already listed.
    pub update: bool,
}

/// Forks the index, commits the entry on a branch of the fork, and opens the
/// pull request — the same four steps `crust pkg publish --submit` takes.
///
/// The branch is cut from where *upstream* is rather than from the fork, since
/// a fork shares its objects with what it came from. A fork made months ago
/// and never updated still produces a clean request.
pub fn submit(session: Session, name: String, version: String, entry: String) -> Task<Result<Submission, String>> {
    Task::new(async move {
        let token = session.token;
        let me = session.login;
        let path = format!("{PACKAGES_DIR}/{name}.yaml");

        // 1. The fork. Forking something already forked is not an error.
        let (status, body) =
            api(&token, "POST", &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/forks"), Some(serde_json::json!({})))
                .await?;
        if !(status == 202 || status == 200) {
            return Err(format!("could not fork the index: {}", why(status, &body)));
        }
        let fork = format!("{me}/{UPSTREAM_REPO}");
        wait_for_fork(&token, &fork).await?;

        // 2. Where upstream is now.
        let (status, body) =
            api(&token, "GET", &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/git/ref/heads/{UPSTREAM_BRANCH}"), None)
                .await?;
        if status != 200 {
            return Err(format!("could not read the index: {}", why(status, &body)));
        }
        let base_sha = body["object"]["sha"].as_str().ok_or("the index has no commit on it")?.to_string();

        // 3. A branch in the fork, cut from that.
        let branch = format!("crustpack/{name}-{}", version.replace('+', "-"));
        let (status, body) = api(
            &token,
            "POST",
            &format!("/repos/{fork}/git/refs"),
            Some(serde_json::json!({ "ref": format!("refs/heads/{branch}"), "sha": base_sha })),
        )
        .await?;
        // 422 is "already there", which is what a retried submission hits.
        if !(status == 201 || status == 422) {
            return Err(format!("could not start a branch: {}", why(status, &body)));
        }

        // 4. The file. Something already listed is updated, which is what a
        //    new version of an existing package does.
        let (existing_status, existing) =
            api(&token, "GET", &format!("/repos/{fork}/contents/{path}?ref={branch}"), None).await?;
        let update = existing_status == 200;
        let mut file = serde_json::json!({
            "message": format!("{} {name} {version}", if update { "Update" } else { "Add" }),
            "content": base64(entry.as_bytes()),
            "branch": branch,
        });
        if let Some(sha) = existing["sha"].as_str() {
            file["sha"] = serde_json::Value::String(sha.to_string());
        }
        let (status, body) = api(&token, "PUT", &format!("/repos/{fork}/contents/{path}"), Some(file)).await?;
        if !(status == 200 || status == 201) {
            return Err(format!("could not write the entry: {}", why(status, &body)));
        }

        // 5. The pull request.
        let title = format!("{} {name} {version}", if update { "Update" } else { "Add" });
        let (status, body) = api(
            &token,
            "POST",
            &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/pulls"),
            Some(serde_json::json!({
                "title": title,
                "head": format!("{me}:{branch}"),
                "base": UPSTREAM_BRANCH,
                "body": format!(
                    "{} `{name}` {version} on crustpack.store.\n\nSubmitted from crustpack.store.\n",
                    if update { "Updating" } else { "Adding" }
                ),
                "maintainer_can_modify": true,
            })),
        )
        .await?;
        if status == 201 {
            return Ok(Submission { url: body["html_url"].as_str().unwrap_or_default().to_string(), update });
        }
        // A request for this branch may already be open, which is not a failure.
        let (_, open) = api(
            &token,
            "GET",
            &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/pulls?head={me}:{branch}&state=open"),
            None,
        )
        .await?;
        if let Some(url) = open.as_array().and_then(|a| a.first()).and_then(|p| p["html_url"].as_str()) {
            return Ok(Submission { url: url.to_string(), update });
        }
        Err(format!("could not open the pull request: {}", why(status, &body)))
    })
}

/// A fork is made in the background, so it may not answer at once.
async fn wait_for_fork(token: &str, fork: &str) -> Result<(), String> {
    for attempt in 0..10u32 {
        let (status, _) = api(token, "GET", &format!("/repos/{fork}"), None).await?;
        if status == 200 {
            return Ok(());
        }
        crust::runtime::delayed(std::time::Duration::from_millis(500 * u64::from(attempt + 1))).await;
    }
    Err(format!("{fork} did not appear — GitHub may still be making it, so try again in a moment"))
}

/// Standard base64, which is how the contents API takes a file.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ALPHABET[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ALPHABET[n as usize & 63] as char } else { '=' });
    }
    out
}

/// What a pasted entry is for: its `name:` and its first `version:`.
///
/// This is deliberately not a YAML parse. The entry comes from
/// `crust pkg publish`, which has already checked it, and the index's own
/// validator checks it again when the pull request lands — so all this needs
/// is the two fields that decide the file name and the branch. Being lenient
/// here means a hand-written entry with the fields in a different order still
/// submits.
pub fn describe(entry: &str) -> Result<(String, String), String> {
    let mut name = None;
    let mut version = None;
    for line in entry.lines() {
        let trimmed = line.trim_start();
        let indented = line.len() != trimmed.len() || trimmed.starts_with("- ");
        let trimmed = trimmed.trim_start_matches("- ");
        if let Some(rest) = trimmed.strip_prefix("name:") {
            // Only the top-level `name:`, not one nested under something else.
            if name.is_none() && !indented {
                name = Some(rest.trim().trim_matches('"').trim_matches('\'').to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("version:") {
            if version.is_none() {
                version = Some(rest.trim().trim_matches('"').trim_matches('\'').to_string());
            }
        }
    }
    let name = name.filter(|n| !n.is_empty()).ok_or("the entry has no `name:` line")?;
    let version = version.filter(|v| !v.is_empty()).ok_or("the entry has no `version:` under `versions:`")?;
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(format!("`{name}` is not a package name: lowercase letters, digits and underscores"));
    }
    Ok((name, version))
}
