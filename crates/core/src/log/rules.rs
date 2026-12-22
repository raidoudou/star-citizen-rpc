//! Rules that recognize Game.log lines.

use regex::Regex;

use crate::data::{required_groups, DataError, LogEventKind, RuleDef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEvent {
    LoadingScreenOpened,
    LoadingScreenClosed { map: String },
    JoinPu { shard: String },
    ArmisticeEnter,
    ArmisticeLeave,
    JurisdictionEnter { name: String },
    QuantumArrived,
    TelemetryPort(u16),
    Handle(String),
    VehicleControlReleased { class: String },
    ActorDeath { victim: String, killer: String },
    LocalDeath,
    ActorDead { victim: String },
    ContractAccepted { mission: String },
    ContractEnded { mission: String },
    GameRules { rules: String },
    InventoryLocation { location: String },
    LandingChanged { from: String, to: String },
    LocalDowned,
    LocalRespawning,
    LocalSpawned,
    LocalHealed,
    TelemetryUnavailable,
    ShipChannelJoined { ship: String },
    ShipChannelLeft { ship: String },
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

    /// Event of the first rule that matches the line.
    pub fn match_line(&self, line: &str) -> Option<LogEvent> {
        let (kind, caps) = self
            .rules
            .iter()
            .filter(|(kind, _)| *kind != LogEventKind::Unknown)
            .find_map(|(kind, re)| re.captures(line).map(|c| (*kind, c)))?;
        let group = |name: &str| caps.name(name).map(|m| m.as_str().to_string());
        Some(match kind {
            LogEventKind::LoadingScreenOpened => LogEvent::LoadingScreenOpened,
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
            LogEventKind::ActorDeath => LogEvent::ActorDeath {
                victim: group("victim")?,
                killer: group("killer")?,
            },
            LogEventKind::LocalDeath => LogEvent::LocalDeath,
            LogEventKind::ActorDead => LogEvent::ActorDead {
                victim: group("victim")?,
            },
            LogEventKind::ContractAccepted => LogEvent::ContractAccepted {
                mission: group("mission")?,
            },
            LogEventKind::ContractEnded => LogEvent::ContractEnded {
                mission: group("mission")?,
            },
            LogEventKind::GameRules => LogEvent::GameRules {
                rules: group("rules")?,
            },
            LogEventKind::InventoryLocation => LogEvent::InventoryLocation {
                location: group("location")?,
            },
            LogEventKind::LandingChanged => LogEvent::LandingChanged {
                from: group("from")?,
                to: group("to")?,
            },
            LogEventKind::LocalDowned => LogEvent::LocalDowned,
            LogEventKind::LocalRespawning => LogEvent::LocalRespawning,
            LogEventKind::LocalSpawned => LogEvent::LocalSpawned,
            LogEventKind::LocalHealed => LogEvent::LocalHealed,
            LogEventKind::TelemetryUnavailable => LogEvent::TelemetryUnavailable,
            LogEventKind::ShipChannelJoined => LogEvent::ShipChannelJoined {
                ship: group("ship")?,
            },
            LogEventKind::ShipChannelLeft => LogEvent::ShipChannelLeft {
                ship: group("ship")?,
            },
            LogEventKind::Unknown => return None,
        })
    }
}

/// Region code of a shard (`ptu_use1b_13248297_020` -> `use1`).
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

    const MISSION: &str = "0f3c2a1b-1111-4222-8333-944445555666";

    #[test]
    fn matches_combat_contract_mode_and_location_lines() {
        use LogEvent::*;
        let r = rules();
        let cases: Vec<(String, LogEvent)> = vec![
            (
                "<2026-12-08T15:48:47.632Z> [CGlobalGameUI::OpenLoadingScreen] Started".into(),
                LoadingScreenOpened,
            ),
            (
                "<2026-12-08T03:00:00.000Z> [Notice] <Actor Death> CActor::Kill: 'Victim01' [201] in zone 'OOC_Stanton_2b' killed by 'raidstone' [205] using 'KLWE_Rifle' [Class KLWE_Rifle] with damage type 'Bullet' from direction x: 0 [Team_ActorTech][Actor]".into(),
                ActorDeath { victim: "Victim01".into(), killer: "raidstone".into() },
            ),
            (
                "<2026-12-08T03:00:00.000Z> [Notice] <[ActorState] Corpse> [ACTOR STATE][SSCActorStateCVars::LogCorpse] Player 'raidstone' <local client>: Entering control state dead. [Team_ActorTech][Actor]".into(),
                LocalDeath,
            ),
            (
                format!("<2026-12-08T03:00:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Contract Accepted: Eliminate All Hostiles: \" [9] to queue. New queue size: 1, MissionId: [{MISSION}], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]"),
                ContractAccepted { mission: MISSION.into() },
            ),
            (
                format!("<2026-12-08T03:00:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Contract Complete: Eliminate All Hostiles: \" [12] to queue. New queue size: 1, MissionId: [{MISSION}], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]"),
                ContractEnded { mission: MISSION.into() },
            ),
            (
                format!("<2026-12-08T03:00:00.000Z> [Notice] <EndMission> Ending mission for player. MissionId[{MISSION}] Player[raidstone] PlayerId[205] CompletionType[Abandon] Reason[Player abandoned] [Team_MissionFeatures][Missions]"),
                ContractEnded { mission: MISSION.into() },
            ),
            (
                "<2026-12-08T02:01:52.100Z> [Notice] <Context Establisher Done> establisher=\"Network\" runningTime=64.329926 map=\"megamap\" gamerules=\"SC_Default\" sessionId=\"0528aa68e5ca34793464765c6afcc0cf\" [Team_Network][Network][Replication][Loading][Persistence]".into(),
                GameRules { rules: "SC_Default".into() },
            ),
            (
                "<2026-12-08T02:30:00.000Z> [Notice] <RequestLocationInventory> Player[raidstone] requested inventory for Location[Stanton4_NewBabbage] [Team_CoreGameplayFeatures][Inventory]".into(),
                InventoryLocation { location: "Stanton4_NewBabbage".into() },
            ),
            // Lines captured in game (LIVE 5.0, 2026-12-22): without
            // `grpc.client.server.*` in user.cfg, the port only shows here.
            (
                "<2026-12-22T20:55:24.020Z>    Endpoint '0.0.0.0:2942' Secured: False".into(),
                TelemetryPort(2942),
            ),
            (
                "<2026-12-22T21:16:25.023Z> [Notice] <Update Inventory Location> Player [raidstone] is changing location. Landing [1123010922] -> [0]. Location [1123010922] -> [2627827560]. Pending [0] [Team_CoreGameplayFeatures][Inventory]".into(),
                LandingChanged { from: "1123010922".into(), to: "0".into() },
            ),
            // Lines captured in game (LIVE 4.10, 2026-12-08).
            (
                "<2026-12-08T15:10:45.096Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Incapacitated: While incapacitated, ask others in your party, in chat, or through rescue service beacons to revive you before the 'Time to Death' timer expires.\" [28] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]".into(),
                LocalDowned,
            ),
            (
                "<2026-12-08T15:20:46.411Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Standby, Local Emergency Services Are En Route: \" [40] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]".into(),
                LocalRespawning,
            ),
            (
                "<2026-12-08T15:39:13.674Z> [Notice] <[ActorState] Dead> [ACTOR STATE][CSCActorControlStateDead::PrePhysicsUpdate] Actor 'raidstone' [205621716509] ejected from zone 'AEGS_Sabre_Raven_EX_975966783020' [975966783020] to zone 'OOC_Stanton_4b_Clio' [926796228075] due to previous zone being in a destroyed vehicle with detached interior. [Team_ActorFeatures][Actor]".into(),
                ActorDead { victim: "raidstone".into() },
            ),
            (
                "<2026-12-08T15:11:49.633Z> [CSessionManager::OnClientSpawned] Spawned!".into(),
                LocalSpawned,
            ),
            // Lines captured in game (5.0 PTU, 2026-12-19): boarding and leaving a ship.
            (
                "<2026-12-19T00:54:50.026Z> [Notice] <SHUDEvent_OnNotification> Added notification \"You have joined channel 'Drake Corsair : raidstone'.".into(),
                ShipChannelJoined { ship: "Drake Corsair".into() },
            ),
            (
                "<2026-12-19T01:00:23.757Z> [Notice] <SHUDEvent_OnNotification> Added notification \"You have left the channel 'Drake Corsair : raidstone'.".into(),
                ShipChannelLeft { ship: "Drake Corsair".into() },
            ),
            (
                "<2026-12-08T15:12:25.099Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Medical Bed: The bed has restored your health and reset your BDL. Use the Treatment tab to heal injuries (depending on tier), and the Medication tab for dosage.\" [35] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]".into(),
                LocalHealed,
            ),
            (
                // PTU 5.0 of 2026-12-09: the build starts no telemetry server.
                "<2026-12-09T17:28:36.267Z> [Notice] <GRPC Server> No services configured [Team_OnlineTech][gRPC]".into(),
                TelemetryUnavailable,
            ),
        ];
        for (line, want) in cases {
            assert_eq!(r.match_line(&line), Some(want), "{line}");
        }
    }

    #[test]
    fn contract_lines_without_mission_or_other_notifications_do_not_match() {
        let r = rules();
        // "Contract Shared" comes without an ID (zeros): not an accepted contract.
        let shared = "Added notification \"Contract Shared: X: \" [3] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: []";
        assert_eq!(r.match_line(shared), None);
        // Reminders of an already added notification are not events.
        let next = format!("<UpdateNotificationItem> Notification \"Contract Accepted: X: \" [9], Action: Next MissionId: [{MISSION}]");
        assert_eq!(r.match_line(&next), None);
    }

    #[test]
    fn noise_matches_nothing() {
        let r = rules();
        assert_eq!(
            r.match_line("<2026-12-01T19:59:00.000Z> [Notice] <Some Noise> hi"),
            None
        );
        assert_eq!(r.match_line(""), None);
        // A rule of an event type this app does not know is skipped.
        let defs: Vec<RuleDef> = serde_json::from_str(
            r#"[{"id": "future", "event": "something_new", "pattern": "hi"}]"#,
        )
        .unwrap();
        let future = LogRules::compile(&defs).unwrap();
        assert_eq!(future.match_line("hi"), None);
        // Corpse cleanup: the game logs it for anyone's corpse nearby (5.0
        // PTU: other players'), never saying whose, so it is no death.
        assert_eq!(
            r.match_line("<2026-12-19T00:22:35.673Z> [Notice] <Adding non kept item [CSCActorCorpseUtils::PopulateItemPortForItemRecoveryEntitlement]> Item 'body_01_noMagicPocket_902296993506 - Class(body_01_noMagicPocket) - Context(Streamable Runtime-spawned) - Socpak()', Recorded data is: Port Name 'Body_ItemPort', Class GUID: 'dbaa8a7d-755f-4104-8b24-7b58fd1e76f6', KeptId: '902296993506' [Team_CoreGameplayFeatures][Unknown]"),
            None
        );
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
