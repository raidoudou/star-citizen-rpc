//! Builds the Discord presence from the state and the settings.
//!
//! The first line goes to the most pressing situation, in this order:
//! loading, main menu, simulation mode, prison, death or downed, quantum
//! travel, landing, combat, job (mining, salvage...), then the vehicle and
//! the activity. The second line says where, with the most precise place
//! known; the full path is in the place image's tooltip.

use std::time::{Duration, SystemTime};

use serde::Serialize;

use crate::data::{image_key, DataBundle};
use crate::i18n;
use crate::settings::{EnlistLink, Lang, Settings};
use crate::state::{
    Activity, CrewRole, FlightPhase, GameMode, Life, OperatorMode, PlayerState, VehicleKind, Zone,
};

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
    /// Pages opened by a click on the images: the ship's and the place's on
    /// the Star Citizen Wiki.
    pub large_url: Option<String>,
    pub small_url: Option<String>,
    /// Discord's "(2 of 5)" after the second line: the tracked contract's
    /// objective and its number of objectives.
    pub party: Option<(u32, u32)>,
    pub buttons: Vec<(String, String)>,
}

/// The menu shows on the card once open this long: a glance at the map or
/// the settings is not worth an update.
const MENU_SHOWN_AFTER: Duration = Duration::from_secs(30);

/// Page of a ship or a place on the Star Citizen Wiki. Its search goes
/// straight to the page of that name, and lists the closest ones otherwise.
fn wiki_url(name: &str) -> String {
    let mut q = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
            q.push(b as char);
        } else {
            q.push_str(&format!("%{b:02X}"));
        }
    }
    format!("https://starcitizen.tools/index.php?search={q}&go=Go")
}

/// Where the player is, as the card shows it.
#[derive(Default)]
struct Place {
    /// From the system down: `Stanton`, `Crusader`, `Daymar`.
    chain: Vec<String>,
    /// Picture of the most precise level that has one.
    image: Option<String>,
    /// Armistice zone and jurisdiction, for the on-foot badge's tooltip.
    zone: Vec<String>,
    /// Logo of the jurisdiction and its tooltip (`People's Alliance · Armistice
    /// zone`), shown small when there is no picture of the place.
    jurisdiction_logo: Option<(String, String)>,
    /// The last level is a jurisdiction that names no planet (no picture).
    vague_last: bool,
}

impl Place {
    /// The most precise level: the second line. A jurisdiction that is not
    /// a place of its own (`Ungoverned`) keeps its system before it.
    fn line(&self) -> Option<String> {
        let last = self.chain.last()?;
        match (self.chain.first(), self.vague_last) {
            (Some(system), true) if self.chain.len() > 1 => Some(format!("{system} · {last}")),
            _ => Some(last.clone()),
        }
    }

    fn path(&self) -> Option<String> {
        (!self.chain.is_empty()).then(|| self.chain.join(" · "))
    }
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
    if matches!(
        state.mode.as_ref().map(|m| m.value),
        Some(GameMode::MainMenu)
    ) {
        return Some(menu_presence(state, settings, data, lang));
    }

    let activity = state.activity.as_ref().map(|a| a.value);
    // Off a seat, telemetry sends no vehicle: the ship's channel tells it.
    let walking = matches!(activity, None | Some(Activity::OnFoot));
    let class = state
        .vehicle_class
        .as_ref()
        .map(|c| c.value.as_str())
        .or_else(|| state.aboard.as_deref().filter(|_| walking));
    let shown_class = class.filter(|_| settings.show_ship);
    let ship = shown_class.map(|c| data.ship_display(c));
    let ship_name = ship.as_ref().map(|(name, _)| name.as_str());
    let role = state.crew_role.as_ref().map(|r| r.value);
    let vehicle = state.vehicle_status.as_ref().map(|v| &v.value);

    // Arena Commander, Star Marine...: no place of the universe applies.
    let sim_mode = state.sim_mode.as_deref().filter(|_| settings.show_activity);
    let place = if sim_mode.is_some() {
        Place::default()
    } else {
        place_of(state, settings, data, lang)
    };

    let on_ground = state
        .vehicle_kind
        .as_ref()
        .is_some_and(|k| k.value != VehicleKind::Spaceship);
    let ship_line = match (ship_name, role) {
        (Some(name), Some(CrewRole::Pilot)) if settings.show_role && on_ground => {
            Some(i18n::details_drives(lang, name))
        }
        (Some(name), Some(role)) if settings.show_role => {
            Some(i18n::details_role(lang, role, name))
        }
        (Some(name), _) => Some(i18n::details_aboard(lang, name)),
        _ => None,
    };
    // What leads the first line in a ship: the ship, else the activity.
    let lead = ship_line.clone().or_else(|| {
        settings
            .show_activity
            .then(|| activity.map(|a| i18n::activity(lang, a).to_string()))
            .flatten()
    });

    let quantum = state
        .quantum
        .as_ref()
        .map(|q| &q.value)
        .filter(|_| settings.show_quantum);
    let life = state.life.filter(|_| settings.show_life);
    let flying = activity == Some(Activity::Flying);
    let landing = settings.show_flight
        && flying
        && state.flight.as_ref().map(|f| f.value) == Some(FlightPhase::Landing);
    // Weapons, missiles or a turret ready is no fight: only the work modes
    // (mining, salvage...) say something. The seat's crew role and the
    // flight line stay instead.
    let operator = state.operator.as_ref().map(|o| o.value).filter(|o| {
        settings.show_activity
            && !matches!(
                o,
                OperatorMode::Combat | OperatorMode::Turret | OperatorMode::Missile
            )
    });
    // A fight is the ship being hit or locked by a missile.
    let fighting = settings.show_activity && vehicle.is_some_and(|v| v.under_fire);

