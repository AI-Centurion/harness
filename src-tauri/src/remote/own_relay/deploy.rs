//! Deploying the relay, and the worker phones open servers at, to the owner's Cloudflare account the way wrangler does:
//! the static files Cloudflare does not have yet, then the worker with its bindings, then its workers.dev address. Both
//! come from dist/relay/bundle.json, which `npm run build` writes (scripts/build-relay.js).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tauri::AppHandle;

use super::api::{self, Body, Part, Request, API};
use crate::remote::{page_file, random_bytes};

/// The workers' names in the owner's account, each the first part of its address.
const RELAY: &str = "harness-relay";
/// Pages of servers are untrusted, so they have an address other than the phone page's.
const SERVER_PAGES: &str = "harness-server-pages";
/// The same as relay/wrangler.jsonc and relay/server-pages/wrangler.jsonc.
const COMPATIBILITY_DATE: &str = "2026-06-01";
const MIGRATION: &str = "v1";
/// Cloudflare's code for an account with no workers.dev subdomain yet.
const NO_SUBDOMAIN: i64 = 10007;

/// Both workers as built.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub relay: Worker,
    pub server_pages: Worker,
}

/// One worker as built: one ES module, and each static file in base64 by the path it is served at.
#[derive(serde::Deserialize)]
pub struct Worker {
    pub worker: String,
    pub assets: BTreeMap<String, String>,
}

/// The bundle this app carries, and a hash of it that tells whether the deployed workers are these.
pub fn bundle(app: &AppHandle) -> Result<(Bundle, String), String> {
    let (bytes, _) = page_file(app, "/relay/bundle.json").ok_or("This build of Harness has no relay to deploy. Run npm run build.")?;
    let bundle = serde_json::from_slice(&bytes).map_err(|e| format!("The relay in this build could not be read: {e}"))?;
    Ok((bundle, hex(&openssl::sha::sha256(&bytes))))
}

pub struct Account {
    pub id: String,
    pub name: String,
}

/// The first Cloudflare account the sign-in reaches.
pub fn account(token: &str) -> Result<Account, String> {
    let v = api::call(&get(format!("{API}/accounts?per_page=50"), token), "list your accounts")?;
    let first = v.as_array().and_then(|a| a.first()).ok_or("The Cloudflare sign-in reaches no account.")?;
    Ok(Account { id: text(&first["id"]), name: text(&first["name"]) })
}

/// The deployed workers' addresses.
pub struct Deployed {
    pub relay: String,
    pub server_pages: String,
}

/// Deploys both workers, serving `room` only, to the account.
pub fn deploy(token: &str, account: &str, room: &str, bundle: &Bundle) -> Result<Deployed, String> {
    let subdomain = subdomain(token, account)?;
    let address = |script: &str| format!("https://{script}.{subdomain}.workers.dev");
    let deployed = Deployed { relay: address(RELAY), server_pages: address(SERVER_PAGES) };
    let tag = migration_tag(token, account);
    let relay = Script { token, account, name: RELAY };
    relay.deploy(&bundle.relay, |assets| metadata(room, assets, tag.as_deref()))?;
    let server_pages = Script { token, account, name: SERVER_PAGES };
    server_pages.deploy(&bundle.server_pages, |assets| server_pages_metadata(room, &deployed.relay, assets))?;
    Ok(deployed)
}

/// A worker's place in the owner's account.
struct Script<'a> {
    token: &'a str,
    account: &'a str,
    name: &'static str,
}

impl Script<'_> {
    /// `metadata` gives the worker's settings from the token of its uploaded files.
    fn deploy(&self, worker: &Worker, metadata: impl Fn(&str) -> Value) -> Result<(), String> {
        let scratch = Scratch::new()?;
        let assets = upload_assets(self, worker, &scratch.0)?;
        upload_worker(self, &metadata(&assets), &worker.worker, &scratch.0)?;
        enable_workers_dev(self)
    }

    fn url(&self, rest: &str) -> String {
        format!("{API}/accounts/{}/workers/scripts/{}{rest}", self.account, self.name)
    }
}

/// Uploads the static files Cloudflare asks for; the token that names the whole set for the worker's upload.
fn upload_assets(script: &Script, worker: &Worker, dir: &Path) -> Result<String, String> {
    let body = json!({ "manifest": manifest(worker) });
    let url = script.url("/assets-upload-session");
    let session = api::call(&Request { method: "POST", url, token: script.token, headers: &[], body: Body::Json(&body) }, "start the upload of the relay's files")?;
    let upload_token = text(&session["jwt"]);
    let mut done = upload_token.clone();
    let by_hash: BTreeMap<String, (&String, &String)> = worker.assets.iter().map(|(p, b)| (asset_hash(p, b), (p, b))).collect();
    for bucket in session["buckets"].as_array().into_iter().flatten() {
        let parts = bucket_parts(bucket, &by_hash, dir)?;
        let url = format!("{API}/accounts/{}/workers/assets/upload?base64=true", script.account);
        let upload = Request { method: "POST", url, token: &upload_token, headers: &[], body: Body::Multipart(&parts) };
        let answer = api::call(&upload, "take the relay's files")?;
        if let Some(jwt) = answer["jwt"].as_str() {
            done = jwt.into();
        }
    }
    Ok(done)
}

/// The files of one upload bucket, written to `dir` and named by hash.
fn bucket_parts(bucket: &Value, by_hash: &BTreeMap<String, (&String, &String)>, dir: &Path) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    for hash in bucket.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let (path, content) = by_hash.get(hash).ok_or("Cloudflare asked for a file the relay does not have.")?;
        let file = dir.join(hash);
        std::fs::write(&file, content).map_err(|e| e.to_string())?;
        parts.push(Part { name: hash.into(), file, mime: mime(path) });
    }
    Ok(parts)
}

