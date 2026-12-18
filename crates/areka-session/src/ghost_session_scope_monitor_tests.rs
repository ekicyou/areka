//! 窓が居るモニターの読み手の決定論テスト。

use super::*;

/// 本物の読みは、答えの有無にかかわらず呼んだスレッドの DPI の扱いを呼ぶ前と同じに戻す。
#[test]
fn os_monitor_of_rect_restores_dpi_context() {
    use crate::bindings::{
        AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_UNAWARE, GetThreadDpiAwarenessContext,
        SetThreadDpiAwarenessContext,
    };
    let near = ScreenRect {
        left: 0,
        top: 0,
        right: 100,
        bottom: 100,
    };
    let far = ScreenRect {
        left: 1_000_000,
        top: 1_000_000,
        right: 1_000_100,
        bottom: 1_000_100,
    };
    // SAFETY: 呼んだスレッドの DPI の扱いを変えるだけの Win32 呼び出しで、終わりに元へ戻す。
    let original = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) };
    let mut restored = Vec::new();
    for rect in [near, far] {
        let _ = os_monitor_of_rect(rect);
        // SAFETY: スレッドの DPI の扱いを読んで定数と比べるだけで、ポインターは扱わない。
        restored.push(
            unsafe {
                AreDpiAwarenessContextsEqual(
                    GetThreadDpiAwarenessContext(),
                    DPI_AWARENESS_CONTEXT_UNAWARE,
                )
            }
            .as_bool(),
        );
    }
    // SAFETY: 手前で読んだ元の扱いへ戻すだけ。
    unsafe { SetThreadDpiAwarenessContext(original) };
    assert_eq!(restored, [true, true]);
}

use std::collections::BTreeMap;
use std::sync::{Mutex, RwLock};

use areka_sylphya::{PullSource, parse_dotted};
use log_capture_kit::{LineFormat, capture_lines};

use super::super::ghost_session_scope_rect::{ScopeWindowKeys, ScopeWindowTable, WindowKey};

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 主の画面より左で上にずれたモニター（タスクバーなし）。
const LEFT_MONITOR: MonitorReading = MonitorReading {
    rect: ScreenRect {
        left: -2560,
        top: 195,
        right: 0,
        bottom: 1795,
    },
    work: ScreenRect {
        left: -2560,
        top: 195,
        right: 0,
        bottom: 1795,
    },
    primary: false,
    bpp: Some(32),
};

/// 主の画面（下にタスクバー）。
const PRIMARY_MONITOR: MonitorReading = MonitorReading {
    rect: ScreenRect {
        left: 0,
        top: 0,
        right: 2880,
        bottom: 1800,
    },
    work: ScreenRect {
        left: 0,
        top: 0,
        right: 2880,
        bottom: 1704,
    },
    primary: true,
    bpp: Some(32),
};

const ON_LEFT: ScreenRect = ScreenRect {
    left: -782,
    top: 201,
    right: -51,
    bottom: 1227,
};
const ON_PRIMARY: ScreenRect = ScreenRect {
    left: 1483,
    top: 733,
    right: 1917,
    bottom: 1420,
};

/// 偽の画面の構成: 窓の印 → 矩形と、渡された矩形を記録する「矩形 → モニター」の固定の表。
#[derive(Default)]
struct FakeScreens {
    windows: Mutex<BTreeMap<isize, ScreenRect>>,
    monitors: Mutex<Vec<(ScreenRect, Option<MonitorReading>)>>,
    rect_reads: Mutex<Vec<WindowKey>>,
    passed: Mutex<Vec<ScreenRect>>,
}

impl FakeScreens {
    /// 印 1 は左のモニター・印 2 と 3 は主の画面に居る基本の並び。
    fn base() -> Arc<Self> {
        let fake = Arc::new(Self::default());
        fake.put_window(1, ON_LEFT);
        fake.put_window(2, ON_PRIMARY);
        fake.put_window(3, ON_PRIMARY);
        fake.put_monitor(ON_LEFT, Some(LEFT_MONITOR));
        fake.put_monitor(ON_PRIMARY, Some(PRIMARY_MONITOR));
        fake
    }

