//! Signing in to GitHub, and opening the pull request that submits a package.
//!
//! crustpack.store keeps its index in git, so "publishing" is a file in a pull
//! request. That is a chore to do by hand, and this is what makes it one
//! command: sign in once, then `crust pkg publish --submit` forks the index,
//! commits the entry and opens the request.
//!
//! The sign-in is GitHub's **device flow** — the one `gh auth login` uses. It
//! was designed for programs with nowhere to keep a secret, so there is no
//! server in the middle here and nothing to run: the command asks GitHub for a
//! code, you type it into a page, and GitHub hands the command a token.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The index this submits to.
pub const UPSTREAM_OWNER: &str = "MSatyam-Mishra";
pub const UPSTREAM_REPO: &str = "crust";
pub const UPSTREAM_BRANCH: &str = "master";
/// Where in that repository an entry goes.
pub const PACKAGES_DIR: &str = "crustpack.store/packages";

/// The OAuth app the device flow signs in to. A client id is public — it is
/// in every copy of this command — and on its own it can do nothing; the token
/// is what GitHub hands back after a person approves it.
///
/// Set `CRUSTPACK_GITHUB_CLIENT_ID` to point at a different app, which is what
/// a fork of the index needs.
const DEFAULT_CLIENT_ID: &str = "";

/// What the submission needs to be able to do: fork a public repository and
/// open a pull request against it.
const SCOPE: &str = "public_repo";

/// Where GitHub is. Overridable because GitHub Enterprise is somewhere else,
/// and because it is the only way to test the sign-in without a real one.
fn host() -> String {
    std::env::var("CRUSTPACK_GITHUB_HOST").unwrap_or_else(|_| "https://github.com".into())
}

fn api() -> String {
    std::env::var("CRUSTPACK_GITHUB_API").unwrap_or_else(|_| "https://api.github.com".into())
}

fn device_code_url() -> String {
    format!("{}/login/device/code", host())
}

fn access_token_url() -> String {
    format!("{}/login/oauth/access_token", host())
}

pub fn client_id() -> Result<String> {
    let id = std::env::var("CRUSTPACK_GITHUB_CLIENT_ID").unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_string());
    if id.trim().is_empty() {
        bail!(
            "this build has no GitHub app to sign in to.\n       \
             Create an OAuth app at https://github.com/settings/applications/new with Device Flow\n       \
             enabled, then set CRUSTPACK_GITHUB_CLIENT_ID to its client id — or submit by hand with\n       \
             `crust pkg publish`, which prints the entry to paste."
        );
    }
    Ok(id)
}

// ---------------------------------------------------------------------------
// Where the token is kept
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default)]
struct Credentials {
    token: Option<String>,
    login: Option<String>,
}

/// `%APPDATA%\crust\credentials.json`, or `~/.config/crust/credentials.json`.
fn credentials_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("CRUSTPACK_CREDENTIALS") {
        return Ok(PathBuf::from(path));
    }
    let dir = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).map(|p| p.join("crust"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("crust"))
    };
    dir.map(|d| d.join("credentials.json")).context("could not work out where to keep the sign-in")
}

fn read_credentials() -> Credentials {
    credentials_path()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_credentials(credentials: &Credentials) -> Result<()> {
    let path = credentials_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(credentials)?)?;
    // A token is a password. On anything with real file modes, keep it to the
    // one account; Windows inherits the user's profile permissions.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The token to act with: the environment first, so CI can hand one in.
pub fn token() -> Option<String> {
    std::env::var("CRUSTPACK_TOKEN")
        .or_else(|_| std::env::var("GITHUB_TOKEN"))
        .ok()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| read_credentials().token)
}

/// Who is signed in, as last recorded. [`whoami`] asks GitHub.
pub fn signed_in_as() -> Option<String> {
    read_credentials().login
}

