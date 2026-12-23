//! gRPC client for the game telemetry stream (loopback only).
//!
//! Frames are read as raw bytes (custom codec), then decoded into
//! `DynamicMessage` with the schema extracted from the executable.

use std::path::PathBuf;
use std::time::Duration;

use bytes::{Buf, BufMut, Bytes};
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::Endpoint;
use tonic::{Code, Request, Status};

use crate::data::TelemetryPaths;
use crate::telemetry::passphrase;
use crate::telemetry::schema::STREAM_RESPONSE;
use crate::telemetry::snapshot::{snapshot, ContractLatch, TelemetrySnapshot};

/// gRPC method called (the only one used: no action is ever triggered).
const PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";

/// Diagnostics: when set, decoded frames are appended to the file it names.
const DUMP_ENV: &str = "SCRPC_TELEMETRY_DUMP";
/// A changed frame is written at most this often, unless the snapshot changed.
const DUMP_EVERY: Duration = Duration::from_secs(1);

/// Writes decoded frames to a local file, for diagnosing what the game sends.
struct Dumper {
    file: std::fs::File,
    last_text: String,
    last_write: Option<std::time::Instant>,
}

impl Dumper {
    fn from_env() -> Option<Dumper> {
        Dumper::open(std::env::var_os(DUMP_ENV).filter(|p| !p.is_empty())?)
    }

    fn open(path: impl AsRef<std::path::Path>) -> Option<Dumper> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        Some(Dumper {
            file,
            last_text: String::new(),
            last_write: None,
        })
    }

    fn frame(&mut self, msg: &DynamicMessage, snapshot_changed: bool) {
        use std::io::Write;
        let due = self.last_write.is_none_or(|t| t.elapsed() >= DUMP_EVERY);
        if !(snapshot_changed || due) {
            return;
        }
        let text = msg.to_text_format();
        if text == self.last_text {
            return;
        }
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let tag = if snapshot_changed {
            " snapshot changed"
        } else {
            ""
        };
        let _ = writeln!(self.file, "=== {ms}{tag}\n{text}\n");
        self.last_text = text;
        self.last_write = Some(std::time::Instant::now());
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TelemetryEvent {
    Connected(u16),
    Snapshot(Box<TelemetrySnapshot>),
    Disconnected(String),
    /// The game refused the passphrase (5.0+). `had_passphrase` is false
    /// when none was found in the profile. Sent once per refusal streak.
    Rejected {
        had_passphrase: bool,
    },
}

/// How one connection attempt ended.
enum End {
    /// Connection failed or the stream ended.
    Lost(String),
    /// `Unauthenticated`: missing or wrong passphrase.
    Rejected { had_passphrase: bool },
}

/// Delay before the next attempt: 1, 2, 4, 8, 16 then 30 s (cap).
pub fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(match attempt {
        0 => 1,
        1 => 2,
        2 => 4,
        3 => 8,
        4 => 16,
        _ => 30,
    })
}

/// Codec that carries messages without interpreting them.
#[derive(Debug, Default, Clone, Copy)]
struct RawCodec;
struct RawEncoder;
struct RawDecoder;

impl Encoder for RawEncoder {
    type Item = Bytes;
    type Error = Status;
    fn encode(&mut self, item: Bytes, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        dst.put_slice(&item);
        Ok(())
    }
}

impl Decoder for RawDecoder {
    type Item = Bytes;
    type Error = Status;
    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Bytes>, Status> {
        Ok(Some(src.copy_to_bytes(src.remaining())))
    }
}

impl Codec for RawCodec {
    type Encode = Bytes;
    type Decode = Bytes;
    type Encoder = RawEncoder;
    type Decoder = RawDecoder;
    fn encoder(&mut self) -> RawEncoder {
        RawEncoder
    }
    fn decoder(&mut self) -> RawDecoder {
        RawDecoder
    }
}

