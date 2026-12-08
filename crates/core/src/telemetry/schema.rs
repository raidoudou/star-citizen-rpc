//! Extraction du schéma protobuf de télémétrie embarqué dans l'exécutable du jeu.
//!
//! L'exe contient des `FileDescriptorProto` sérialisés pour le package
//! `sc.game.telemetry.v1`. On les retrouve en scannant le binaire, puis on les
//! range dans un `DescriptorPool` (avec un cache disque).

use std::path::Path;
use std::time::UNIX_EPOCH;

use prost::Message;
use prost_reflect::DescriptorPool;
use prost_types::{FileDescriptorProto, FileDescriptorSet};

/// Nom complet du message de réponse du flux de télémétrie.
pub const STREAM_RESPONSE: &str = "sc.game.telemetry.v1.TelemetryStreamResponse";

/// Préfixe des noms de fichiers `.proto` recherchés.
const NAME_PREFIX: &[u8] = b"sc/game/telemetry/v1/";

#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    #[error("no telemetry schema found in the executable")]
    NotFound,
    #[error("unresolved schema files: {0:?}")]
    Unresolved(Vec<String>),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("decode error: {0}")]
    Decode(String),
}

/// Lit un varint à `pos`; renvoie `(valeur, position suivante)`.
fn read_varint(buf: &[u8], mut pos: usize) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for shift in (0..70).step_by(7) {
        let byte = *buf.get(pos)?;
        pos += 1;
        if shift < 64 {
            value |= u64::from(byte & 0x7F) << shift;
        }
        if byte & 0x80 == 0 {
            return Some((value, pos));
        }
    }
    None
}

/// Parcourt les champs d'un `FileDescriptorProto` à partir de `start` et
/// renvoie la position de fin du dernier champ valide.
fn walk_file_descriptor(buf: &[u8], start: usize) -> usize {
    let mut pos = start;
    let mut seen_name = false;
    loop {
        let Some((tag, after_tag)) = read_varint(buf, pos) else {
            return pos;
        };
        let (field, wire) = (tag >> 3, tag & 7);
        let valid = match field {
            1..=9 | 12 | 15 => wire == 2,
            10 | 11 => wire == 0 || wire == 2,
            14 => wire == 0,
            _ => false,
        };
        // `name` n'apparaît qu'une fois: un second champ 1 marque le début du
        // descripteur suivant, collé au premier.
        if !valid || (field == 1 && seen_name) {
            return pos;
        }
        seen_name |= field == 1;
        let Some((value, body)) = read_varint(buf, after_tag) else {
            return pos;
        };
        pos = if wire == 0 {
            body
        } else {
            match usize::try_from(value)
                .ok()
                .and_then(|l| body.checked_add(l))
                .filter(|&e| e <= buf.len())
            {
                Some(e) => e,
                None => return pos,
            }
        };
    }
}

/// Extrait de l'exe tous les `FileDescriptorProto` du package de télémétrie.
pub fn extract_descriptors(exe_bytes: &[u8]) -> Vec<FileDescriptorProto> {
    let mut found: Vec<FileDescriptorProto> = Vec::new();
    for hit in memchr::memmem::find_iter(exe_bytes, NAME_PREFIX) {
        // `0x0A <varint len>` doit précéder le nom.
        let Some(start) = (1..=5).find_map(|back| {
            let start = hit.checked_sub(back)?;
            let (len, after) = read_varint(exe_bytes, start + 1)?;
            let ok = exe_bytes[start] == 0x0A
                && after == hit
                && usize::try_from(len).is_ok_and(|l| l >= NAME_PREFIX.len());
            ok.then_some(start)
        }) else {
            continue;
        };
        let end = walk_file_descriptor(exe_bytes, start);
        let Ok(fdp) = FileDescriptorProto::decode(&exe_bytes[start..end]) else {
            continue;
        };
        if !fdp.name().starts_with("sc/game/telemetry/v1/") {
            continue;
        }
        if found.iter().all(|f| f.name() != fdp.name()) {
            found.push(fdp);
        }
    }
    found
}

/// Construit un pool en réessayant tant que des fichiers restent (ordre des
/// dépendances quelconque).
fn build_pool(files: Vec<FileDescriptorProto>) -> Result<DescriptorPool, SchemaError> {
    let mut pool = DescriptorPool::new();
    let mut remaining = files;
    while !remaining.is_empty() {
        let before = remaining.len();
        remaining.retain(|f| pool.add_file_descriptor_proto(f.clone()).is_err());
        if remaining.len() == before {
            return Err(SchemaError::Unresolved(
                remaining.iter().map(|f| f.name().to_owned()).collect(),
            ));
        }
    }
    Ok(pool)
}

fn pool_from_cache(path: &Path) -> Option<DescriptorPool> {
    let bytes = std::fs::read(path).ok()?;
    let set = FileDescriptorSet::decode(bytes.as_slice()).ok()?;
    build_pool(set.file).ok()
}

