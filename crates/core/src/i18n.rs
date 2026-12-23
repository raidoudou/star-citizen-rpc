//! FR/EN presence labels.

use crate::settings::Lang;
use crate::state::{
    Activity, CrewRole, DeathCause, FlightPhase, Life, MasterMode, OperatorMode, VehicleStatus,
};

pub fn details_role(lang: Lang, role: CrewRole, ship: &str) -> String {
    match (lang, role) {
        (Lang::Fr, CrewRole::Pilot) => format!("Pilote un {ship}"),
        (Lang::Fr, CrewRole::Copilot) => format!("Copilote d'un {ship}"),
        (Lang::Fr, CrewRole::Gunner) => format!("Tireur à bord d'un {ship}"),
        (Lang::Fr, CrewRole::Turret) => format!("En tourelle sur un {ship}"),
        (Lang::Fr, CrewRole::Crew) => format!("Équipage d'un {ship}"),
        (Lang::En, CrewRole::Pilot) => format!("Pilots a {ship}"),
        (Lang::En, CrewRole::Copilot) => format!("Co-pilot of a {ship}"),
        (Lang::En, CrewRole::Gunner) => format!("Gunner aboard a {ship}"),
        (Lang::En, CrewRole::Turret) => format!("Manning a turret on a {ship}"),
        (Lang::En, CrewRole::Crew) => format!("Crew of a {ship}"),
    }
}

/// Driver of a ground vehicle, gravlev or boat.
pub fn details_drives(lang: Lang, vehicle: &str) -> String {
    match lang {
        Lang::Fr => format!("Conduit un {vehicle}"),
        Lang::En => format!("Drives a {vehicle}"),
    }
}

pub fn flight_phase(lang: Lang, phase: FlightPhase) -> &'static str {
    match (lang, phase) {
        (Lang::Fr, FlightPhase::Space) => "Dans l'espace",
        (Lang::Fr, FlightPhase::Atmosphere) => "En atmosphère",
        (Lang::Fr, FlightPhase::Landing) => "Atterrissage",
        (Lang::En, FlightPhase::Space) => "In space",
        (Lang::En, FlightPhase::Atmosphere) => "In atmosphere",
        (Lang::En, FlightPhase::Landing) => "Landing",
    }
}

pub fn life(lang: Lang, life: Life) -> &'static str {
    match (lang, life) {
        (Lang::Fr, Life::Downed) => "À terre",
        (Lang::Fr, Life::Dead) => "Mort",
        (Lang::En, Life::Downed) => "Downed",
        (Lang::En, Life::Dead) => "Dead",
        (Lang::Fr, Life::Respawning) => "Réapparition",
        (Lang::En, Life::Respawning) => "Respawning",
    }
}

pub fn in_prison(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "En prison",
        Lang::En => "In prison",
    }
}

pub fn on_contract(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Sous contrat",
        Lang::En => "On a contract",
    }
}

pub fn kills_deaths(kills: u32, deaths: u32) -> String {
    format!("K{kills}/D{deaths}")
}

/// The pilot is landing the ship (`Lands a Corsair in VTOL mode`).
pub fn details_lands(lang: Lang, ship: &str, vtol: bool) -> String {
    match (lang, vtol) {
        (Lang::Fr, false) => format!("Pose un {ship}"),
        (Lang::Fr, true) => format!("Pose un {ship} en mode VTOL"),
        (Lang::En, false) => format!("Lands a {ship}"),
        (Lang::En, true) => format!("Lands a {ship} in VTOL mode"),
    }
}

pub fn details_aboard(lang: Lang, ship: &str) -> String {
    match lang {
        Lang::Fr => format!("À bord d'un {ship}"),
        Lang::En => format!("Aboard a {ship}"),
    }
}

pub fn activity(lang: Lang, a: Activity) -> &'static str {
    match (lang, a) {
        (Lang::Fr, Activity::Flying) => "En vol",
        (Lang::Fr, Activity::Landed) => "Posé",
        (Lang::Fr, Activity::OnFoot) => "À pied",
        (Lang::Fr, Activity::Eva) => "En EVA",
        (Lang::Fr, Activity::InGroundVehicle) => "En véhicule",
        (Lang::En, Activity::Flying) => "Flying",
        (Lang::En, Activity::Landed) => "Landed",
        (Lang::En, Activity::OnFoot) => "On foot",
        (Lang::En, Activity::Eva) => "On EVA",
        (Lang::En, Activity::InGroundVehicle) => "In a vehicle",
    }
}

pub fn main_menu(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Menu principal",
        Lang::En => "Main menu",
    }
}

pub fn universe(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Dans l'univers persistant",
        Lang::En => "In the Persistent Universe",
    }
}

pub fn in_game(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "En jeu",
        Lang::En => "In game",
    }
}

pub fn armistice(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Zone d'armistice",
        Lang::En => "Armistice zone",
    }
}

pub fn quantum(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Saut quantique",
        Lang::En => "Quantum travel",
    }
}

pub fn loading(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Chargement",
        Lang::En => "Loading",
    }
}

pub fn quantum_to(lang: Lang, destination: &str) -> String {
    match lang {
        Lang::Fr => format!("Saut quantique vers {destination}"),
        Lang::En => format!("Quantum travel to {destination}"),
    }
}

pub fn citizen_handle(lang: Lang, handle: &str) -> String {
    match lang {
        Lang::Fr => format!("Citoyen : {handle}"),
        Lang::En => format!("Citizen: {handle}"),
    }
}

