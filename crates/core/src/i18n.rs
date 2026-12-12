//! FR/EN presence labels.

use crate::settings::Lang;
use crate::state::{Activity, CrewRole, FlightPhase, Life};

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
    format!("K/D {kills}/{deaths}")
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

pub fn profile_button(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Profil RSI",
        Lang::En => "RSI profile",
    }
}

pub fn org_button(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Mon org",
        Lang::En => "My org",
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
