//! nicxlive のログと失敗の文が `tracing` へ届くこと。

use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::sync::{Arc, Mutex};

use nicxlive::{
    Error, HostError, ParamValue, Renderer, RendererConfig, Result, TextureDesc, TextureHandle,
    TextureHost,
};
use nicxlive_sys::{NICX_OK, nicx_runtime_init, nicx_runtime_term};
use tracing::field::{Field, Visit};
use tracing::{Level, span};

use crate::common::raw::{Source, raw_outcome};
use crate::common::{CountingHost, runtime_lock};
use crate::test_model::{part, small_model};

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 4,
    viewport_height: 4,
};

const LOAD: &str = "nicx_puppet_load_memory";

#[derive(Clone, PartialEq, Debug)]
struct Event {
    target: &'static str,
    level: Level,
    op: Option<String>,
    message: String,
}

fn event(level: Level, op: Option<&str>, message: impl Into<String>) -> Event {
    Event {
        target: "nicxlive::native",
        level,
        op: op.map(str::to_owned),
        message: message.into(),
    }
}

impl Visit for Event {
    fn record_str(&mut self, field: &Field, value: &str) {
        assert_eq!(field.name(), "op");
        self.op = Some(value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        assert_eq!(field.name(), "message");
        self.message = format!("{value:?}");
    }
}

/// 全部の出来事を控える、`tracing` の受け手。
struct Recorder(Arc<Mutex<Vec<Event>>>);

impl tracing::Subscriber for Recorder {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, raw: &tracing::Event<'_>) {
        let metadata = raw.metadata();
        let mut event = Event {
            target: metadata.target(),
            level: *metadata.level(),
            op: None,
            message: String::new(),
        };
        raw.record(&mut event);
        self.0.lock().unwrap().push(event);
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

/// `work` の結果と、その間にこのスレッドで起きた出来事。
///
/// The caller holds the runtime lock. `tracing` keeps for the whole process whether an event is wanted: installing
/// the recorder asks again for every known event, and the lock keeps the threads without a subscriber from being
/// the first to reach a new event of nicxlive after that, which would switch it off here too.
fn recorded<R>(work: impl FnOnce() -> R) -> (R, Vec<Event>) {
    let events = Arc::default();
    let result = tracing::subscriber::with_default(Recorder(Arc::clone(&events)), work);
    let events = events.lock().unwrap().clone();
    (result, events)
}

fn renderer() -> Renderer<CountingHost> {
    Renderer::new(CONFIG, CountingHost::default()).unwrap()
}

fn load(bytes: &[u8]) -> Result<usize> {
    let mut renderer = renderer();
    let puppet = renderer.load_bytes(bytes)?;
    Ok(puppet.as_ref().params().len())
}

/// 頂点 3 つのパーツ 1 つと、0 から 1 までの 1 軸のパラメータ 1 つのモデル。`high` は、1 での頂点の移動量の JSON である。
fn model_with_param(name: &[u8], high: &str) -> Vec<u8> {
    const MESH: &str =
        r#""mesh":{"verts":[0,0,1,0,0,1],"uvs":[0,0,1,0,0,1],"indices":[0,1,2],"origin":[0,0]},"#;
    const NO_PARAM: &[u8] = br#""param":null"#;
    let model = small_model(1, &[part(1, 0, MESH)]);
    let length = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let (json, textures) = model[12..].split_at(length);
    let at = json
        .windows(NO_PARAM.len())
        .position(|window| window == NO_PARAM)
        .unwrap();
    let rest = format!(
        r#"","is_vec2":false,"min":[0,0],"max":[1,1],"defaults":[0,0],"axis_points":[[0,1],[0]],"bindings":[{{"node":1,"param_name":"deform","values":[[[[0,0],[0,0],[0,0]]],[{high}]],"isSet":[[true],[true]],"interpolate_mode":"Linear"}}]}}]"#
    );
    let json = [
        &json[..at],
        br#""param":[{"uuid":9,"name":""#,
        name,
        rest.as_bytes(),
        &json[at + NO_PARAM.len()..],
    ]
    .concat();
    let length = u32::try_from(json.len()).unwrap().to_be_bytes();
    [&model[..8], &length, &json, textures].concat()
}

/// 読み込みの失敗の文と、その間の出来事。
#[track_caller]
fn failed_load(bytes: &[u8]) -> (String, Vec<Event>) {
    let (loaded, events) = recorded(|| load(bytes));
    match loaded {
        Err(Error::Native { op: LOAD, message }) => (message, events),
        other => panic!("{other:?}"),
    }
}

/// 上流のログの口に出る文と、返る失敗の文。
fn events_of_a_failed_load(message: &str) -> [Event; 2] {
    [
        event(
            Level::DEBUG,
            None,
            format!("[nicxlive] nicx_puppet_load_memory: {message}"),
        ),
        event(Level::WARN, Some(LOAD), message),
    ]
}

#[test]
fn log_and_failure_of_a_load_arrive() {
    let _lock = runtime_lock();
    let (message, events) = failed_load(&[0xA5; 64]);
    assert!(!message.is_empty());
    assert_eq!(events, events_of_a_failed_load(&message));

    let (loaded, events) = recorded(|| load(&small_model(0, &[])));
    loaded.unwrap();
    let text = "[physics-check] drivers=0 enabled=1";
    assert_eq!(events, [event(Level::DEBUG, None, text)]);
}

#[test]
fn text_that_is_not_utf8_arrives_with_replacement_characters() {
    let _lock = runtime_lock();
    let (message, events) = failed_load(&model_with_param(b"a\xff\x83b", "[[1]]"));
    assert!(
        message.contains("Parameter 'a\u{fffd}\u{fffd}b'"),
        "{message}"
    );
    assert_eq!(events, events_of_a_failed_load(&message));
}

#[test]
fn text_of_an_exception_arrives() {
    let _lock = runtime_lock();
    let mut renderer = renderer();
    let two_of_three_vertices = "[[1,1],[1,1]]";
    let mut puppet = renderer
        .load_bytes(&model_with_param(b"Move", two_of_three_vertices))
        .unwrap();
    puppet.set_by_name("Move", ParamValue::Scalar(0.5)).unwrap();
    renderer.begin_frame(4, 4).unwrap();
    let (ticked, events) = recorded(|| renderer.tick(0.0));
    let Err(Error::Exception { op, message }) = ticked else {
        panic!("{ticked:?}");
    };
    assert_eq!(op, "nicx_puppet_tick");
    assert!(message.contains("different vertex counts"), "{message}");
    assert_eq!(events, [event(Level::ERROR, Some(op), message)]);
}

#[test]
fn load_gives_the_same_result_without_a_subscriber() {
    let _lock = runtime_lock();
    let name_not_utf8 = |high| model_with_param(b"a\xffb", high);
    for (bytes, loads) in [
        (vec![0xA5; 64], false),
        (name_not_utf8("[[1]]"), false),
        (name_not_utf8("[[1,1],[1,1],[1,1]]"), true),
    ] {
        let alone = load(&bytes);
        assert_eq!(alone.is_ok(), loads, "{alone:?}");
        let (watched, events) = recorded(|| load(&bytes));
        assert!(!events.is_empty());
        assert_eq!(format!("{alone:?}"), format!("{watched:?}"));
    }
}

#[test]
fn log_is_connected_only_while_a_renderer_lives() {
    let _lock = runtime_lock();
    let model = small_model(0, &[]);
    for _ in 0..2 {
        let (_, events) = recorded(|| load(&model).unwrap());
        assert_eq!(events.len(), 1);
        let (_, events) = recorded(|| raw_outcome(Source::Memory(&model), [4, 4], 0.0));
        assert_eq!(events, []);
    }
}

#[test]
fn refused_frame_arrives_once() {
    const BROKEN: &str = r#""mesh":{"verts":[0,0,1,0,0,1],"uvs":[0,0,1,0,0,1],"indices":[0,1,60000],"origin":[0,0]},"#;
    let _lock = runtime_lock();
    let mut renderer = renderer();
    renderer
        .load_bytes(&small_model(1, &[part(1, 0, BROKEN)]))
        .unwrap();
    renderer.begin_frame(4, 4).unwrap();
    renderer.tick(0.0).unwrap();
    let (result, events) = recorded(|| renderer.with_commands(|_, _| ()));
    let Err(Error::Native { op, message }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(op, "reading the frame");
    assert_eq!(events, [event(Level::WARN, Some(op), message)]);
}

/// 命令の窓の途中で実行時を作り直すと、shim はハンドルを忘れ、その後の Flush と破棄を断る。
#[test]
fn failures_of_the_clean_up_arrive() {
    let _lock = runtime_lock();
    let mut renderer = renderer();
    renderer.begin_frame(4, 4).unwrap();
    renderer.tick(0.0).unwrap();
    let ((), events) = recorded(|| {
        let window = catch_unwind(AssertUnwindSafe(|| {
            renderer.with_commands(|_, _| {
                // SAFETY: the lock keeps the other threads out of nicxlive, and the frame is not read any more.
                unsafe {
                    assert_eq!(nicx_runtime_term(), NICX_OK);
                    assert_eq!(nicx_runtime_init(), NICX_OK);
                }
                panic_any("window")
            })
        }));
        assert_eq!(window.unwrap_err().downcast_ref(), Some(&"window"));
        renderer.close().unwrap();
    });
    let failed = |op| event(Level::ERROR, Some(op), format!("invalid argument: {op}"));
    assert_eq!(
        events,
        [failed("nicx_frame_flush"), failed("nicx_renderer_destroy")]
    );
}

/// 作成を `creations` 回だけ受け、解放のたびに panic するホスト。
struct PanicsInRelease {
    creations: usize,
}

impl TextureHost for PanicsInRelease {
    fn create(&mut self, _: &TextureDesc) -> std::result::Result<TextureHandle, HostError> {
        self.creations = self.creations.checked_sub(1).ok_or("no memory")?;
        Ok(TextureHandle::new(NonZeroUsize::MIN))
    }

    fn update(
        &mut self,
        _: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> std::result::Result<(), HostError> {
        Ok(())
    }

    fn release(&mut self, _: TextureHandle) {
        panic_any("release");
    }
}

#[test]
fn panic_of_the_host_while_a_renderer_is_dropped_arrives() {
    let _lock = runtime_lock();
    let mut renderer = Renderer::new(CONFIG, PanicsInRelease { creations: 2 }).unwrap();
    renderer.begin_frame(4, 4).unwrap();
    let ((), events) = recorded(|| drop(renderer));
    let text = "the texture host panicked during a clean-up: release";
    assert_eq!(events, [event(Level::ERROR, None, text)]);
}

#[test]
fn error_of_the_host_before_its_panic_arrives() {
    let _lock = runtime_lock();
    let mut renderer = Renderer::new(CONFIG, PanicsInRelease { creations: 1 }).unwrap();
    let model = small_model(2, &[]);
    let (loaded, events) =
        recorded(|| catch_unwind(AssertUnwindSafe(|| renderer.load_bytes(&model).map(drop))));
    assert_eq!(loaded.unwrap_err().downcast_ref(), Some(&"release"));
    let text = "the texture host failed before it panicked: no memory";
    assert_eq!(events.last(), Some(&event(Level::ERROR, None, text)));
}
