//! Builds the Discord presence from the state and the settings.

use std::time::SystemTime;

use serde::Serialize;

use crate::data::{image_key, DataBundle};
use crate::i18n;
use crate::settings::{Lang, Settings};
use crate::state::{Activity, CrewRole, GameMode, PlayerState, VehicleKind, Zone};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Presence {
    pub details: Option<String>,
    pub state: Option<String>,
    pub start: Option<SystemTime>,
    pub end: Option<SystemTime>,
    pub large_image: String,
    pub large_text: Option<String>,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
    pub buttons: Vec<(String, String)>,
}

pub fn build_presence(
    state: &PlayerState,
    settings: &Settings,
    data: &DataBundle,
) -> Option<Presence> {
    if !state.game_running {
        return None;
    }
    // Discord shows the same text to every viewer whatever their client
    // language, so the presence is always in English (owner decision).
    // `settings.lang` only drives the app's own interface.
    let lang = Lang::En;
    if state.loading_since.is_some() {
        return Some(loading_presence(state, settings, data, lang));
    }

    let class = state.vehicle_class.as_ref().map(|c| c.value.as_str());
    let shown_class = class.filter(|_| settings.show_ship);
    let ship = shown_class.map(|c| data.ship_display(c));
    let role = state.crew_role.as_ref().map(|r| r.value);

    let quantum = state.quantum.as_ref().map(|q| &q.value);
    // Arena Commander, Star Marine...: no place of the universe applies.
    let sim_mode = state.sim_mode.as_deref().filter(|_| settings.show_activity);
    let life = state
        .life
        .filter(|_| settings.show_life)
        .map(|l| i18n::life(lang, l.kind));
    // A state that replaces the whole first line; in a simulation, the life
    // state follows the mode.
    let headline = match sim_mode {
        Some(mode) => Some(match life {
            Some(l) => format!("{mode} · {l}"),
            None => mode.to_string(),
        }),
        None if settings.show_prison && state.in_prison => Some(i18n::in_prison(lang).to_string()),
        None => life.map(str::to_string),
    };

    let on_ground = state
        .vehicle_kind
        .as_ref()
        .is_some_and(|k| k.value != VehicleKind::Spaceship);
    let ship_line = match (&ship, role) {
        (Some((name, _)), Some(CrewRole::Pilot)) if settings.show_role && on_ground => {
            Some(i18n::details_drives(lang, name))
        }
        (Some((name, _)), Some(role)) if settings.show_role => {
            Some(i18n::details_role(lang, role, name))
        }
        (Some((name, _)), _) => Some(i18n::details_aboard(lang, name)),
        _ => None,
    };
    // In a simulation the ship goes below the mode, before the map.
    let sim_ship = ship_line.clone().filter(|_| sim_mode.is_some());
    let mut details = headline.or(ship_line);
    let from_ship = details.is_some() && ship.is_some();
    // Only "in the PU" is known: the location says more on the first line.
    let vague = details.is_none() && state.activity.is_none();
    if details.is_none() && settings.show_activity {
        details = activity_label(state, lang).map(str::to_string);
    }
    let mut status = flight_status(state, settings, from_ship, lang);
    if let Some(d) = &mut details {
        if let Some(s) = status.take() {
            d.push_str(" · ");
            d.push_str(&s);
        }
    }

    let mut chunks: Vec<String> = Vec::new();
    let channel = state
        .channel
        .as_deref()
        .filter(|c| settings.show_channel.iter().any(|s| s == c))
        .map(channel_label);
    if let Some(c) = &channel {
        chunks.push(c.clone());
    }
    if sim_mode.is_some() {
        chunks.extend(sim_ship);
        if let Some(m) = &state.sim_map {
            chunks.push(m.clone());
        }
    }
    if sim_mode.is_none() {
        // The planet goes with the system: where the player is, not a zone.
        let body = state
            .body
            .as_ref()
            .map(|b| b.value.as_str())
            .filter(|_| settings.show_system);
        if settings.show_system {
            if let Some(s) = &state.system {
                chunks.push(s.value.clone());
            }
            chunks.extend(body.map(str::to_string));
        }
        if settings.show_zone {
            // The jurisdiction stays shown in an armistice zone; the city or
            // station, when known, says more than "Armistice zone".
            let zone = state.zone.as_ref().map(|z| &z.value);
            // Stanton's jurisdictions are its planets: not twice.
            let same = |n: &str| body.is_some_and(|b| b.eq_ignore_ascii_case(n));
            chunks.extend(jurisdiction(state).filter(|j| !same(j)).map(str::to_string));
            match (&state.place, zone) {
                (Some(place), _) if same(place) => {}
                (Some(place), _) => chunks.push(place.clone()),
                (None, Some(Zone::Armistice)) => chunks.push(i18n::armistice(lang).to_string()),
                _ => {}
            }
        }
        if settings.show_region {
            if let Some(r) = &state.region {
                chunks.push(region_name(data, &r.value, lang));
            }
        }
    }
    // No first line to follow: the flight status stays on the second.
    chunks.extend(status);
    let in_menu = matches!(
        state.mode.as_ref().map(|m| m.value),
        Some(GameMode::MainMenu)
    );
    if vague && !in_menu && !chunks.is_empty() {
        details = Some(std::mem::take(&mut chunks).join(" · "));
    }
    // What the player is doing: the contract follows the first line.
    if settings.show_contract && !state.contracts.is_empty() && sim_mode.is_none() {
        let contract = i18n::on_contract(lang);
        match &mut details {
            Some(d) => {
                d.push_str(" · ");
                d.push_str(contract);
            }
            None => chunks.push(contract.to_string()),
        }
    }
    if settings.show_handle {
        if let Some(h) = &state.handle {
            chunks.push(i18n::citizen_handle(lang, &h.value));
        }
    }
    // Nothing to fight in the menu.
    if settings.show_kills && !in_menu {
        chunks.push(i18n::kills_deaths(state.kills, state.deaths));
    }
    // The persistent-universe balance means nothing in Arena Commander or Star Marine.
    if settings.show_uec && state.sim_mode.is_none() {
        if let Some(u) = &state.uec {
            chunks.push(i18n::uec(lang, u.value));
        }
    }
    let state_text = if chunks.is_empty() {
        None
    } else {
        Some(chunks.join(" · "))
    };

    if details.is_none() && state_text.is_none() {
        details = Some(i18n::in_game(lang).to_string());
    }

    // In quantum: countdown to arrival if the game gives it, otherwise
    // time elapsed since departure. Outside quantum, back to session time.
    let jump = quantum.filter(|_| settings.show_quantum);
    let (start, end) = match (jump.and_then(|q| q.eta), jump.and_then(|q| q.since)) {
        (Some(eta), _) => (None, Some(eta)),
        (None, Some(since)) => (Some(since), None),
        (None, None) if settings.show_session_time => (state.session_start, None),
        (None, None) => (None, None),
    };

    let images = data.images.as_ref();
    let ship_image = shown_class
        .map(DataBundle::ship_key)
        .and_then(|k| images?.ship_url(&k));
    // The planet only where the player is in the universe and shows where:
    // the body goes with the system, the jurisdiction with the zone.
    let planet_image = (sim_mode.is_none() && !in_menu)
        .then(|| {
            let body = state
                .body
                .as_ref()
                .map(|b| b.value.as_str())
                .filter(|_| settings.show_system);
            let zone = jurisdiction(state).filter(|_| settings.show_zone);
            [body, zone]
                .into_iter()
                .flatten()
                .find_map(|p| images?.url("planets", &image_key(p)))
        })
        .flatten();
    let known = ship.as_ref().and_then(|(_, info)| *info);
    let brand_logo = known.and_then(|i| images?.url("manufacturers", &image_key(&i.mfr_code)));
    // The ship photo with its brand logo as the small image; without a
    // photo, the brand logo takes the large image.
    let (large_image, small_image) = match (ship_image, brand_logo) {
        (Some(photo), logo) => (photo, logo),
        (None, Some(logo)) => (logo, None),
        // On foot: the place large and the on-foot icon small; without a
        // picture of the place, the on-foot icon large.
        (None, None) => {
            let generic = generic_image(data, large_image(state));
            match planet_image {
                Some(planet) if large_image(state) == "onfoot" => (planet, Some(generic)),
                Some(planet) => (planet, None),
                None => (generic, None),
            }
        }
    };
    let large_text = known
        .map(|i| format!("{} — {}", i.name, i.manufacturer))
        .or_else(|| channel.map(|c| format!("Star Citizen {c}")));

    Some(Presence {
        details,
        state: state_text,
        start,
        end,
        large_image,
        large_text,
        small_image,
        small_text: None,
        buttons: buttons(state, settings, lang),
    })
}