    fn put_window(&self, key: isize, r: ScreenRect) {
        self.windows.lock().unwrap().insert(key, r);
    }

    fn put_monitor(&self, window: ScreenRect, reading: Option<MonitorReading>) {
        let mut monitors = self.monitors.lock().unwrap();
        monitors.retain(|(w, _)| *w != window);
        monitors.push((window, reading));
    }

    fn read_rect(self: &Arc<Self>) -> WindowRectFn {
        let fake = self.clone();
        Arc::new(move |key| {
            fake.rect_reads.lock().unwrap().push(key);
            fake.windows.lock().unwrap().get(&key.0).copied()
        })
    }

    fn read_monitor(self: &Arc<Self>) -> MonitorOfRectFn {
        let fake = self.clone();
        Arc::new(move |r| {
            fake.passed.lock().unwrap().push(r);
            let monitors = fake.monitors.lock().unwrap();
            monitors.iter().find(|(w, _)| *w == r).and_then(|(_, m)| *m)
        })
    }

    /// これまでの読みの回数（窓の矩形・モニター）を返して数え直す。
    fn take_counts(&self) -> (usize, usize) {
        let rects = std::mem::take(&mut *self.rect_reads.lock().unwrap()).len();
        let monitors = std::mem::take(&mut *self.passed.lock().unwrap()).len();
        (rects, monitors)
    }
}

fn keys(character: Option<isize>) -> ScopeWindowKeys {
    ScopeWindowKeys {
        character: character.map(WindowKey),
        balloon: Some(WindowKey(99)),
    }
}

/// スコープ 0 は左・1 と 2 は主の画面に窓を持つ表。
fn base_table() -> Arc<RwLock<ScopeWindowTable>> {
    Arc::new(RwLock::new(ScopeWindowTable(BTreeMap::from([
        (0, keys(Some(1))),
        (1, keys(Some(2))),
        (2, keys(Some(3))),
    ]))))
}

const PARTS: [(MonitorPart, &str); 4] = [
    (MonitorPart::Rect, "rect"),
    (MonitorPart::Work, "work"),
    (MonitorPart::Primary, "primary"),
    (MonitorPart::Bpp, "bpp"),
];

fn source(
    part: MonitorPart,
    table: &Arc<RwLock<ScopeWindowTable>>,
    fake: &Arc<FakeScreens>,
) -> ScopeMonitorSource {
    ScopeMonitorSource::new(part, table.clone(), fake.read_rect(), fake.read_monitor())
}

fn read(src: &ScopeMonitorSource, sel: &str, leaf: &str) -> Option<String> {
    src.read(&parse_dotted(&format!("currentghost.scope({sel}).currentmonitor.{leaf}")).unwrap())
}

