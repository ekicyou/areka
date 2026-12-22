//! `render.rs` の試験（下地の画素・大きさと位置・2 度で同じ・ファイルの名前と書き出し）。
//!
//! 検体は `offline_dump_test_support::variety_shell`（土台 16×8・負の座標の絵が -2,-2）。期待の絵は
//! 画面と同じ入力（同じ面・同じ着せ替え・`settle_surface` の同じ状態）で hardware の
//! `OffscreenRenderer` が描いた絵を、試験の側で 1 画素ずつ `(-left, -top)` に置いて作る。

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{BindSet, EmoWorld, shell_bounds};
use areka_emo_present::{OffscreenRenderer, ShellTarget, load_shell_target};
use areka_seriko::{AnimationTable, settle_surface, settle_time};
use dola::TimeSpan;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::super::offline_dump_test_support as fixture;
use std::path::{Path, PathBuf};

use super::{
    Canvas, DEFAULT_PREFIX, RenderError, png_path, render_png, render_surface, write_surface,
};

/// 読み込んだ検体のシェル（根は Drop まで残す）。
struct Loaded {
    _root: TempPath,
    target: ShellTarget,
    world: EmoWorld,
    table: AnimationTable,
    canvas: Canvas,
}

fn load(label: &str) -> Loaded {
    load_shell(label, fixture::variety_shell("master"))
}

fn load_shell(label: &str, shell: fixture::ShellSpec<'_>) -> Loaded {
    // SAFETY: テストスレッドごとの COM 初期化。結果は既初期化でも続けてよいので捨てる。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let root = fixture::build_ghost(label, Some(&["name,g_render"]), &[shell]);
    let arm = WicDecoderArm::new().expect("WIC の工場が作れる");
    let (target, _) = capture(|| load_shell_target(&root.path().join("shell/master"), &arm));
    let target = target.expect("検体のシェルは読める");
    let world = target.build_world();
    let table = AnimationTable::from_world(&world);
    let canvas = Canvas::from_bounds(shell_bounds(&world, target.atlas()));
    Loaded {
        _root: root,
        target,
        world,
        table,
        canvas,
    }
}

impl Loaded {
    fn render(&self, binds: &BindSet, id: u32) -> Result<Vec<u8>, RenderError> {
        render_surface(
            &mut renderer(),
            &self.world,
            self.target.atlas(),
            &self.table,
            binds,
            0,
            id,
            &self.canvas,
        )
    }

    fn png(&self, binds: &BindSet, id: u32) -> Vec<u8> {
        render_png(
            &mut renderer(),
            &self.world,
            self.target.atlas(),
            &self.table,
            binds,
            0,
            id,
            &self.canvas,
        )
        .unwrap_or_else(|e| panic!("面 {id} を PNG にできる: {e:?}"))
    }

    /// 面 `id` をスコープ `scope` で `dir` へ頭の文字列 `prefix` で書く。
    fn write(&self, scope: u32, id: u32, dir: &Path, prefix: &str) -> Result<PathBuf, RenderError> {
        write_surface(
            &mut renderer(),
            &self.world,
            self.target.atlas(),
            &self.table,
            &default_binds(),
            scope,
            id,
            &self.canvas,
            dir,
            prefix,
        )
    }

    /// 画面と同じ入力で組んだ絵を、下地の `(-left, -top)` に 1 画素ずつ置いた期待の絵。
    fn expected(&self, binds: &BindSet, id: u32) -> Vec<u8> {
        let pattern = settle_surface(&self.table, 0, binds, id);
        let pic = renderer()
            .render(&self.world, self.target.atlas(), id, binds, &pattern)
            .unwrap_or_else(|e| panic!("面 {id} は組める: {e:?}"));
        let (cw, ch) = (self.canvas.width as usize, self.canvas.height as usize);
        let (ox, oy) = (-self.canvas.left as usize, -self.canvas.top as usize);
        let mut out = vec![0u8; cw * ch * 4];
        for y in 0..pic.height() as usize {
            for x in 0..pic.width() as usize {
                let src = y * pic.stride() as usize + x * 4;
                let dst = ((oy + y) * cw + ox + x) * 4;
                out[dst..dst + 4].copy_from_slice(&pic.bytes()[src..src + 4]);
            }
        }
        out
    }