/// Loading screen: where the player goes is only known once it closes, so
/// nothing of the place being left is shown.
fn loading_presence(
    state: &PlayerState,
    settings: &Settings,
    data: &DataBundle,
    lang: Lang,
) -> Presence {
    let channel = state
        .channel
        .as_deref()
        .filter(|c| settings.show_channel.iter().any(|s| s == c))
        .map(channel_label);
    let mut chunks: Vec<String> = channel.iter().cloned().collect();
    if settings.show_handle {
        if let Some(h) = &state.handle {
            chunks.push(i18n::citizen_handle(lang, &h.value));
        }
    }
    Presence {
        details: Some(i18n::loading(lang).to_string()),
        state: (!chunks.is_empty()).then(|| chunks.join(" · ")),
        start: state.session_start.filter(|_| settings.show_session_time),
        end: None,
        large_image: generic_image(data, "logo"),
        large_text: channel.map(|c| format!("Star Citizen {c}")),
        small_image: None,
        small_text: None,
        buttons: buttons(state, settings, lang),
    }
}

fn buttons(state: &PlayerState, settings: &Settings, lang: Lang) -> Vec<(String, String)> {
    let mut buttons = Vec::new();
    if settings.show_profile_button {
        if let Some(h) = &state.handle {
            buttons.push((
                i18n::profile_button(lang).to_string(),
                format!("https://robertsspaceindustries.com/citizens/{}", h.value),
            ));
        }
    }
    // Without an org, the second button leads to the app.
    match settings
        .org_url
        .as_deref()
        .filter(|u| u.starts_with("https://"))
    {
        Some(url) => buttons.push((i18n::org_button(lang).to_string(), url.to_string())),
        None => buttons.push((
            i18n::app_button(lang).to_string(),
            format!("https://github.com/{}", crate::REPO),
        )),
    }
    buttons
}