/// 4 つの部分をスコープ `sel` で読んだ答え（rect・work・primary・bpp の順）。
fn read_all(
    table: &Arc<RwLock<ScopeWindowTable>>,
    fake: &Arc<FakeScreens>,
    sel: &str,
) -> [Option<String>; 4] {
    PARTS.map(|(part, leaf)| read(&source(part, table, fake), sel, leaf))
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn left_monitor_has_negative_numbers_work_equal_to_rect_and_is_not_primary() {
    let fake = FakeScreens::base();
    assert_eq!(
        read_all(&base_table(), &fake, "0"),
        [
            some("-2560,195,0,1795"),
            some("-2560,195,0,1795"),
            some("0"),
            some("32"),
        ]
    );
}

#[test]
fn primary_monitor_work_is_shorter_at_the_bottom_and_primary_is_one() {
    let fake = FakeScreens::base();
    assert_eq!(
        read_all(&base_table(), &fake, "1"),
        [
            some("0,0,2880,1800"),
            some("0,0,2880,1704"),
            some("1"),
            some("32"),
        ]
    );
}

/// どのモニターを選ぶかは OS に任せ、窓の今の矩形が渡って返った値をそのまま答えることだけを見る。
#[test]
fn spanning_and_off_screen_window_rect_is_passed_and_the_returned_value_answered() {
    let fake = FakeScreens::base();
    let table = base_table();
    let spanning = rect(-300, 400, 500, 1100);
    let off_screen = rect(1_000_000, 1_000_000, 1_000_434, 1_000_687);
    for (window, monitor) in [(spanning, PRIMARY_MONITOR), (off_screen, LEFT_MONITOR)] {
        fake.put_window(1, window);
        fake.put_monitor(window, Some(monitor));
        let expected = [
            Some(rect_text(monitor.rect)),
            Some(rect_text(monitor.work)),
            some(if monitor.primary { "1" } else { "0" }),
            some("32"),
        ];
        fake.take_counts();
        assert_eq!(read_all(&table, &fake, "0"), expected);
        assert_eq!(*fake.passed.lock().unwrap(), [window; 4]);
    }
}

#[test]
fn reads_after_move_and_after_relayout_answer_new_values_reading_each_once() {
    let fake = FakeScreens::base();
    let table = base_table();
    let sources = PARTS.map(|(part, leaf)| (source(part, &table, &fake), leaf));
    let answers = || -> Vec<Option<String>> {
        sources
            .iter()
            .map(|(src, leaf)| {
                let answer = read(src, "0", leaf);
                assert_eq!(fake.take_counts(), (1, 1), "{leaf}");
                answer
            })
            .collect()
    };
    assert_eq!(answers()[2], some("0"));

    fake.put_window(1, ON_PRIMARY);
    assert_eq!(
        answers(),
        [
            some("0,0,2880,1800"),
            some("0,0,2880,1704"),
            some("1"),
            some("32"),
        ]
    );

    let relaid = MonitorReading {
        rect: rect(-1920, -1080, 0, 0),
        work: rect(-1920, -1080, 0, -48),
        primary: false,
        bpp: Some(16),
    };
    fake.put_monitor(ON_PRIMARY, Some(relaid));
    assert_eq!(
        answers(),
        [
            some("-1920,-1080,0,0"),
            some("-1920,-1080,0,-48"),
            some("0"),
            some("16"),
        ]
    );
}

#[test]
fn scopes_zero_to_two_answer_in_the_same_shape() {
    let fake = FakeScreens::base();
    let table = base_table();
    for (sel, monitor) in [
        ("0", LEFT_MONITOR),
        ("1", PRIMARY_MONITOR),
        ("2", PRIMARY_MONITOR),
        ("00", LEFT_MONITOR),
    ] {
        assert_eq!(
            read_all(&table, &fake, sel)[0],
            Some(rect_text(monitor.rect)),
            "{sel}"
        );
    }
}

/// 窓を持たないスコープ・読めない書式は値なしで、偽の OS を呼ばない（起動の途中＝印がまだ無いを含む）。
#[test]
fn scope_without_window_or_malformed_selector_has_no_value_and_does_not_ask_the_os() {
    let fake = FakeScreens::base();
    let table = Arc::new(RwLock::new(ScopeWindowTable(BTreeMap::from([
        (0, keys(Some(1))),
        (1, keys(None)),
    ]))));
    let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
        for sel in ["-1", "5", "1", "", "x", "+1", "-"] {
            assert_eq!(
                read_all(&table, &fake, sel),
                [None, None, None, None],
                "{sel}"
            );
        }
    });
    assert_eq!(fake.take_counts(), (0, 0));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(read_all(&table, &fake, "0")[2], some("0"));
}

fn count(lines: &[String], level: &str, event: &str) -> usize {
    lines
        .iter()
        .filter(|l| l.starts_with(&format!("level={level} ")) && l.contains(event))
        .count()
}

#[test]
fn destroyed_window_has_no_value_and_logs_debug_only() {
    let fake = FakeScreens::base();
    let table = base_table();
    fake.windows.lock().unwrap().remove(&1);
    let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
        assert_eq!(read_all(&table, &fake, "0"), [None, None, None, None]);
    });
    assert_eq!(fake.take_counts(), (4, 0));
    assert_eq!(
        count(&lines, "DEBUG", "scope_monitor_window_gone"),
        4,
        "{lines:?}"
    );
    assert_eq!(lines.len(), 4, "{lines:?}");

    table.write().unwrap().0.remove(&0);
    assert_eq!(read_all(&table, &fake, "0"), [None, None, None, None]);
    assert_eq!(fake.take_counts(), (0, 0));
}

