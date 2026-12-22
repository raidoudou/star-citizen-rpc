//! Prints the game telemetry stream, field by field, on every change.
//!
//! Research tool: finds out which fields move during an in-game action
//! (quantum travel, landing...). Read-only, loopback only.
//!
//! Usage: `cargo run -p sc-rpc-core --example telemetry-dump -- <StarCitizen.exe> [port] [--all]`
//! The 5.0 passphrase comes from `SCRPC_PASSPHRASE` or the channel's profile.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use bytes::{Buf, BufMut, Bytes};
use prost_reflect::{DynamicMessage, Value};
use sc_rpc_core::telemetry::schema::{load_pool, STREAM_RESPONSE};
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::Endpoint;
use tonic::{Request, Status};

const PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";
/// Fields too noisy to be useful here, printed with `--all`.
const SKIP: &[&str] = &[
    "header",
    "force_feedback",
    "actor.vitals",
    "actor.environment",
];

/// Prints every field of `msg`, nested messages included, once per type.
fn print_schema(msg: &prost_reflect::MessageDescriptor, indent: usize, seen: &mut Vec<String>) {
    for f in msg.fields() {
        let list = if f.is_list() { "[]" } else { "" };
        match f.kind() {
            prost_reflect::Kind::Message(m) => {
                println!("{:indent$}{}{list}: {}", "", f.name(), m.full_name());
                if !seen.contains(&m.full_name().to_string()) {
                    seen.push(m.full_name().to_string());
                    print_schema(&m, indent + 2, seen);
                }
            }
            prost_reflect::Kind::Enum(e) => {
                let values: Vec<_> = e.values().map(|v| v.name().to_string()).collect();
                println!(
                    "{:indent$}{}{list}: enum {}",
                    "",
                    f.name(),
                    values.join("|")
                );
            }
            k => println!("{:indent$}{}{list}: {k:?}", "", f.name()),
        }
    }
}

#[derive(Clone, Copy)]
struct RawCodec;
struct Raw;

impl Encoder for Raw {
    type Item = Bytes;
    type Error = Status;
    fn encode(&mut self, item: Bytes, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        dst.put_slice(&item);
        Ok(())
    }
}

impl Decoder for Raw {
    type Item = Bytes;
    type Error = Status;
    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Bytes>, Status> {
        Ok(Some(src.copy_to_bytes(src.remaining())))
    }
}

impl Codec for RawCodec {
    type Encode = Bytes;
    type Decode = Bytes;
    type Encoder = Raw;
    type Decoder = Raw;
    fn encoder(&mut self) -> Raw {
        Raw
    }
    fn decoder(&mut self) -> Raw {
        Raw
    }
}

fn scalar(v: &Value) -> String {
    match v {
        // Rounding: avoids printing every tiny change of a gauge.
        // Gauges (fuel...) go from 0 to 1: keep decimals,
        // and tiny values (residual density) in scientific notation.
        Value::F32(f) if *f != 0.0 && f.abs() < 0.001 => format!("{f:.2e}"),
        Value::F64(f) if *f != 0.0 && f.abs() < 0.001 => format!("{f:.2e}"),
        Value::F32(f) if f.abs() < 100.0 => format!("{f:.3}"),
        Value::F64(f) if f.abs() < 100.0 => format!("{f:.3}"),
        Value::F32(f) => format!("{f:.0}"),
        Value::F64(f) => format!("{f:.0}"),
        Value::String(s) => format!("{s:?}"),
        other => format!("{other:?}"),
    }
}

fn flatten(prefix: &str, msg: &DynamicMessage, out: &mut BTreeMap<String, String>) {
    for (field, value) in msg.fields() {
        let key = if prefix.is_empty() {
            field.name().to_string()
        } else {
            format!("{prefix}.{}", field.name())
        };
        if SKIP.iter().any(|s| key.starts_with(s)) && !std::env::args().any(|a| a == "--all") {
            continue;
        }
        match value {
            Value::Message(m) => flatten(&key, m, out),
            Value::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    match item {
                        Value::Message(m) => flatten(&format!("{key}[{i}]"), m, out),
                        other => {
                            out.insert(format!("{key}[{i}]"), scalar(other));
                        }
                    }
                }
            }
            other => {
                out.insert(key, scalar(other));
            }
        }
    }
}

fn now() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{:02}:{:02}:{:02}Z", t / 3600 % 24, t / 60 % 60, t % 60)
}

/// `SCRPC_PASSPHRASE`, else `GameTelemetryPassphrase` from the channel's
/// default profile (`<channel>/user/client/0/Profiles/default/attributes.xml`).
fn passphrase(exe: &Path) -> Option<String> {
    if let Ok(p) = std::env::var("SCRPC_PASSPHRASE") {
        return Some(p);
    }
    let user_cfg = exe.parent()?.parent()?.join("user.cfg");
    sc_rpc_core::telemetry::passphrase::read(
        &sc_rpc_core::telemetry::passphrase::profile_attributes(&user_cfg),
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let exe = args
        .next()
        .ok_or("usage: telemetry-dump <StarCitizen.exe> [port]")?;
    let port: u16 = args.next().map_or(Ok(50051), |p| p.parse())?;
    let cache = std::env::temp_dir().join("scrpc-telemetry-dump");
    let pool = load_pool(Path::new(&exe), &cache)?;
    let desc = pool
        .get_message_by_name(STREAM_RESPONSE)
        .ok_or("stream response type missing from schema")?;
    if std::env::args().any(|a| a == "--schema") {
        print_schema(&desc, 0, &mut Vec::new());
        for svc in pool.services() {
            for m in svc.methods() {
                println!("rpc {}/{}", svc.full_name(), m.name());
            }
        }
        return Ok(());
    }

    let channel = Endpoint::from_shared(format!("http://127.0.0.1:{port}"))?
        .connect_timeout(Duration::from_secs(3))
        .connect()
        .await?;
    let mut grpc = tonic::client::Grpc::new(channel);
    grpc.ready().await?;
    let mut request = Request::new(Bytes::new());
    // 5.0: the game asks for `authorization: Bearer <passphrase>`.
    if let Some(pass) = passphrase(Path::new(&exe)) {
        request
            .metadata_mut()
            .insert("authorization", format!("Bearer {pass}").parse()?);
    }
    let mut stream = grpc
        .server_streaming(request, PathAndQuery::from_static(PATH), RawCodec)
        .await?
        .into_inner();
    println!("{} connected to 127.0.0.1:{port}", now());

    let mut last: BTreeMap<String, String> = BTreeMap::new();
    while let Some(frame) = stream.message().await? {
        let Ok(msg) = DynamicMessage::decode(desc.clone(), frame) else {
            continue;
        };
        let mut cur = BTreeMap::new();
        flatten("", &msg, &mut cur);
        // A frame often carries only part of the stream: merge.
        for (k, v) in &cur {
            if last.get(k) != Some(v) {
                println!("{} {k} = {v}", now());
                last.insert(k.clone(), v.clone());
            }
        }
        // A field back to its default value (0, false) is not sent:
        // it vanishes from a section that is still in the frame.
        let sections: Vec<&str> = cur.keys().filter_map(|k| k.split('.').next()).collect();
        let gone: Vec<String> = last
            .keys()
            .filter(|k| !cur.contains_key(*k))
            .filter(|k| k.split('.').next().is_some_and(|s| sections.contains(&s)))
            .cloned()
            .collect();
        for k in gone {
            println!("{} {k} = <default>", now());
            last.remove(&k);
        }
    }
    println!("{} stream ended", now());
    Ok(())
}
