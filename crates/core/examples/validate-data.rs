//! Validates `data/sc-rpc-data.json` (schema and compilable rules).
//!
//! With a tag (argument or `GITHUB_REF_NAME`, shaped `data-vN`), also checks that
//! `version == N`. Non-zero exit code on any failure.

use sc_rpc_core::data::DataBundle;
use sc_rpc_core::datasync::data_tag_version;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/sc-rpc-data.json");
    let json = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let bundle = DataBundle::parse(&json).map_err(|e| e.to_string())?;

    let tag = std::env::args().nth(1).or_else(|| {
        std::env::var("GITHUB_REF_NAME")
            .ok()
            .filter(|t| t.starts_with("data-v"))
    });
    if let Some(tag) = tag {
        let n = data_tag_version(&tag).ok_or_else(|| format!("bad data tag: {tag}"))?;
        if bundle.version != n {
            return Err(format!(
                "version {} does not match tag {tag}",
                bundle.version
            ));
        }
    }
    println!("OK version {}", bundle.version);
    Ok(())
}
