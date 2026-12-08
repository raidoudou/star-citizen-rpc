//! Publication de la présence vers Discord : transport IPC et éditeur
//! avec déduplication, limitation de débit et reconnexion.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Button, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

use crate::presence::Presence;

/// Nombre maximal d'envois réussis dans la fenêtre glissante.
const MAX_SENDS: usize = 5;
/// Durée de la fenêtre glissante.
const WINDOW: Duration = Duration::from_secs(20);
/// Délai minimal entre deux tentatives de connexion.
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Transport vers Discord (objet-sûr ; les implémentations doivent être `Send`).
pub trait DiscordTransport {
    fn connect(&mut self) -> Result<(), String>;
    fn set(&mut self, a: &Presence) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
}

/// Transport réel via l'IPC local de Discord.
pub struct IpcTransport {
    app_id: String,
    client: Option<DiscordIpcClient>,
}

impl IpcTransport {
    pub fn new(app_id: &str) -> Self {
        Self {
            app_id: app_id.to_string(),
            client: None,
        }
    }

    fn client(&mut self) -> Result<&mut DiscordIpcClient, String> {
        self.client
            .as_mut()
            .ok_or_else(|| "not connected".to_string())
    }
}

/// Millisecondes Unix d'un `SystemTime` (négatif avant l'epoch).
/// Unité validée par la doc de la crate (ms) ; à confirmer sur le vrai client (tâche 15).
fn unix_millis(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    }
}

/// Les deux premiers boutons seulement (limite Discord).
fn limited_buttons(buttons: &[(String, String)]) -> &[(String, String)] {
    &buttons[..buttons.len().min(2)]
}

/// Discord refuse toute l'activité si une ligne dépasse 128 caractères.
const LINE_MAX: usize = 128;

/// Coupe une ligne trop longue à la limite de Discord, avec « … ».
fn fit(line: &str) -> Cow<'_, str> {
    if line.chars().count() <= LINE_MAX {
        return Cow::Borrowed(line);
    }
    let mut cut: String = line.chars().take(LINE_MAX - 1).collect();
    cut.truncate(cut.trim_end_matches([' ', '·']).len());
    cut.push('…');
    Cow::Owned(cut)
}

fn to_activity(p: &Presence) -> Activity<'_> {
    let mut act = Activity::new().activity_type(ActivityType::Playing);
    if let Some(d) = &p.details {
        act = act.details(fit(d));
    }
    if let Some(s) = &p.state {
        act = act.state(fit(s));
    }
    if p.start.is_some() || p.end.is_some() {
        let mut ts = Timestamps::new();
        if let Some(s) = p.start {
            ts = ts.start(unix_millis(s));
        }
        if let Some(e) = p.end {
            ts = ts.end(unix_millis(e));
        }
        act = act.timestamps(ts);
    }
    let mut assets = Assets::new().large_image(p.large_image.as_str());
    if let Some(t) = &p.large_text {
        assets = assets.large_text(t.as_str());
    }
    if let Some(i) = &p.small_image {
        assets = assets.small_image(i.as_str());
    }
    if let Some(t) = &p.small_text {
        assets = assets.small_text(t.as_str());
    }
    act = act.assets(assets);
    let buttons: Vec<Button> = limited_buttons(&p.buttons)
        .iter()
        .map(|(l, u)| Button::new(l.as_str(), u.as_str()))
        .collect();
    act.buttons(buttons)
}

impl DiscordTransport for IpcTransport {
    fn connect(&mut self) -> Result<(), String> {
        if let Some(mut old) = self.client.take() {
            let _ = old.close();
        }
        let mut client = DiscordIpcClient::new(&self.app_id);
        client.connect().map_err(|e| e.to_string())?;
        self.client = Some(client);
        Ok(())
    }

    fn set(&mut self, a: &Presence) -> Result<(), String> {
        self.client()?
            .set_activity(to_activity(a))
            .map_err(|e| e.to_string())
    }

