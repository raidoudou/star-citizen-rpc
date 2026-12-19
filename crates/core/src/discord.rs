//! Publishes the presence to Discord: IPC transport and publisher
//! with deduplication, rate limiting and reconnection.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Button, Party, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

use crate::presence::Presence;

/// Maximum number of successful sends in the sliding window.
const MAX_SENDS: usize = 5;
/// Length of the sliding window.
const WINDOW: Duration = Duration::from_secs(20);
/// Minimum delay between two connection attempts.
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
/// A lost Discord (restarted, closed) only shows when a send fails: past this
/// delay without a send, the current activity is sent again to find out.
const KEEPALIVE: Duration = Duration::from_secs(30);

/// Transport to Discord (object-safe; implementations must be `Send`).
pub trait DiscordTransport {
    fn connect(&mut self) -> Result<(), String>;
    fn set(&mut self, a: &Presence) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
}

/// Real transport over Discord's local IPC.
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

/// Unix milliseconds of a `SystemTime` (negative before the epoch).
/// Unit checked against the crate docs (ms); to confirm on the real client (task 15).
fn unix_millis(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    }
}

/// Only the first two buttons (Discord limit).
fn limited_buttons(buttons: &[(String, String)]) -> &[(String, String)] {
    &buttons[..buttons.len().min(2)]
}

/// Discord rejects the whole activity if a line exceeds 128 characters.
const LINE_MAX: usize = 128;

/// Cuts a line that is too long at Discord's limit, with "…".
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
        assets = assets.large_text(fit(t));
    }
    if let Some(i) = &p.small_image {
        assets = assets.small_image(i.as_str());
    }
    if let Some(t) = &p.small_text {
        assets = assets.small_text(fit(t));
    }
    act = act.assets(assets);
    if let Some((current, max)) = p.party {
        let size = [
            i32::try_from(current).unwrap_or(i32::MAX),
            i32::try_from(max).unwrap_or(i32::MAX),
        ];
        act = act.party(Party::new().id("contract").size(size));
    }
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

/// Publisher: deduplicates, limits to 5 sends / 20 s, reconnects and resends.
pub struct Publisher<T: DiscordTransport> {
    transport: T,
    connected: bool,
    /// Last value sent successfully (`None` = cleared).
    last_sent: Option<Presence>,
    /// Wanted value, to send if `pending`.
    desired: Option<Presence>,
    pending: bool,
    sends: VecDeque<Instant>,
    last_connect_attempt: Option<Instant>,
    /// Last time Discord answered (connection or send).
    last_ok: Option<Instant>,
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
            last_ok: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Records the wanted presence (`None` = clear) and tries to send it.
    pub fn update(&mut self, a: Option<Presence>, now: Instant) {
        self.desired = a;
        self.pending = true;
        self.flush(now);
    }

    /// Reconnects and sends the pending state.
    pub fn tick(&mut self, now: Instant) {
        self.flush(now);
    }

    fn flush(&mut self, now: Instant) {
        let keepalive = self.connected
            && self
                .last_ok
                .is_some_and(|t| now.saturating_duration_since(t) >= KEEPALIVE);
        if keepalive {
            self.pending = true;
        }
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
            self.last_ok = Some(now);
            // After a (re)connection, Discord has no activity.
            self.last_sent = None;
        }
        if self.desired == self.last_sent && !keepalive {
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
                self.last_ok = Some(now);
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
            party: None,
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
        // The window of the 1st send (t0) expires at t0+20 s.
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
        // Too early: no new attempt.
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
        // Reconnection with the same value as the last one sent: resent.
        p.transport.connect_ok = true;
        p.connected = false;
        p.last_connect_attempt = None;
        p.update(Some(pres("b")), t0 + Duration::from_secs(7));
        assert_eq!(p.transport.sends(), vec![set("a"), set("b"), set("b")]);
    }

    #[test]
    fn keepalive_finds_a_restarted_discord() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        // Same activity for a while: nothing sent.
        p.update(Some(pres("a")), t0 + Duration::from_secs(29));
        assert_eq!(p.transport.sends(), vec![set("a")]);
        // 30 s without a send: the activity goes again.
        p.update(Some(pres("a")), t0 + Duration::from_secs(30));
        assert_eq!(p.transport.sends(), vec![set("a"), set("a")]);
        // Discord restarted meanwhile: the keepalive fails, then the app
        // reconnects and sets the activity on the new Discord.
        p.transport.fail_next_send = true;
        p.tick(t0 + Duration::from_secs(60));
        assert!(!p.connected());
        p.tick(t0 + Duration::from_secs(65));
        assert!(p.connected());
        assert_eq!(p.transport.sends(), vec![set("a"), set("a"), set("a")]);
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