/// The tag of the last Durable Object migration the deployed worker ran; None when there is no worker yet.
fn migration_tag(token: &str, account: &str) -> Option<String> {
    let v = api::call(&get(format!("{API}/accounts/{account}/workers/services/{RELAY}"), token), "").ok()?;
    v["default_environment"]["script"]["migration_tag"].as_str().map(String::from)
}

fn upload_worker(script: &Script, metadata: &Value, worker: &str, dir: &Path) -> Result<(), String> {
    let (meta_file, worker_file) = (dir.join("metadata.json"), dir.join("worker.js"));
    std::fs::write(&meta_file, metadata.to_string()).map_err(|e| e.to_string())?;
    std::fs::write(&worker_file, worker).map_err(|e| e.to_string())?;
    let parts = [
        Part { name: "metadata".into(), file: meta_file, mime: "application/json" },
        Part { name: "worker.js".into(), file: worker_file, mime: "application/javascript+module" },
    ];
    api::call(&Request { method: "PUT", url: script.url(""), token: script.token, headers: &[], body: Body::Multipart(&parts) }, "deploy the relay").map(drop)
}

/// The account's workers.dev subdomain, registered first when it has none.
fn subdomain(token: &str, account: &str) -> Result<String, String> {
    let url = format!("{API}/accounts/{account}/workers/subdomain");
    let v = api::send(&get(url.clone(), token))?;
    if !api::codes(&v).contains(&NO_SUBDOMAIN) {
        return api::check(v, "read your workers.dev subdomain").map(|r| text(&r["subdomain"]));
    }
    let body = json!({ "subdomain": new_subdomain(account) });
    let made = api::call(&Request { method: "PUT", url, token, headers: &[], body: Body::Json(&body) }, "make a workers.dev subdomain")?;
    Ok(text(&made["subdomain"]))
}

/// Serves the worker at its workers.dev address, without preview addresses.
fn enable_workers_dev(script: &Script) -> Result<(), String> {
    let body = json!({ "enabled": true, "previews_enabled": false });
    let headers = [("Cloudflare-Workers-Script-Api-Date", "2025-08-01")];
    api::call(&Request { method: "POST", url: script.url("/subdomain"), token: script.token, headers: &headers, body: Body::Json(&body) }, "give the relay its workers.dev address").map(drop)
}

/// A workers.dev subdomain for an account that has none, from its id so another account does not take it.
pub fn new_subdomain(account: &str) -> String {
    format!("harness-{}", account.chars().take(8).collect::<String>().to_lowercase())
}

/// Each static file's hash and size, by path, as the upload session takes them.
pub fn manifest(worker: &Worker) -> Value {
    let files = worker.assets.iter().map(|(path, b64)| (path.clone(), json!({ "hash": asset_hash(path, b64), "size": decoded_len(b64) })));
    Value::Object(files.collect())
}

/// The relay's settings: the static files, the room's Durable Object, the owner's room, and the migration that
/// makes the Durable Object's class when the worker has not run it yet.
pub fn metadata(room: &str, assets: &str, tag: Option<&str>) -> Value {
    let mut metadata = json!({
        "main_module": "worker.js",
        "compatibility_date": COMPATIBILITY_DATE,
        "assets": { "jwt": assets, "config": { "html_handling": "none", "run_worker_first": true } },
        "bindings": [
            { "type": "assets", "name": "ASSETS" },
            { "type": "durable_object_namespace", "name": "ROOMS", "class_name": "RoomObject" },
            { "type": "plain_text", "name": "OWNER_ROOM", "text": room },
        ],
    });
    if tag.is_none() {
        metadata["migrations"] = json!({ "new_tag": MIGRATION, "steps": [{ "new_sqlite_classes": ["RoomObject"] }] });
    }
    metadata
}

/// The settings of the worker phones open servers at: its static files, and the one room on the one relay they reach.
pub fn server_pages_metadata(room: &str, relay: &str, assets: &str) -> Value {
    json!({
        "main_module": "worker.js",
        "compatibility_date": COMPATIBILITY_DATE,
        "assets": { "jwt": assets, "config": { "html_handling": "none", "run_worker_first": true } },
        "bindings": [
            { "type": "assets", "name": "ASSETS" },
            { "type": "plain_text", "name": "OWNER_ROOM", "text": room },
            { "type": "plain_text", "name": "RELAY_ORIGIN", "text": relay },
        ],
    })
}

/// 32 hex digits naming a file's content and type, as Cloudflare's asset upload takes them.
pub fn asset_hash(path: &str, b64: &str) -> String {
    let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
    hex(&openssl::sha::sha256(format!("{b64}{extension}").as_bytes()))[..32].to_string()
}

fn decoded_len(b64: &str) -> usize {
    b64.len() / 4 * 3 - b64.bytes().rev().take_while(|&b| b == b'=').count()
}

pub fn mime(path: &str) -> &'static str {
    match path.rsplit_once('.').map_or("", |(_, e)| e) {
        "html" => "text/html",
        "js" => "application/javascript",
        "json" => "application/json",
        "png" => "image/png",
        _ => "application/octet-stream",
    }
}

fn get(url: String, token: &str) -> Request<'_> {
    Request { method: "GET", url, token, headers: &[], body: Body::Empty }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A private temporary folder for the files an upload sends, deleted when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, String> {
        use std::os::unix::fs::DirBuilderExt;
        let name: String = random_bytes::<8>()?.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("harness-relay-{name}"));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| e.to_string())?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
