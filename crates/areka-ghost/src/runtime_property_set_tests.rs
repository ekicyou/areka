//! 本物の実行系と sylphya で、`\![set,property]` で書いた値を次の台本と同じ台本で読み返す。
//!
//! 台本の `%property[…]` は、翻訳の前の展開（kanade）か再生の源（dispatcher）のどちらかで
//! 値が決まる。各試験は両方の道で回す: 展開の道は SHIORI が台本をそのまま返して `OnTranslate` を
//! 204 で答え、再生の道は SHIORI が空の台本を返して `OnTranslate` の答えで台本を差し替える。
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use areka_kanade::{KanadeMsg, ShioriBackend};
use areka_sakura::contract::{CueCommand, CueSink, TalkCue};
use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};
use areka_sylphya::{AskerContext, DottedResolution};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;

use crate::dispatcher::DispatcherMsg;
use crate::prop_write_queue::PropWritePort;
use crate::runtime::{GhostBootOptions, GhostRuntime, ShioriWiring, SystemVarWiring, boot};
use crate::test_support::{Requests, fake_options, shutdown_bounded, write_ghost};

thread_local! {
    static PORT_DELAY: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// 起こすスレッドで遅さが決めてあれば、書く口を 1 件ごとにその分だけ遅らせる。
pub(super) fn slowed_port(port: PropWritePort) -> PropWritePort {
    match PORT_DELAY.with(Cell::get) {
        None => port,
        Some(delay) => Box::new(move |name, value| {
            std::thread::sleep(delay);
            port(name, value)
        }),
    }
}

#[derive(Clone, Copy, Debug)]
enum Path {
    Translate,
    Playback,
}

const PATHS: [Path; 2] = [Path::Translate, Path::Playback];

struct ScriptedShiori {
    scripts: HashMap<&'static str, &'static str>,
    path: Path,
    requests: Requests,
}

impl ShioriBackend for ScriptedShiori {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.requests
            .lock()
            .expect("requests mutex poisoned")
            .push((id.to_string(), references.to_vec()));
        let script = |event: &str| self.scripts.get(event).map(|s| s.to_string());
        Ok(match (self.path, id) {
            (Path::Translate, "OnTranslate") => None,
            (Path::Translate, _) => script(id),
            (Path::Playback, "OnTranslate") => references.get(2).and_then(|event| script(event)),
            (Path::Playback, _) => script(id).map(|_| r"\0\e".to_string()),
        })
    }

    fn notify(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        Ok(())
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

#[derive(Clone)]
struct TextRecorder(Arc<Mutex<String>>);

impl CueSink for TextRecorder {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Text(text) = cue.command {
            self.0.lock().expect("text mutex poisoned").push_str(&text);
        }
    }
}

struct Booted {
    runtime: GhostRuntime,
    requests: Requests,
    text: Arc<Mutex<String>>,
    now: i64,
    _temp: TempPath,
}

impl Booted {
    fn start(
        tag: &str,
        path: Path,
        scripts: &[(&'static str, &'static str)],
        port_delay: Option<Duration>,
    ) -> Self {
        let temp = TempPath::new(&format!("ghost-runtime-property-set-{tag}-{path:?}"));
        write_ghost(temp.path());
        let requests: Requests = Arc::default();
        let text = Arc::new(Mutex::new(String::new()));
        let shiori = ScriptedShiori {
            scripts: scripts.iter().copied().collect(),
            path,
            requests: Arc::clone(&requests),
        };
        let options = GhostBootOptions {
            shiori: ShioriWiring::Custom(Box::new(move || {
                Ok(Box::new(shiori) as Box<dyn ShioriBackend>)
            })),
            parallel_sinks: Vec::new(),
            sinks: vec![Box::new(TextRecorder(Arc::clone(&text)))],
            system_vars: SystemVarWiring::FromSylphya,
            ..fake_options(temp.path().to_path_buf())
        };
        PORT_DELAY.with(|cell| cell.set(port_delay));
        let runtime = boot(options);
        PORT_DELAY.with(|cell| cell.set(None));
        Self {
            runtime: runtime.expect("boot"),
            requests,
            text,
            now: 1,
            _temp: temp,
        }
    }

    /// `done` が成り立つまで合成の時刻で Tick を注入する（壁時計は宙吊りを防ぐ上限だけ）。
    fn drive_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "{what} に届かなかった: text={:?} requests={:?}",
                self.text(),
                self.requests.lock().expect("requests mutex poisoned")
            );
            self.runtime
                .dispatcher()
                .send(DispatcherMsg::Tick {
                    now: at_ms(self.now),
                })
                .expect("dispatcher alive");
            self.now += 10;
            std::thread::yield_now();
        }
    }

    fn text(&self) -> String {
        self.text.lock().expect("text mutex poisoned").clone()
    }

    fn references_of(&self, event: &str) -> Option<Vec<String>> {
        self.requests
            .lock()
            .expect("requests mutex poisoned")
            .iter()
            .find(|(id, _)| id == event)
            .map(|(_, references)| references.clone())
    }

    fn wait_for_event(&mut self, event: &str) -> Vec<String> {
        self.drive_until(event, |b| b.references_of(event).is_some());
        self.references_of(event).expect("event seen")
    }

    fn notify(&self, event: &str) {
        let (reply, _outcome) = areka_actor::reply_channel();
        self.runtime
            .kanade()
            .send(KanadeMsg::SstpNotify {
                event: event.to_string(),
                references: Vec::new(),
                strict: None,
                reply,
            })
            .expect("kanade alive");
    }

    fn resolve(&self, name: &str) -> String {
        let asker = AskerContext {
            asker: crate::sylphya_wiring::ghost_asker_id(&self.runtime.mount().shiori.dir),
        };
        match self
            .runtime
            .sylphya_reader()
            .resolve_dotted_str(&asker, name)
        {
            DottedResolution::Value(value) => value,
            DottedResolution::NotFound => String::new(),
        }
    }

    fn finish(self) {
        shutdown_bounded(self.runtime);
    }
}

