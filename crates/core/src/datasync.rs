//! Syncs the signed (minisign) data bundle from GitHub releases.

use std::fs;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};

use crate::data::{DataBundle, DataError};
use crate::REPO;

/// Updater minisign public key (replaced in task 14).
pub const DATA_PUBKEY: &str = include_str!("pubkey.txt");

const DATA_FILE: &str = "sc-rpc-data.json";
const SIG_FILE: &str = "sc-rpc-data.json.minisig";

/// Read candidates: raw text, then content decoded from base64
/// (format `tauri signer`).
fn text_candidates(input: &str) -> Vec<String> {
    let trimmed = input.trim();
    let mut out = vec![trimmed.to_string()];
    let compact: String = trimmed.split_whitespace().collect();
    if let Some(decoded) = STANDARD
        .decode(compact)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
    {
        out.push(decoded);
    }
    out
}

fn parse_pubkey(input: &str) -> Option<PublicKey> {
    let trimmed = input.trim();
    text_candidates(trimmed)
        .iter()
        .find_map(|t| PublicKey::decode(t).ok())
        .or_else(|| PublicKey::from_base64(trimmed).ok())
}

fn parse_signature(input: &str) -> Option<Signature> {
    text_candidates(input)
        .iter()
        .find_map(|t| Signature::decode(t).ok())
}

/// Verifies the minisign signature, then parses the bundle.
pub fn verify_bundle(json: &[u8], minisig: &str, pubkey: &str) -> Result<DataBundle, DataError> {
    let pk = parse_pubkey(pubkey).ok_or(DataError::BadSignature)?;
    let sig = parse_signature(minisig).ok_or(DataError::BadSignature)?;
    pk.verify(json, &sig, false)
        .map_err(|_| DataError::BadSignature)?;
    let text = std::str::from_utf8(json).map_err(|e| DataError::Update(e.to_string()))?;
    DataBundle::parse(text)
}

/// The cached bundle if valid and at least as recent as the embedded one,
/// otherwise the embedded bundle.
pub fn load_best(cache_dir: &Path, pubkey: &str) -> DataBundle {
    let embedded = DataBundle::embedded();
    let cached = fs::read(cache_dir.join(DATA_FILE))
        .ok()
        .zip(fs::read_to_string(cache_dir.join(SIG_FILE)).ok())
        .and_then(|(json, sig)| verify_bundle(&json, &sig, pubkey).ok());
    match cached {
        Some(b) if b.version >= embedded.version => b,
        _ => embedded,
    }
}

/// Picks the `data-vN` release with the highest N.
/// Returns `(tag, json url, signature url)`.
pub fn pick_data_release(releases_json: &str) -> Option<(String, String, String)> {
    let releases: serde_json::Value = serde_json::from_str(releases_json).ok()?;
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let n: u32 = tag.strip_prefix("data-v")?.parse().ok()?;
            let url_of = |name: &str| {
                r["assets"]
                    .as_array()?
                    .iter()
                    .find(|a| a["name"].as_str() == Some(name))
                    .and_then(|a| a["browser_download_url"].as_str())
                    .map(str::to_string)
            };
            Some((n, tag.to_string(), url_of(DATA_FILE)?, url_of(SIG_FILE)?))
        })
        .max_by_key(|(n, ..)| *n)
        .map(|(_, tag, json, sig)| (tag, json, sig))
}

fn net(e: impl std::fmt::Display) -> DataError {
    DataError::Update(e.to_string())
}

async fn get_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, DataError> {
    let resp = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "sc-rpc")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(net)?;
    Ok(resp.bytes().await.map_err(net)?.to_vec())
}

/// Number N of a `data-vN` tag.
pub fn data_tag_version(tag: &str) -> Option<u32> {
    tag.strip_prefix("data-v")?.parse().ok()
}

/// Downloads the latest data release, verifies it, then writes it to the cache.
///
/// Returns `Ok(None)` if no release is strictly newer than
/// `current_version`. Without a usable public key (`UNSET`), fails right away
/// with `BadSignature`, without any network access.
pub async fn refresh(
    client: &reqwest::Client,
    cache_dir: &Path,
    pubkey: &str,
    current_version: u32,
) -> Result<Option<DataBundle>, DataError> {
    if parse_pubkey(pubkey).is_none() {
        return Err(DataError::BadSignature);
    }
    let list = get_bytes(
        client,
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=100"),
    )
    .await?;
    let list = String::from_utf8_lossy(&list);
    let (tag, json_url, sig_url) =
        pick_data_release(&list).ok_or_else(|| net("no data release found"))?;
    if data_tag_version(&tag).is_some_and(|n| n <= current_version) {
        return Ok(None);
    }
    let json = get_bytes(client, &json_url).await?;
    let sig = String::from_utf8_lossy(&get_bytes(client, &sig_url).await?).into_owned();
    let bundle = verify_bundle(&json, &sig, pubkey)?;
    if bundle.version <= current_version {
        return Ok(None);
    }
    fs::create_dir_all(cache_dir).map_err(net)?;
    fs::write(cache_dir.join(DATA_FILE), &json).map_err(net)?;
    fs::write(cache_dir.join(SIG_FILE), sig).map_err(net)?;
    Ok(Some(bundle))
}

/// Interval between two data checks (at startup, then every 6 h).
pub const REFRESH_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 3600);

