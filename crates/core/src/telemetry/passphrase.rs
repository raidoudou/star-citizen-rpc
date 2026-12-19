//! Telemetry passphrase (game 5.0+).
//!
//! The game asks every client for `authorization: Bearer <passphrase>`.
//! It keeps the passphrase in the channel's default profile,
//! `<channel>/user/client/0/Profiles/default/attributes.xml`, as
//! `<Attr name="GameTelemetryPassphrase" value="..."/>`. It is read again
//! before each connection, so a regenerated passphrase is picked up.

use std::path::{Path, PathBuf};

const ATTR: &str = "GameTelemetryPassphrase";

/// Profile file of the channel whose `user.cfg` is `user_cfg`.
pub fn profile_attributes(user_cfg: &Path) -> PathBuf {
    user_cfg
        .with_file_name("user")
        .join("client")
        .join("0")
        .join("Profiles")
        .join("default")
        .join("attributes.xml")
}

/// Passphrase stored in `attributes.xml`, if any (empty counts as none).
pub fn read(attributes: &Path) -> Option<String> {
    parse(&std::fs::read_to_string(attributes).ok()?)
}

fn parse(xml: &str) -> Option<String> {
    let start = xml.find(&format!("name=\"{ATTR}\""))?;
    let tail = &xml[start..];
    let tag_end = tail.find('>')?;
    let tag = &tail[..tag_end];
    let value = tag.find("value=\"")? + "value=\"".len();
    let raw = &tag[value..value + tag[value..].find('"')?];
    let pass = unescape(raw);
    (!pass.is_empty()).then_some(pass)
}

/// The five XML entities (a custom passphrase may contain `&`, `<`, `"`...).
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_path_from_user_cfg() {
        let p = profile_attributes(Path::new("C:/SC/PTU/user.cfg"));
        assert_eq!(
            p,
            Path::new("C:/SC/PTU/user/client/0/Profiles/default/attributes.xml")
        );
    }

    #[test]
    fn parses_the_attribute() {
        let xml = r#"<Attributes Version="1">
 <Attr name="GameTelemetryEnabled" value="1"/>
 <Attr name="GameTelemetryPassphrase" value="alpha-bravo-charlie"/>
</Attributes>"#;
        assert_eq!(parse(xml).as_deref(), Some("alpha-bravo-charlie"));
    }

    #[test]
    fn unescapes_custom_passphrases() {
        let xml =
            r#"<Attr name="GameTelemetryPassphrase" value="a&amp;b &lt;c&gt; &quot;d&quot;"/>"#;
        assert_eq!(parse(xml).as_deref(), Some(r#"a&b <c> "d""#));
    }

    #[test]
    fn missing_or_empty_is_none() {
        assert_eq!(
            parse(r#"<Attr name="GameTelemetryEnabled" value="1"/>"#),
            None
        );
        assert_eq!(
            parse(r#"<Attr name="GameTelemetryPassphrase" value=""/>"#),
            None
        );
        // The value of another attribute is never taken.
        assert_eq!(
            parse(r#"<Attr name="GameTelemetryPassphrase"/><Attr name="x" value="y"/>"#),
            None
        );
    }

    #[test]
    fn reads_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = profile_attributes(&dir.path().join("user.cfg"));
        assert_eq!(read(&path), None);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"<Attr name="GameTelemetryPassphrase" value="x-y-z"/>"#,
        )
        .unwrap();
        assert_eq!(read(&path).as_deref(), Some("x-y-z"));
    }
}