#[test]
fn unreadable_monitor_warns_once_per_source_then_debug() {
    let fake = FakeScreens::base();
    let table = base_table();
    fake.put_monitor(ON_LEFT, None);
    for (part, leaf) in PARTS {
        let src = source(part, &table, &fake);
        let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
            for _ in 0..3 {
                assert_eq!(read(&src, "0", leaf), None);
            }
        });
        assert_eq!(
            count(&lines, "WARN", "scope_monitor_unreadable"),
            1,
            "{lines:?}"
        );
        assert_eq!(
            count(&lines, "DEBUG", "scope_monitor_unreadable"),
            2,
            "{lines:?}"
        );
        assert_eq!(lines.len(), 3, "{lines:?}");

        let rebuilt = source(part, &table, &fake);
        let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
            assert_eq!(read(&rebuilt, "0", leaf), None);
        });
        assert_eq!(
            count(&lines, "WARN", "scope_monitor_unreadable"),
            1,
            "{lines:?}"
        );
    }
}

#[test]
fn unreadable_bpp_warns_once_per_source_and_other_parts_answer_silently() {
    let fake = FakeScreens::base();
    let table = base_table();
    fake.put_monitor(
        ON_LEFT,
        Some(MonitorReading {
            bpp: None,
            ..LEFT_MONITOR
        }),
    );
    let bpp = source(MonitorPart::Bpp, &table, &fake);
    let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
        for _ in 0..3 {
            assert_eq!(read(&bpp, "0", "bpp"), None);
        }
        let others: Vec<_> = PARTS[..3]
            .iter()
            .map(|&(part, leaf)| read(&source(part, &table, &fake), "0", leaf))
            .collect();
        assert_eq!(
            others,
            [
                some("-2560,195,0,1795"),
                some("-2560,195,0,1795"),
                some("0")
            ]
        );
    });
    assert_eq!(
        count(&lines, "WARN", "scope_monitor_bpp_unreadable"),
        1,
        "{lines:?}"
    );
    assert_eq!(
        count(&lines, "DEBUG", "scope_monitor_bpp_unreadable"),
        2,
        "{lines:?}"
    );
    assert_eq!(lines.len(), 3, "{lines:?}");

    let rebuilt = source(MonitorPart::Bpp, &table, &fake);
    let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
        assert_eq!(read(&rebuilt, "0", "bpp"), None);
    });
    assert_eq!(
        count(&lines, "WARN", "scope_monitor_bpp_unreadable"),
        1,
        "{lines:?}"
    );
}

// ---- 結線（scope.rect の登録から読みの道へ）----

mod wiring {
    use super::super::super::ghost_session_scope_rect::test_support::placement;
    use super::super::super::ghost_session_scope_rect::{
        ScopeRectReadSeam, sync_scope_window_table, wire_reader,
    };
    use super::*;
    use areka_placement::seat::GhostSeatId;
    use areka_placement::source::GhostTitles;
    use areka_placement::test_support::{fake_handle, spawn_first_seat_windows};
    use areka_sylphya::keytable::SetClass;
    use areka_sylphya::store::MemBackend;
    use areka_sylphya::{
        AskerContext, AskerId, DottedResolution, ScopeRoots, SylphyaInit, SylphyaParts,
        classify_set, spawn_sylphya,
    };
    use bevy_ecs::schedule::{Schedule, SingleThreadedExecutor};
    use wintf::ecs::{Point, WindowPos};

    const NAMES: [&str; 4] = [
        "currentghost.scope(0).currentmonitor.rect",
        "currentghost.scope(0).currentmonitor.work",
        "currentghost.scope(0).currentmonitor.primary",
        "currentghost.scope(0).currentmonitor.bpp",
    ];