/// Discord's limit on a button label.
const BUTTON_MAX: usize = 32;

/// Label of the RSI profile button: the handle, within Discord's 32 characters.
pub fn profile_button(lang: Lang, handle: &str) -> String {
    let label = citizen_handle(lang, handle);
    if label.chars().count() <= BUTTON_MAX {
        label
    } else {
        handle.chars().take(BUTTON_MAX).collect()
    }
}

/// Profile button carrying the balance (`raidstone · 1,234,567 aUEC`), if it
/// fits in Discord's 32 characters.
pub fn profile_button_with_uec(handle: &str, uec: &str) -> Option<String> {
    let label = format!("{handle} · {uec}");
    (label.chars().count() <= BUTTON_MAX).then_some(label)
}

pub fn operator(lang: Lang, mode: OperatorMode, ship: Option<&str>) -> String {
    let (fr, en) = match mode {
        OperatorMode::Mining => ("Minage", "Mining"),
        OperatorMode::Salvage => ("Récupération", "Salvaging"),
        OperatorMode::Scanning => ("Scan", "Scanning"),
        OperatorMode::Refuel => ("Ravitaillement", "Refueling"),
        OperatorMode::Combat | OperatorMode::Turret | OperatorMode::Missile => {
            return in_combat(lang, ship)
        }
    };
    match (lang, ship) {
        (Lang::Fr, Some(s)) => format!("{fr} avec un {s}"),
        (Lang::En, Some(s)) => format!("{en} with a {s}"),
        (Lang::Fr, None) => fr.to_string(),
        (Lang::En, None) => en.to_string(),
    }
}

pub fn in_combat(lang: Lang, ship: Option<&str>) -> String {
    let base = match lang {
        Lang::Fr => "En combat",
        Lang::En => "In combat",
    };
    match ship {
        Some(s) => format!("{base} · {s}"),
        None => base.to_string(),
    }
}

pub fn master_mode(mode: MasterMode) -> &'static str {
    match mode {
        MasterMode::Nav => "NAV",
        MasterMode::Scm => "SCM",
        MasterMode::Stealth => "Stealth",
    }
}

pub fn vtol() -> &'static str {
    "VTOL"
}

pub fn death_cause(lang: Lang, cause: DeathCause) -> &'static str {
    match (lang, cause) {
        (Lang::Fr, DeathCause::Suffocation) => "Asphyxie",
        (Lang::En, DeathCause::Suffocation) => "Out of oxygen",
    }
}

/// How drunk or drugged the player is; `None` when sober.
pub fn intoxication(lang: Lang, level: u32) -> Option<&'static str> {
    Some(match (lang, level) {
        (_, 0) => return None,
        (Lang::Fr, 1) => "Pompette",
        (Lang::Fr, 2) => "Ivre",
        (Lang::Fr, _) => "En overdose",
        (Lang::En, 1) => "Tipsy",
        (Lang::En, 2) => "Intoxicated",
        (Lang::En, _) => "Overdosed",
    })
}

pub fn in_menu(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Dans le menu",
        Lang::En => "In the menu",
    }
}

pub fn crime_stat(level: u32) -> String {
    format!("CrimeStat {level}")
}

/// Length of a quantum jump: `12.4 Gm`, `850 Mm`, `95 km`.
pub fn quantum_trip(lang: Lang, metres: u64) -> String {
    let m = metres as f64;
    let length = if m >= 1e9 {
        format!("{:.1} Gm", m / 1e9)
    } else if m >= 1e6 {
        format!("{:.0} Mm", m / 1e6)
    } else {
        format!("{:.0} km", m / 1e3)
    };
    match lang {
        Lang::Fr => format!("Saut de {length}"),
        Lang::En => format!("{length} jump"),
    }
}

pub fn altitude(metres: u32) -> String {
    format!("{metres} m")
}

/// Readings of the ship for its image's tooltip.
pub fn vehicle_stats(lang: Lang, v: &VehicleStatus) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(m) = v.master_mode {
        out.push(master_mode(m).to_string());
    }
    if let Some(s) = v.speed.filter(|s| *s > 0) {
        out.push(format!("{s} m/s"));
    }
    let (hull, shields) = match lang {
        Lang::Fr => ("Coque", "Boucliers"),
        Lang::En => ("Hull", "Shields"),
    };
    for (label, value) in [
        ("H₂", v.hydrogen),
        ("QT", v.quantum_fuel),
        (hull, v.hull),
        (shields, v.shields),
    ] {
        if let Some(p) = value {
            out.push(format!("{label} {p} %"));
        }
    }
    out
}

pub fn org_button(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Mon org",
        Lang::En => "My org",
    }
}

/// Button to the game's sign-up page.
pub fn enlist_button(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Rejoins le 'Verse !",
        Lang::En => "Join the 'Verse!",
    }
}

/// Button to the app's GitHub page, in place of the org button.
pub fn app_button(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "SC Rich Presence sur GitHub",
        Lang::En => "SC Rich Presence on GitHub",
    }
}

/// "1 234 567 aUEC" (FR, ASCII space) or "1,234,567 aUEC" (EN).
pub fn uec(lang: Lang, value: i64) -> String {
    let sep = match lang {
        Lang::Fr => ' ',
        Lang::En => ',',
    };
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{out} aUEC")
}
