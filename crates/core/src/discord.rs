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
/// Sends are spread evenly over the window (20 s / 5) rather than in a burst
/// followed by a long wait.
const MIN_GAP: Duration = Duration::from_secs(4);
/// Minimum delay between two connection attempts.
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
/// A lost Discord (restarted, closed) only shows when a send fails: past this
/// delay without a send, the current activity is sent again to find out.
const KEEPALIVE: Duration = Duration::from_secs(60);
/// A change of the images' tooltips alone (speed, fuel...) waits this long
/// after the last send: they move on every frame in flight, and every send
/// makes Discord fetch the images again, which it soon throttles ("?").
const TOOLTIP_INTERVAL: Duration = Duration::from_secs(60);
/// A change of numbers alone on the card (altitude, balance, K/D) waits this
/// long after the last send, for the same reason.
const NUMBERS_INTERVAL: Duration = Duration::from_secs(15);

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
    if let Some(u) = &p.large_url {
        assets = assets.large_url(u.as_str());
    }
    if let Some(i) = &p.small_image {
        assets = assets.small_image(i.as_str());
    }
    if let Some(t) = &p.small_text {
        assets = assets.small_text(fit(t));
    }
    if let Some(u) = &p.small_url {
        assets = assets.small_url(u.as_str());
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
    /// Last successful send.
    last_send: Option<Instant>,
}

/// Same card except for the images' tooltips and links.
fn same_but_tooltips(a: &Presence, b: &Presence) -> bool {
    let strip = |p: &Presence| Presence {
        large_text: None,
        small_text: None,
        large_url: None,
        small_url: None,
        ..p.clone()
    };
    strip(a) == strip(b)
}