/// OnBoot が `old` を書き、OnA が同じ名前を 2 回書いて、OnB が読む。OnB・OnX の Reference0 と
/// 再生された文字の並びを確かめる。
fn write_then_read_back(path: Path, port_delay: Option<Duration>) {
    let mut ghost = Booted::start(
        if port_delay.is_some() {
            "slow"
        } else {
            "plain"
        },
        path,
        &[
            (
                "OnBoot",
                r"\0\![set,property,my.flag,old]\![get,property,OnA,my.flag]\e",
            ),
            (
                "OnA",
                r"\0a[%property[my.flag]]\![set,property,my.flag,w]\![set,property,my.flag,v]a[%property[my.flag]]\![get,property,OnB,my.flag]\e",
            ),
            (
                "OnB",
                r"\0b[%property[MY.FLAG]]\![get,property,OnX,my.flag]\e",
            ),
        ],
        port_delay,
    );

    let on_x = ghost.wait_for_event("OnX");
    ghost.drive_until("b[v]", |b| b.text().contains("b["));

    assert_eq!(
        ghost.references_of("OnA").expect("OnA")[0],
        "old",
        "{path:?}: 同じ台本の書きの後の読みは書いた値"
    );
    assert_eq!(
        ghost.references_of("OnB").expect("OnB")[0],
        "v",
        "{path:?}: 同じ台本で 2 回書いた後の読みは後の値"
    );
    assert_eq!(on_x[0], "v", "{path:?}: 次の台本の読みは前の台本で書いた値");
    assert_eq!(
        ghost.text(),
        "a[old]a[old]b[v]",
        "{path:?}: 同じ台本の %property は書く前の値・次の台本は書いた後の値"
    );
    ghost.finish();
}