/// Sync loop: calls `refresh` at time 0 then every `every`,
/// and passes each newer bundle to `on_bundle`. Failures are silent
/// (the embedded or cached bundle stays in use).
pub async fn sync_loop(
    cache_dir: std::path::PathBuf,
    pubkey: &str,
    mut current_version: u32,
    every: std::time::Duration,
    mut on_bundle: impl FnMut(DataBundle),
) {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
    else {
        return;
    };
    let mut interval = tokio::time::interval(every);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        if let Ok(Some(bundle)) = refresh(&client, &cache_dir, pubkey, current_version).await {
            current_version = bundle.version;
            on_bundle(bundle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct Keys {
        pubkey: String,
        sk: minisign::SecretKey,
    }

    fn keys() -> Keys {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        Keys {
            pubkey: kp.pk.to_box().unwrap().into_string(),
            sk: kp.sk,
        }
    }

    fn sign(k: &Keys, data: &[u8]) -> String {
        minisign::sign(
            None,
            &k.sk,
            Cursor::new(data),
            Some("trusted"),
            Some("test"),
        )
        .unwrap()
        .into_string()
    }

    fn bundle_json(version: u32) -> Vec<u8> {
        let mut v: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/sc-rpc-data.json")).unwrap();
        v["version"] = version.into();
        v.to_string().into_bytes()
    }

    #[test]
    fn verify_bundle_accepts_signed_and_rejects_tampered() {
        let k = keys();
        let json = bundle_json(2);
        let sig = sign(&k, &json);
        assert_eq!(verify_bundle(&json, &sig, &k.pubkey).unwrap().version, 2);

        // Tauri format: key and signature encoded in base64.
        let (pk64, sig64) = (STANDARD.encode(&k.pubkey), STANDARD.encode(&sig));
        assert_eq!(verify_bundle(&json, &sig64, &pk64).unwrap().version, 2);

        let mut bad = json.clone();
        bad[10] ^= 1;
        assert!(matches!(
            verify_bundle(&bad, &sig, &k.pubkey),
            Err(DataError::BadSignature)
        ));
        // Wrong key and unset key.
        assert!(matches!(
            verify_bundle(&json, &sig, &keys().pubkey),
            Err(DataError::BadSignature)
        ));
        assert!(matches!(
            verify_bundle(&json, &sig, "UNSET"),
            Err(DataError::BadSignature)
        ));
    }

    #[test]
    fn embedded_pubkey_parses() {
        // A key that does not parse silently disables data updates.
        assert!(parse_pubkey(DATA_PUBKEY).is_some());
    }

    #[test]
    fn load_best_prefers_newer_valid_cache() {
        let k = keys();
        let dir = tempfile::tempdir().unwrap();
        let embedded = DataBundle::embedded().version;

        // No cache: embedded.
        assert_eq!(load_best(dir.path(), &k.pubkey).version, embedded);

        // Valid and newer cache.
        let json = bundle_json(embedded + 1);
        fs::write(dir.path().join(DATA_FILE), &json).unwrap();
        fs::write(dir.path().join(SIG_FILE), sign(&k, &json)).unwrap();
        assert_eq!(load_best(dir.path(), &k.pubkey).version, embedded + 1);

        // Unknown key (UNSET): embedded.
        assert_eq!(load_best(dir.path(), "UNSET").version, embedded);

        // Corrupt cache: embedded.
        let mut bad = json.clone();
        bad[10] ^= 1;
        fs::write(dir.path().join(DATA_FILE), &bad).unwrap();
        assert_eq!(load_best(dir.path(), &k.pubkey).version, embedded);

        // Valid cache but older than the embedded one: embedded.
        if embedded > 1 {
            let old = bundle_json(embedded - 1);
            fs::write(dir.path().join(DATA_FILE), &old).unwrap();
            fs::write(dir.path().join(SIG_FILE), sign(&k, &old)).unwrap();
            assert_eq!(load_best(dir.path(), &k.pubkey).version, embedded);
        }
    }

    #[tokio::test]
    async fn refresh_with_unset_key_fails_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let client = reqwest::Client::new();
        let r = refresh(&client, dir.path(), "UNSET", 1).await;
        assert!(matches!(r, Err(DataError::BadSignature)));
        assert!(!dir.path().join(DATA_FILE).exists());
    }

    #[test]
    fn data_tag_version_parses_only_data_tags() {
        assert_eq!(data_tag_version("data-v7"), Some(7));
        assert_eq!(data_tag_version("v1.0.0"), None);
        assert_eq!(data_tag_version("data-vx"), None);
    }

    #[test]
    fn pick_data_release_takes_highest_n() {
        let rel = |tag: &str, assets: &[&str], draft: bool| {
            serde_json::json!({
                "tag_name": tag,
                "draft": draft,
                "assets": assets.iter().map(|n| serde_json::json!({
                    "name": n,
                    "browser_download_url": format!("https://example.test/{tag}/{n}")
                })).collect::<Vec<_>>()
            })
        };
        let both = [DATA_FILE, SIG_FILE];
        let list = serde_json::json!([
            rel("v1.0.0", &both, false),
            rel("data-v2", &both, false),
            rel("data-v10", &both, false),
            rel("data-v11", &[DATA_FILE], false),
            rel("data-v12", &both, true),
            rel("data-vx", &both, false),
        ])
        .to_string();
        let (tag, json, sig) = pick_data_release(&list).unwrap();
        assert_eq!(tag, "data-v10");
        assert_eq!(json, "https://example.test/data-v10/sc-rpc-data.json");
        assert_eq!(
            sig,
            "https://example.test/data-v10/sc-rpc-data.json.minisig"
        );
        assert_eq!(pick_data_release("[]"), None);
        assert_eq!(pick_data_release("not json"), None);
    }
}