/// Same card except for the digits in its texts: same images, timer and
/// wording (`1250 m` → `1200 m`, `K1/D0` → `K2/D0`).
fn same_but_numbers(a: &Presence, b: &Presence) -> bool {
    let no_digits = |s: &String| s.replace(|c: char| c.is_ascii_digit(), "");
    let strip = |p: &Presence| Presence {
        details: p.details.as_ref().map(no_digits),
        state: p.state.as_ref().map(no_digits),
        large_text: p.large_text.as_ref().map(no_digits),
        small_text: p.small_text.as_ref().map(no_digits),
        buttons: p
            .buttons
            .iter()
            .map(|(l, u)| (no_digits(l), u.clone()))
            .collect(),
        ..p.clone()
    };
    strip(a) == strip(b)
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
            last_send: None,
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
        // Only a tooltip or a number moved: it waits (still pending) until
        // long enough after the last send.
        let hold = match (&self.desired, &self.last_sent) {
            (Some(d), Some(l)) if same_but_tooltips(d, l) => Some(TOOLTIP_INTERVAL),
            (Some(d), Some(l)) if same_but_numbers(d, l) => Some(NUMBERS_INTERVAL),
            _ => None,
        };
        let held = hold.is_some_and(|wait| {
            self.last_send
                .is_some_and(|t| now.saturating_duration_since(t) < wait)
        });
        if held && !keepalive {
            return;
        }
        while let Some(&t) = self.sends.front() {
            if now.saturating_duration_since(t) >= WINDOW {
                self.sends.pop_front();
            } else {
                break;
            }
        }
        // Clearing (game closed) does not wait.
        let too_soon = self.desired.is_some()
            && self
                .last_send
                .is_some_and(|t| now.saturating_duration_since(t) < MIN_GAP);
        if self.sends.len() >= MAX_SENDS || too_soon {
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
                self.last_send = Some(now);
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
            large_url: None,
            small_url: None,
            party: None,
            buttons: vec![],
        }
    }

    #[test]
    fn links_reach_discord() {
        let json = |p: &Presence| serde_json::to_value(to_activity(p)).unwrap();
        let p = Presence {
            large_url: Some("https://a/".into()),
            small_image: Some("x".into()),
            small_url: Some("https://b/".into()),
            ..pres("Pilots a Corsair")
        };
        let v = json(&p);
        assert_eq!(v["assets"]["large_url"], "https://a/");
        assert_eq!(v["assets"]["small_url"], "https://b/");
    }

    /// A distinct wording per index (digits alone would be a number change).
    fn word(i: u64) -> String {
        ((b'a' + i as u8) as char).to_string()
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
    fn sends_are_spread_4s_apart_and_coalesce() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        // A burst of changes: the first goes, the rest wait.
        for i in 0..8 {
            p.update(Some(pres(&word(i))), t0 + Duration::from_millis(i * 100));
        }
        assert_eq!(p.transport.sends(), vec![set("a")]);
        p.tick(t0 + Duration::from_millis(3_900));
        assert_eq!(p.transport.sends().len(), 1);
        // 4 s later, only the latest one.
        p.tick(t0 + Duration::from_secs(4));
        assert_eq!(p.transport.sends(), vec![set("a"), set(&word(7))]);
        // Changing all the time: one send every 4 s, 5 per 20 s.
        for s in 5..=24 {
            p.update(Some(pres(&word(s % 20))), t0 + Duration::from_secs(s));
        }
        let times: Vec<u64> = p.sends.iter().map(|t| (*t - t0).as_secs()).collect();
        assert_eq!(times, vec![8, 12, 16, 20, 24]);
    }

    #[test]
    fn none_clears() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        p.update(None, t0 + Duration::from_secs(4));
        p.update(None, t0 + Duration::from_secs(8));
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
        p.update(Some(pres("b")), t0 + Duration::from_secs(4));
        assert!(!p.connected());
        p.tick(t0 + Duration::from_secs(9));
        assert!(p.connected());
        assert_eq!(p.transport.sends(), vec![set("a"), set("b")]);
        // Reconnection with the same value as the last one sent: resent.
        p.transport.connect_ok = true;
        p.connected = false;
        p.last_connect_attempt = None;
        p.update(Some(pres("b")), t0 + Duration::from_secs(13));
        assert_eq!(p.transport.sends(), vec![set("a"), set("b"), set("b")]);
    }

    #[test]
    fn keepalive_finds_a_restarted_discord() {
        let t0 = Instant::now();
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(pres("a")), t0);
        // Same activity for a while: nothing sent.
        p.update(Some(pres("a")), t0 + Duration::from_secs(59));
        assert_eq!(p.transport.sends(), vec![set("a")]);
        // A minute without a send: the activity goes again.
        p.update(Some(pres("a")), t0 + Duration::from_secs(60));
        assert_eq!(p.transport.sends(), vec![set("a"), set("a")]);
        // Discord restarted meanwhile: the keepalive fails, then the app
        // reconnects and sets the activity on the new Discord.
        p.transport.fail_next_send = true;
        p.tick(t0 + Duration::from_secs(120));
        assert!(!p.connected());
        p.tick(t0 + Duration::from_secs(125));
        assert!(p.connected());
        assert_eq!(p.transport.sends(), vec![set("a"), set("a"), set("a")]);
    }

    #[test]
    fn tooltip_changes_alone_wait_a_minute() {
        let t0 = Instant::now();
        let with_tip = |d: &str, tip: &str| Presence {
            large_text: Some(tip.to_string()),
            ..pres(d)
        };
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(with_tip("a", "120 m/s")), t0);
        // The speed moves every second: held back.
        for s in 1..60 {
            p.update(
                Some(with_tip("a", &format!("{} m/s", 120 + s))),
                t0 + Duration::from_secs(s),
            );
        }
        assert_eq!(p.transport.sends(), vec![set("a")]);
        // A visible change goes at once, with the latest tooltip.
        p.update(Some(with_tip("b", "200 m/s")), t0 + Duration::from_secs(61));
        assert_eq!(p.transport.sends(), vec![set("a"), set("b")]);
        // A held tooltip goes out once the minute has passed.
        p.update(Some(with_tip("b", "210 m/s")), t0 + Duration::from_secs(62));
        assert_eq!(p.transport.sends().len(), 2);
        p.tick(t0 + Duration::from_secs(121));
        assert_eq!(p.transport.sends().len(), 3);
        assert_eq!(p.last_sent.unwrap().large_text.as_deref(), Some("210 m/s"));
    }

    #[test]
    fn number_changes_alone_wait_15_seconds() {
        let t0 = Instant::now();
        let landing = |m: u32| Presence {
            state: Some(format!("Nyx · {m} m")),
            ..pres("Lands a Corsair")
        };
        let mut p = Publisher::new(FakeTransport::new());
        p.update(Some(landing(900)), t0);
        // The altitude drops every few seconds: held back.
        for (s, m) in [(3, 850), (6, 800), (9, 750), (12, 700)] {
            p.update(Some(landing(m)), t0 + Duration::from_secs(s));
        }
        assert_eq!(p.transport.sends().len(), 1);
        // 15 s after the last send, the latest altitude goes.
        p.tick(t0 + Duration::from_secs(15));
        assert_eq!(p.transport.sends().len(), 2);
        assert_eq!(
            p.last_sent.as_ref().unwrap().state.as_deref(),
            Some("Nyx · 700 m")
        );
        // A change of wording goes as soon as 4 s have passed.
        p.update(Some(pres("Pilots a Corsair")), t0 + Duration::from_secs(19));
        assert_eq!(p.transport.sends().len(), 3);
        // So does a new image, even with the same texts.
        let other = Presence {
            small_image: Some("x".into()),
            ..pres("Pilots a Corsair")
        };
        p.update(Some(other), t0 + Duration::from_secs(23));
        assert_eq!(p.transport.sends().len(), 4);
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
