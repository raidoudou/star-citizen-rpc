//! Affiche le flux de télémétrie du jeu, champ par champ, à chaque changement.
//!
//! Outil de recherche: sert à découvrir quels champs bougent pendant une action
//! en jeu (saut quantique, atterrissage...). Lecture seule, loopback uniquement.
//!
//! Usage: `cargo run -p sc-rpc-core --example telemetry-dump -- <StarCitizen.exe> [port]`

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
/// Champs trop bavards pour être utiles ici.
const SKIP: &[&str] = &["force_feedback", "actor.vitals", "actor.environment"];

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
        // Arrondi: évite d'afficher chaque micro-variation d'une jauge.
        // Les jauges (carburant...) vont de 0 à 1: on garde des décimales,
        // et les valeurs minuscules (densité résiduelle) en notation scientifique.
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
        if SKIP.iter().any(|s| key.starts_with(s)) {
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

    let channel = Endpoint::from_shared(format!("http://127.0.0.1:{port}"))?
        .connect_timeout(Duration::from_secs(3))
        .connect()
        .await?;
    let mut grpc = tonic::client::Grpc::new(channel);
    grpc.ready().await?;
    let mut stream = grpc
        .server_streaming(
            Request::new(Bytes::new()),
            PathAndQuery::from_static(PATH),
            RawCodec,
        )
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
        // Une trame ne porte souvent qu'une partie du flux: on fusionne.
        for (k, v) in &cur {
            if last.get(k) != Some(v) {
                println!("{} {k} = {v}", now());
                last.insert(k.clone(), v.clone());
            }
        }
        // Un champ revenu à sa valeur par défaut (0, false) n'est pas transmis:
        // il disparaît d'une section pourtant présente dans la trame.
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