    /// 下地の座標 `(x, y)` の乗算済み BGRA。
    fn pixel(&self, bgra: &[u8], x: usize, y: usize) -> [u8; 4] {
        let at = (y * self.canvas.width as usize + x) * 4;
        bgra[at..at + 4].try_into().unwrap()
    }
}

fn renderer() -> OffscreenRenderer {
    OffscreenRenderer::hardware().expect("hardware の描き手を作れる")
}

/// 中身の無い面を除く検体の面。
fn drawable() -> impl Iterator<Item = u32> {
    fixture::VARIETY_SURFACES
        .into_iter()
        .filter(|&id| id != fixture::EMPTY)
}

/// 既定の着せ替え（head の hat・acc の a と b）。
fn default_binds() -> BindSet {
    BindSet::from_ids([20, 30, 31])
}

const GRAY: [u8; 4] = [128, 128, 128, 255];
const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

/// 下地の画素は、同じ面・同じ着せ替え・同じ状態で描いた絵を `(-left,-top)` に置いたものと同じ。
#[test]
fn pixels_are_the_screen_composition_placed_at_minus_left_top() {
    let shell = load("offline-render-pixels");
    for binds in [BindSet::default(), default_binds()] {
        for id in drawable() {
            let got = shell.render(&binds, id).expect("描ける");
            assert!(
                got == shell.expected(&binds, id),
                "面 {id}・着せ替え {:?} の画素が画面の合成と違う",
                binds.ids()
            );
        }
    }
}

/// 下地の大きさと位置はシェルで 1 つで、どの面も同じ。土台の原点は下地の (2,2)。
#[test]
fn canvas_size_and_position_are_the_same_for_every_surface() {
    let shell = load("offline-render-canvas");
    assert_eq!(
        shell.canvas,
        Canvas {
            left: -2,
            top: -2,
            width: 18,
            height: 10
        }
    );
    for id in drawable() {
        let got = shell.render(&default_binds(), id).expect("描ける");
        assert_eq!(got.len(), 18 * 10 * 4, "面 {id} の下地の大きさ");
        // 土台の原点は下地の (2,2)。負の座標の絵（-2〜2）の外の (5,5) は土台の灰。
        if id < fixture::PARTS[0] && id != fixture::RUNONCE && id != fixture::BIND {
            assert_eq!(shell.pixel(&got, 5, 5), GRAY, "面 {id} の土台の位置");
        }
    }
    // 合成は負の座標の部分を切るので、下地の左上の余白は透明で、絵の残りが
    // 土台の原点 (2,2) に重なる（画面の絵と同じ）。
    let corner = shell.render(&default_binds(), fixture::NEGATIVE).unwrap();
    assert_eq!(shell.pixel(&corner, 0, 0), [0, 0, 0, 0]);
    assert_ne!(
        shell.pixel(&corner, 2, 2),
        GRAY,
        "負の座標の絵の残りが土台の原点に在る"
    );
    assert_eq!(shell.pixel(&corner, 4, 4), GRAY);
}

/// 絵の無い画素は `(0,0,0,0)`。
#[test]
fn uncovered_pixels_are_transparent_zero() {
    let shell = load("offline-render-transparent");
    let red = shell.render(&default_binds(), fixture::PARTS[0]).unwrap();
    assert_eq!(shell.pixel(&red, 2, 2), RED);
    for (x, y) in [(0, 0), (1, 9), (10, 2), (17, 9)] {
        assert_eq!(shell.pixel(&red, x, y), [0, 0, 0, 0], "({x},{y})");
    }
}

/// PNG は MCP と同じ `png_image::encode_png` から出る。
#[test]
fn png_comes_from_the_function_mcp_uses() {
    let shell = load("offline-render-png");
    for id in drawable() {
        let bgra = shell.render(&default_binds(), id).unwrap();
        let want = crate::png_image::encode_png(&bgra, shell.canvas.width, shell.canvas.height);
        assert_eq!(shell.png(&default_binds(), id), want, "面 {id}");
    }
}