/// Flight suffix after the ship (or the "Flying" activity): quantum,
/// landed, landing, atmosphere or space. Nothing outside an ongoing flight.
fn flight_status(
    state: &PlayerState,
    settings: &Settings,
    from_ship: bool,
    lang: Lang,
) -> Option<String> {
    if state.life.is_some() && settings.show_life
        || state.in_prison && settings.show_prison
        || state.sim_mode.is_some() && settings.show_activity
    {
        return None;
    }
    if settings.show_quantum {
        if let Some(q) = &state.quantum {
            return Some(match &q.value.destination {
                Some(dest) => i18n::quantum_to(lang, dest),
                None => i18n::quantum(lang).to_string(),
            });
        }
    }
    if !settings.show_flight {
        return None;
    }
    let activity = state.activity.as_ref().map(|a| a.value);
    // Without a ship shown, the "Landed" activity already says it.
    if activity == Some(Activity::Landed) && from_ship {
        return Some(i18n::activity(lang, Activity::Landed).to_string());
    }
    if activity != Some(Activity::Flying) || !(from_ship || settings.show_activity) {
        return None;
    }
    state
        .flight
        .as_ref()
        .map(|f| i18n::flight_phase(lang, f.value).to_string())
}

fn activity_label(state: &PlayerState, lang: Lang) -> Option<&'static str> {
    if let Some(a) = &state.activity {
        return Some(i18n::activity(lang, a.value));
    }
    match state.mode.as_ref().map(|m| m.value) {
        Some(GameMode::MainMenu) => Some(i18n::main_menu(lang)),
        Some(GameMode::Universe) => Some(i18n::universe(lang)),
        None => None,
    }
}

/// Display name of a channel: `TECH-PREVIEW` → `Tech Preview`, others unchanged.
fn channel_label(channel: &str) -> String {
    match channel {
        "TECH-PREVIEW" => "Tech Preview".to_string(),
        c => c.to_string(),
    }
}

fn region_name(data: &DataBundle, code: &str, lang: Lang) -> String {
    match data.regions.get(code) {
        Some(r) => match lang {
            Lang::Fr => r.fr.clone(),
            Lang::En => r.en.clone(),
        },
        None => code.to_string(),
    }
}

/// Current jurisdiction, kept in an armistice zone.
fn jurisdiction(state: &PlayerState) -> Option<&str> {
    match state.zone.as_ref().map(|z| &z.value) {
        Some(Zone::Jurisdiction(j)) => Some(j),
        Some(Zone::Armistice) => state.last_jurisdiction.as_deref(),
        None => None,
    }
}