/// Starts the telemetry task.
///
/// It (re)connects to `127.0.0.1:{port}` while a port is known, and
/// ends when `tx` is closed or the port sender is dropped.
/// `passphrase_file` is the profile's `attributes.xml`, read before each
/// attempt; when it holds no passphrase, the request carries none (4.x).
pub fn spawn_telemetry(
    port_rx: watch::Receiver<Option<u16>>,
    pool: DescriptorPool,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    passphrase_file: Option<PathBuf>,
    tx: mpsc::Sender<TelemetryEvent>,
) -> JoinHandle<()> {
    spawn_with_backoff(port_rx, pool, paths, read_uec, passphrase_file, tx, backoff)
}

fn spawn_with_backoff(
    port_rx: watch::Receiver<Option<u16>>,
    pool: DescriptorPool,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    passphrase_file: Option<PathBuf>,
    tx: mpsc::Sender<TelemetryEvent>,
    backoff_fn: fn(u32) -> Duration,
) -> JoinHandle<()> {
    let ctx = Ctx {
        desc: pool.get_message_by_name(STREAM_RESPONSE),
        paths,
        read_uec,
        passphrase_file,
        tx,
        backoff_fn,
    };
    tokio::spawn(run(port_rx, ctx))
}

struct Ctx {
    desc: Option<MessageDescriptor>,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    passphrase_file: Option<PathBuf>,
    tx: mpsc::Sender<TelemetryEvent>,
    backoff_fn: fn(u32) -> Duration,
}

/// Request carrying `authorization: Bearer <passphrase>` when there is one.
fn request(passphrase: Option<&str>) -> Request<Bytes> {
    let mut req = Request::new(Bytes::new());
    if let Some(value) = passphrase.and_then(|p| format!("Bearer {p}").parse().ok()) {
        req.metadata_mut().insert("authorization", value);
    }
    req
}

/// Main loop: follows the port and starts/drops connections.
async fn run(mut port_rx: watch::Receiver<Option<u16>>, ctx: Ctx) {
    loop {
        let port = *port_rx.borrow_and_update();
        let Some(port) = port else {
            tokio::select! {
                changed = port_rx.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                () = ctx.tx.closed() => return,
            }
            continue;
        };
        let mut connected = false;
        let tx_closed = tokio::select! {
            () = connect_forever(port, &ctx, &mut connected) => true,
            () = ctx.tx.closed() => true,
            changed = port_rx.changed() => {
                if changed.is_err() {
                    return;
                }
                false
            }
        };
        if tx_closed {
            return;
        }
        // Port change during an established connection.
        if connected
            && ctx
                .tx
                .send(TelemetryEvent::Disconnected(
                    "telemetry port changed".into(),
                ))
                .await
                .is_err()
        {
            return;
        }
    }
}

/// Connects, reads the stream, retries with backoff. Only returns once `tx` is closed.
async fn connect_forever(port: u16, ctx: &Ctx, connected: &mut bool) {
    let mut attempt = 0u32;
    // Last refusal reported (`had_passphrase`), until the next success or loss.
    let mut rejected: Option<bool> = None;
    loop {
        let end = match stream_once(port, ctx, connected, &mut attempt).await {
            Ok(end) => end,
            Err(Closed) => return,
        };
        let event = match end {
            End::Rejected { had_passphrase } => {
                // Refused after a success: a new streak.
                if std::mem::take(connected) {
                    rejected = None;
                }
                (rejected != Some(had_passphrase)).then(|| {
                    rejected = Some(had_passphrase);
                    TelemetryEvent::Rejected { had_passphrase }
                })
            }
            End::Lost(reason) => {
                let report = *connected || rejected.is_some();
                *connected = false;
                rejected = None;
                report.then_some(TelemetryEvent::Disconnected(reason))
            }
        };
        if let Some(event) = event {
            if ctx.tx.send(event).await.is_err() {
                return;
            }
        }
        tokio::time::sleep((ctx.backoff_fn)(attempt)).await;
        attempt = attempt.saturating_add(1);
    }
}

/// `tx` is closed: the task must end.
struct Closed;