/// Forgets the token. Returns whether there was one.
pub fn logout() -> Result<bool> {
    let path = credentials_path()?;
    if !path.exists() {
        return Ok(false);
    }
    std::fs::remove_file(&path)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Talking to GitHub
// ---------------------------------------------------------------------------

/// One agent for everything, configured to hand back a 4xx rather than an
/// error — GitHub puts the reason in the body, and that is the only thing worth
/// showing someone whose submission just failed.
fn agent() -> ureq::Agent {
    ureq::Agent::new_with_config(ureq::Agent::config_builder().http_status_as_error(false).build())
}

const USER_AGENT: &str = concat!("crust/", env!("CARGO_PKG_VERSION"));

/// A GET against the API, as the signed-in user.
fn get(token: &str, path: &str) -> Result<(u16, Value)> {
    let response = agent()
        .get(format!("{}{path}", api()))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", USER_AGENT)
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    read_json(response)
}

/// A POST or PUT with a JSON body.
fn send(token: &str, method: &str, path: &str, body: &Value) -> Result<(u16, Value)> {
    let agent = agent();
    let url = format!("{}{path}", api());
    let request = match method {
        "POST" => agent.post(url),
        "PUT" => agent.put(url),
        other => bail!("unsupported method {other}"),
    };
    let response = request
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", USER_AGENT)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(body)?);
    read_json(response)
}

/// A POST to github.com itself, which is where the sign-in lives rather than
/// the API. No token: this is how one is obtained.
fn send_unauthenticated(url: &str, body: Value) -> Result<(u16, Value)> {
    let response = agent()
        .post(url)
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(&body)?);
    read_json(response)
}

fn read_json(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(u16, Value)> {
    match response {
        Ok(mut response) => {
            let status = response.status().as_u16();
            let text = response.body_mut().read_to_string().unwrap_or_default();
            let value = serde_json::from_str(&text).unwrap_or(Value::Null);
            Ok((status, value))
        }
        Err(error) => Err(anyhow::anyhow!(error).context("could not reach github.com")),
    }
}

/// Why a sign-in would not start. These endpoints are not the API and do not
/// answer in the API's shape: they use `error` and `error_description`, and a
/// client id GitHub has never heard of is a bare 404.
fn why_sign_in(status: u16, body: &Value, client_id: &str) -> String {
    let error = body["error"].as_str().unwrap_or("");
    if status == 404 || error == "Not Found" {
        return format!(
            "there is no GitHub app with client id `{client_id}`, or it does not have Device Flow
                    enabled. Turn that on in the app's settings — it is off by default."
        );
    }
    let described = body["error_description"].as_str().unwrap_or(error);
    if described.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("{described} (HTTP {status})")
    }
}

/// What the API said went wrong, as a sentence.
fn why(status: u16, body: &Value) -> String {
    let message = body.get("message").and_then(|m| m.as_str()).unwrap_or("no reason given");
    match status {
        401 => format!("{message} — the sign-in has expired; run `crust pkg login` again"),
        403 => format!("{message} — the token may not have the `{SCOPE}` scope"),
        404 => format!("{message} — or the repository is private and this token cannot see it"),
        _ => format!("{message} (HTTP {status})"),
    }
}

// ---------------------------------------------------------------------------
// Signing in
// ---------------------------------------------------------------------------

/// Asks GitHub for a code, waits for it to be approved, and keeps the token.
/// Returns the account it signed in as.
pub fn login() -> Result<String> {
    let client_id = client_id()?;

    let (status, start) = send_unauthenticated(
        &device_code_url(),
        serde_json::json!({ "client_id": client_id, "scope": SCOPE }),
    )?;
    if status != 200 {
        bail!("github.com would not start the sign-in: {}", why_sign_in(status, &start, &client_id));
    }
    let device_code = start["device_code"].as_str().context("github.com sent no device code")?.to_string();
    let user_code = start["user_code"].as_str().unwrap_or("").to_string();
    let url = start["verification_uri"].as_str().unwrap_or("https://github.com/login/device").to_string();
    let mut interval = Duration::from_secs(start["interval"].as_u64().unwrap_or(5).max(1));
    let expires = Duration::from_secs(start["expires_in"].as_u64().unwrap_or(900));

    println!("\n  Open {url}");
    println!("  and enter this code: {user_code}\n");
    print!("Waiting for you to approve it… ");
    let _ = std::io::stdout().flush();

    let started = Instant::now();
    loop {
        if started.elapsed() > expires {
            println!();
            bail!("the code expired before it was approved; run `crust pkg login` again");
        }
        std::thread::sleep(interval);

        let (_, body) = send_unauthenticated(
            &access_token_url(),
            serde_json::json!({
                "client_id": client_id,
                "device_code": device_code,
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
            }),
        )?;

        if let Some(token) = body["access_token"].as_str() {
            println!("done.");
            let login = account(token)?;
            write_credentials(&Credentials { token: Some(token.to_string()), login: Some(login.clone()) })?;
            return Ok(login);
        }
        match body["error"].as_str().unwrap_or("") {
            // Still waiting for the person to type the code in.
            "authorization_pending" => continue,
            // GitHub is asking to be polled less often.
            "slow_down" => {
                interval += Duration::from_secs(body["interval"].as_u64().unwrap_or(5).max(1));
            }
            "expired_token" => {
                println!();
                bail!("the code expired before it was approved; run `crust pkg login` again");
            }
            "access_denied" => {
                println!();
                bail!("the sign-in was refused");
            }
            other if !other.is_empty() => {
                println!();
                bail!("github.com refused the sign-in: {other}");
            }
            _ => continue,
        }
    }
}