/// Charge le schéma de télémétrie depuis l'exe, avec un cache disque
/// `<cache_dir>/schema-<taille>-<mtime>.bin`.
pub fn load_pool(exe: &Path, cache_dir: &Path) -> Result<DescriptorPool, SchemaError> {
    let meta = std::fs::metadata(exe)?;
    let mtime = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let cache_file = cache_dir.join(format!("schema-{}-{}.bin", meta.len(), mtime));

    if let Some(pool) = pool_from_cache(&cache_file) {
        return Ok(pool);
    }

    let bytes = std::fs::read(exe)?;
    let files = extract_descriptors(&bytes);
    drop(bytes);
    if files.is_empty() {
        return Err(SchemaError::NotFound);
    }
    let set = FileDescriptorSet { file: files };
    let pool = build_pool(set.file.clone())?;

    std::fs::create_dir_all(cache_dir)?;
    std::fs::write(&cache_file, set.encode_to_vec())?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost_types::{field_descriptor_proto::Type, DescriptorProto, FieldDescriptorProto};
    use std::fs::File;

    const FIXTURE_NAME: &str = "sc/game/telemetry/v1/telemetry_fixture.proto";

    fn fixture_fdp() -> FileDescriptorProto {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/proto");
        let set = protox::compile([FIXTURE_NAME], [root]).unwrap();
        set.file.into_iter().next().unwrap()
    }

    /// Bruit déterministe sans l'octet 0x0A (évite les faux départs).
    fn noise(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 200) as u8 + 11).collect()
    }

    fn fake_exe(fdps: &[FileDescriptorProto]) -> Vec<u8> {
        let mut bytes = noise(4096);
        for f in fdps {
            bytes.extend(f.encode_to_vec());
            bytes.extend(noise(4096));
        }
        bytes
    }

    #[test]
    fn extracts_descriptor_embedded_in_noise() {
        let bytes = fake_exe(&[fixture_fdp()]);
        let found = extract_descriptors(&bytes);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), FIXTURE_NAME);
        assert_eq!(found[0], fixture_fdp());
    }

    #[test]
    fn pool_resolves_stream_response() {
        let dir = tempdir("pool");
        let exe = dir.path().join("fake.exe");
        std::fs::write(&exe, fake_exe(&[fixture_fdp()])).unwrap();
        let pool = load_pool(&exe, &dir.path().join("cache")).unwrap();
        assert!(pool.get_message_by_name(STREAM_RESPONSE).is_some());
    }

    #[test]
    fn cache_hit_skips_scan() {
        let dir = tempdir("cache");
        let exe = dir.path().join("fake.exe");
        let cache = dir.path().join("cache");
        let original = fake_exe(&[fixture_fdp()]);
        std::fs::write(&exe, &original).unwrap();
        let mtime = std::fs::metadata(&exe).unwrap().modified().unwrap();

        load_pool(&exe, &cache).unwrap();
        let entries: Vec<_> = std::fs::read_dir(&cache).unwrap().collect();
        assert_eq!(entries.len(), 1);

        // Même taille, même mtime, mais contenu sans schéma: seul le cache peut répondre.
        std::fs::write(&exe, vec![0u8; original.len()]).unwrap();
        File::options()
            .write(true)
            .open(&exe)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        let pool = load_pool(&exe, &cache).unwrap();
        assert!(pool.get_message_by_name(STREAM_RESPONSE).is_some());
    }

    #[test]
    fn corrupt_cache_is_rescanned() {
        let dir = tempdir("corrupt");
        let exe = dir.path().join("fake.exe");
        let cache = dir.path().join("cache");
        std::fs::write(&exe, fake_exe(&[fixture_fdp()])).unwrap();
        load_pool(&exe, &cache).unwrap();
        let file = std::fs::read_dir(&cache).unwrap().next().unwrap().unwrap();
        std::fs::write(file.path(), [0xFFu8; 16]).unwrap();
        let pool = load_pool(&exe, &cache).unwrap();
        assert!(pool.get_message_by_name(STREAM_RESPONSE).is_some());
        assert!(pool_from_cache(&file.path()).is_some());
    }

    #[test]
    fn no_descriptor_is_an_error() {
        let dir = tempdir("none");
        let exe = dir.path().join("fake.exe");
        std::fs::write(&exe, noise(8192)).unwrap();
        let err = load_pool(&exe, &dir.path().join("cache")).unwrap_err();
        assert!(matches!(err, SchemaError::NotFound));
    }

    fn two_files() -> (FileDescriptorProto, FileDescriptorProto) {
        let types = FileDescriptorProto {
            name: Some("sc/game/telemetry/v1/types.proto".into()),
            package: Some("sc.game.telemetry.v1".into()),
            syntax: Some("proto3".into()),
            message_type: vec![DescriptorProto {
                name: Some("Foo".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let api = FileDescriptorProto {
            name: Some("sc/game/telemetry/v1/api.proto".into()),
            package: Some("sc.game.telemetry.v1".into()),
            syntax: Some("proto3".into()),
            dependency: vec!["sc/game/telemetry/v1/types.proto".into()],
            message_type: vec![DescriptorProto {
                name: Some("Bar".into()),
                field: vec![FieldDescriptorProto {
                    name: Some("foo".into()),
                    number: Some(1),
                    r#type: Some(Type::Message as i32),
                    type_name: Some(".sc.game.telemetry.v1.Foo".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        (types, api)
    }

    #[test]
    fn pool_handles_dependencies_in_reverse_order() {
        let (types, api) = two_files();
        // api (dépend de types) d'abord, puis types, collés l'un à l'autre.
        let mut bytes = noise(1024);
        bytes.extend(api.encode_to_vec());
        bytes.extend(types.encode_to_vec());
        bytes.extend(noise(1024));
        let found = extract_descriptors(&bytes);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], api);
        assert_eq!(found[1], types);

        let pool = build_pool(found).unwrap();
        assert!(pool
            .get_message_by_name("sc.game.telemetry.v1.Bar")
            .is_some());
    }

    #[test]
    fn missing_dependency_is_unresolved() {
        let (_, api) = two_files();
        match build_pool(vec![api]) {
            Err(SchemaError::Unresolved(names)) => {
                assert_eq!(names, vec!["sc/game/telemetry/v1/api.proto".to_owned()]);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    /// Dossier temporaire supprimé en fin de test.
    fn tempdir(tag: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("scrpc-schema-{tag}-"))
            .tempdir()
            .unwrap()
    }
}