    fn clear(&mut self) -> Result<(), String> {
        self.client()?.clear_activity().map_err(|e| e.to_string())
    }
}

/// Éditeur : déduplique, limite à 5 envois / 20 s, reconnecte et renvoie.
pub struct Publisher<T: DiscordTransport> {
    transport: T,
    connected: bool,
    /// Dernière valeur envoyée avec succès (`None` = effacement).
    last_sent: Option<Presence>,
    /// Valeur voulue, à envoyer si `pending`.
    desired: Option<Presence>,
    pending: bool,
    sends: VecDeque<Instant>,
    last_connect_attempt: Option<Instant>,
}

impl<T: DiscordTransport> Publisher<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            connected: false,
            last_sent: None,
            desired: None,
            pending: false,
            sends: VecDeque::new(),
            last_connect_attempt: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Enregistre la présence voulue (`None` = effacer) et tente l'envoi.
    pub fn update(&mut self, a: Option<Presence>, now: Instant) {
        self.desired = a;
        self.pending = true;
        self.flush(now);
    }

    /// Reconnexion et envoi de l'état en attente.
    pub fn tick(&mut self, now: Instant) {
        self.flush(now);
    }

    fn flush(&mut self, now: Instant) {
        if !self.pending {
            return;
        }
        if !self.connected {
            if let Some(t) = self.last_connect_attempt {
                if now.saturating_duration_since(t) < RECONNECT_DELAY {
                    return;
                }
            }
            self.last_connect_attempt = Some(now);
            if self.transport.connect().is_err() {
                return;
            }
            self.connected = true;
            // Après (re)connexion, Discord n'a aucune activité.
            self.last_sent = None;
        }
        if self.desired == self.last_sent {
            self.pending = false;
            return;
        }
        while let Some(&t) = self.sends.front() {
            if now.saturating_duration_since(t) >= WINDOW {
                self.sends.pop_front();
            } else {
                break;
            }
        }
        if self.sends.len() >= MAX_SENDS {
            return;
        }
        let result = match &self.desired {
            Some(p) => self.transport.set(p),
            None => self.transport.clear(),
        };
        match result {
            Ok(()) => {
                self.sends.push_back(now);
                self.last_sent = self.desired.clone();
                self.pending = false;
            }
            Err(_) => {
                self.connected = false;
                self.last_connect_attempt = Some(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_cut_to_discords_limit() {
        assert_eq!(fit("Pilots a Perseus"), "Pilots a Perseus");
        let exact = "é".repeat(LINE_MAX);
        assert_eq!(fit(&exact), exact.as_str());
        let long = format!("{} · On a contract", "x".repeat(LINE_MAX - 3));
        let cut = fit(&long);
        assert!(cut.chars().count() <= LINE_MAX);
        assert!(cut.ends_with("x…"), "{cut}");
    }

    #[derive(Debug, PartialEq, Clone)]
    enum Call {
        Connect,
        Set(String),
        Clear,
    }

    #[derive(Default)]
    struct FakeTransport {
        calls: Vec<Call>,
        connect_ok: bool,
        fail_next_send: bool,
    }

    impl FakeTransport {
        fn new() -> Self {
            Self {
                connect_ok: true,
                ..Default::default()
            }
        }
        fn sends(&self) -> Vec<Call> {
            self.calls
                .iter()
                .filter(|c| **c != Call::Connect)
                .cloned()
                .collect()
        }
    }

    impl DiscordTransport for FakeTransport {
        fn connect(&mut self) -> Result<(), String> {
            self.calls.push(Call::Connect);
            if self.connect_ok {
                Ok(())
            } else {
                Err("no discord".into())
            }
        }
        fn set(&mut self, a: &Presence) -> Result<(), String> {
            if self.fail_next_send {
                self.fail_next_send = false;
                return Err("broken pipe".into());
            }
            self.calls
                .push(Call::Set(a.details.clone().unwrap_or_default()));
            Ok(())
        }
        fn clear(&mut self) -> Result<(), String> {
            self.calls.push(Call::Clear);
            Ok(())
        }
    }

    fn pres(d: &str) -> Presence {
        Presence {
            details: Some(d.to_string()),
            state: None,
            start: None,
            end: None,
            large_image: "logo".into(),
            large_text: None,
            small_image: None,
            small_text: None,
            buttons: vec![],
        }
    }

    fn set(d: &str) -> Call {
        Call::Set(d.to_string())
    }

    #[test]
    fn dedupes_identical_activity() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        p.update(Some(pres("a")), t0 + Duration::from_secs(1));
        p.tick(t0 + Duration::from_secs(2));
        assert_eq!(p.transport.sends(), vec![set("a")]);
    }

    #[test]
    fn rate_limits_to_5_per_20s_and_coalesces() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        for i in 0..8 {
            p.update(
                Some(pres(&i.to_string())),
                t0 + Duration::from_millis(i * 100),
            );
        }
        let expected: Vec<Call> = (0..5).map(|i| set(&i.to_string())).collect();
        assert_eq!(p.transport.sends(), expected);
        p.tick(t0 + Duration::from_secs(10));
        assert_eq!(p.transport.sends().len(), 5);
        // La fenêtre de la 1re émission (t0) expire à t0+20 s.
        p.tick(t0 + Duration::from_secs(20));
        let sends = p.transport.sends();
        assert_eq!(sends.len(), 6);
        assert_eq!(sends[5], set("7"));
        p.tick(t0 + Duration::from_secs(21));
        assert_eq!(p.transport.sends().len(), 6);
    }

    #[test]
    fn none_clears() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        p.update(None, t0 + Duration::from_secs(1));
        p.update(None, t0 + Duration::from_secs(2));
        assert_eq!(p.transport.sends(), vec![set("a"), Call::Clear]);
    }

    #[test]
    fn reconnects_and_resends_last_activity() {
        let t0 = Instant::now();
        let mut ft = FakeTransport::new();
        ft.connect_ok = false;
        let mut p = Publisher::new(ft);
        p.update(Some(pres("a")), t0);
        assert!(!p.connected());
        assert!(p.transport.sends().is_empty());
        // Trop tôt : pas de nouvelle tentative.
        p.tick(t0 + Duration::from_secs(4));
        assert_eq!(p.transport.calls, vec![Call::Connect]);
        p.transport.connect_ok = true;
        p.tick(t0 + Duration::from_secs(5));
        assert!(p.connected());
        assert_eq!(p.transport.sends(), vec![set("a")]);
    }

    #[test]
    fn send_error_disconnects_and_resends_same_value_after_reconnect() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        p.transport.fail_next_send = true;
        p.update(Some(pres("b")), t0 + Duration::from_secs(1));
        assert!(!p.connected());
        p.tick(t0 + Duration::from_secs(6));
        assert!(p.connected());
        assert_eq!(p.transport.sends(), vec![set("a"), set("b")]);
        // Reconnexion avec la même valeur que la dernière envoyée : renvoyée.
        p.transport.connect_ok = true;
        p.connected = false;
        p.last_connect_attempt = None;
        p.update(Some(pres("b")), t0 + Duration::from_secs(7));
        assert_eq!(p.transport.sends(), vec![set("a"), set("b"), set("b")]);
    }

    #[test]
    fn unix_millis_and_button_limit() {
        assert_eq!(
            unix_millis(UNIX_EPOCH + Duration::from_secs(1234)),
            1_234_000
        );
        let b: Vec<(String, String)> = (0..3).map(|i| (format!("l{i}"), "u".into())).collect();
        assert_eq!(limited_buttons(&b).len(), 2);
    }

    #[test]
    fn transport_is_object_safe_and_send() {
        fn assert_send<T: Send>() {}
        assert_send::<IpcTransport>();
        let _b: Box<dyn DiscordTransport + Send> = Box::new(IpcTransport::new("0"));
    }
}