/// The account a token belongs to.
pub fn account(token: &str) -> Result<String> {
    let (status, body) = get(token, "/user")?;
    if status != 200 {
        bail!("github.com would not say who this is: {}", why(status, &body));
    }
    Ok(body["login"].as_str().unwrap_or_default().to_string())
}

/// Who is signed in, asking GitHub rather than trusting what was stored.
pub fn whoami() -> Result<Option<String>> {
    match token() {
        Some(token) => account(&token).map(Some),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Submitting
// ---------------------------------------------------------------------------

/// Where a submitted pull request ended up.
pub struct Submission {
    pub url: String,
    /// True when this updated an entry that was already there.
    pub update: bool,
}

/// Forks the index, commits the entry on a branch of the fork, and opens the
/// pull request.
///
/// A fork shares its object store with what it came from, so the branch is cut
/// from the upstream's head rather than the fork's — a fork left behind months
/// ago still produces a clean request.
pub fn submit(name: &str, version: &str, entry: &str) -> Result<Submission> {
    let token = token().context(
        "not signed in — run `crust pkg login` first, or `crust pkg publish` without --submit \
         to get the entry to paste by hand",
    )?;
    let me = account(&token)?;
    let path = format!("{PACKAGES_DIR}/{name}.yaml");

    // 1. The fork. Making one that already exists is not an error.
    let (status, body) = send(&token, "POST", &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/forks"), &serde_json::json!({}))?;
    if !(status == 202 || status == 200) {
        bail!("could not fork {UPSTREAM_OWNER}/{UPSTREAM_REPO}: {}", why(status, &body));
    }
    let fork = format!("{me}/{UPSTREAM_REPO}");
    wait_for_fork(&token, &fork)?;

    // 2. Where upstream is now.
    let (status, body) =
        get(&token, &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/git/ref/heads/{UPSTREAM_BRANCH}"))?;
    if status == 404 {
        bail!(
            "github.com/{UPSTREAM_OWNER}/{UPSTREAM_REPO} is not something this account can read, so there is 
                    nothing to submit to. If the index is not public yet, `crust pkg publish` without --submit 
                    prints the entry to send however you can."
        );
    }
    if status != 200 {
        bail!("could not read {UPSTREAM_OWNER}/{UPSTREAM_REPO}: {}", why(status, &body));
    }
    let base_sha = body["object"]["sha"].as_str().context("no commit on the index's branch")?.to_string();

    // 3. A branch in the fork, cut from that.
    let branch = format!("crustpack/{name}-{}", version.replace('+', "-"));
    let (status, body) = send(
        &token,
        "POST",
        &format!("/repos/{fork}/git/refs"),
        &serde_json::json!({ "ref": format!("refs/heads/{branch}"), "sha": base_sha }),
    )?;
    // 422 is "it is already there", which happens when a submission is retried.
    if !(status == 201 || status == 422) {
        bail!("could not start a branch in {fork}: {}", why(status, &body));
    }

    // 4. The file. An entry that is already listed is updated, which is what a
    //    new version of an existing package does.
    let existing = get(&token, &format!("/repos/{fork}/contents/{path}?ref={branch}"))?;
    let existing_sha = existing.1["sha"].as_str().map(|s| s.to_string());
    let update = existing.0 == 200;
    let mut file = serde_json::json!({
        "message": format!("{} {name} {version}", if update { "Update" } else { "Add" }),
        "content": base64(entry.as_bytes()),
        "branch": branch,
    });
    if let Some(sha) = existing_sha {
        file["sha"] = Value::String(sha);
    }
    let (status, body) = send(&token, "PUT", &format!("/repos/{fork}/contents/{path}"), &file)?;
    if !(status == 200 || status == 201) {
        bail!("could not write {path}: {}", why(status, &body));
    }

    // 5. The pull request.
    let title = format!("{} {name} {version}", if update { "Update" } else { "Add" });
    let (status, body) = send(
        &token,
        "POST",
        &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/pulls"),
        &serde_json::json!({
            "title": title,
            "head": format!("{me}:{branch}"),
            "base": UPSTREAM_BRANCH,
            "body": pull_request_body(name, version, update),
            "maintainer_can_modify": true,
        }),
    )?;
    if status == 201 {
        let url = body["html_url"].as_str().unwrap_or_default().to_string();
        return Ok(Submission { url, update });
    }
    // A request for this branch may already be open, which is not a failure.
    if let Some(url) = already_open(&token, &me, &branch)? {
        return Ok(Submission { url, update });
    }
    bail!("could not open the pull request: {}", why(status, &body));
}

fn pull_request_body(name: &str, version: &str, update: bool) -> String {
    format!(
        "{} `{name}` {version} on crustpack.store.\n\n\
         Opened by `crust pkg publish --submit`, which checked that the manifest has everything \
         the index asks for and that the version has a tag to check out.\n",
        if update { "Updating" } else { "Adding" }
    )
}

/// The pull request already open for this branch, if there is one.
fn already_open(token: &str, me: &str, branch: &str) -> Result<Option<String>> {
    let (status, body) =
        get(token, &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/pulls?head={me}:{branch}&state=open"))?;
    if status != 200 {
        return Ok(None);
    }
    Ok(body.as_array().and_then(|a| a.first()).and_then(|p| p["html_url"].as_str()).map(|s| s.to_string()))
}

/// A fork is made in the background, so it may not answer for a moment.
fn wait_for_fork(token: &str, fork: &str) -> Result<()> {
    for attempt in 0..10 {
        let (status, _) = get(token, &format!("/repos/{fork}"))?;
        if status == 200 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
    }
    bail!("{fork} did not appear; GitHub may still be making it — try again in a moment")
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Where GitHub is, and who is signed in, are process-wide — they have to
    /// be, because a real run reads them from the environment. Tests that set
    /// them therefore cannot run beside each other, so they take this first.
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn exclusive() -> std::sync::MutexGuard<'static, ()> {
        // A panic in one of these tests poisons the lock, and the next test
        // reporting a poisoned lock instead of its own result hides the one
        // failure that matters.
        ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn base64_matches_what_the_contents_api_expects() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn a_whole_entry_survives_the_round_trip() {
        // What actually gets committed: YAML with newlines and punctuation.
        let entry = "name: crust_charts\ndescription: \"Charts: line, bar.\"\nversions:\n  - version: 0.2.1\n";
        let encoded = base64(entry.as_bytes());
        assert!(!encoded.contains('\n'), "the API wants one line: {encoded}");
        // Decode it back by hand to be sure.
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut bits = Vec::new();
        for c in encoded.bytes().filter(|c| *c != b'=') {
            bits.push(ALPHABET.iter().position(|a| *a == c).expect("a base64 character") as u8);
        }
        let mut decoded = Vec::new();
        for chunk in bits.chunks(4) {
            let mut n = 0u32;
            for (i, v) in chunk.iter().enumerate() {
                n |= (*v as u32) << (18 - 6 * i);
            }
            decoded.push((n >> 16) as u8);
            if chunk.len() > 2 {
                decoded.push((n >> 8) as u8);
            }
            if chunk.len() > 3 {
                decoded.push(n as u8);
            }
        }
        assert_eq!(String::from_utf8(decoded).unwrap(), entry);
    }

    #[test]
    fn the_branch_name_is_one_git_will_take() {
        // A Flutter-style version carries a build number after a `+`, which is
        // fine in a version and not in a ref.
        let version = "1.0.0+12";
        let branch = format!("crustpack/charts-{}", version.replace('+', "-"));
        assert_eq!(branch, "crustpack/charts-1.0.0-12");
        assert!(!branch.contains('+'));
    }

    #[test]
    fn a_missing_client_id_says_what_to_do_about_it() {
        let _guard = exclusive();
        // Nothing is configured in a plain build, and the message has to point
        // at both the fix and the way round it.
        if std::env::var("CRUSTPACK_GITHUB_CLIENT_ID").is_ok() {
            return;
        }
        let error = client_id().expect_err("no app is configured by default");
        let text = error.to_string();
        assert!(text.contains("CRUSTPACK_GITHUB_CLIENT_ID"), "{text}");
        assert!(text.contains("crust pkg publish"), "it offers the manual route: {text}");
    }

    /// A stand-in for github.com that speaks the device flow, so the sign-in
    /// can be driven for real without a GitHub app.
    ///
    /// It answers `authorization_pending` once before handing over a token,
    /// which is what GitHub does while someone is still typing the code in —
    /// the loop that waits for that is the part worth testing.
    fn fake_github(pending_rounds: usize, listed: bool) -> (String, std::sync::mpsc::Receiver<String>) {
        use std::io::{BufRead, BufReader, Read};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let mut polls = 0usize;
            for stream in listener.incoming() {
                let mut stream = match stream {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = rest.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; length];
                if length > 0 {
                    reader.read_exact(&mut body).unwrap();
                }
                let path = request.split_whitespace().nth(1).unwrap_or("").to_string();
                let _ = tx.send(format!("{path} {}", String::from_utf8_lossy(&body)));

                let method = request.split_whitespace().next().unwrap_or("").to_string();
                let (status, reply) = if path.ends_with("/login/device/code") {
                    (200, r#"{"device_code":"dev-code","user_code":"WDJB-MJHT","verification_uri":"http://localhost/device","expires_in":900,"interval":1}"#)
                } else if path.ends_with("/login/oauth/access_token") {
                    polls += 1;
                    if polls <= pending_rounds {
                        (200, r#"{"error":"authorization_pending"}"#)
                    } else {
                        (200, r#"{"access_token":"gho_pretend","token_type":"bearer","scope":"public_repo"}"#)
                    }
                } else if path == "/user" {
                    (200, r#"{"login":"octocat","id":1}"#)
                } else if path.ends_with("/forks") {
                    // GitHub makes a fork in the background, hence 202.
                    (202, r#"{"full_name":"octocat/crust"}"#)
                } else if path.contains("/git/ref/heads/") {
                    (200, r#"{"object":{"sha":"1111111111111111111111111111111111111111"}}"#)
                } else if path.ends_with("/git/refs") {
                    (201, r#"{"ref":"refs/heads/crustpack/crust_sparkline-0.2.1"}"#)
                } else if path.contains("/contents/") {
                    if method == "PUT" {
                        (201, r#"{"content":{"path":"crustpack.store/packages/crust_sparkline.yaml"}}"#)
                    } else if listed {
                        // Already in the index: this is a new version of it,
                        // and the write has to name the blob it replaces.
                        (200, r#"{"sha":"abcabcabcabcabcabcabcabcabcabcabcabcabca","path":"x"}"#)
                    } else {
                        // Nothing listed under this name yet: a new package.
                        (404, r#"{"message":"Not Found"}"#)
                    }
                } else if path.starts_with("/repos/") && path.matches('/').count() == 3 {
                    // `/repos/owner/name`: the fork exists.
                    (200, r#"{"full_name":"octocat/crust","default_branch":"master"}"#)
                } else if path.contains("/pulls") {
                    (201, r#"{"html_url":"https://github.com/MSatyam-Mishra/crust/pull/7","number":7}"#)
                } else {
                    (404, r#"{"message":"Not Found"}"#)
                };
                let response = format!(
                    "HTTP/1.1 {status} X\r\n\
                     Content-Type: application/json\r\n\
                     Content-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                use std::io::Write as _;
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        (base, rx)
    }

    /// The whole sign-in, driven against [`fake_github`]: ask for a code, wait
    /// through a pending round, take the token, and record who it belongs to.
    #[test]
    fn the_sign_in_waits_for_approval_and_then_keeps_the_token() {
        let _guard = exclusive();
        let (base, requests) = fake_github(1, false);
        let store = std::env::temp_dir().join(format!("crust-credentials-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&store);

        // Safe in 2021, and this is the only test that touches these.
        std::env::set_var("CRUSTPACK_GITHUB_HOST", &base);
        std::env::set_var("CRUSTPACK_GITHUB_API", &base);
        std::env::set_var("CRUSTPACK_GITHUB_CLIENT_ID", "Iv1.test");
        std::env::set_var("CRUSTPACK_CREDENTIALS", &store);
        std::env::remove_var("CRUSTPACK_TOKEN");
        std::env::remove_var("GITHUB_TOKEN");

        let who = login().expect("the sign-in completed");
        assert_eq!(who, "octocat");

        // The token is kept, and so is who it is for, so `whoami` works offline.
        assert_eq!(token().as_deref(), Some("gho_pretend"));
        assert_eq!(signed_in_as().as_deref(), Some("octocat"));

        let seen: Vec<String> = requests.try_iter().collect();
        assert!(seen[0].starts_with("/login/device/code"), "{seen:?}");
        assert!(seen[0].contains("Iv1.test") && seen[0].contains("public_repo"), "{seen:?}");
        // Two polls: the pending one, then the one that succeeded.
        let polls: Vec<_> = seen.iter().filter(|r| r.starts_with("/login/oauth/access_token")).collect();
        assert_eq!(polls.len(), 2, "{seen:?}");
        assert!(
            polls[0].contains("urn:ietf:params:oauth:grant-type:device_code"),
            "the grant type the device flow requires: {polls:?}"
        );
        assert!(polls[0].contains("dev-code"), "it sends back the code it was given: {polls:?}");

        // And signing out forgets it.
        assert!(logout().unwrap());
        assert_eq!(token(), None);
        assert!(!logout().unwrap(), "signing out twice is not an error");

        std::env::remove_var("CRUSTPACK_GITHUB_HOST");
        std::env::remove_var("CRUSTPACK_GITHUB_API");
        std::env::remove_var("CRUSTPACK_GITHUB_CLIENT_ID");
        std::env::remove_var("CRUSTPACK_CREDENTIALS");
    }

    /// The whole submission, driven against [`fake_github`]: fork, cut a
    /// branch, write the file, open the request.
    ///
    /// What this is really checking is the order and the content — a branch cut
    /// from the wrong sha, or a `head` without the fork owner on it, both fail
    /// only against a real GitHub, where they fail in front of a user.
    #[test]
    fn a_submission_forks_commits_and_opens_the_request() {
        let _guard = exclusive();
        let (base, requests) = fake_github(0, false);
        std::env::set_var("CRUSTPACK_GITHUB_API", &base);
        std::env::set_var("CRUSTPACK_TOKEN", "gho_pretend");

        let entry = "name: crust_sparkline
version: 0.2.1
";
        let submission = submit("crust_sparkline", "0.2.1", entry).expect("the submission went through");
        assert_eq!(submission.url, "https://github.com/MSatyam-Mishra/crust/pull/7");
        assert!(!submission.update, "nothing was listed under that name, so this adds it");

        let seen: Vec<String> = requests.try_iter().collect();
        let paths: Vec<&str> = seen.iter().map(|r| r.split(' ').next().unwrap_or("")).collect();
        assert_eq!(
            paths,
            vec![
                "/user",
                "/repos/MSatyam-Mishra/crust/forks",
                "/repos/octocat/crust",
                "/repos/MSatyam-Mishra/crust/git/ref/heads/master",
                "/repos/octocat/crust/git/refs",
                "/repos/octocat/crust/contents/crustpack.store/packages/crust_sparkline.yaml?ref=crustpack/crust_sparkline-0.2.1",
                "/repos/octocat/crust/contents/crustpack.store/packages/crust_sparkline.yaml",
                "/repos/MSatyam-Mishra/crust/pulls",
            ],
            "{seen:#?}"
        );

        // The branch is cut from where upstream is, not from the fork, so a
        // fork left behind months ago still produces a clean request.
        let refs = seen.iter().find(|r| r.contains("/git/refs ")).expect("the branch");
        assert!(refs.contains("1111111111111111111111111111111111111111"), "{refs}");
        assert!(refs.contains("refs/heads/crustpack/crust_sparkline-0.2.1"), "{refs}");

        // The file goes in base64, on that branch, with no sha because there
        // was nothing there to replace.
        let put = seen.iter().find(|r| r.ends_with("}") && r.contains("content")).expect("the file");
        assert!(put.contains(&base64(entry.as_bytes())), "the entry itself: {put}");
        assert!(put.contains("crustpack/crust_sparkline-0.2.1"), "on the branch: {put}");
        assert!(!put.contains("\"sha\""), "nothing to replace: {put}");
        assert!(put.contains("Add crust_sparkline 0.2.1"), "{put}");

        // `head` has to name the fork's owner, or GitHub looks for the branch
        // on the upstream and does not find it.
        let pull = seen.iter().find(|r| r.starts_with("/repos/MSatyam-Mishra/crust/pulls")).expect("the request");
        assert!(pull.contains("\"head\":\"octocat:crustpack/crust_sparkline-0.2.1\""), "{pull}");
        assert!(pull.contains("\"base\":\"master\""), "{pull}");
        assert!(pull.contains("Add crust_sparkline 0.2.1"), "{pull}");

        std::env::remove_var("CRUSTPACK_GITHUB_API");
        std::env::remove_var("CRUSTPACK_TOKEN");
    }

    /// A new version of a package that is already listed. The contents API
    /// refuses a write over an existing file unless it is told which blob it
    /// is replacing, so this is where a missing `sha` would show up.
    #[test]
    fn a_new_version_of_a_listed_package_replaces_the_entry() {
        let _guard = exclusive();
        let (base, requests) = fake_github(0, true);
        std::env::set_var("CRUSTPACK_GITHUB_API", &base);
        std::env::set_var("CRUSTPACK_TOKEN", "gho_pretend");

        let submission = submit("crust_sparkline", "0.3.0", "name: crust_sparkline
").expect("went through");
        assert!(submission.update, "it was already listed");

        let seen: Vec<String> = requests.try_iter().collect();
        let put = seen.iter().find(|r| r.contains("\"content\"")).expect("the file");
        assert!(put.contains("abcabcabcabcabcabcabcabcabcabcabcabcabca"), "the blob it replaces: {put}");
        assert!(put.contains("Update crust_sparkline 0.3.0"), "and it says update, not add: {put}");

        let pull = seen.iter().find(|r| r.contains("\"head\"")).expect("the request");
        assert!(pull.contains("Update crust_sparkline 0.3.0"), "{pull}");
        assert!(pull.contains("Updating"), "the body reads as an update too: {pull}");

        std::env::remove_var("CRUSTPACK_GITHUB_API");
        std::env::remove_var("CRUSTPACK_TOKEN");
    }

    /// Against real GitHub. Ignored by default so the suite does not need a
    /// network, but this is what proves the headers, the agent configuration
    /// and the error-body parsing are right — a wrong `Accept` or a missing
    /// user agent is not something the offline tests can catch.
    ///
    /// `cargo test -p crust_cli -- --ignored github`
    #[test]
    #[ignore = "needs the network"]
    fn github_answers_the_shape_this_expects() {
        // A token that was never valid: GitHub should say so in a body, rather
        // than the agent turning the 401 into an error with nothing in it.
        let (status, body) = get("gho_0000000000000000000000000000000000", "/user").expect("reached github.com");
        assert_eq!(status, 401, "{body:?}");
        assert_eq!(body["message"].as_str(), Some("Bad credentials"), "{body:?}");
        assert!(why(status, &body).contains("Bad credentials"));

        // The one unauthenticated read the submission makes: where upstream is.
        // It also tells us whether the index repository is public yet.
        let (status, body) =
            get("", &format!("/repos/{UPSTREAM_OWNER}/{UPSTREAM_REPO}/git/ref/heads/{UPSTREAM_BRANCH}")).unwrap();
        assert!(status == 200 || status == 401 || status == 404, "unexpected {status}: {body:?}");
        if status == 200 {
            assert!(body["object"]["sha"].as_str().is_some_and(|s| s.len() == 40), "{body:?}");
        }
    }

    #[test]
    fn what_github_said_is_turned_into_something_actionable() {
        let body = serde_json::json!({ "message": "Bad credentials" });
        assert!(why(401, &body).contains("crust pkg login"));
        let body = serde_json::json!({ "message": "Resource not accessible" });
        assert!(why(403, &body).contains(SCOPE));
        let body = serde_json::json!({ "message": "Not Found" });
        assert!(why(404, &body).contains("private"));
    }

    #[test]
    fn a_refused_sign_in_is_explained_in_its_own_terms() {
        // What github.com actually answers for a client id it does not know:
        // a 404 with `error`, not the API's `message`.
        let body = serde_json::json!({ "error": "Not Found" });
        let text = why_sign_in(404, &body, "Iv1.beef");
        assert!(text.contains("Iv1.beef"), "{text}");
        assert!(text.contains("Device Flow"), "it names the setting that is off by default: {text}");

        // The documented shape, when the app exists but the request is wrong.
        let body = serde_json::json!({
            "error": "unsupported_grant_type",
            "error_description": "device_flow is not enabled for this OAuth application",
        });
        let text = why_sign_in(400, &body, "Iv1.beef");
        assert!(text.contains("device_flow is not enabled"), "{text}");
    }
}