    /// スコープ 0 のキャラクターの窓に印 1 を付け、2 つの差し替え口に偽の画面の構成を入れて結線した World。
    fn wired(fake: &Arc<FakeScreens>) -> (World, Entity, SylphyaParts) {
        let mut world = World::new();
        let gw = spawn_first_seat_windows(
            &mut world,
            &[placement()],
            &GhostTitles::from_scope_titles([(0, "s".to_string())]),
        );
        let ch = gw.char_window(0).unwrap();
        world.entity_mut(ch).insert(fake_handle(1));
        world.insert_resource(ScopeRectReadSeam(fake.read_rect()));
        world.insert_resource(ScopeMonitorReadSeam(fake.read_monitor()));
        let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
        wire_reader(&mut world, GhostSeatId::FIRST, &parts.reader);
        (world, ch, parts)
    }

    fn resolve(reader: &SylphyaReader, name: &str) -> DottedResolution {
        let asker = AskerContext {
            asker: AskerId::new("test"),
        };
        reader.resolve_dotted_str(&asker, name)
    }

    fn numbers(value: DottedResolution) -> [i32; 4] {
        let DottedResolution::Value(text) = value else {
            panic!("値が無い: {value:?}");
        };
        let n: Vec<i32> = text.split(',').map(|s| s.parse().unwrap()).collect();
        n.try_into().unwrap()
    }

    /// 窓の矩形とモニターの矩形を読み、モニターに対するはみ出しの量（左・上・右・下、内側なら 0）を返す。
    fn overhang(reader: &SylphyaReader) -> [i32; 4] {
        let [wl, wt, wr, wb] = numbers(resolve(reader, "currentghost.scope(0).rect"));
        let [ml, mt, mr, mb] = numbers(resolve(reader, NAMES[0]));
        [
            (ml - wl).max(0),
            (mt - wt).max(0),
            (wr - mr).max(0),
            (wb - mb).max(0),
        ]
    }

    /// 窓の矩形とモニターの値は同じ座標の系で比べられる（内側の窓ははみ出し 0・またがる窓は偽の値どおりはみ出す）。
    #[test]
    fn window_rect_and_its_monitor_rect_share_one_coordinate_system() {
        let fake = FakeScreens::base();
        let (_world, _, parts) = wired(&fake);
        let r = &parts.reader;
        assert_eq!(
            NAMES.map(|n| resolve(r, n)),
            ["-2560,195,0,1795", "-2560,195,0,1795", "0", "32"]
                .map(|s| DottedResolution::Value(s.into()))
        );
        assert_eq!(overhang(r), [0, 0, 0, 0]);

        let spanning = rect(-300, 201, 131, 888);
        fake.put_window(1, spanning);
        fake.put_monitor(spanning, Some(LEFT_MONITOR));
        assert_eq!(overhang(r), [0, 0, 131, 0]);
    }

    fn frame() -> Schedule {
        let mut schedule = Schedule::default();
        schedule.set_executor(SingleThreadedExecutor::new());
        schedule.add_systems(sync_scope_window_table);
        schedule
    }