    // The second line: the place, unless the situation has better to say.
    let mut where_line = place.line();
    let mut extras: Vec<String> = Vec::new();
    let mut details: Option<String> = if let Some(mode) = sim_mode {
        Some(match life {
            Some(l) => format!("{mode} · {}", i18n::life(lang, l.kind)),
            None => mode.to_string(),
        })
    } else if settings.show_prison && state.in_prison {
        // A death sends to prison: being there says more.
        Some(i18n::in_prison(lang).to_string())
    } else if let Some(l) = life {
        // Dead or downed replaces the activity: "On foot" says nothing then.
        let mut d = i18n::life(lang, l.kind).to_string();
        if let Some(cause) = state.death_cause.filter(|_| l.kind == Life::Dead) {
            d.push_str(" · ");
            d.push_str(i18n::death_cause(lang, cause));
        }
        Some(d)
    } else if let Some(q) = quantum {
        if let Some(m) = q.distance_m {
            where_line = Some(i18n::quantum_trip(lang, m));
        }
        let jump = match &q.destination {
            Some(dest) => i18n::quantum_to(lang, dest),
            None => i18n::quantum(lang).to_string(),
        };
        Some(join([lead.clone(), Some(jump)]))
    } else if landing {
        let vtol = vehicle
            .is_some_and(|v| v.vtol)
            .then(|| i18n::vtol().to_string());
        extras.extend(
            vehicle
                .and_then(|v| v.altitude)
                .filter(|m| *m > 0)
                .map(i18n::altitude),
        );
        match (ship_name, role) {
            // At the controls: "Lands a Corsair (in VTOL mode)".
            (Some(name), Some(CrewRole::Pilot)) if settings.show_role => {
                Some(i18n::details_lands(lang, name, vtol.is_some()))
            }
            _ => Some(join([
                lead.clone(),
                Some(i18n::flight_phase(lang, FlightPhase::Landing).to_string()),
                vtol,
            ])),
        }
    } else if fighting {
        Some(i18n::in_combat(lang, ship_name))
    } else if let Some(op) = operator {
        Some(i18n::operator(lang, op, ship_name))
    } else {
        let mut parts = vec![lead.clone()];
        let from_ship = ship_line.is_some();
        if settings.show_flight && (from_ship || settings.show_activity) {
            if flying {
                parts.push(
                    vehicle
                        .and_then(|v| v.master_mode)
                        .map(|m| i18n::master_mode(m).to_string()),
                );
                parts.push(
                    state
                        .flight
                        .as_ref()
                        .map(|f| i18n::flight_phase(lang, f.value).to_string()),
                );
            } else if activity == Some(Activity::Landed) && from_ship {
                // Without a ship shown, the "Landed" activity already says it.
                parts.push(Some(i18n::activity(lang, Activity::Landed).to_string()));
            }
        }
        let d = join(parts);
        (!d.is_empty()).then_some(d)
    };
    let details_is_activity = life.is_none()
        && sim_mode.is_none()
        && ship_line.is_none()
        && matches!(activity, Some(Activity::OnFoot | Activity::Eva));

    // The tracked contract takes the second line, with its objectives.
    let mut party = None;
    let mut contract_end = None;
    let tracked = state
        .contract
        .as_ref()
        .map(|c| &c.value)
        .filter(|_| settings.show_contract_details && sim_mode.is_none());
    if let Some(c) = tracked {
        // On foot the place moves up: "On foot · Levski".
        if details_is_activity {
            if let (Some(d), Some(p)) = (&mut details, &where_line) {
                d.push_str(" · ");
                d.push_str(p);
            }
        }
        // Many titles already name who gives the contract.
        let giver = c.giver.clone().filter(|g| !c.title.contains(g.as_str()));
        where_line = Some(join([Some(c.title.clone()), giver]));
        if c.objectives_total > 0 {
            let current = (c.objectives_done + 1).min(c.objectives_total);
            party = Some((current, c.objectives_total));
        }
        contract_end = c.ends_at;
    } else if settings.show_contract
        && sim_mode.is_none()
        && (!state.contracts.is_empty() || state.contract.is_some())
    {
        match &mut details {
            Some(d) => {
                d.push_str(" · ");
                d.push_str(i18n::on_contract(lang));
            }
            None => extras.insert(0, i18n::on_contract(lang).to_string()),
        }
    }

    // How the player is doing, after what they do.
    if let Some(d) = details
        .as_mut()
        .filter(|_| settings.show_mood && life.is_none())
    {
        let drunk = state
            .intoxication
            .as_ref()
            .and_then(|i| i18n::intoxication(lang, i.value));
        let in_menu = state
            .menu_since
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|e| e >= MENU_SHOWN_AFTER)
            .then(|| i18n::in_menu(lang));
        for mood in [drunk, in_menu].into_iter().flatten() {
            d.push_str(" · ");
            d.push_str(mood);
        }
    }

    // The channel (PTU...) is only shown at the main menu.
    let mut chunks: Vec<String> = Vec::new();
    if sim_mode.is_some() {
        // In a simulation the ship goes below the mode, before the map.
        chunks.extend(ship_line.clone());
        chunks.extend(state.sim_map.clone());
    } else {
        chunks.extend(where_line);
        if settings.show_region {
            if let Some(r) = &state.region {
                chunks.push(region_name(data, &r.value, lang));
            }
        }
    }
    chunks.extend(extras);
    if settings.show_crime_stat && sim_mode.is_none() {
        if let Some(c) = state.crime_stat.as_ref().filter(|c| c.value > 0) {
            chunks.push(i18n::crime_stat(c.value));
        }
    }
    // What says where; the player's own counters follow.
    let placed = chunks.len();
    // The profile button already shows the handle.
    if settings.show_handle && !profile_button_shown(state, settings) {
        if let Some(h) = &state.handle {
            chunks.push(i18n::citizen_handle(lang, &h.value));
        }
    }
    // Nothing to show before the first kill or death.
    if settings.show_kills && (state.kills > 0 || state.deaths > 0) {
        chunks.push(i18n::kills_deaths(state.kills, state.deaths));
    }
    // The balance goes in the profile button when it fits there.
    if !uec_in_button(state, settings, lang) {
        chunks.extend(uec_text(state, settings, lang));
    }

    // Only "in the PU" is known: the place says more on the first line.
    if details.is_none() && activity.is_none() && placed > 0 && party.is_none() {
        details = Some(chunks.drain(..placed).collect::<Vec<_>>().join(" · "));
    }
    if details.is_none()
        && settings.show_activity
        && state.mode.as_ref().map(|m| m.value) == Some(GameMode::Universe)
    {
        details = Some(i18n::universe(lang).to_string());
    }
    let state_text = (!chunks.is_empty()).then(|| chunks.join(" · "));
    if details.is_none() && state_text.is_none() {
        details = Some(i18n::in_game(lang).to_string());
    }

    // The timer: arrival of the jump, else its start; the contract's
    // deadline; the time since death or downed; the session.
    let now = SystemTime::now();
    let (start, end) = if let Some(eta) = quantum.and_then(|q| q.eta) {
        (None, Some(eta))
    } else if let Some(since) = quantum.and_then(|q| q.since) {
        (Some(since), None)
    } else if let Some(deadline) = contract_end.filter(|t| *t > now) {
        (None, Some(deadline))
    } else if let Some(l) = life.filter(|_| sim_mode.is_none()) {
        (Some(l.since), None)
    } else if settings.show_session_time {
        (state.session_start, None)
    } else {
        (None, None)
    };

    // Images: in a vehicle, its photo large and the place small (else its
    // brand); on foot, the place large and the on-foot badge small.
    let images = data.images.as_ref();
    // A ship with several photos keeps the same one for the whole game
    // session, so the presence is not resent; another session, another ship
    // may show another.
    let photo_pick = state
        .session_start
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let ship_photo = shown_class.map(DataBundle::ship_key).and_then(|k| {
        let pick = k.bytes().fold(photo_pick, |p, b| p.wrapping_add(b.into()));
        images?.ship_url(&k, pick)
    });
    let known = ship.as_ref().and_then(|(_, info)| *info);
    let brand_logo = known.and_then(|i| images?.url("manufacturers", &image_key(&i.mfr_code)));
    let ship_text = ship.as_ref().map(|(name, info)| {
        let mut parts = vec![match info {
            Some(i) => format!("{} — {}", i.name, i.manufacturer),
            None => name.clone(),
        }];
        if settings.show_vehicle_stats {
            if let Some(v) = vehicle {
                parts.extend(i18n::vehicle_stats(lang, v));
            }
        }
        parts.join(" · ")
    });
    let ship_url = ship.as_ref().map(|(name, _)| wiki_url(name));
    let place_url = place
        .chain
        .last()
        .filter(|_| !place.vague_last)
        .map(|name| wiki_url(name));
    let place_image = place.image.clone();
    let place_text = place.path();
    // No picture of the place: the jurisdiction's logo, else the brand's.
    let shows_ship = ship_photo.is_some() || brand_logo.is_some();
    // The small image is the place's next to a ship; anything else in its
    // spot (brand, jurisdiction, on-foot badge) has no page.
    let (large_url, small_url) = match (shows_ship, place_image.is_some()) {
        (true, true) => (ship_url, place_url),
        (true, false) => (ship_url, None),
        (false, true) => (place_url, None),
        (false, false) => (None, None),
    };
    let (large_image, large_text, small_image, small_text) = match (ship_photo, brand_logo) {
        (Some(photo), logo) => match (place_image, place.jurisdiction_logo.clone()) {
            (Some(p), _) => (photo, ship_text, Some(p), place_text),
            (None, Some((j, text))) => (photo, ship_text, Some(j), Some(text)),
            (None, None) => (
                photo,
                ship_text,
                logo,
                known.map(|i| i.manufacturer.clone()),
            ),
        },
        (None, Some(logo)) => match (place_image, place.jurisdiction_logo.clone()) {
            (None, Some((j, text))) => (logo, ship_text, Some(j), Some(text)),
            (p, _) => (logo, ship_text, p, place_text),
        },
        (None, None) => {
            let icon = generic_key(state);
            let generic = generic_image(data, icon);
            match place_image {
                Some(p) if icon == "onfoot" => {
                    let zone = (!place.zone.is_empty()).then(|| place.zone.join(" · "));
                    (p, place_text, Some(generic), zone)
                }
                Some(p) => (p, place_text, None, None),
                None => (generic, ship_text, None, None),
            }
        }
    };
    let large_text = large_text.or_else(|| place.path().filter(|_| place.chain.len() > 1));

    Some(Presence {
        details,
        state: state_text,
        start,
        end,
        large_image,
        large_text,
        small_image,
        small_text,
        large_url,
        small_url,
        party,
        buttons: buttons(state, settings, lang),
    })
}

