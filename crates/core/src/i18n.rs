//! Libellés FR/EN de la présence.

use crate::settings::Lang;
use crate::state::{Activity, CrewRole};

pub fn details_role(lang: Lang, role: CrewRole, ship: &str) -> String {
    match (lang, role) {
        (Lang::Fr, CrewRole::Pilot) => format!("Pilote un {ship}"),
        (Lang::Fr, CrewRole::Gunner) => format!("Tireur à bord d'un {ship}"),
        (Lang::Fr, CrewRole::Crew) => format!("Équipage d'un {ship}"),
        (Lang::En, CrewRole::Pilot) => format!("Pilots a {ship}"),
        (Lang::En, CrewRole::Gunner) => format!("Gunner aboard a {ship}"),
        (Lang::En, CrewRole::Crew) => format!("Crew of a {ship}"),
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

/// « 1 234 567 aUEC » (FR, espace ASCII) ou « 1,234,567 aUEC » (EN).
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
