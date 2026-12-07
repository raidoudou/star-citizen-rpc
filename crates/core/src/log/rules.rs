//! Règles de reconnaissance des lignes de Game.log.

use regex::Regex;

use crate::data::{required_groups, DataError, LogEventKind, RuleDef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEvent {
    LoadingScreenClosed { map: String },
    JoinPu { shard: String },
    ArmisticeEnter,
    ArmisticeLeave,
    JurisdictionEnter { name: String },
    QuantumArrived,
    TelemetryPort(u16),
    Handle(String),
    VehicleControlReleased { class: String },
}

#[derive(Debug)]
pub struct LogRules {
    rules: Vec<(LogEventKind, Regex)>,
}

impl LogRules {
    pub fn compile(defs: &[RuleDef]) -> Result<LogRules, DataError> {
        let mut rules = Vec::with_capacity(defs.len());
        for def in defs {
            let re = Regex::new(&def.pattern).map_err(|source| DataError::BadRegex {
                rule: def.id.clone(),
                source,
            })?;
            for &group in required_groups(def.event) {
                if !re.capture_names().flatten().any(|n| n == group) {
                    return Err(DataError::MissingGroup {
                        rule: def.id.clone(),
                        group,
                    });
                }
            }
            rules.push((def.event, re));
        }
        Ok(LogRules { rules })
    }

    /// Événement de la première règle qui correspond à la ligne.
    pub fn match_line(&self, line: &str) -> Option<LogEvent> {
        let (kind, caps) = self
            .rules
            .iter()
            .find_map(|(kind, re)| re.captures(line).map(|c| (*kind, c)))?;
        let group = |name: &str| caps.name(name).map(|m| m.as_str().to_string());
        Some(match kind {
            LogEventKind::LoadingScreenClosed => {
                LogEvent::LoadingScreenClosed { map: group("map")? }
            }
            LogEventKind::JoinPu => LogEvent::JoinPu {
                shard: group("shard")?,
            },
            LogEventKind::ArmisticeEnter => LogEvent::ArmisticeEnter,
            LogEventKind::ArmisticeLeave => LogEvent::ArmisticeLeave,
            LogEventKind::JurisdictionEnter => LogEvent::JurisdictionEnter {
                name: group("name")?,
            },
            LogEventKind::QuantumArrived => LogEvent::QuantumArrived,
            LogEventKind::TelemetryPort => LogEvent::TelemetryPort(group("port")?.parse().ok()?),
            LogEventKind::Handle => LogEvent::Handle(group("handle")?),
            LogEventKind::VehicleControlReleased => LogEvent::VehicleControlReleased {
                class: group("class")?,
            },
        })
    }
}

/// Code de région d'un shard (`ptu_use1b_13248297_020` -> `use1`).
pub fn region_code(shard: &str) -> Option<String> {
    let re = Regex::new(r"^[a-z]{2,4}\d$").expect("static regex");
    shard.split('_').find_map(|seg| {
        if re.is_match(seg) {
            return Some(seg.to_string());
        }
        let last = seg.chars().last()?;
        if !last.is_ascii_lowercase() {
            return None;
        }
        let rest = &seg[..seg.len() - 1];
        re.is_match(rest).then(|| rest.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::DataBundle;

    fn rules() -> LogRules {
        LogRules::compile(&DataBundle::embedded().log_rules).unwrap()
    }

    fn fixture() -> &'static str {
        include_str!("../../tests/fixtures/game_sample.log")
    }

    fn events() -> Vec<LogEvent> {
        let r = rules();
        fixture().lines().filter_map(|l| r.match_line(l)).collect()
    }

    #[test]
    fn matches_each_rule_from_fixture() {
        use LogEvent::*;
        assert_eq!(
            events(),
            vec![
                JoinPu {
                    shard: "pub_euw1b_9999999_100".into()
                },
                LoadingScreenClosed {
                    map: "Stanton".into()
                },
                ArmisticeEnter,
                ArmisticeLeave,
                JurisdictionEnter {
                    name: "Crusader Security".into()
                },
                QuantumArrived,
                TelemetryPort(50051),
                Handle("TestPilot".into()),
                VehicleControlReleased {
                    class: "RSI_Perseus_000000000123".into()
                },
            ]
        );
    }

    #[test]
    fn noise_matches_nothing() {
        let r = rules();
        assert_eq!(
            r.match_line("<2026-12-01T19:59:00.000Z> [Notice] <Some Noise> hi"),
            None
        );
        assert_eq!(r.match_line(""), None);
    }

    #[test]
    fn non_u16_port_yields_no_event() {
        let r = rules();
        assert_eq!(
            r.match_line("GameTelemetryService]: 127.0.0.1:99999 [Insecure]"),
            None
        );
    }

    #[test]
    fn compile_rejects_missing_group_and_bad_regex() {
        let bad = |pattern: &str, event| RuleDef {
            id: "x".into(),
            pattern: pattern.into(),
            event,
        };
        assert!(matches!(
            LogRules::compile(&[bad("Handle", LogEventKind::Handle)]),
            Err(DataError::MissingGroup { .. })
        ));
        assert!(matches!(
            LogRules::compile(&[bad("(", LogEventKind::QuantumArrived)]),
            Err(DataError::BadRegex { .. })
        ));
    }

    #[test]
    fn region_code_from_shard() {
        assert_eq!(
            region_code("ptu_use1b_13248297_020").as_deref(),
            Some("use1")
        );
        assert_eq!(
            region_code("pub_euw1b_9999999_100").as_deref(),
            Some("euw1")
        );
        assert_eq!(region_code("pub_euw1_1").as_deref(), Some("euw1"));
        assert_eq!(region_code("garbage"), None);
    }
}