/// The non-empty parts, joined by " · ".
fn join(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// Where the player is: the game's own location (5.0+), else what the
/// log tells (system, planet, jurisdiction, city).
fn place_of(state: &PlayerState, settings: &Settings, data: &DataBundle, lang: Lang) -> Place {
    if !settings.show_system && !settings.show_zone {
        return Place::default();
    }
    let telemetry = state.location.as_ref().map(|l| &l.value);
    let system = state.system.as_ref().map(|s| s.value.as_str());
    let mut chain: Vec<String> = Vec::new();
    let push = |chain: &mut Vec<String>, name: &str| {
        let name = name.trim();
        if !name.is_empty() && !chain.iter().any(|c| c.eq_ignore_ascii_case(name)) {
            chain.push(name.to_string());
        }
    };
    match telemetry.filter(|_| settings.show_system) {
        Some(loc) => {
            for level in &loc.chain {
                push(&mut chain, level);
            }
        }
        None => {
            if settings.show_system {
                if let Some(s) = system {
                    push(&mut chain, s);
                }
                if let Some(b) = &state.body {
                    push(&mut chain, &b.value);
                }
            }
            if settings.show_zone {
                // The jurisdiction stands for the planet when telemetry is off.
                let has_body = settings.show_system && state.body.is_some();
                if let Some(j) = jurisdiction(state).filter(|_| !has_body) {
                    push(&mut chain, j);
                }
                if let Some(p) = &state.place {
                    push(&mut chain, p);
                }
            }
        }
    }

    let images = data.images.as_ref();
    let image_system = chain.first().map(String::as_str).or(system);
    // The deepest level with a picture; the system itself has none.
    let image = chain
        .iter()
        .skip(1)
        .rev()
        .chain(chain.iter().take(1).filter(|_| chain.len() == 1))
        .find_map(|name| images?.place_url(name, image_system))
        .or_else(|| {
            jurisdiction(state)
                .filter(|_| settings.show_zone)
                .and_then(|j| images?.place_url(j, image_system))
        });

    let vague_last = telemetry.is_none()
        && jurisdiction(state).is_some_and(|j| {
            chain.last().is_some_and(|l| l.eq_ignore_ascii_case(j))
                && images.and_then(|i| i.place_url(j, image_system)).is_none()
        });

    let armistice = telemetry.map_or(
        state.zone.as_ref().map(|z| &z.value) == Some(&Zone::Armistice),
        |l| l.armistice,
    );
    let mut zone = Vec::new();
    if armistice {
        zone.push(i18n::armistice(lang).to_string());
    }
    let juris = telemetry
        .and_then(|l| l.jurisdiction.as_deref())
        .or_else(|| jurisdiction(state));
    if let Some(j) = juris.filter(|j| !chain.iter().any(|c| c.eq_ignore_ascii_case(j))) {
        zone.push(j.to_string());
    }
    let jurisdiction_logo = juris
        .and_then(|j| Some((images?.jurisdiction_url(j)?, j)))
        .map(|(url, j)| {
            let text = match armistice {
                true => format!("{j} · {}", i18n::armistice(lang)),
                false => j.to_string(),
            };
            (url, text)
        });
    Place {
        chain,
        image,
        zone,
        jurisdiction_logo,
        vague_last,
    }
}

/// Main menu: nothing of the universe left behind.
fn menu_presence(
    state: &PlayerState,
    settings: &Settings,
    data: &DataBundle,
    lang: Lang,
) -> Presence {
    let channel = shown_channel(state, settings);
    let mut chunks: Vec<String> = channel.iter().cloned().collect();
    if settings.show_handle && !profile_button_shown(state, settings) {
        if let Some(h) = &state.handle {
            chunks.push(i18n::citizen_handle(lang, &h.value));
        }
    }
    Presence {
        details: Some(i18n::main_menu(lang).to_string()),
        state: (!chunks.is_empty()).then(|| chunks.join(" · ")),
        start: state.session_start.filter(|_| settings.show_session_time),
        end: None,
        large_image: generic_image(data, "logo"),
        large_text: channel.map(|c| format!("Star Citizen {c}")),
        small_image: None,
        small_text: None,
        large_url: None,
        small_url: None,
        party: None,
        buttons: buttons(state, settings, lang),
    }
}

/// Loading screen: where the player goes is only known once it closes, so
/// nothing of the place being left is shown.
fn loading_presence(
    state: &PlayerState,
    settings: &Settings,
    data: &DataBundle,
    lang: Lang,
) -> Presence {
    let mut chunks: Vec<String> = Vec::new();
    if settings.show_handle && !profile_button_shown(state, settings) {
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
        large_text: None,
        small_image: None,
        small_text: None,
        large_url: None,
        small_url: None,
        party: None,
        buttons: buttons(state, settings, lang),
    }
}

fn shown_channel(state: &PlayerState, settings: &Settings) -> Option<String> {
    state
        .channel
        .as_deref()
        .filter(|c| settings.show_channel.iter().any(|s| s == c))
        .map(|c| match &state.game_version {
            Some(v) => format!("{} {v}", channel_label(c)),
            None => channel_label(c),
        })
}

fn profile_button_shown(state: &PlayerState, settings: &Settings) -> bool {
    settings.show_profile_button && state.handle.is_some()
}

/// The aUEC balance, if shown: the persistent-universe balance means nothing
/// in Arena Commander or Star Marine.
fn uec_text(state: &PlayerState, settings: &Settings, lang: Lang) -> Option<String> {
    let u = state
        .uec
        .as_ref()
        .filter(|_| settings.show_uec && state.sim_mode.is_none())?;
    Some(i18n::uec(lang, u.value))
}

/// The profile button's label, with the balance when it fits.
fn profile_label(state: &PlayerState, settings: &Settings, lang: Lang) -> Option<String> {
    let h = state
        .handle
        .as_ref()
        .filter(|_| settings.show_profile_button)?;
    Some(
        uec_text(state, settings, lang)
            .and_then(|u| i18n::profile_button_with_uec(&h.value, &u))
            .unwrap_or_else(|| i18n::profile_button(lang, &h.value)),
    )
}

/// Whether the balance already sits in the profile button.
fn uec_in_button(state: &PlayerState, settings: &Settings, lang: Lang) -> bool {
    uec_text(state, settings, lang)
        .is_some_and(|u| profile_label(state, settings, lang).is_some_and(|l| l.ends_with(&u)))
}

/// How long each of two buttons sharing one spot stays.
const BUTTON_TURN: Duration = Duration::from_secs(30);

/// Referral code of the app's author, for players who choose to support them.
const AUTHOR_REFERRAL: &str = "STAR-X4W7-R9Q2";

/// `STAR-XXXX-XXXX`: anything else never reaches the link.
fn is_referral_code(code: &str) -> bool {
    let mut parts = code.split('-');
    let group = |p: Option<&str>| {
        p.is_some_and(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    };
    parts.next() == Some("STAR")
        && group(parts.next())
        && group(parts.next())
        && parts.next().is_none()
}

/// The game's sign-up page, with the referral code the player chose, if any.
fn enlist_url(settings: &Settings) -> Option<String> {
    let page = "https://robertsspaceindustries.com/enlist";
    let code = match settings.enlist {
        EnlistLink::Hidden => return None,
        EnlistLink::Official => None,
        EnlistLink::Own => settings
            .referral_code
            .as_deref()
            .filter(|c| is_referral_code(c)),
        EnlistLink::Support => Some(AUTHOR_REFERRAL),
    };
    Some(match code {
        Some(c) => format!("{page}?referral={c}"),
        None => page.to_string(),
    })
}

fn buttons(state: &PlayerState, settings: &Settings, lang: Lang) -> Vec<(String, String)> {
    buttons_at(state, settings, lang, SystemTime::now())
}

/// Discord shows two buttons: the RSI profile, the org (else the app's page),
/// then the sign-up page if there is room. The org keeps its spot; the app's
/// page takes turns with the sign-up page when they have one spot for two.
fn buttons_at(
    state: &PlayerState,
    settings: &Settings,
    lang: Lang,
    now: SystemTime,
) -> Vec<(String, String)> {
    let mut buttons = Vec::new();
    if let (Some(label), Some(h)) = (profile_label(state, settings, lang), &state.handle) {
        buttons.push((
            label,
            format!("https://robertsspaceindustries.com/citizens/{}", h.value),
        ));
    }
    let enlist = enlist_url(settings).map(|url| (i18n::enlist_button(lang).to_string(), url));
    let one_spot = !buttons.is_empty();
    match settings
        .org_url
        .as_deref()
        .filter(|u| u.starts_with("https://"))
    {
        Some(url) => buttons.push((i18n::org_button(lang).to_string(), url.to_string())),
        None => {
            let turn = now
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() / BUTTON_TURN.as_secs());
            if let Some(e) = enlist.clone().filter(|_| one_spot && turn % 2 == 1) {
                buttons.push(e);
            } else {
                buttons.push((
                    i18n::app_button(lang).to_string(),
                    format!("https://github.com/{}", crate::REPO),
                ));
            }
        }
    }
    if !one_spot {
        buttons.extend(enlist);
    }
    buttons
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

/// On foot (or EVA) has its own image; everything else shows the Star Citizen logo.
fn generic_key(state: &PlayerState) -> &'static str {
    let on_foot = state.vehicle_kind.is_none()
        && matches!(
            state.activity.as_ref().map(|a| a.value),
            Some(Activity::OnFoot | Activity::Eva)
        );
    if on_foot {
        "onfoot"
    } else {
        "logo"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{set, Contract, Location, MasterMode, Quantum, Source, VehicleStatus};
    use std::collections::BTreeSet;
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
                distance_m: None,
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
            distance_m: None,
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
        // Only the most precise place on the line; the whole path and the
        // jurisdiction in the tooltips.
        let defaults = Settings::default_fr();
        assert_eq!(state_of(&st, &defaults), "Nyx I");
        let a = build_presence(&st, &defaults, &data()).unwrap();
        assert_eq!(a.large_text.as_deref(), Some("Nyx · Nyx I"));
        assert_eq!(a.small_text.as_deref(), Some("Ungoverned"));

        let zone = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        assert_eq!(state_of(&st, &zone), "Nyx I");

        // Stanton: the jurisdiction is the planet, not repeated.
        st.system = sourced("Stanton".to_string());
        st.zone = sourced(Zone::Jurisdiction("Hurston".into()));
        st.body = sourced("Hurston".to_string());
        assert_eq!(state_of(&st, &zone), "Hurston");
        let a = build_presence(&st, &zone, &data()).unwrap();
        assert_eq!(a.large_text.as_deref(), Some("Stanton · Hurston"));
        assert_eq!(a.small_text, None);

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
    fn one_of_the_ship_photos_for_the_whole_session() {
        let mut d = data();
        let images = d.images.as_mut().unwrap();
        let base = images.base_url.clone();
        images.ships.insert("rsi_perseus-2".into());
        images.ships.insert("rsi_perseus-3".into());
        let s = Settings::default_fr();
        let photo = |st: &PlayerState| build_presence(st, &s, &d).unwrap().large_image;

        // The same photo as long as the session lasts, whatever else changes.
        let mut st = flying_perseus();
        let first = photo(&st);
        st.quantum = None;
        st.activity = sourced(Activity::Landed);
        assert_eq!(photo(&st), first);

        // Over the sessions, each photo is shown.
        let mut seen = BTreeSet::new();
        for secs in 0..3 {
            st.session_start = Some(t() + Duration::from_secs(secs));
            seen.insert(photo(&st));
        }
        let all: BTreeSet<String> = ["rsi_perseus", "rsi_perseus-2", "rsi_perseus-3"]
            .iter()
            .map(|k| format!("{base}ships/{k}.jpg"))
            .collect();
        assert_eq!(seen, all);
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

        // A numbered station: the photo of its family.
        st.body = sourced("People's Service Station Delta".to_string());
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(
            a.large_image,
            format!("{base}locations/peoples_service_station.jpg")
        );
        // A place with no picture: the on-foot icon large.
        st.body = sourced("Unknown Outpost".to_string());
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.large_image, format!("{base}icons/onfoot.png"));
        assert_eq!(a.small_image, None);
    }

    #[test]
    fn in_space_the_jurisdiction_logo_stands_for_the_place() {
        let base = data().images.unwrap().base_url;
        // Near a Delamar station: telemetry names only the system.
        let mut st = PlayerState {
            vehicle_class: sourced("DRAK_Corsair_123456789".to_string()),
            activity: sourced(Activity::Flying),
            ..at(&["Nyx"], Some("People's Alliance"), true)
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.large_image, format!("{base}ships/drak_corsair.jpg"));
        assert_eq!(
            a.small_image,
            Some(format!("{base}jurisdictions/peoples_alliance.png"))
        );
        assert_eq!(
            a.small_text.as_deref(),
            Some("People's Alliance · Armistice zone")
        );

        // Ungoverned space has no logo: the brand's.
        st.location = sourced(Location {
            chain: vec!["Nyx".into()],
            jurisdiction: Some("Ungoverned".into()),
            armistice: false,
        });
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.small_image, Some(format!("{base}manufacturers/drak.png")));
        assert_eq!(a.small_text.as_deref(), Some("Drake Interplanetary"));

        // A place with a picture keeps it.
        st.location = sourced(Location {
            chain: vec!["Nyx".into(), "Delamar".into(), "Levski".into()],
            jurisdiction: Some("People's Alliance".into()),
            armistice: true,
        });
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.small_image, Some(format!("{base}locations/levski.jpg")));
    }

    fn at(chain: &[&str], jurisdiction: Option<&str>, armistice: bool) -> PlayerState {
        PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::OnFoot),
            location: sourced(Location {
                chain: chain.iter().map(|s| s.to_string()).collect(),
                jurisdiction: jurisdiction.map(String::from),
                armistice,
            }),
            ..running()
        }
    }

    #[test]
    fn on_foot_the_place_photo_with_the_zone_in_the_badge() {
        let base = data().images.unwrap().base_url;
        let st = at(
            &["Nyx", "Delamar", "Levski"],
            Some("People's Alliance"),
            true,
        );
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("On foot"));
        assert_eq!(a.state.as_deref(), Some("Levski"));
        assert_eq!(a.large_image, format!("{base}locations/levski.jpg"));
        assert_eq!(a.large_text.as_deref(), Some("Nyx · Delamar · Levski"));
        assert_eq!(a.small_image, Some(format!("{base}icons/onfoot.png")));
        assert_eq!(
            a.small_text.as_deref(),
            Some("Armistice zone · People's Alliance")
        );

        // A gateway's photo carries its system.
        let st = at(&["Nyx", "Pyro Gateway"], None, true);
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(
            a.large_image,
            format!("{base}locations/pyro_gateway_nyx.jpg")
        );
        // No picture for the place: its planet's.
        let st = at(
            &["Stanton", "Crusader", "Daymar", "Shubin SAL-2"],
            None,
            false,
        );
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Shubin SAL-2"));
        assert_eq!(a.large_image, format!("{base}planets/daymar.png"));
    }

    #[test]
    fn in_a_ship_the_place_takes_the_badge() {
        let base = data().images.unwrap().base_url;
        let mut st = at(&["Stanton", "Hurston", "Lorville"], None, false);
        st.activity = sourced(Activity::Landed);
        st.crew_role = sourced(CrewRole::Pilot);
        st.vehicle_class = sourced("RSI_Perseus_123456789".to_string());
        st.vehicle_kind = sourced(VehicleKind::Spaceship);
        st.vehicle_status = sourced(VehicleStatus {
            master_mode: Some(MasterMode::Scm),
            hydrogen: Some(70),
            ..VehicleStatus::default()
        });
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.large_image, format!("{base}ships/rsi_perseus.jpg"));
        assert_eq!(
            a.large_text.as_deref(),
            Some("Perseus — Roberts Space Industries · SCM · H₂ 70 %")
        );
        assert_eq!(a.small_image, Some(format!("{base}locations/lorville.jpg")));
        assert_eq!(
            a.small_text.as_deref(),
            Some("Stanton · Hurston · Lorville")
        );
        assert_eq!(a.state.as_deref(), Some("Lorville"));

        // No picture of the place: the brand logo, as before.
        st.location = sourced(Location {
            chain: vec!["Stanton".into()],
            ..Location::default()
        });
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.small_image, Some(format!("{base}manufacturers/rsi.png")));
        assert_eq!(a.small_text.as_deref(), Some("Roberts Space Industries"));

        // Readings hidden.
        let quiet = Settings {
            show_vehicle_stats: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &quiet, &data()).unwrap();
        assert_eq!(
            a.large_text.as_deref(),
            Some("Perseus — Roberts Space Industries")
        );
    }

    fn piloting(status: VehicleStatus) -> PlayerState {
        PlayerState {
            vehicle_status: sourced(status),
            quantum: None,
            ..flying_perseus()
        }
    }

    #[test]
    fn the_most_pressing_situation_takes_the_first_line() {
        let s = Settings::default_fr();
        // Master mode and phase after the ship.
        let mut st = piloting(VehicleStatus {
            master_mode: Some(MasterMode::Stealth),
            ..VehicleStatus::default()
        });
        st.flight = sourced(FlightPhase::Space);
        assert_eq!(details(&st, &s), "Pilots a Perseus · Stealth · In space");

        // Landing, VTOL and the altitude below.
        let mut st = piloting(VehicleStatus {
            vtol: true,
            altitude: Some(300),
            ..VehicleStatus::default()
        });
        st.flight = sourced(FlightPhase::Landing);
        st.location = sourced(Location {
            chain: vec!["Stanton".into(), "Hurston".into(), "Lorville".into()],
            ..Location::default()
        });
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Lands a Perseus in VTOL mode"));
        assert_eq!(a.state.as_deref(), Some("Lorville · 300 m"));

        // Jobs and combat.
        let mut st = piloting(VehicleStatus::default());
        st.operator = sourced(OperatorMode::Mining);
        assert_eq!(details(&st, &s), "Mining with a Perseus");
        // Weapons or missiles ready is no fight: the flight line stays.
        let calm = details(&piloting(VehicleStatus::default()), &s);
        for mode in [OperatorMode::Combat, OperatorMode::Missile] {
            st.operator = sourced(mode);
            assert_eq!(details(&st, &s), calm);
        }
        let st = piloting(VehicleStatus {
            under_fire: true,
            ..VehicleStatus::default()
        });
        assert_eq!(details(&st, &s), "In combat · Perseus");

        // Quantum wins over combat, the jump's length on the second line.
        let mut st = st;
        st.quantum = sourced(Quantum {
            destination: Some("Hurston".into()),
            distance_m: Some(12_400_000_000),
            ..Quantum::default()
        });
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(
            a.details.as_deref(),
            Some("Pilots a Perseus · Quantum travel to Hurston")
        );
        assert_eq!(a.state.as_deref(), Some("12.4 Gm jump"));

        // Dead wins over everything in the universe, with its cause; the
        // timer counts since death.
        st.life = Some(crate::state::LifeState {
            kind: crate::state::Life::Dead,
            since: t(),
        });
        st.death_cause = Some(crate::state::DeathCause::Suffocation);
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Dead · Out of oxygen"));
        assert_eq!((a.start, a.end), (Some(t()), None));
    }

    #[test]
    fn menu_and_crime_stat() {
        let mut st = PlayerState {
            mode: sourced(GameMode::MainMenu),
            location: sourced(Location {
                chain: vec!["Stanton".into()],
                ..Location::default()
            }),
            crime_stat: sourced(2),
            ..running()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Main menu"));
        assert_eq!(a.state, None);

        st.mode = sourced(GameMode::Universe);
        st.activity = sourced(Activity::OnFoot);
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let wanted = Settings {
            show_crime_stat: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &wanted, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton · CrimeStat 2"));
    }

    #[test]
    fn tracked_contract_with_objectives_and_deadline() {
        let deadline = SystemTime::now() + Duration::from_secs(3600);
        let mut st = at(&["Nyx", "Delamar", "Levski"], None, true);
        st.contract = sourced(Contract {
            title: "Delivery for Covalex".into(),
            giver: Some("Covalex".into()),
            objectives_done: 1,
            objectives_total: 5,
            ends_at: Some(deadline),
        });
        // Off by default: only "On a contract".
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("On foot · On a contract"));
        assert_eq!(a.party, None);

        let shown = Settings {
            show_contract_details: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &shown, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("On foot · Levski"));
        assert_eq!(a.state.as_deref(), Some("Delivery for Covalex"));
        assert_eq!(a.party, Some((2, 5)));
        assert_eq!((a.start, a.end), (None, Some(deadline)));

        st.contract.as_mut().unwrap().value.giver = Some("Ling Family".into());
        let a = build_presence(&st, &shown, &data()).unwrap();
        assert_eq!(
            a.state.as_deref(),
            Some("Delivery for Covalex · Ling Family")
        );
    }

    #[test]
    fn images_open_the_wiki() {
        let mut st = at(&["Nyx", "Delamar", "Levski"], None, true);
        let s = Settings::default_fr();
        let a = build_presence(&st, &s, &data()).unwrap();
        let levski = "https://starcitizen.tools/index.php?search=Levski&go=Go";
        // On foot: the place is the large image, its badge opens nothing.
        assert_eq!(a.large_url.as_deref(), Some(levski));
        assert_eq!(a.small_url, None);

        st.activity = sourced(Activity::Landed);
        st.crew_role = sourced(CrewRole::Pilot);
        st.vehicle_kind = sourced(VehicleKind::Spaceship);
        st.vehicle_class = sourced("DRAK_Corsair_902046063249".to_string());
        let a = build_presence(&st, &s, &data()).unwrap();
        assert!(a.large_url.unwrap().contains("search=Corsair&"));
        assert_eq!(a.small_url.as_deref(), Some(levski));
        assert_eq!(
            wiki_url("Nyx I & Co"),
            "https://starcitizen.tools/index.php?search=Nyx%20I%20%26%20Co&go=Go"
        );
    }

    #[test]
    fn mood_follows_the_activity() {
        let mut st = at(&["Nyx", "Delamar", "Levski"], None, true);
        let details = |st: &PlayerState, s: &Settings| {
            build_presence(st, s, &data()).unwrap().details.unwrap()
        };
        let s = Settings::default_fr();
        st.intoxication = sourced(0);
        st.menu_since = Some(SystemTime::now());
        assert_eq!(details(&st, &s), "On foot");
        st.intoxication = sourced(2);
        assert_eq!(details(&st, &s), "On foot · Intoxicated");
        st.intoxication = sourced(3);
        st.menu_since = Some(SystemTime::now() - Duration::from_secs(60));
        assert_eq!(details(&st, &s), "On foot · Overdosed · In the menu");
        let off = Settings {
            show_mood: false,
            ..s
        };
        assert_eq!(details(&st, &off), "On foot");
    }

    /// Against stream sniping: whatever the situation, the "discreet" profile
    /// names no ship, place, destination, server, contract or player.
    #[test]
    fn the_discreet_profile_gives_nothing_away() {
        let profiles: serde_json::Value =
            serde_json::from_str(include_str!("../../../app/src/lib/profiles.json")).unwrap();
        let mut json = serde_json::to_value(Settings::default_fr()).unwrap();
        for (k, v) in profiles["discreet"].as_object().unwrap() {
            assert!(json.get(k).is_some(), "unknown setting {k}");
            json[k] = v.clone();
        }
        let s: Settings = serde_json::from_value(json).unwrap();

        let mut st = flying_perseus();
        st.location = at(&["Nyx", "Delamar", "Levski"], Some("Ungoverned"), true).location;
        st.zone = sourced(Zone::Jurisdiction("Crusader".into()));
        st.last_jurisdiction = Some("Crusader".into());
        st.body = sourced("Daymar".to_string());
        st.place = Some("Lorville".into());
        st.aboard = Some("DRAK_Corsair_902046063249".into());
        st.region = sourced("euw1".to_string());
        st.handle = sourced("raidstone".to_string());
        st.uec = sourced(1_234_567i64);
        st.quantum = sourced(Quantum {
            destination: Some("Hurston".into()),
            eta: Some(t()),
            since: None,
            distance_m: Some(12_400_000_000),
        });
        st.contracts.insert("m".into());
        st.contract = sourced(Contract {
            title: "Delivery".into(),
            giver: Some("Covalex".into()),
            objectives_done: 0,
            objectives_total: 2,
            ends_at: None,
        });
        st.crime_stat = sourced(3);
        let check = |st: &PlayerState| {
            let card = serde_json::to_string(&build_presence(st, &s, &data()).unwrap()).unwrap();
            for secret in [
                "Perseus",
                "RSI",
                "Corsair",
                "Drake",
                "Nyx",
                "Delamar",
                "Levski",
                "Ungoverned",
                "Crusader",
                "Daymar",
                "Lorville",
                "Stanton",
                "Hurston",
                "Europe",
                "euw1",
                "raidstone",
                "aUEC",
                "Covalex",
                "Delivery",
                "CrimeStat",
                "prison",
                "Gm",
            ] {
                let found = card.to_lowercase().contains(&secret.to_lowercase());
                assert!(!found, "{secret} in {card}");
            }
        };
        check(&st);
        for phase in [FlightPhase::Landing, FlightPhase::Atmosphere] {
            st.flight = sourced(phase);
            check(&st);
        }
        for op in [OperatorMode::Mining, OperatorMode::Salvage] {
            st.operator = sourced(op);
            check(&st);
        }
        st.operator = None;
        st.vehicle_status = sourced(VehicleStatus {
            under_fire: true,
            ..VehicleStatus::default()
        });
        check(&st);
        st.in_prison = true;
        st.activity = sourced(Activity::OnFoot);
        st.vehicle_class = None;
        st.vehicle_kind = None;
        check(&st);
        st.loading_since = Some(t());
        check(&st);
    }

    #[test]
    fn profile_button_names_the_citizen() {
        let st = PlayerState {
            handle: sourced("raidstone".to_string()),
            ..running()
        };
        let s = Settings {
            show_profile_button: true,
            show_handle: true,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &s, &data()).unwrap();
        assert_eq!(a.buttons[0].0, "Citizen: raidstone");
        // Not twice: the button already says it.
        assert!(!a.state.unwrap_or_default().contains("raidstone"));
        let long = "x".repeat(30);
        assert_eq!(i18n::profile_button(Lang::En, &long), long);

        // The balance goes in the button, and leaves the second line.
        let rich = PlayerState {
            uec: sourced(15_001_986i64),
            system: sourced("Stanton".to_string()),
            mode: sourced(GameMode::Universe),
            ..st
        };
        let s = Settings {
            show_uec: true,
            ..s
        };
        let a = build_presence(&rich, &s, &data()).unwrap();
        assert_eq!(a.buttons[0].0, "raidstone · 15,001,986 aUEC");
        assert!(!a.state.unwrap_or_default().contains("aUEC"));
        // A handle too long for both: the balance stays on the second line.
        let long_handle = PlayerState {
            handle: sourced("a_rather_long_handle".to_string()),
            ..rich.clone()
        };
        let a = build_presence(&long_handle, &s, &data()).unwrap();
        assert_eq!(a.buttons[0].0, "Citizen: a_rather_long_handle");
        assert!(a.state.unwrap().ends_with("15,001,986 aUEC"));
        // Too long even for "Citizen: ": the bare handle, balance below.
        let longest = PlayerState {
            handle: sourced("an_even_much_longer_handle".to_string()),
            ..rich.clone()
        };
        let a = build_presence(&longest, &s, &data()).unwrap();
        assert_eq!(a.buttons[0].0, "an_even_much_longer_handle");
        assert!(a.state.unwrap().ends_with("15,001,986 aUEC"));
        // Without the button, the balance stays on the second line too.
        let no_button = Settings {
            show_profile_button: false,
            ..s
        };
        let a = build_presence(&rich, &no_button, &data()).unwrap();
        assert!(a.state.unwrap().ends_with("15,001,986 aUEC"));
    }

    #[test]
    fn standing_aboard_a_ship_shows_it() {
        let st = PlayerState {
            mode: sourced(GameMode::Universe),
            activity: sourced(Activity::OnFoot),
            system: sourced("Nyx".to_string()),
            aboard: Some("DRAK_Corsair".into()),
            ..running()
        };
        let a = build_presence(&st, &Settings::default_fr(), &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Aboard a Corsair"));
        let base = data().images.unwrap().base_url;
        assert_eq!(a.large_image, format!("{base}ships/drak_corsair.jpg"));
        assert_eq!(
            a.large_text.as_deref(),
            Some("Corsair — Drake Interplanetary")
        );
        // In EVA the ship is no longer around the player.
        let eva = PlayerState {
            activity: sourced(Activity::Eva),
            ..st.clone()
        };
        let a = build_presence(&eva, &Settings::default_fr(), &data()).unwrap();
        assert_ne!(a.details.as_deref(), Some("Aboard a Corsair"));
        // Ship hidden in the settings: not shown either.
        let no_ship = Settings {
            show_ship: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&st, &no_ship, &data()).unwrap();
        assert_ne!(a.details.as_deref(), Some("Aboard a Corsair"));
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
        assert!(!a.state.unwrap_or_default().contains("K2/D1"));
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
    fn channel_only_at_the_main_menu() {
        let on = |channel: &str, mode: GameMode| PlayerState {
            channel: Some(channel.to_string()),
            mode: sourced(mode),
            system: sourced("Nyx".to_string()),
            ..running()
        };
        let s = Settings::default_fr();
        // Main menu: the channel below, and in the logo's tooltip.
        let a = build_presence(&on("PTU", GameMode::MainMenu), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Main menu"));
        assert_eq!(a.state.as_deref(), Some("PTU"));
        assert_eq!(a.large_text.as_deref(), Some("Star Citizen PTU"));
        let a = build_presence(&on("TECH-PREVIEW", GameMode::MainMenu), &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Tech Preview"));
        let a = build_presence(&on("LIVE", GameMode::MainMenu), &s, &data()).unwrap();
        assert_eq!(a.state, None);
        // Only the channels the user checked.
        let live_only = Settings {
            show_channel: vec!["LIVE".into()],
            ..Settings::default_fr()
        };
        let a = build_presence(&on("LIVE", GameMode::MainMenu), &live_only, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("LIVE"));
        let a = build_presence(&on("PTU", GameMode::MainMenu), &live_only, &data()).unwrap();
        assert_eq!(a.state, None);
        // The game version follows the channel.
        let versioned = PlayerState {
            game_version: Some("5.0.0".into()),
            ..on("PTU", GameMode::MainMenu)
        };
        let a = build_presence(&versioned, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("PTU 5.0.0"));
        assert_eq!(a.large_text.as_deref(), Some("Star Citizen PTU 5.0.0"));

        // In the universe and while loading: never.
        let a = build_presence(&on("PTU", GameMode::Universe), &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Nyx"));
        assert_eq!(a.large_text, None);
        let flying = PlayerState {
            channel: Some("PTU".into()),
            ..flying_perseus()
        };
        let a = build_presence(&flying, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let loading = PlayerState {
            loading_since: Some(t()),
            ..on("PTU", GameMode::Universe)
        };
        let a = build_presence(&loading, &s, &data()).unwrap();
        assert_eq!(a.state, None);
        assert_eq!(a.large_text, None);
    }

    #[test]
    fn none_when_game_not_running() {
        assert!(
            build_presence(&PlayerState::default(), &Settings::default_fr(), &data()).is_none()
        );
    }

    #[test]
    fn enlist_button_fills_the_free_spot_or_takes_turns() {
        let with_handle = PlayerState {
            handle: sourced("Raid".to_string()),
            ..running()
        };
        let labels = |profile: bool, org: bool, enlist: EnlistLink, secs: u64| {
            let s = Settings {
                show_profile_button: profile,
                org_url: org.then(|| "https://example.com/org".to_string()),
                enlist,
                ..Settings::default_fr()
            };
            let now = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
            buttons_at(&with_handle, &s, Lang::En, now)
                .into_iter()
                .map(|(l, _)| l)
                .collect::<Vec<_>>()
        };
        let (profile, org) = ("Citizen: Raid", "My org");
        let (app, join) = ("SC Rich Presence on GitHub", "Join the 'Verse!");
        let on = EnlistLink::Official;
        for secs in [0, 29, 30, 59, 60] {
            // The org never gives its spot away.
            assert_eq!(labels(true, true, on, secs), [profile, org]);
            assert_eq!(labels(false, true, on, secs), [org, join]);
            assert_eq!(labels(false, false, on, secs), [app, join]);
            // Hidden: as if it did not exist.
            let off = EnlistLink::Hidden;
            assert_eq!(labels(true, false, off, secs), [profile, app]);
            assert_eq!(labels(false, false, off, secs), [app]);
        }
        for (secs, second) in [(0, app), (29, app), (30, join), (59, join), (60, app)] {
            assert_eq!(labels(true, false, on, secs), [profile, second]);
        }
    }

    #[test]
    fn a_referral_code_is_only_used_when_chosen() {
        let url = |enlist: EnlistLink, code: Option<&str>| {
            enlist_url(&Settings {
                enlist,
                referral_code: code.map(String::from),
                ..Settings::default_fr()
            })
        };
        let page = "https://robertsspaceindustries.com/enlist";
        let mine = Some("STAR-AB12-CD34");
        assert_eq!(enlist_url(&Settings::default_fr()).as_deref(), Some(page));
        assert_eq!(url(EnlistLink::Official, mine).as_deref(), Some(page));
        assert_eq!(url(EnlistLink::Hidden, mine), None);
        assert_eq!(
            url(EnlistLink::Own, mine),
            Some(format!("{page}?referral=STAR-AB12-CD34"))
        );
        // No code yet, or not a code: the plain page, never the author's.
        for bad in [
            None,
            Some(""),
            Some("STAR-AB12"),
            Some("STAR-AB12-CD3&"),
            Some("x"),
        ] {
            assert_eq!(url(EnlistLink::Own, bad).as_deref(), Some(page));
        }
        assert!(is_referral_code(AUTHOR_REFERRAL));
        assert_eq!(
            url(EnlistLink::Support, mine),
            Some(format!("{page}?referral={AUTHOR_REFERRAL}"))
        );
    }

    #[test]
    fn buttons_require_data_and_https() {
        let mut s = Settings {
            show_profile_button: true,
            org_url: Some("http://x".into()),
            ..Settings::default_fr()
        };
        s.enlist = EnlistLink::Hidden;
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
                    "Citizen: Raid".to_string(),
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
            "Lands a Perseus"
        );
        // Another seat while landing: the role, then the phase.
        let copilot = PlayerState {
            crew_role: sourced(CrewRole::Copilot),
            ..cruising(Some(FlightPhase::Landing))
        };
        assert_eq!(details(&copilot, &s), "Co-pilot of a Perseus · Landing");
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
        assert_eq!(a.details.as_deref(), Some("Quantum travel"));
        assert_eq!(a.state.as_deref(), Some("Stanton"));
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
        assert_eq!(a.state.as_deref(), Some("Pilots a Perseus"));
        let with_map = PlayerState {
            sim_map: Some("The Good Doctor".into()),
            ..arena.clone()
        };
        let a = build_presence(&with_map, &s, &data()).unwrap();
        assert_eq!(
            a.state.as_deref(),
            Some("Pilots a Perseus · The Good Doctor")
        );
        let no_ship = Settings {
            show_ship: false,
            ..Settings::default_fr()
        };
        let a = build_presence(&with_map, &no_ship, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("The Good Doctor"));
        // Driving a ground vehicle in the arena.
        let utv = PlayerState {
            activity: sourced(Activity::InGroundVehicle),
            vehicle_class: sourced("GRIN_UTV".to_string()),
            vehicle_kind: sourced(VehicleKind::Ground),
            ..with_map.clone()
        };
        let a = build_presence(&utv, &s, &data()).unwrap();
        assert_eq!(a.details.as_deref(), Some("Arena Commander"));
        assert_eq!(a.state.as_deref(), Some("Drives a UTV · The Good Doctor"));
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
        assert_eq!(a.state.as_deref(), Some("Stanton · K3/D1"));
        // Left out at 0/0, shown again from the first death.
        let clean = PlayerState {
            kills: 0,
            deaths: 0,
            ..st.clone()
        };
        let a = build_presence(&clean, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        let died = PlayerState { deaths: 1, ..clean };
        let a = build_presence(&died, &s, &data()).unwrap();
        assert_eq!(a.state.as_deref(), Some("Stanton · K0/D1"));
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
        // The turret's operator mode is no combat: the role stays.
        let in_turret = PlayerState {
            operator: sourced(OperatorMode::Turret),
            ..with_role(CrewRole::Turret)
        };
        assert_eq!(details(&in_turret, &s), "Manning a turret on a Perseus");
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