/// A generic image: its hosted icon if there is one, else the Discord asset key.
fn generic_image(data: &DataBundle, key: &str) -> String {
    data.images
        .as_ref()
        .and_then(|i| i.url("icons", key))
        .unwrap_or_else(|| key.to_string())
}

/// On foot has its own image; everything else shows the Star Citizen logo.
fn large_image(state: &PlayerState) -> &'static str {
    let on_foot = state.vehicle_kind.is_none()
        && state.activity.as_ref().map(|a| a.value) == Some(Activity::OnFoot);
    if on_foot {
        "onfoot"
    } else {
        "logo"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{set, CrewRole, FlightPhase, Quantum, Source};
    use std::time::{Duration, Instant};

    fn t() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }

    fn sourced<T>(value: T) -> Option<crate::state::Sourced<T>> {
        let mut slot = None;
        set(&mut slot, Some(value), Source::Log, Instant::now());
        slot
    }

    fn running() -> PlayerState {
        PlayerState {
            game_running: true,
            session_start: Some(t()),
            ..PlayerState::default()
        }
    }

    fn flying_perseus() -> PlayerState {
        PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::Flying),
            crew_role: sourced(CrewRole::Pilot),
            vehicle_class: sourced("RSI_Perseus_123456789".to_string()),
            vehicle_kind: sourced(VehicleKind::Spaceship),
            system: sourced("Stanton".to_string()),
            quantum: sourced(Quantum {
                destination: None,
                eta: Some(t()),
                since: None,
            }),
            ..running()
        }
    }

    #[test]
    fn quantum_timer_then_back_to_session_time() {
        let jump_start = t() + Duration::from_secs(600);
        let s = Settings::default_fr();

        // LIVE: no ETA, the timer starts when the jump starts.
        let mut st = flying_perseus();
        st.quantum = sourced(Quantum {
            since: Some(jump_start),
            ..Quantum::default()
        });
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!((a.start, a.end), (Some(jump_start), None));

        // 5.0: countdown and destination.
        st.quantum = sourced(Quantum {
            destination: Some("Hurston".into()),
            eta: Some(jump_start + Duration::from_secs(90)),
            since: Some(jump_start),
        });
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(
            (a.start, a.end),
            (None, Some(jump_start + Duration::from_secs(90)))
        );
        assert_eq!(
            a.details.as_deref(),
            Some("Pilots a Perseus · Quantum travel to Hurston")
        );

        // Arrival: back to elapsed play time.
        st.quantum = None;
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!((a.start, a.end), (Some(t()), None));
    }

    fn data() -> DataBundle {
        DataBundle::embedded()
    }

    #[test]
    fn planet_follows_the_system_and_is_not_repeated() {
        let state_of = |st: &PlayerState, s: &Settings| {
            build_presence(st, s, &data())
                .unwrap()
                .state
                .unwrap_or_default()
        };
        // Nyx I on 5.0: the jurisdiction says "Ungoverned", only telemetry
        // names the planet. Shown with the default settings.
        let mut st = PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::OnFoot),
            system: sourced("Nyx".to_string()),
            zone: sourced(Zone::Jurisdiction("Ungoverned".into())),
            body: sourced("Nyx I".to_string()),
            ..running()
        };
        let defaults = Settings::default_fr();
        let text = state_of(&st, &defaults);
        assert!(text.starts_with("Nyx · Nyx I"), "{text}");
        assert!(!text.contains("Ungoverned"), "{text}");

        let zone = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        let text = state_of(&st, &zone);
        assert!(text.starts_with("Nyx · Nyx I · Ungoverned"), "{text}");

        // Stanton: the jurisdiction is the planet, not repeated.
        st.system = sourced("Stanton".to_string());
        st.zone = sourced(Zone::Jurisdiction("Hurston".into()));
        st.body = sourced("Hurston".to_string());
        let text = state_of(&st, &zone);
        assert!(text.starts_with("Stanton · Hurston"), "{text}");
        assert!(!text.contains("Hurston · Hurston"), "{text}");

        // System hidden: no planet either.
        let hidden = Settings {
            show_system: false,
            ..Settings::default_fr()
        };
        assert!(!state_of(&st, &hidden).contains("Hurston"));
    }

    #[test]
    fn default_settings_match_spec_example() {
        let a = build_presence(&flying_perseus(), &Settings::default_fr(), &data()).unwrap();
        assert_eq!(
            a.details.as_deref(),
            Some("Pilots a Perseus · Quantum travel")
        );
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        assert_eq!(a.end, Some(t()));
        assert_eq!(a.start, None);
        // The hosted ship photo, with its manufacturer logo as the small image.
        let base = data().images.unwrap().base_url;
        assert_eq!(a.large_image, format!("{base}ships/rsi_perseus.jpg"));
        assert_eq!(a.small_image, Some(format!("{base}manufacturers/rsi.png")));
        assert!(a.large_text.unwrap().starts_with("Perseus — "));
    }

    #[test]
    fn hosted_images_with_fallbacks() {
        let mut d = data();
        let images = d.images.as_mut().unwrap();
        let base = images.base_url.clone();
        images.ships.insert("rsi_perseus".into());
        images.manufacturers.insert("rsi".into());
        images.planets.insert("hurston".into());
        images.icons.insert("onfoot".into());
        let s = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };

        let a = build_presence(&flying_perseus(), &s, &d).unwrap();
        assert_eq!(a.large_image, format!("{base}ships/rsi_perseus.jpg"));
        assert_eq!(a.small_image, Some(format!("{base}manufacturers/rsi.png")));

        // Ship without a photo: its manufacturer logo as the large image,
        // not repeated as the small one.
        d.images.as_mut().unwrap().ships.remove("aegs_gladius");
        let mut st = flying_perseus();
        st.vehicle_class = sourced("AEGS_Gladius_123456789".to_string());
        let a = build_presence(&st, &s, &d).unwrap();
        assert_eq!(a.large_image, format!("{base}manufacturers/aegs.png"));
        assert_eq!(a.small_image, None);

        // Neither photo nor logo: the Star Citizen logo.
        d.images.as_mut().unwrap().manufacturers.remove("aegs");
        let a = build_presence(&st, &s, &d).unwrap();
        assert_eq!(a.large_image, format!("{base}icons/logo.png"));
        assert_eq!(a.small_image, None);

        // Icon not hosted: the bare key, for a Discord Art Asset.
        d.images.as_mut().unwrap().icons.remove("logo");
        let a = build_presence(&st, &s, &d).unwrap();
        assert_eq!(a.large_image, "logo");

        // On foot on Hurston, also in its armistice zone.
        let mut st = PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::OnFoot),
            zone: sourced(Zone::Jurisdiction("Hurston".into())),
            ..running()
        };
        // The place large, the on-foot icon small.
        let onfoot = Some(format!("{base}icons/onfoot.png"));
        let a = build_presence(&st, &s, &d).unwrap();
        assert_eq!(a.large_image, format!("{base}planets/hurston.png"));
        assert_eq!(a.small_image, onfoot);
        st.zone = sourced(Zone::Armistice);
        st.last_jurisdiction = Some("Hurston".into());
        let a = build_presence(&st, &s, &d).unwrap();
        assert_eq!(a.large_image, format!("{base}planets/hurston.png"));
        assert_eq!(a.small_image, onfoot);

        // Zone hidden (the default) and no planet from telemetry: the on-foot
        // icon large, nothing small.
        let a = build_presence(&st, &Settings::default_fr(), &d).unwrap();
        assert_eq!(a.large_image, format!("{base}icons/onfoot.png"));
        assert_eq!(a.small_image, None);

        // Nyx I on 5.0: the planet from telemetry, with the default settings.
        let mut st = PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::OnFoot),
            system: sourced("Nyx".to_string()),
            body: sourced("Nyx I".to_string()),
            ..running()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.large_image, format!("{base}planets/nyx_i.png"));
        assert_eq!(a.small_image, onfoot);

        // In a station with no picture: the on-foot icon large.
        st.body = sourced("People's Service Station Delta".to_string());
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.large_image, format!("{base}icons/onfoot.png"));
        assert_eq!(a.small_image, None);
    }

    #[test]
    fn unchecked_fields_disappear() {
        let s = Settings {
            show_ship: false,
            show_role: false,
            show_system: false,
            show_quantum: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&flying_perseus(), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Flying"));
        assert_eq!(a.state, None);
        assert_eq!(a.small_image, None);
        assert_eq!(a.large_text, None);
        assert_eq!(a.end, None);
        assert_eq!(a.start, Some(t()));
    }

    #[test]
    fn falls_back_to_in_game() {
        let a = build_presence(&running(), &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("In game"));
        assert_eq!(a.state, None);
        assert_eq!(a.start, Some(t()));
        let base = data().images.unwrap().base_url;
        assert_eq!(a.large_image, format!("{base}icons/logo.png"));
    }

    #[test]
    fn main_menu() {
        let st = PlayerState {
            mode: sourced(GameMode::MainMenu),
            ..running()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Main menu"));
        // The Star Citizen logo, as outside the menu.
        let base = data().images.unwrap().base_url;
        assert_eq!(a.large_image, format!("{base}icons/logo.png"));

        // No K/D in the menu, even when enabled.
        let st = PlayerState {
            kills: 2,
            deaths: 1,
            ..st
        };
        let s = Settings {
            show_kills: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &s, &data()).unwrap();
        assert!(!a.state.unwrap_or_default().contains("K/D"));
    }

    #[test]
    fn universe_without_activity() {
        let st = PlayerState {
            mode: sourced(GameMode::Universe),
            ..running()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("In the Persistent Universe"));
        let en = Settings {
            lang: Lang::En,
            ..Settings::default()
        };
        let a = build_presence(&st, &en, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("In the Persistent Universe"));
    }

    #[test]
    fn location_moves_up_when_activity_unknown() {
        let st = PlayerState {
            mode: sourced(GameMode::Universe),
            system: sourced("Nyx".to_string()),
            zone: sourced(Zone::Jurisdiction("Ungoverned".to_string())),
            handle: sourced("raidstone".to_string()),
            ..running()
        };
        let s = Settings {
            show_zone: true,
            show_handle: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Nyx · Ungoverned"));
        assert_eq!(a.state.as_deref(), Some("Citizen: raidstone"));

        let no_handle = PlayerState {
            handle: None,
            ..st.clone()
        };
        let a = build_presence(&no_handle, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Nyx · Ungoverned"));
        assert_eq!(a.state, None);

        // A known activity keeps the first line; location stays below.
        let on_foot = PlayerState {
            activity: sourced(Activity::OnFoot),
            ..st
        };
        let a = build_presence(&on_foot, &s, &data()).unwrap();
        assert_eq!(
            a.details.as_deref(),
            Some(i18n::activity(Lang::En, Activity::OnFoot))
        );
        assert_eq!(
            a.state.as_deref(),
            Some("Nyx · Ungoverned · Citizen: raidstone")
        );
    }

    #[test]
    fn channel_tag_only_for_checked_channels() {
        let on = |channel: &str| PlayerState {
            channel: Some(channel.to_string()),
            mode: sourced(GameMode::Universe),
            system: sourced("Nyx".to_string()),
            ..running()
        };
        let s = Settings::default_fr();
        // Default: every channel except LIVE is tagged.
        let a = build_presence(&on("PTU"), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("PTU · Nyx"));
        assert_eq!(a.large_text.as_deref(), Some("Star Citizen PTU"));
        let a = build_presence(&on("TECH-PREVIEW"), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Tech Preview · Nyx"));
        let a = build_presence(&on("LIVE"), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Nyx"));
        assert_eq!(a.large_text, None);

        // Only the channels the user checked.
        let live_only = Settings {
            show_channel: vec!["LIVE".into()],
            ..Settings::default_fr()
        };
        let a = build_presence(&on("LIVE"), &live_only, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("LIVE · Nyx"));
        let a = build_presence(&on("PTU"), &live_only, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Nyx"));

        // With a known activity the tag goes to the second line.
        let flying = PlayerState {
            channel: Some("PTU".into()),
            ..flying_perseus()
        };
        let a = build_presence(&flying, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("PTU · Stanton"));
    }

    #[test]
    fn none_when_game_not_running() {
        assert!(
            build_presence(&PlayerState::default(), &Settings::default_fr(), &data()).is_none()
        );
    }

    #[test]
    fn buttons_require_data_and_https() {
        let mut s = Settings {
            show_profile_button: true,
            org_url: Some("http://x".into()),
            ..Settings::default_fr()
        };
        // No handle, and an org URL that is not https: only the app's button.
        let a = build_presence(&running(), &s, &data()).unwrap();
        assert_eq!(
            a.buttons,
            vec![(
                "SC Rich Presence on GitHub".to_string(),
                "https://github.com/raidoudou/star-citizen-rpc".to_string()
            )]
        );

        let st = PlayerState {
            handle: sourced("Raid".to_string()),
            ..running()
        };
        s.org_url = Some("https://example.com/org".into());
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(
            a.buttons,
            vec![
                (
                    "RSI profile".to_string(),
                    "https://robertsspaceindustries.com/citizens/Raid".to_string()
                ),
                ("My org".to_string(), "https://example.com/org".to_string()),
            ]
        );
    }

    #[test]
    fn uec_only_when_enabled_and_formatted() {
        let st = PlayerState {
            uec: sourced(1_234_567i64),
            ..flying_perseus()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert!(!a.state.unwrap().contains("aUEC"));

        let fr = Settings {
            show_uec: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &fr, &data()).unwrap();
        assert!(a.state.unwrap().ends_with("1,234,567 aUEC"));

        let en = Settings {
            lang: Lang::En,
            show_uec: true,
            ..Settings::default()
        };
        let a = build_presence(&st, &en, &data()).unwrap();
        assert!(a.state.unwrap().ends_with("1,234,567 aUEC"));

        assert_eq!(i18n::uec(Lang::En, -1234), "-1,234 aUEC");
        assert_eq!(i18n::uec(Lang::Fr, 0), "0 aUEC");
    }

    #[test]
    fn english_labels() {
        let en = Settings {
            lang: Lang::En,
            ..Settings::default()
        };
        let a = build_presence(&flying_perseus(), &en, &data()).unwrap();
        assert_eq!(
            a.details.as_deref(),
            Some("Pilots a Perseus · Quantum travel")
        );
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let a = build_presence(&running(), &en, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("In game"));
    }

    fn cruising(phase: Option<FlightPhase>) -> PlayerState {
        PlayerState {
            quantum: None,
            flight: phase.and_then(sourced),
            ..flying_perseus()
        }
    }

    fn details(st: &PlayerState, s: &Settings) -> String {
        build_presence(st, s, &data()).unwrap().details.unwrap()
    }

    #[test]
    fn flight_status_follows_the_ship() {
        let s = Settings::default_fr();
        assert_eq!(
            details(&cruising(Some(FlightPhase::Space)), &s),
            "Pilots a Perseus · In space"
        );
        assert_eq!(
            details(&cruising(Some(FlightPhase::Atmosphere)), &s),
            "Pilots a Perseus · In atmosphere"
        );
        assert_eq!(
            details(&cruising(Some(FlightPhase::Landing)), &s),
            "Pilots a Perseus · Landing"
        );
        assert_eq!(details(&cruising(None), &s), "Pilots a Perseus");
        let landed = PlayerState {
            activity: sourced(Activity::Landed),
            ..cruising(None)
        };
        assert_eq!(details(&landed, &s), "Pilots a Perseus · Landed");

        let off = Settings {
            show_flight: false,
            ..Settings::default_fr()
        };
        assert_eq!(
            details(&cruising(Some(FlightPhase::Space)), &off),
            "Pilots a Perseus"
        );
        assert_eq!(details(&landed, &off), "Pilots a Perseus");
        // Quantum travel wins over the flight phase.
        let quantum = PlayerState {
            flight: sourced(FlightPhase::Space),
            ..flying_perseus()
        };
        assert_eq!(details(&quantum, &s), "Pilots a Perseus · Quantum travel");
    }

    #[test]
    fn flight_status_without_ship_name() {
        let no_ship = Settings {
            show_ship: false,
            ..Settings::default_fr()
        };
        assert_eq!(
            details(&cruising(Some(FlightPhase::Space)), &no_ship),
            "Flying · In space"
        );
        // "Landed" alone already says it.
        let landed = PlayerState {
            activity: sourced(Activity::Landed),
            ..cruising(None)
        };
        assert_eq!(details(&landed, &no_ship), "Landed");

        // No first line at all: quantum travel stays visible below.
        let bare = Settings {
            show_ship: false,
            show_activity: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&flying_perseus(), &bare, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton · Quantum travel"));
    }

    #[test]
    fn life_prison_and_mode_take_the_first_line() {
        let s = Settings::default_fr();
        let at = |kind| Some(crate::state::LifeState { kind, since: t() });
        let downed = PlayerState {
            life: at(crate::state::Life::Downed),
            ..flying_perseus()
        };
        let a = build_presence(&downed, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Downed"));
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let dead = PlayerState {
            life: at(crate::state::Life::Dead),
            ..flying_perseus()
        };
        assert_eq!(details(&dead, &s), "Dead");
        let hide_life = Settings {
            show_life: false,
            ..Settings::default_fr()
        };
        assert_eq!(
            details(&dead, &hide_life),
            "Pilots a Perseus · Quantum travel"
        );

        let jailed = PlayerState {
            in_prison: true,
            activity: sourced(Activity::OnFoot),
            ..running()
        };
        assert_eq!(details(&jailed, &s), "In prison");
        let hide_prison = Settings {
            show_prison: false,
            ..Settings::default_fr()
        };
        assert_eq!(details(&jailed, &hide_prison), "On foot");

        let arena = PlayerState {
            sim_mode: Some("Arena Commander".into()),
            channel: Some("PTU".into()),
            contracts: ["m".to_string()].into(),
            ..flying_perseus()
        };
        let a = build_presence(&arena, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Arena Commander"));
        // No universe place nor contract in a simulation; the ship goes below.
        assert_eq!(a.state.as_deref(), Some("PTU · Pilots a Perseus"));
        let with_map = PlayerState {
            sim_map: Some("The Good Doctor".into()),
            ..arena.clone()
        };
        let a = build_presence(&with_map, &s, &data()).unwrap();
        assert_eq!(
            a.state.as_deref(),
            Some("PTU · Pilots a Perseus · The Good Doctor")
        );
        let no_ship = Settings {
            show_ship: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&with_map, &no_ship, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("PTU · The Good Doctor"));
        // Driving a ground vehicle in the arena.
        let utv = PlayerState {
            activity: sourced(Activity::InGroundVehicle),
            vehicle_class: sourced("GRIN_UTV".to_string()),
            vehicle_kind: sourced(VehicleKind::Ground),
            ..with_map.clone()
        };
        let a = build_presence(&utv, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Arena Commander"));
        assert_eq!(
            a.state.as_deref(),
            Some("PTU · Drives a UTV · The Good Doctor")
        );
        // Death in the arena: after the mode, not instead of it.
        let dead = PlayerState {
            life: Some(crate::state::LifeState {
                kind: crate::state::Life::Dead,
                since: t(),
            }),
            ..with_map.clone()
        };
        let a = build_presence(&dead, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Arena Commander · Dead"));
        let hide_life = Settings {
            show_life: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&dead, &hide_life, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Arena Commander"));
        // No aUEC balance in a simulation, even with the option ticked.
        let rich_arena = PlayerState {
            uec: sourced(1_234_567i64),
            ..with_map.clone()
        };
        let show_uec = Settings {
            show_uec: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&rich_arena, &show_uec, &data()).unwrap();
        assert!(!a.state.unwrap_or_default().contains("aUEC"));
    }

    #[test]
    fn contract_on_the_first_line_kills_on_the_second() {
        let st = PlayerState {
            contracts: ["m".to_string()].into(),
            kills: 3,
            deaths: 1,
            ..cruising(None)
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert!(
            a.details.as_deref().unwrap().ends_with(" · On a contract"),
            "{:?}",
            a.details
        );
        // K/D is opt-in.
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let s = Settings {
            show_kills: true,
            show_contract: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton · K/D 3/1"));
    }

    #[test]
    fn crew_roles_from_seat() {
        let s = Settings::default_fr();
        let with_role = |role| PlayerState {
            crew_role: sourced(role),
            ..cruising(None)
        };
        assert_eq!(
            details(&with_role(CrewRole::Turret), &s),
            "Manning a turret on a Perseus"
        );
        assert_eq!(
            details(&with_role(CrewRole::Copilot), &s),
            "Co-pilot of a Perseus"
        );
    }

    #[test]
    fn settings_roundtrip_and_invalid_file() {
        let dir = std::env::temp_dir().join(format!("sc-rpc-settings-{}", std::process::id()));
        let path = dir.join("sub").join("settings.json");
        let s = Settings {
            show_uec: true,
            org_url: Some("https://x.y".into()),
            ..Settings::default_fr()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);

        std::fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        std::fs::write(&path, r#"{"show_uec":true}"#).unwrap();
        assert!(Settings::load(&path).show_uec);
        assert_eq!(
            Settings::load(&dir.join("missing.json")),
            Settings::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