/// One full connection attempt; returns why the stream ended.
async fn stream_once(
    port: u16,
    ctx: &Ctx,
    connected: &mut bool,
    attempt: &mut u32,
) -> Result<End, Closed> {
    let lost = |e: &dyn std::fmt::Display| Ok(End::Lost(e.to_string()));
    // Loopback only: the address is never configurable.
    let endpoint = match Endpoint::from_shared(format!("http://127.0.0.1:{port}")) {
        Ok(e) => e.connect_timeout(Duration::from_secs(3)),
        Err(e) => return lost(&e),
    };
    let channel = match endpoint.connect().await {
        Ok(c) => c,
        Err(e) => return lost(&e),
    };
    let mut grpc = tonic::client::Grpc::new(channel);
    if let Err(e) = grpc.ready().await {
        return lost(&e);
    }
    let pass = ctx.passphrase_file.as_deref().and_then(passphrase::read);
    let rejected = |status: &Status| {
        (status.code() == Code::Unauthenticated).then_some(End::Rejected {
            had_passphrase: pass.is_some(),
        })
    };
    let response = grpc
        .server_streaming(
            request(pass.as_deref()),
            PathAndQuery::from_static(PATH),
            RawCodec,
        )
        .await;
    let mut stream = match response {
        Ok(r) => r.into_inner(),
        Err(status) => return rejected(&status).map_or_else(|| lost(&status), Ok),
    };

    *connected = true;
    *attempt = 0;
    ctx.tx
        .send(TelemetryEvent::Connected(port))
        .await
        .map_err(|_| Closed)?;

    let mut last: Option<TelemetrySnapshot> = None;
    // Per stream: the game sends the details again to each new client.
    let mut contract = ContractLatch::default();
    let mut dumper = Dumper::from_env();
    loop {
        let frame = match stream.message().await {
            Ok(Some(frame)) => frame,
            Ok(None) => return lost(&"stream ended"),
            Err(status) => return rejected(&status).map_or_else(|| lost(&status), Ok),
        };
        // An unreadable frame is skipped; it is not a disconnect.
        let Some(desc) = ctx.desc.clone() else {
            continue;
        };
        let Ok(msg) = DynamicMessage::decode(desc, frame) else {
            continue;
        };
        let mut snap = snapshot(&msg, &ctx.paths, *ctx.read_uec.borrow());
        snap.contract = contract.absorb(&msg, &ctx.paths, snap.contract.take());
        let changed = last.as_ref() != Some(&snap);
        if let Some(d) = &mut dumper {
            d.frame(&msg, changed);
        }
        if changed {
            last = Some(snap.clone());
            ctx.tx
                .send(TelemetryEvent::Snapshot(Box::new(snap)))
                .await
                .map_err(|_| Closed)?;
        }
    }
}
#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    use bytes::Bytes;
    use prost::Message;
    use prost_reflect::{DynamicMessage, Value};
    use tokio_stream::StreamExt;
    use tonic::codegen::http;
    use tonic::server::{Grpc, NamedService, ServerStreamingService};
    use tonic::{Request, Response, Status};

    use super::*;
    use crate::state::Activity;
    use crate::telemetry::schema::STREAM_RESPONSE;

    // --- Test server ---

    #[derive(Clone)]
    struct TestSvc {
        frames: Vec<Bytes>,
        /// Required passphrase (5.0), or none (4.x).
        pass: Option<String>,
    }

    impl NamedService for TestSvc {
        const NAME: &'static str = "sc.game.telemetry.v1.GameTelemetryService";
    }

    struct StreamMethod(Vec<Bytes>, Option<String>);

    impl ServerStreamingService<Bytes> for StreamMethod {
        type Response = Bytes;
        type ResponseStream =
            Pin<Box<dyn tokio_stream::Stream<Item = Result<Bytes, Status>> + Send>>;
        type Future = std::future::Ready<Result<Response<Self::ResponseStream>, Status>>;

        fn call(&mut self, request: Request<Bytes>) -> Self::Future {
            if !request.get_ref().is_empty() {
                return std::future::ready(Err(Status::invalid_argument("request must be empty")));
            }
            if let Some(pass) = &self.1 {
                let sent = request.metadata().get("authorization");
                if sent.and_then(|v| v.to_str().ok()) != Some(&format!("Bearer {pass}")) {
                    return std::future::ready(Err(Status::unauthenticated(
                        "Missing or wrong telemetry passphrase.",
                    )));
                }
            }
            // The frames, then the stream stays open.
            let stream = tokio_stream::iter(self.0.clone().into_iter().map(Ok))
                .chain(tokio_stream::pending());
            std::future::ready(Ok(Response::new(Box::pin(stream) as Self::ResponseStream)))
        }
    }

    impl tonic::codegen::Service<http::Request<tonic::body::Body>> for TestSvc {
        type Response = http::Response<tonic::body::Body>;
        type Error = Infallible;
        type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Infallible>> + Send>>;

        fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, req: http::Request<tonic::body::Body>) -> Self::Future {
            let frames = self.frames.clone();
            let pass = self.pass.clone();
            Box::pin(async move {
                assert_eq!(req.uri().path(), PATH);
                Ok(Grpc::new(RawCodec)
                    .server_streaming(StreamMethod(frames, pass), req)
                    .await)
            })
        }
    }

    /// Server on its own runtime: dropping it cuts everything (sockets included).
    struct TestServer(tokio::runtime::Runtime);

    impl TestServer {
        fn start(port: u16, frames: Vec<Bytes>) -> (TestServer, u16) {
            TestServer::start_with(port, frames, None)
        }

        fn start_with(port: u16, frames: Vec<Bytes>, pass: Option<&str>) -> (TestServer, u16) {
            let pass = pass.map(str::to_string);
            let mut listener = None;
            for _ in 0..100 {
                match std::net::TcpListener::bind(("127.0.0.1", port)) {
                    Ok(l) => {
                        listener = Some(l);
                        break;
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
            let listener = listener.expect("bind test server");
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap();
            rt.spawn(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let _ = tonic::transport::Server::builder()
                    .add_service(TestSvc { frames, pass })
                    .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                    .await;
            });
            (TestServer(rt), port)
        }

        fn stop(self) {
            self.0.shutdown_background();
        }
    }

    // --- Data ---

    fn pool() -> DescriptorPool {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/proto");
        let set =
            protox::compile(["sc/game/telemetry/v1/telemetry_fixture.proto"], [root]).unwrap();
        DescriptorPool::from_file_descriptor_set(set).unwrap()
    }

    fn paths() -> TelemetryPaths {
        TelemetryPaths {
            locomotion: Some("actor.state.locomotion".into()),
            contract: Some("actor.state.tracked_contract.details".into()),
            ..TelemetryPaths::default()
        }
    }

    /// Fixture frame with the given locomotion (1 = on foot, 2 = EVA).
    fn frame(locomotion: i32) -> Bytes {
        frame_with(locomotion, None)
    }

    /// Same, tracking a contract: its details only if there is a title.
    fn frame_with(locomotion: i32, contract: Option<Option<&str>>) -> Bytes {
        let pool = pool();
        let get = |n: &str| pool.get_message_by_name(n).unwrap();
        let mut state = DynamicMessage::new(get("sc.game.telemetry.v1.ActorState"));
        state.set_field_by_name("locomotion", Value::EnumNumber(locomotion));
        if let Some(title) = contract {
            let mut c = DynamicMessage::new(get("sc.game.telemetry.v1.ActorContract"));
            c.set_field_by_name("revision", Value::U32(1));
            if let Some(t) = title {
                let mut d = DynamicMessage::new(get("sc.game.telemetry.v1.ContractDetails"));
                d.set_field_by_name("title", Value::String(t.into()));
                c.set_field_by_name("details", Value::Message(d));
            }
            state.set_field_by_name("tracked_contract", Value::Message(c));
        }
        let mut actor = DynamicMessage::new(get("sc.game.telemetry.v1.ActorFrame"));
        actor.set_field_by_name("state", Value::Message(state));
        let mut msg = DynamicMessage::new(get(STREAM_RESPONSE));
        msg.set_field_by_name("actor", Value::Message(actor));
        Bytes::from(msg.encode_to_vec())
    }

    fn on_foot() -> TelemetrySnapshot {
        TelemetrySnapshot {
            activity: Some(Activity::OnFoot),
            ..Default::default()
        }
    }

    fn eva() -> TelemetrySnapshot {
        TelemetrySnapshot {
            activity: Some(Activity::Eva),
            ..Default::default()
        }
    }

    fn fast_backoff(_: u32) -> Duration {
        Duration::from_millis(20)
    }

    const WAIT: Duration = Duration::from_secs(20);

    async fn next(rx: &mut mpsc::Receiver<TelemetryEvent>) -> TelemetryEvent {
        tokio::time::timeout(WAIT, rx.recv())
            .await
            .expect("timeout waiting for event")
            .expect("event channel closed")
    }

    struct Harness {
        port_tx: watch::Sender<Option<u16>>,
        _uec_tx: watch::Sender<bool>,
        rx: mpsc::Receiver<TelemetryEvent>,
        handle: JoinHandle<()>,
    }

    fn harness(port: Option<u16>) -> Harness {
        harness_with(port, None)
    }

    fn harness_with(port: Option<u16>, passphrase_file: Option<PathBuf>) -> Harness {
        let (port_tx, port_rx) = watch::channel(port);
        let (uec_tx, uec_rx) = watch::channel(false);
        let (tx, rx) = mpsc::channel(32);
        let handle = spawn_with_backoff(
            port_rx,
            pool(),
            paths(),
            uec_rx,
            passphrase_file,
            tx,
            fast_backoff,
        );
        Harness {
            port_tx,
            _uec_tx: uec_tx,
            rx,
            handle,
        }
    }

    #[test]
    fn dumper_writes_readable_frames_and_skips_repeats() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dump.txt");
        let mut d = Dumper::open(&path).unwrap();
        let desc = pool().get_message_by_name(STREAM_RESPONSE).unwrap();
        let decode = |b: Bytes| DynamicMessage::decode(desc.clone(), b).unwrap();
        d.frame(&decode(frame(1)), true);
        // Same frame: not written again, even with a changed snapshot.
        d.frame(&decode(frame(1)), true);
        // Too soon and the snapshot is the same: skipped.
        d.frame(&decode(frame(2)), false);
        d.frame(&decode(frame(2)), true);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("===").count(), 2);
        assert!(text.contains("ACTOR_LOCOMOTION_STATE_ON_FOOT"));
        assert!(text.contains("ACTOR_LOCOMOTION_STATE_EVA"));
    }

    #[test]
    fn backoff_schedule() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 9].map(|a| backoff(a).as_secs()),
            [1, 2, 4, 8, 16, 30, 30]
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn emits_only_changed_snapshots() {
        let garbage = Bytes::from_static(&[0xFF]);
        let frames = vec![frame(1), frame(1), garbage, frame(1), frame(2)];
        let (server, port) = TestServer::start(0, frames);
        let mut h = harness(Some(port));

        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(on_foot()))
        );
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(eva()))
        );
        server.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_the_contract_sent_once() {
        let frames = vec![
            frame_with(1, Some(Some("Haul"))),
            frame_with(1, Some(None)),
            frame_with(2, Some(None)),
            frame(2),
        ];
        let (server, port) = TestServer::start(0, frames);
        let mut h = harness(Some(port));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        // The second frame changes nothing: not sent.
        for (activity, title) in [
            (Activity::OnFoot, Some("Haul")),
            (Activity::Eva, Some("Haul")),
            (Activity::Eva, None),
        ] {
            let TelemetryEvent::Snapshot(s) = next(&mut h.rx).await else {
                panic!("snapshot expected")
            };
            assert_eq!(s.activity, Some(activity));
            assert_eq!(s.contract.as_ref().map(|c| c.title.as_str()), title);
        }
        server.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reports_disconnect_and_retries() {
        let (server, port) = TestServer::start(0, vec![frame(1)]);
        let mut h = harness(Some(port));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(on_foot()))
        );

        server.stop();
        assert!(matches!(
            next(&mut h.rx).await,
            TelemetryEvent::Disconnected(_)
        ));

        let (server, same) = TestServer::start(port, vec![frame(2)]);
        assert_eq!(same, port);
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        // New connection: deduplication starts over.
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(eva()))
        );
        server.stop();
    }

    /// Writes the profile in one step: `fs::write` truncates first, and a
    /// client rereading the empty file in between would report a refusal
    /// without passphrase.
    fn write_pass(file: &std::path::Path, pass: &str) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let xml = format!(r#"<Attr name="GameTelemetryPassphrase" value="{pass}"/>"#);
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, xml).unwrap();
        std::fs::rename(&tmp, file).unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sends_the_profile_passphrase() {
        let dir = tempfile::tempdir().unwrap();
        let file = passphrase::profile_attributes(&dir.path().join("user.cfg"));
        write_pass(&file, "alpha-bravo-charlie");
        let (server, port) = TestServer::start_with(0, vec![frame(1)], Some("alpha-bravo-charlie"));
        let mut h = harness_with(Some(port), Some(file));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(on_foot()))
        );
        server.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reports_refusals_once_and_rereads_the_profile() {
        let dir = tempfile::tempdir().unwrap();
        let file = passphrase::profile_attributes(&dir.path().join("user.cfg"));
        let (server, port) = TestServer::start_with(0, vec![frame(1)], Some("new-pass-word"));
        let mut h = harness_with(Some(port), Some(file.clone()));

        // No profile yet (telemetry never turned on in game).
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Rejected {
                had_passphrase: false
            }
        );
        // Old passphrase: a new kind of refusal, reported once.
        write_pass(&file, "old-pass-word");
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Rejected {
                had_passphrase: true
            }
        );
        // Several failed retries go by without new events...
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(h.rx.try_recv().is_err());
        // ...then the regenerated passphrase is picked up.
        write_pass(&file, "new-pass-word");
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(on_foot()))
        );
        server.stop();
    }

    #[test]
    fn request_header_only_with_a_passphrase() {
        assert!(request(None).metadata().get("authorization").is_none());
        let req = request(Some("a-b-c"));
        assert_eq!(req.metadata().get("authorization").unwrap(), "Bearer a-b-c");
        // A value that is not a valid header is left out, not a panic.
        assert!(request(Some("bad\nvalue"))
            .metadata()
            .get("authorization")
            .is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn exits_when_receiver_dropped_while_idle() {
        let h = harness(None);
        let Harness {
            rx,
            handle,
            port_tx,
            ..
        } = h;
        drop(rx);
        tokio::time::timeout(WAIT, handle).await.unwrap().unwrap();
        drop(port_tx);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn exits_when_receiver_dropped_and_server_absent() {
        // Port free then closed: connections fail and the backoff runs.
        let (server, port) = TestServer::start(0, vec![]);
        server.stop();
        let h = harness(Some(port));
        let Harness {
            rx,
            handle,
            port_tx,
            ..
        } = h;
        drop(rx);
        tokio::time::timeout(WAIT, handle).await.unwrap().unwrap();
        drop(port_tx);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn port_change_reconnects_to_new_port() {
        let (server_a, port_a) = TestServer::start(0, vec![frame(1)]);
        let (server_b, port_b) = TestServer::start(0, vec![frame(2)]);
        let mut h = harness(None);

        h.port_tx.send(Some(port_a)).unwrap();
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port_a));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(on_foot()))
        );

        h.port_tx.send(Some(port_b)).unwrap();
        assert!(matches!(
            next(&mut h.rx).await,
            TelemetryEvent::Disconnected(_)
        ));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port_b));
        assert_eq!(
            next(&mut h.rx).await,
            TelemetryEvent::Snapshot(Box::new(eva()))
        );

        // Closing the port sender ends the task.
        let Harness {
            port_tx, handle, ..
        } = h;
        drop(port_tx);
        tokio::time::timeout(WAIT, handle).await.unwrap().unwrap();
        server_a.stop();
        server_b.stop();
    }
}