#[test]
fn a_property_written_by_a_script_is_read_back_by_the_next_script() {
    for path in PATHS {
        write_then_read_back(path, None);
    }
}

#[test]
fn a_slow_write_port_still_lands_before_the_next_read() {
    for path in PATHS {
        write_then_read_back(path, Some(Duration::from_millis(200)));
    }
}

/// 台本 A に読みが無くても、A の後に組まれる台本 B の `%property` は遅い書きが済んでから決まる。
#[test]
fn the_next_script_waits_for_a_slow_write_with_no_read_in_between() {
    for path in PATHS {
        let mut ghost = Booted::start(
            "slow-next",
            path,
            &[
                ("OnBoot", r"\0\![get,property,OnA,my.flag]\e"),
                ("OnA", r"\0\![set,property,my.flag,v]a\e"),
                (
                    "OnB",
                    r"\0b[%property[MY.FLAG]]\![get,property,OnX,my.flag]\e",
                ),
            ],
            Some(Duration::from_millis(200)),
        );
        ghost.drive_until("a", |b| b.text().contains('a'));
        ghost.notify("OnB");
        let on_x = ghost.wait_for_event("OnX");
        ghost.drive_until("b[v]", |b| b.text().contains("b["));

        assert_eq!(on_x[0], "v", "{path:?}");
        assert_eq!(ghost.text(), "ab[v]", "{path:?}");
        ghost.finish();
    }
}

#[test]
fn a_script_cut_before_the_set_writes_nothing() {
    for path in PATHS {
        let mut ghost = Booted::start(
            "cut",
            path,
            &[
                ("OnBoot", r"\0\![get,property,OnA,my.flag]\e"),
                (
                    "OnA",
                    r"\0c[%property[my.flag]]\_w[86400000]\![set,property,my.flag,cut]\e",
                ),
                (
                    "OnB",
                    r"\0b[%property[my.flag]]\![get,property,OnX,my.flag]\e",
                ),
            ],
            None,
        );
        ghost.drive_until("c[]", |b| b.text().contains("c[]"));
        ghost
            .runtime
            .kanade()
            .send(KanadeMsg::UserBreak {
                scope: 0,
                talk_id: None,
            })
            .expect("kanade alive");
        ghost.notify("OnB");
        let on_x = ghost.wait_for_event("OnX");
        ghost.drive_until("b[]", |b| b.text().contains("b["));

        assert_eq!(on_x[0], "", "{path:?}: 打ち切った台本の書きは無い");
        assert_eq!(ghost.text(), "c[]b[]", "{path:?}");
        ghost.finish();
    }
}

#[test]
fn a_sound_runtime_value_is_refused_on_write_and_read_under_the_same_name() {
    const NAME: &str = "currentghost.sound(bgm.wav).pause";
    for path in PATHS {
        let mut ghost = Booted::start(
            "sound",
            path,
            &[
                (
                    "OnBoot",
                    r"\0\![set,property,currentghost.sound(bgm.wav).pause,written]\![get,property,OnB,currentghost.sound(bgm.wav).pause]\e",
                ),
                (
                    "OnB",
                    r"\0s[%property[currentghost.sound(bgm.wav).pause]]\![get,property,OnX,currentghost.sound(bgm.wav).pause]\e",
                ),
            ],
            None,
        );
        let on_x = ghost.wait_for_event("OnX");
        ghost.drive_until("s[", |b| b.text().contains(']'));

        let read = ghost.resolve(NAME);
        assert_ne!(read, "written", "{path:?}: 運行の値は書かれない");
        assert_eq!(
            ghost.references_of("OnB").expect("OnB")[0],
            read,
            "{path:?}"
        );
        assert_eq!(on_x[0], read, "{path:?}");
        assert_eq!(ghost.text(), format!("s[{read}]"), "{path:?}");
        ghost.finish();
    }
}