/// runonce の面は 1 周の最後のコマ（102＝青）で出る。
#[test]
fn runonce_shows_its_last_frame() {
    let shell = load("offline-render-runonce");
    assert_eq!(
        settle_time(&shell.table, fixture::RUNONCE, &default_binds()),
        TimeSpan::from_millis(300)
    );
    let got = shell.render(&default_binds(), fixture::RUNONCE).unwrap();
    assert_eq!(shell.pixel(&got, 2, 2), BLUE, "最後のコマの 102");
    assert_eq!(shell.pixel(&got, 10, 2), GRAY, "102 の右は土台");
}

/// 0: 着せ替え 20 の `bind+runonce`。1: `runonce+random,1`。2: 1 回の長さが周期ちょうどの
/// `runonce+periodic,1`。どれも赤→青で、最後のコマは青。
const COMBINED_SURFACES_TXT: &[&str] = &[
    "surface0",
    "{",
    "element0,overlay,base.png,0,0",
    "animation20.interval,bind+runonce",
    "animation20.pattern0,overlay,100,100,0,0",
    "animation20.pattern1,overlay,102,200,0,0",
    "}",
    "surface1",
    "{",
    "element0,overlay,base.png,0,0",
    "animation0.interval,runonce+random,1",
    "animation0.pattern0,overlay,100,500,0,0",
    "animation0.pattern1,overlay,102,1000,0,0",
    "}",
    "surface2",
    "{",
    "element0,overlay,base.png,0,0",
    "animation0.interval,runonce+periodic,1",
    "animation0.pattern0,overlay,100,500,0,0",
    "animation0.pattern1,overlay,102,500,0,0",
    "}",
    "surface100",
    "{",
    "element0,overlay,red.png,0,0",
    "}",
    "surface102",
    "{",
    "element0,overlay,blue.png,0,0",
    "}",
];

/// 先に 1 回再生する組み合わせの面は、その 1 回の最後のコマで出る。着せ替えが要るものは、書き出しの
/// ときに無効なら待たず、土台だけで出る。
#[test]
fn combinations_show_the_last_frame_of_the_first_play() {
    let shell = load_shell(
        "offline-render-combined",
        fixture::ShellSpec {
            surfaces: COMBINED_SURFACES_TXT,
            ..fixture::variety_shell("master")
        },
    );
    let undressed = BindSet::default();
    for (id, binds, wait, color) in [
        (0, &default_binds(), 300, BLUE),
        (0, &undressed, 0, GRAY),
        (1, &undressed, 1500, BLUE),
        (2, &undressed, 1000, BLUE),
    ] {
        assert_eq!(
            settle_time(&shell.table, id, binds),
            TimeSpan::from_millis(wait),
            "面 {id}"
        );
        let got = shell.render(binds, id).expect("描ける");
        assert_eq!(shell.pixel(&got, 2, 2), color, "面 {id} の左");
        assert_eq!(shell.pixel(&got, 10, 2), GRAY, "面 {id} の右は土台");
    }
}

/// always の面は時点 T（runonce が無いので 0）のコマで出る。コマ 0 は待ち 50 の後なので T=0 では
/// 何も出ない（SSP 2.9.23 の測り）。
#[test]
fn always_shows_the_frame_at_t() {
    let shell = load("offline-render-always");
    assert_eq!(
        settle_time(&shell.table, fixture::ALWAYS, &default_binds()),
        TimeSpan::ZERO
    );
    let got = shell.render(&default_binds(), fixture::ALWAYS).unwrap();
    assert_eq!(
        shell.pixel(&got, 10, 2),
        GRAY,
        "T=0 では always のコマはまだ出ない"
    );
}

/// random は抽選されず、土台だけで出る。
#[test]
fn random_never_appears() {
    let shell = load("offline-render-random");
    let got = shell.render(&default_binds(), fixture::RANDOM).unwrap();
    assert_eq!(shell.pixel(&got, 10, 2), GRAY, "random の 8,0 は土台のまま");
}

/// periodic は T まで進む・この面は runonce が無く T=0 なのでまだ出ない。
#[test]
fn periodic_advances_to_t_and_has_not_fired_at_zero() {
    let shell = load("offline-render-periodic");
    assert_eq!(
        settle_time(&shell.table, fixture::PERIODIC, &default_binds()),
        TimeSpan::ZERO
    );
    let got = shell.render(&default_binds(), fixture::PERIODIC).unwrap();
    assert_eq!(
        shell.pixel(&got, 10, 2),
        GRAY,
        "T=0 では periodic のコマはまだ出ない"
    );
}