    /// 窓を 40 フレーム動かしても表は組み直さず、モニターは読んだ回数だけ聞き、読みは WARN 以上を出さない。
    #[test]
    fn moving_the_window_reads_the_monitor_only_when_read_and_never_warns() {
        let fake = FakeScreens::base();
        let (mut world, ch, parts) = wired(&fake);
        let mut schedule = frame();
        schedule.run(&mut world);
        fake.take_counts();

        let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
            for n in 0..40 {
                world.get_mut::<WindowPos>(ch).unwrap().position = Some(Point { x: n, y: n });
                let moved = rect(1483 + n, 733 + n, 1917 + n, 1420 + n);
                fake.put_window(1, moved);
                fake.put_monitor(moved, Some(PRIMARY_MONITOR));
                schedule.run(&mut world);
                if n % 4 == 0 {
                    assert_eq!(
                        resolve(&parts.reader, NAMES[0]),
                        DottedResolution::Value("0,0,2880,1800".into())
                    );
                }
            }
        });
        assert_eq!(fake.take_counts(), (10, 10));
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains("scope_rect_table_updated"))
                .count(),
            0,
            "{lines:?}"
        );
        assert!(
            !lines
                .iter()
                .any(|l| l.starts_with("level=WARN") || l.starts_with("level=ERROR")),
            "{lines:?}"
        );

        // 捕捉が効いていることの確かめ: モニターを読めなければ WARN が 1 件出る。
        let ((), lines) = capture_lines(LineFormat::LevelTargetFields, || {
            fake.put_monitor(rect(1522, 772, 1956, 1459), None);
            assert_eq!(resolve(&parts.reader, NAMES[0]), DottedResolution::NotFound);
        });
        assert_eq!(
            count(&lines, "WARN", "scope_monitor_unreadable"),
            1,
            "{lines:?}"
        );
    }

    /// 4 つの名前への書き込みは `scope(0).rect` と同じ断りで、値は変わらない。
    #[test]
    fn writes_are_refused_like_scope_rect_and_leave_values_unchanged() {
        let fake = FakeScreens::base();
        let (_world, _, parts) = wired(&fake);
        let rect_name = "currentghost.scope(0).rect";
        let before = NAMES.map(|n| resolve(&parts.reader, n));
        let rect_before = resolve(&parts.reader, rect_name);
        assert!(
            before
                .iter()
                .all(|v| matches!(v, DottedResolution::Value(_))),
            "{before:?}"
        );
        for name in NAMES.iter().chain([&rect_name]) {
            assert_eq!(classify_set(name), SetClass::NotSettable, "{name}");
            parts
                .publisher
                .set(AskerId::new("test"), name.to_string(), "1".to_owned());
        }
        parts.publisher.barrier().expect("番人が居る");
        assert_eq!(NAMES.map(|n| resolve(&parts.reader, n)), before);
        assert_eq!(resolve(&parts.reader, rect_name), rect_before);
    }
}

