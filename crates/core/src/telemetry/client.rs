//! gRPC client for the game telemetry stream (loopback only).
//!
//! Frames are read as raw bytes (custom codec), then decoded into
//! `DynamicMessage` with the schema extracted from the executable.

use std::time::Duration;

use bytes::{Buf, BufMut, Bytes};
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::Endpoint;
use tonic::{Request, Status};

use crate::data::TelemetryPaths;
use crate::telemetry::schema::STREAM_RESPONSE;
use crate::telemetry::snapshot::{snapshot, TelemetrySnapshot};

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
    Snapshot(TelemetrySnapshot),
    Disconnected(String),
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
pub fn spawn_telemetry(
    port_rx: watch::Receiver<Option<u16>>,
    pool: DescriptorPool,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    tx: mpsc::Sender<TelemetryEvent>,
) -> JoinHandle<()> {
    spawn_with_backoff(port_rx, pool, paths, read_uec, tx, backoff)
}

fn spawn_with_backoff(
    port_rx: watch::Receiver<Option<u16>>,
    pool: DescriptorPool,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    tx: mpsc::Sender<TelemetryEvent>,
    backoff_fn: fn(u32) -> Duration,
) -> JoinHandle<()> {
    let ctx = Ctx {
        desc: pool.get_message_by_name(STREAM_RESPONSE),
        paths,
        read_uec,
        tx,
        backoff_fn,
    };
    tokio::spawn(run(port_rx, ctx))
}

struct Ctx {
    desc: Option<MessageDescriptor>,
    paths: TelemetryPaths,
    read_uec: watch::Receiver<bool>,
    tx: mpsc::Sender<TelemetryEvent>,
    backoff_fn: fn(u32) -> Duration,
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
    loop {
        let reason = match stream_once(port, ctx, connected, &mut attempt).await {
            Ok(reason) => reason,
            Err(Closed) => return,
        };
        if *connected {
            *connected = false;
            if ctx
                .tx
                .send(TelemetryEvent::Disconnected(reason))
                .await
                .is_err()
            {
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
) -> Result<String, Closed> {
    // Loopback only: the address is never configurable.
    let endpoint = match Endpoint::from_shared(format!("http://127.0.0.1:{port}")) {
        Ok(e) => e.connect_timeout(Duration::from_secs(3)),
        Err(e) => return Ok(e.to_string()),
    };
    let channel = match endpoint.connect().await {
        Ok(c) => c,
        Err(e) => return Ok(e.to_string()),
    };
    let mut grpc = tonic::client::Grpc::new(channel);
    if let Err(e) = grpc.ready().await {
        return Ok(e.to_string());
    }
    let response = grpc
        .server_streaming(
            Request::new(Bytes::new()),
            PathAndQuery::from_static(PATH),
            RawCodec,
        )
        .await;
    let mut stream = match response {
        Ok(r) => r.into_inner(),
        Err(status) => return Ok(status.to_string()),
    };

    *connected = true;
    *attempt = 0;
    ctx.tx
        .send(TelemetryEvent::Connected(port))
        .await
        .map_err(|_| Closed)?;

    let mut last: Option<TelemetrySnapshot> = None;
    let mut dumper = Dumper::from_env();
    loop {
        let frame = match stream.message().await {
            Ok(Some(frame)) => frame,
            Ok(None) => return Ok("stream ended".into()),
            Err(status) => return Ok(status.to_string()),
        };
        // An unreadable frame is skipped; it is not a disconnect.
        let Some(desc) = ctx.desc.clone() else {
            continue;
        };
        let Ok(msg) = DynamicMessage::decode(desc, frame) else {
            continue;
        };
        let snap = snapshot(&msg, &ctx.paths, *ctx.read_uec.borrow());
        let changed = last.as_ref() != Some(&snap);
        if let Some(d) = &mut dumper {
            d.frame(&msg, changed);
        }
        if changed {
            last = Some(snap.clone());
            ctx.tx
                .send(TelemetryEvent::Snapshot(snap))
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
    }

    impl NamedService for TestSvc {
        const NAME: &'static str = "sc.game.telemetry.v1.GameTelemetryService";
    }

    struct StreamMethod(Vec<Bytes>);

    impl ServerStreamingService<Bytes> for StreamMethod {
        type Response = Bytes;
        type ResponseStream =
            Pin<Box<dyn tokio_stream::Stream<Item = Result<Bytes, Status>> + Send>>;
        type Future = std::future::Ready<Result<Response<Self::ResponseStream>, Status>>;

        fn call(&mut self, request: Request<Bytes>) -> Self::Future {
            if !request.get_ref().is_empty() {
                return std::future::ready(Err(Status::invalid_argument("request must be empty")));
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
            Box::pin(async move {
                assert_eq!(req.uri().path(), PATH);
                Ok(Grpc::new(RawCodec)
                    .server_streaming(StreamMethod(frames), req)
                    .await)
            })
        }
    }

    /// Server on its own runtime: dropping it cuts everything (sockets included).
    struct TestServer(tokio::runtime::Runtime);

    impl TestServer {
        fn start(port: u16, frames: Vec<Bytes>) -> (TestServer, u16) {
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
                    .add_service(TestSvc { frames })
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
            ..TelemetryPaths::default()
        }
    }

    /// Fixture frame with the given locomotion (1 = on foot, 2 = EVA).
    fn frame(locomotion: i32) -> Bytes {
        let pool = pool();
        let get = |n: &str| pool.get_message_by_name(n).unwrap();
        let mut state = DynamicMessage::new(get("sc.game.telemetry.v1.ActorState"));
        state.set_field_by_name("locomotion", Value::EnumNumber(locomotion));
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
        let (port_tx, port_rx) = watch::channel(port);
        let (uec_tx, uec_rx) = watch::channel(false);
        let (tx, rx) = mpsc::channel(32);
        let handle = spawn_with_backoff(port_rx, pool(), paths(), uec_rx, tx, fast_backoff);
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
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(on_foot()));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(eva()));
        server.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reports_disconnect_and_retries() {
        let (server, port) = TestServer::start(0, vec![frame(1)]);
        let mut h = harness(Some(port));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(on_foot()));

        server.stop();
        assert!(matches!(
            next(&mut h.rx).await,
            TelemetryEvent::Disconnected(_)
        ));

        let (server, same) = TestServer::start(port, vec![frame(2)]);
        assert_eq!(same, port);
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port));
        // New connection: deduplication starts over.
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(eva()));
        server.stop();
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
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(on_foot()));

        h.port_tx.send(Some(port_b)).unwrap();
        assert!(matches!(
            next(&mut h.rx).await,
            TelemetryEvent::Disconnected(_)
        ));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Connected(port_b));
        assert_eq!(next(&mut h.rx).await, TelemetryEvent::Snapshot(eva()));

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