/// 2 度描くと同じバイト列。
#[test]
fn rendering_twice_gives_the_same_bytes() {
    let shell = load("offline-render-twice");
    for id in drawable() {
        assert_eq!(
            shell.png(&default_binds(), id),
            shell.png(&default_binds(), id),
            "面 {id}"
        );
    }
}

/// 描き手の失敗は描き手の error 1 行に info を足すだけで、`RenderError::Render`。
#[test]
fn render_failure_adds_only_info() {
    let shell = load("offline-render-failure");
    let (got, events) = capture(|| shell.render(&default_binds(), fixture::EMPTY));
    assert!(matches!(got, Err(RenderError::Render)), "{got:?}");
    let errors = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .count();
    assert_eq!(errors, 1, "error は描き手の 1 行だけ: {events:?}");
    assert!(
        crate::session_tests::levels_of(&events, "offline_dump_surface_skipped")
            .contains(&tracing::Level::INFO),
        "飛ばした info: {events:?}"
    );
}

/// 下地からはみ出す絵は error 1 行で `RenderError::CanvasOverflow`。
#[test]
fn overflow_is_an_error() {
    let mut shell = load("offline-render-overflow");
    shell.canvas = Canvas {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };
    let (got, events) = capture(|| shell.render(&default_binds(), fixture::RUNONCE));
    assert!(matches!(got, Err(RenderError::CanvasOverflow)), "{got:?}");
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(
        errors[0].field_str("event"),
        Some("offline_dump_canvas_overflow")
    );
}

/// 書き出しの試験で書く面（赤の部品）。
const WRITTEN: u32 = fixture::PARTS[0];

/// 既定の名前は `surface<番号>.png` で、中身は `render_png` の PNG。
#[test]
fn default_name_is_surface_and_number() {
    let shell = load("offline-write-default");
    let out = TempPath::under_target("offline-write-default-out");
    assert_eq!(DEFAULT_PREFIX, "surface");
    let got = shell
        .write(0, WRITTEN, out.path(), DEFAULT_PREFIX)
        .expect("書ける");
    assert_eq!(got, out.child(&format!("surface{WRITTEN}.png")));
    assert_eq!(got, png_path(out.path(), DEFAULT_PREFIX, WRITTEN));
    assert_eq!(
        std::fs::read(&got).unwrap(),
        shell.png(&default_binds(), WRITTEN)
    );
}

/// 頭の文字列は既定を置き換える（付け足さない）。
#[test]
fn prefix_replaces_the_default() {
    let shell = load("offline-write-prefix");
    let out = TempPath::under_target("offline-write-prefix-out");
    let got = shell.write(0, WRITTEN, out.path(), "x_").expect("書ける");
    assert_eq!(got, out.child(&format!("x_{WRITTEN}.png")));
    assert!(!out.child(&format!("surface{WRITTEN}.png")).exists());
    assert!(!out.child(&format!("x_surface{WRITTEN}.png")).exists());
}

/// 無い出力先は書く前に作る（深い道も）。
#[test]
fn missing_output_dir_is_created() {
    let shell = load("offline-write-mkdir");
    let out = TempPath::under_target("offline-write-mkdir-out");
    let dir = out.path().join("a").join("b");
    let got = shell
        .write(0, WRITTEN, &dir, DEFAULT_PREFIX)
        .expect("書ける");
    assert_eq!(got, dir.join(format!("surface{WRITTEN}.png")));
    assert!(got.is_file());
}

/// 同じ名前のファイルは書いた絵で置き換える。
#[test]
fn same_name_is_replaced() {
    let shell = load("offline-write-replace");
    let out = TempPath::under_target("offline-write-replace-out");
    let path = out.child(&format!("surface{WRITTEN}.png"));
    std::fs::write(&path, b"old and longer than nothing").unwrap();
    shell
        .write(0, WRITTEN, out.path(), DEFAULT_PREFIX)
        .expect("書ける");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        shell.png(&default_binds(), WRITTEN)
    );
}