/// 実の窓 1 枚が居るモニターを DPI 非対応のスレッドから読んでも、OS が窓について答えるモニターと同じ値を答え、
/// 仮想画面から遠い矩形にも最も近いモニターで答える。2 枚以上なら境目にまたがる矩形は重なりの大きいほうを答える。
#[test]
#[ignore = "real window"]
fn os_monitor_of_rect_real_window_matches_monitor_of_window() {
    use super::super::ghost_session_scope_rect::os_window_rect;
    use crate::bindings::{
        AreDpiAwarenessContextsEqual, CreateWindowExW, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        DPI_AWARENESS_CONTEXT_UNAWARE, DestroyWindow, EnumDisplayMonitors, GetModuleHandleW,
        GetMonitorInfoW, GetThreadDpiAwarenessContext, HDC, HMONITOR, LPARAM, LPRECT,
        MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOF_PRIMARY, MonitorFromWindow, RECT,
        SWP_NOACTIVATE, SWP_NOZORDER, SetThreadDpiAwarenessContext, SetWindowPos, WS_POPUP,
    };
    use std::ptr::{null, null_mut};
    use windows_core::{PCWSTR, w};

    unsafe extern "system" fn collect(
        _: HMONITOR,
        _: HDC,
        r: LPRECT,
        data: LPARAM,
    ) -> windows_core::BOOL {
        // SAFETY: `data` は下の呼び出しが渡した `Vec` への可変の参照で、`EnumDisplayMonitors` の間だけ生きる。
        // `r` は OS が呼び返しの間だけ有効にしたモニターの矩形。
        let (found, r) = unsafe { (&mut *(data as *mut Vec<ScreenRect>), *r) };
        found.push(rect(r.left, r.top, r.right, r.bottom));
        true.into()
    }
    let screen = |r: RECT| rect(r.left, r.top, r.right, r.bottom);

    let placed = rect(201, 151, 321, 187);
    let far = rect(1_000_000, 1_000_000, 1_000_100, 1_000_100);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut monitors: Vec<ScreenRect> = Vec::new();
    // SAFETY: Win32 境界。テストのスレッドで自分の窓を作り、置き、読み、壊す。`info`・`monitors` は局所変数で
    // 呼ぶ間生きており、`info.cbSize` は `MONITORINFO` の大きさ。スレッドの DPI の扱いは終わりに元へ戻す。
    let (window, answer, still_unaware, far_answer, info_read) = unsafe {
        let original = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinstance = GetModuleHandleW(PCWSTR::null());
        assert!(!hinstance.is_null(), "GetModuleHandleW");
        let hwnd = CreateWindowExW(
            0,
            w!("Static"),
            w!("scope-monitor-real-window"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        assert!(!hwnd.is_null(), "CreateWindowExW");
        SetWindowPos(
            hwnd,
            null_mut(),
            placed.left,
            placed.top,
            placed.right - placed.left,
            placed.bottom - placed.top,
            (SWP_NOZORDER | SWP_NOACTIVATE) as u32,
        )
        .ok()
        .expect("SetWindowPos");
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST as u32);
        let info_read = !monitor.is_null() && GetMonitorInfoW(monitor, &mut info).as_bool();
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut monitors as *mut Vec<ScreenRect> as LPARAM,
        )
        .ok()
        .expect("EnumDisplayMonitors");

        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        let window = os_window_rect(WindowKey(hwnd as isize));
        let answer = window.and_then(os_monitor_of_rect);
        let still_unaware = AreDpiAwarenessContextsEqual(
            GetThreadDpiAwarenessContext(),
            DPI_AWARENESS_CONTEXT_UNAWARE,
        )
        .as_bool();
        let far_answer = os_monitor_of_rect(far);

        let _ = DestroyWindow(hwnd);
        SetThreadDpiAwarenessContext(original);
        (window, answer, still_unaware, far_answer, info_read)
    };

    assert!(info_read, "MonitorFromWindow + GetMonitorInfoW");
    let window = window.expect("窓の矩形を読めた");
    let answer = answer.expect("窓が居るモニターを読めた");
    assert_eq!(answer.rect, screen(info.rcMonitor));
    assert_eq!(answer.work, screen(info.rcWork));
    assert_eq!(
        answer.primary,
        info.dwFlags & MONITORINFOF_PRIMARY as u32 != 0
    );
    assert!(
        window.left < answer.rect.right
            && answer.rect.left < window.right
            && window.top < answer.rect.bottom
            && answer.rect.top < window.bottom,
        "窓 {window:?} がモニター {:?} と重ならない",
        answer.rect
    );
    assert!(
        matches!(answer.bpp, Some(8 | 16 | 24 | 32)),
        "bpp = {:?}",
        answer.bpp
    );
    assert!(still_unaware, "読み取りがスレッドの扱いを戻さなかった");
    let far_answer = far_answer.expect("遠い矩形にも最も近いモニターで答える");
    assert!(monitors.contains(&far_answer.rect), "{far_answer:?}");

    if monitors.len() < 2 {
        eprintln!("モニターが 1 枚なので、境目にまたがる矩形の確かめを飛ばした");
        return;
    }
    // 隣り合う 2 枚（a の右か下の辺に b が接する）の境目に、片方へ 300 画素・もう片方へ 100 画素載る矩形。
    let mut checked = 0;
    for a in &monitors {
        for b in &monitors {
            let (top, bottom) = (a.top.max(b.top), a.bottom.min(b.bottom));
            let (left, right) = (a.left.max(b.left), a.right.min(b.right));
            let straddles = if a.right == b.left && top < bottom {
                let (t, b2) = (top, (top + 100).min(bottom));
                [
                    (rect(a.right - 300, t, a.right + 100, b2), *a),
                    (rect(a.right - 100, t, a.right + 300, b2), *b),
                ]
            } else if a.bottom == b.top && left < right {
                let (l, r2) = (left, (left + 100).min(right));
                [
                    (rect(l, a.bottom - 300, r2, a.bottom + 100), *a),
                    (rect(l, a.bottom - 100, r2, a.bottom + 300), *b),
                ]
            } else {
                continue;
            };
            for (straddle, larger) in straddles {
                let got = os_monitor_of_rect(straddle).expect("またがる矩形のモニターを読めた");
                assert_eq!(got.rect, larger, "{straddle:?}");
                checked += 1;
            }
        }
    }
    if checked == 0 {
        eprintln!("隣り合うモニターが無いので、境目にまたがる矩形の確かめを飛ばした");
    }
}