/// 頭の文字列の `\`・`/` は出力先からの相対の道で、在るフォルダへは書ける。
#[test]
fn prefix_with_separators_writes_into_existing_subfolder() {
    let shell = load("offline-write-subdir");
    let out = TempPath::under_target("offline-write-subdir-out");
    std::fs::create_dir(out.child("sub")).unwrap();
    for prefix in [r"sub\p", "sub/q"] {
        let got = shell.write(0, WRITTEN, out.path(), prefix).expect("書ける");
        assert!(got.is_file(), "{prefix}: {}", got.display());
    }
    assert!(out.child("sub").join(format!("p{WRITTEN}.png")).is_file());
    assert!(out.child("sub").join(format!("q{WRITTEN}.png")).is_file());
}

/// 書けなかったら error 1 行（道筋と OS の誤り）で `RenderError::Write` を返す。
fn assert_write_failed(shell: &Loaded, dir: &Path, prefix: &str) {
    let (got, events) = capture(|| shell.write(0, WRITTEN, dir, prefix));
    assert!(
        matches!(got, Err(RenderError::Write(_))),
        "{prefix}: {got:?}"
    );
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{prefix}: {events:?}");
    assert_eq!(
        errors[0].field_str("event"),
        Some("offline_dump_png_write_failed")
    );
    let names = errors[0].field_names_sorted();
    assert!(
        names.contains(&"path") && names.contains(&"error"),
        "{names:?}"
    );
}

/// 頭の文字列の下の無いフォルダは作らず、書けなかった error。
#[test]
fn prefix_with_missing_subfolder_fails_without_creating_it() {
    let shell = load("offline-write-nosub");
    let out = TempPath::under_target("offline-write-nosub-out");
    assert_write_failed(&shell, out.path(), r"none\p");
    assert!(!out.child("none").exists(), "その下のフォルダは作らない");
}

/// 名前にファイル名として使えない文字が入ると書けなかった error。
#[test]
fn invalid_file_name_fails() {
    let shell = load("offline-write-invalid");
    let out = TempPath::under_target("offline-write-invalid-out");
    assert_write_failed(&shell, out.path(), "a?");
}

/// スコープの番号は名前に入らない。
#[test]
fn scope_is_not_in_the_name() {
    let shell = load("offline-write-scope");
    let out = TempPath::under_target("offline-write-scope-out");
    let got = shell
        .write(1, WRITTEN, out.path(), DEFAULT_PREFIX)
        .expect("書ける");
    assert_eq!(got, out.child(&format!("surface{WRITTEN}.png")));
}

/// element定義の大きさと不透明度が、書き出しの絵に映る。
#[test]
fn scaling_and_alpha_of_the_definition_are_drawn() {
    let image = |name, width, height, rgba| fixture::Solid {
        name,
        width,
        height,
        rgba,
    };
    let shell = load_shell(
        "offline-render-scaling-alpha",
        fixture::ShellSpec {
            folder: "master",
            descript: &[],
            surfaces: &[
                "surface0",
                "{",
                "element0,overlay,ground.png,0,0",
                "element1,overlay,part.png,2,3,--scaling,200%,50%,--alpha,102",
                "}",
            ],
            images: &[
                image("ground.png", 16, 8, [100, 100, 100, 255]),
                image("part.png", 4, 4, [255, 0, 0, 255]),
            ],
        },
    );
    let got = shell.render(&BindSet::default(), 0).expect("描ける");
    assert_eq!((shell.canvas.width, shell.canvas.height), (16, 8));
    // 部品は (2, 3) から 8×2。色は 100 × 0.6 = 60 と 255 × 0.4 + 60 = 162。
    for (x, y) in (0..8).flat_map(|y| (0..16).map(move |x| (x, y))) {
        let on_part = (2..10).contains(&x) && (3..5).contains(&y);
        let want = if on_part {
            [60, 60, 162, 255]
        } else {
            [100, 100, 100, 255]
        };
        let px = shell.pixel(&got, x, y);
        assert!(
            px.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1),
            "({x}, {y}): 描いた {px:?}・期待 {want:?}"
        );
    }
}
