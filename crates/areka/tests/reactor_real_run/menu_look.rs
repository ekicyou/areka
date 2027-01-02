//! 本物のメニューの見た目（図形のアイコン・ゴーストの一覧の絵・チェックの印・読み上げの名前と状態）を実機で確かめる走り。
//!
//! 根は `target\reactor-menu\look-root` に毎回作り直す。検体 emo2（動くゴースト・PNG の `icon` を足す）に、
//! descript だけのゴースト 4 体（`.ico`・PNG・壊れたファイル・`icon` なし）を足す。絵は 1 色で塗り、写しの色で見分ける。
//!
//! メニューを 3 回開く。行の場所・名前・状態は UI オートメーションで読み、見え方は写しの画素で判定する。
//! 1. 絵は開いた後に届く（控えからは 0）。
//! 2. `.ico` の中身だけを別の色に替え、更新時刻と大きさは元のままにして開く。前の色が出れば、読み直していない。
//!    この回に「交代モード」を押す。押す行はこれだけで、名前を確かめてから押す。
//! 3. `.ico` の更新時刻を変えて開く。新しい色に替われば、2. の判定が読み直しを見分けられる証になる。
//!    交代モードの行の ✓ と「オン」、ほかの行の項目名の左端が動かないことも見る。
//!
//! 交代モードの入り切りは、走りごとの置き場にだけ残る。外れた点は最後にまとめて落とす。記録と写しは
//! `target\reactor-menu\look*`。

use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use real_run_kit::{Launch, RealRun};
use sample_ghost_kit::SampleRoot;
use windows_core::Interface;

use super::field_u64;
use crate::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CUIAutomation, CoCreateInstance, CoInitializeEx,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GA_ROOT, GetAncestor, IUIAutomation,
    IUIAutomationElement, IUIAutomationTreeWalker, POINT, SetProcessDpiAwarenessContext,
    UIA_MenuItemControlTypeId, VK_ESCAPE, WindowFromPoint,
};
use crate::common::{copy_dir, lines_with, mouse, wait_new};
use crate::desktop::{
    Child, DESK, Records, Win, click, gate_closed, park_cursor, tap, trial_point, wait_line,
};
use crate::probe::dpi_of;
use crate::tray::{descript_name, ico_bytes, quoted, with_icon};

const LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,areka::menu=debug";
const OUT_DIR: &str = "reactor-menu";
const SAFETY_EXIT: Duration = Duration::from_secs(240);
const DEADLINE: Duration = Duration::from_secs(120);
/// 開いたメニューの動きと、後から届く絵が落ち着くまで。
const SETTLE: Duration = Duration::from_millis(1_200);
const HOVER_GAP: Duration = Duration::from_millis(700);
const LIST_SECS: u64 = 4;
const ANSWER_SECS: u64 = 5;

const SHOWN: &str = "event=\"menu_shown\"";
const OPENED: &str = "event=\"reactor_part_opened\"";
const DISMISSED: &str = "event=\"menu_dismissed\"";
const SELECTED: &str = "event=\"menu_selected\"";
const SWAP_ENTERED: &str = "event=\"ghost_swap_entered\"";
const BEGUN: &str = "event=\"menu_pictures_begun\"";
const UNUSABLE: &str = "event=\"menu_picture_unusable\"";
/// 走りの全体で 1 件も出てはならない記録。
const NEVER: [&str; 6] = [
    "event=\"menu_icon_failed\"",
    "event=\"menu_item_status_failed\"",
    "event=\"menu_picture_reader_failed\"",
    "event=\"menu_picture_dpi_unknown\"",
    "event=\"menu_display_failed\"",
    "event=\"menu_fallback\"",
];

const GHOSTS: &str = "ゴースト";
const CALL: &str = "他のゴーストを呼ぶ";
const SWAP: &str = "交代モード";
const SWAP_FRAME: &str = "frame=GhostSwap";
const ON: &str = "オン";
const FIRST_LEVEL: [&str; 15] = [
    GHOSTS,
    CALL,
    SWAP,
    "シェル",
    "バルーン",
    "位置を戻す",
    "ネットワーク更新",
    "インストール…",
    "置き場",
    "通知を受け取る",
    "スタートメニューに登録",
    "設定…",
    "情報",
    "終了",
    "すべて終了",
];
/// 開いて図形を見るまとめの見出しと、その子。「置き場」は子が全部選べないので開かない。
const GROUPS: [(&str, [&str; 2]); 2] = [
    ("位置を戻す", ["シェル位置初期化", "バルーン位置初期化"]),
    ("情報", ["説明書", "バージョン情報"]),
];

const RUNNING_COLOR: [u8; 3] = [200, 0, 200];
const PNG_COLOR: [u8; 3] = [0, 150, 0];
const ICO_COLOR: [u8; 3] = [220, 0, 0];
const ICO_COLOR_AFTER: [u8; 3] = [0, 0, 220];
const PICTURE_SIDE: u32 = 32;
const BROKEN: &str = "Look Broken";
const ICO_GHOST: &str = "Look Ico";
const ICO_FOLDER: &str = "look_ico";
/// 描く側の `DISABLED_PICTURE_OPACITY` と同じ濃さ。
const FADED: f64 = 0.36;
/// 絵の行（動く 1 体と検体 3 体が 2 つの一覧に出る）・控えから入れた数（使える 3 枚の 2 行ずつ）・頼んだ数。
const BEGUN_PER_OPENING: [(u64, u64, u64); 3] = [(8, 0, 4), (8, 6, 4), (8, 6, 4)];

/// 行の左端から測った、余白・絵の一辺・絵と項目名の間・チェックの印が空ける幅（拡大率 100% の画素）。
const PAD: f64 = 11.0;
const SIDE: f64 = 16.0;
const GAP: f64 = 12.0;
const CHECK_SHIFT: f64 = 28.0;
/// 地の色との差がこれを超える画素を、描かれた画素と見る（薄い行の文字と図形も超え、地のむらは超えない）。
const INK: u8 = 40;
const COLOR_TOLERANCE: f64 = 30.0;

/// メニューの 1 行（UI オートメーションの値。矩形は画面の座標）。
#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    status: String,
    enabled: bool,
    rect: [i32; 4],
}

/// メニューの窓の写し。
struct Shot {
    img: image::RgbImage,
    origin: (i32, i32),
    scale: f64,
}

impl Shot {
    /// 行の左端と上下の中央から測った範囲の画素（拡大率 100% の画素で `x` は左端から、`y` は中央から）。
    fn part(&self, row: &Row, x: [f64; 2], y: [f64; 2]) -> impl Iterator<Item = (i32, [u8; 3])> {
        let left = f64::from(row.rect[0] - self.origin.0);
        let middle = f64::from(row.rect[1] + row.rect[3]) / 2.0 - f64::from(self.origin.1);
        let span = |from: f64, [a, b]: [f64; 2]| {
            (from + a * self.scale).round() as i32..(from + b * self.scale).round() as i32
        };
        let xs = span(left, x);
        span(middle, y)
            .flat_map(move |y| xs.clone().map(move |x| (x, y)))
            .filter_map(move |(x, y)| {
                let pixel = self
                    .img
                    .get_pixel_checked(u32::try_from(x).ok()?, u32::try_from(y).ok()?)?;
                Some((x + self.origin.0, pixel.0))
            })
    }

    fn width(&self, row: &Row) -> f64 {
        f64::from(row.rect[2] - row.rect[0]) / self.scale
    }

    /// 行の地の色。
    fn ground(&self, row: &Row) -> [u8; 3] {
        median(self.part(row, [PAD, self.width(row) - PAD], [-9.0, 9.0]))
    }

    /// `x` の範囲で、地の色と違う画素の数。
    fn ink(&self, row: &Row, x: [f64; 2]) -> usize {
        let ground = self.ground(row);
        self.part(row, x, [-9.0, 9.0])
            .filter(|(_, p)| differs(*p, ground))
            .count()
    }

    /// `from` より右で最初に描かれた画素の、行の左端からの距離（物理の画素）。
    fn label_left(&self, row: &Row, from: f64) -> Option<i32> {
        let ground = self.ground(row);
        self.part(row, [from, self.width(row) - PAD], [-9.0, 9.0])
            .filter(|(_, p)| differs(*p, ground))
            .map(|(x, _)| x - row.rect[0])
            .min()
    }

    /// 絵の場所の図形が ✓ か。✓ の線の上の点に画素が在り、線から離れた点に無い。
    fn shows_check(&self, row: &Row) -> bool {
        let ground = self.ground(row);
        let near = |(x, y): (f64, f64)| {
            let pixel = 1.5 / self.scale;
            let (x, y) = (PAD + x, y - SIDE / 2.0);
            self.part(row, [x - pixel, x + pixel], [y - pixel, y + pixel])
                .any(|(_, p)| differs(p, ground))
        };
        [(4.3, 10.35), (6.3, 12.1), (10.0, 8.14), (12.7, 5.1)]
            .into_iter()
            .all(near)
            && ![(4.0, 4.0), (8.0, 4.0), (12.0, 12.0)].into_iter().any(near)
    }
}

fn median(pixels: impl Iterator<Item = (i32, [u8; 3])>) -> [u8; 3] {
    let pixels: Vec<[u8; 3]> = pixels.map(|(_, p)| p).collect();
    [0, 1, 2].map(|c| {
        let mut values: Vec<u8> = pixels.iter().map(|p| p[c]).collect();
        values.sort_unstable();
        values.get(values.len() / 2).copied().unwrap_or(0)
    })
}

fn differs(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > INK)
}

/// 項目名の手前の空きに画素が無く、項目名が在るか。`pad` は絵の左の空き。
fn label_faults(shot: &Shot, row: &Row, pad: f64) -> Vec<String> {
    let gap = [pad + SIDE + 1.0, pad + SIDE + GAP - 1.0];
    let mut faults = Vec::new();
    if shot.ink(row, gap) > 0 {
        faults.push(format!("{}: 絵と項目名の間に画素が在る", row.name));
    }
    if shot.label_left(row, gap[1]).is_none() {
        faults.push(format!("{}: 項目名が見えない", row.name));
    }
    faults
}

/// 項目名と、その左端（行の左端からの物理の画素）。
type LabelLeft = (String, Option<i32>);

/// 2 回の写しで、左端が動いたか見えない項目名（文字の縁のにじみの 1 画素は許す）。
fn moved_labels(before: &[LabelLeft], after: &[LabelLeft]) -> Vec<String> {
    if before.len() != after.len() {
        return vec![format!(
            "行の数が {} から {} に変わった",
            before.len(),
            after.len()
        )];
    }
    before
        .iter()
        .zip(after)
        .filter(|((a, x), (b, y))| a != b || !x.zip(*y).is_some_and(|(x, y)| x.abs_diff(y) <= 1))
        .map(|(a, b)| format!("項目名の左端が動いた: {a:?} → {b:?}"))
        .collect()
}

/// 図形の行で外れた点。図形が絵の場所に在り、チェックの印の場所が空いていない。
fn glyph_faults(shot: &Shot, row: &Row) -> Vec<String> {
    let mut faults = label_faults(shot, row, PAD);
    // The smallest glyph, the check mark, covers about 20 square units.
    let least = (5.0 * shot.scale * shot.scale) as usize;
    let ink = shot.ink(row, [PAD, PAD + SIDE]);
    if ink < least {
        faults.push(format!("{}: 図形が見えない（{ink} 画素）", row.name));
    }
    faults
}

/// ゴーストの一覧の 1 行に期待する見え方。
#[derive(Debug, Clone, PartialEq)]
struct Want {
    name: String,
    picture: Option<[u8; 3]>,
    checked: bool,
    enabled: bool,
}

/// 一覧の行で外れた点（段にチェックの付いた行が在るので、絵と項目名はどの行も印の幅だけ右に在る）。
fn picture_faults(shot: &Shot, row: &Row, want: &Want) -> Vec<String> {
    let pad = PAD + CHECK_SHIFT;
    let mut faults = label_faults(shot, row, pad);
    if row.enabled != want.enabled {
        faults.push(format!("{}: 選べるかが違う（{}）", row.name, row.enabled));
    }
    let marked = shot.ink(row, [PAD, PAD + SIDE]) > 0;
    if marked != want.checked {
        faults.push(format!("{}: チェックの印が違う（{marked}）", row.name));
    }
    let ink = shot.ink(row, [pad, pad + SIDE]);
    match want.picture {
        None if ink > 0 => faults.push(format!("{}: 絵の無い行に画素が在る", row.name)),
        None => {}
        Some(color) => {
            let ground = shot.ground(row);
            let opacity = if want.enabled { 1.0 } else { FADED };
            let seen = median(shot.part(row, [pad + 3.0, pad + SIDE - 3.0], [-5.0, 5.0]));
            let close = (0..3).all(|c| {
                let expected =
                    f64::from(color[c]) * opacity + f64::from(ground[c]) * (1.0 - opacity);
                (f64::from(seen[c]) - expected).abs() <= COLOR_TOLERANCE
            });
            if !close {
                faults.push(format!(
                    "{}: 絵の色が違う（{seen:?}・元の色 {color:?}・濃さ {opacity}）",
                    row.name
                ));
            }
        }
    }
    faults
}

/// 走りの全体の記録で外れた点。
fn record_faults(log: &str) -> Vec<String> {
    let with = |event: &str| -> Vec<&str> { log.lines().filter(|l| l.contains(event)).collect() };
    let mut faults: Vec<String> = NEVER
        .iter()
        .flat_map(|event| with(event))
        .map(|line| format!("出てはならない記録: {line}"))
        .collect();
    let unusable: Vec<_> = with(UNUSABLE)
        .into_iter()
        .map(|l| quoted(l, "label"))
        .collect();
    if unusable != [Some(BROKEN)] {
        faults.push(format!(
            "使えない絵の記録が {BROKEN} の 1 件でない: {unusable:?}"
        ));
    }
    let begun: Vec<_> = with(BEGUN)
        .into_iter()
        .map(|l| {
            let n = |name| field_u64(l, name).unwrap_or(u64::MAX);
            (n(" rows"), n(" cached"), n(" requested"))
        })
        .collect();
    if begun != BEGUN_PER_OPENING {
        faults.push(format!("絵の行・控えから・頼んだ数が違う: {begun:?}"));
    }
    faults
}

/// 「交代モード」の行の押す点。その名の選べる行がちょうど 1 つでないか、点がほかのメニューに隠れていれば `None`。
fn swap_point(rows: &[Row], covers: &[[i32; 4]]) -> Option<(i32, i32)> {
    let mut found = rows.iter().filter(|r| r.name == SWAP);
    let (row, None) = (found.next()?, found.next()) else {
        return None;
    };
    let (x, y) = middle(row.rect);
    let covered = covers
        .iter()
        .any(|c| (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y));
    (row.enabled && !covered).then_some((x, y))
}

fn middle(r: [i32; 4]) -> (i32, i32) {
    ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
}

fn names(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

fn bgra([r, g, b]: [u8; 3]) -> [u8; 4] {
    [b, g, r, 255]
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{} を書けません: {e}", path.display()));
}

fn write_png(path: &Path, color: [u8; 3]) {
    image::RgbImage::from_pixel(PICTURE_SIDE, PICTURE_SIDE, image::Rgb(color))
        .save(path)
        .unwrap_or_else(|e| panic!("{} を書けません: {e}", path.display()));
}

fn set_modified(path: &Path, at: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(at))
        .unwrap_or_else(|e| panic!("{} の更新時刻を変えられません: {e}", path.display()));
}

/// 中身だけを替え、更新時刻と大きさを元のままにする。
fn replace_unnoticed(path: &Path, bytes: &[u8]) {
    let stamp = || {
        let m = path
            .metadata()
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        (m.modified().expect("NTFS keeps the modified time"), m.len())
    };
    let before = stamp();
    write(path, bytes);
    set_modified(path, before.0);
    assert_eq!(stamp(), before, "更新時刻か大きさが変わった");
}

/// 走りの根。
struct Fixture {
    root: PathBuf,
    /// 動くゴースト（emo2）の名。
    running: String,
    ico: PathBuf,
}

impl Fixture {
    /// 根を `target\reactor-menu\<dir>` に作り直す。
    fn stage(dir: &str) -> Fixture {
        let root = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target"))
            .expect("target の絶対パス")
            .join(OUT_DIR)
            .join(dir);
        if root.exists() {
            std::fs::remove_dir_all(&root)
                .unwrap_or_else(|e| panic!("{} を消せません: {e}", root.display()));
        }
        copy_dir(
            SampleRoot::acquire("emo2").expect("検体 emo2").root(),
            &root,
        );
        let _ = std::fs::remove_dir_all(root.join(".nar-work"));
        let master = |folder: &str| root.join("ghost").join(folder).join(r"ghost\master");
        let descript = master("emo2").join("descript.txt");
        let text = std::fs::read_to_string(&descript).expect("emo2 の descript.txt（UTF-8）");
        let running = descript_name(&text)
            .expect("emo2 の descript.txt に name が無い")
            .to_owned();
        write(&descript, with_icon(&text, &running, "look.png").as_bytes());
        write_png(&master("emo2").join("look.png"), RUNNING_COLOR);
        for (folder, name, icon) in [
            ("look_broken", BROKEN, Some("broken.png")),
            (ICO_FOLDER, ICO_GHOST, Some("look.ico")),
            ("look_plain", "Look Plain", None),
            ("look_png", "Look Png", Some("look.png")),
        ] {
            let master = master(folder);
            std::fs::create_dir_all(&master)
                .unwrap_or_else(|e| panic!("{} を作れません: {e}", master.display()));
            let icon = icon.map_or(String::new(), |icon| format!("icon,{icon}\r\n"));
            let text = format!("charset,UTF-8\r\ntype,ghost\r\nname,{name}\r\n{icon}");
            write(&master.join("descript.txt"), text.as_bytes());
        }
        write(&master("look_broken").join("broken.png"), b"not a picture");
        write_png(&master("look_png").join("look.png"), PNG_COLOR);
        let ico = master(ICO_FOLDER).join("look.ico");
        write(&ico, &ico_bytes(PICTURE_SIDE, bgra(ICO_COLOR)));
        Fixture { root, running, ico }
    }

    /// 一覧の行（フォルダ名の順）。動くゴーストは印が付き、「他のゴーストを呼ぶ」では選べない。
    fn wants(&self, heading: &str, ico: [u8; 3]) -> Vec<Want> {
        [
            (self.running.as_str(), Some(RUNNING_COLOR)),
            (BROKEN, None),
            (ICO_GHOST, Some(ico)),
            ("Look Plain", None),
            ("Look Png", Some(PNG_COLOR)),
        ]
        .into_iter()
        .map(|(name, picture)| Want {
            name: name.to_owned(),
            picture,
            checked: name == self.running,
            enabled: heading == GHOSTS || name != self.running,
        })
        .collect()
    }
}

/// UI オートメーションの読み手。
pub(crate) struct Reader {
    pub(crate) client: IUIAutomation,
    pub(crate) walker: IUIAutomationTreeWalker,
}

impl Reader {
    pub(crate) fn new() -> Reader {
        // UI Automation answers in physical pixels only to a DPI-aware process.
        // SAFETY: takes a constant by value; fails harmlessly when the awareness is already set.
        let _ =
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut client = null_mut();
        // SAFETY: standard COM activation on this thread, which keeps COM until it ends; on success
        // `client` receives one owned pointer of the interface whose IID is passed.
        let client = unsafe {
            CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32)
                .ok()
                .expect("CoInitializeEx");
            CoCreateInstance(
                &CUIAutomation,
                null_mut(),
                CLSCTX_INPROC_SERVER as u32,
                &IUIAutomation::IID,
                &mut client,
            )
            .ok()
            .expect("CUIAutomation");
            IUIAutomation::from_raw(client)
        };
        // SAFETY: a read on the live client.
        let walker = unsafe { client.RawViewWalker() }.expect("RawViewWalker");
        Reader { client, walker }
    }

    /// 窓の中のメニューの行を上から順に。
    fn rows(&self, window: &Win) -> Vec<Row> {
        let mut rows = Vec::new();
        // SAFETY: a dead window only makes the call fail.
        if let Ok(root) = unsafe { self.client.ElementFromHandle(window.h.cast()) } {
            self.collect(&root, &mut rows);
        }
        rows.sort_by_key(|r| r.rect[1]);
        rows
    }

    fn collect(&self, element: &IUIAutomationElement, rows: &mut Vec<Row>) {
        // SAFETY: property reads on a live element; an element that is gone answers with an error.
        let row = unsafe {
            element
                .CurrentControlType()
                .is_ok_and(|t| t == UIA_MenuItemControlTypeId)
                .then(|| {
                    let r = element.CurrentBoundingRectangle().unwrap_or_default();
                    Row {
                        name: String::from_utf16_lossy(&element.CurrentName().unwrap_or_default()),
                        status: String::from_utf16_lossy(
                            &element.CurrentItemStatus().unwrap_or_default(),
                        ),
                        enabled: element.CurrentIsEnabled().is_ok_and(|b| b.as_bool()),
                        rect: [r.left, r.top, r.right, r.bottom],
                    }
                })
        };
        if let Some(row) = row {
            rows.push(row);
            return;
        }
        // SAFETY: tree reads on live elements; the end of the list comes back as an error.
        let mut next = unsafe { self.walker.GetFirstChildElement(element) };
        while let Ok(child) = next {
            self.collect(&child, rows);
            // SAFETY: as above.
            next = unsafe { self.walker.GetNextSiblingElement(&child) };
        }
    }
}

/// 走り 1 回。外れた点は溜めて最後に落とす。
struct Look {
    child: Child,
    reader: Reader,
    rec: Records,
    faults: Vec<String>,
}

impl Look {
    fn fault(&mut self, at: &str, faults: Vec<String>) {
        for fault in faults {
            let fault = format!("{at}: {fault}");
            self.rec.add(format!("fault {fault}"));
            self.faults.push(fault);
        }
    }

    fn check(&mut self, at: &str, ok: bool, what: &str) {
        self.fault(
            at,
            if ok {
                Vec::new()
            } else {
                vec![what.to_owned()]
            },
        );
    }

    fn shot(&self, label: &str, window: &Win) -> Shot {
        let path = self
            .rec
            .shot(label, window.rect)
            .unwrap_or_else(|e| panic!("{label} を写せません: {e}"));
        let img = image::open(&path)
            .unwrap_or_else(|e| panic!("{} を読めません: {e}", path.display()))
            .to_rgb8();
        Shot {
            img,
            origin: (window.rect[0], window.rect[1]),
            scale: f64::from(dpi_of(window.h)) / 96.0,
        }
    }

    /// `n` 回目（0 から）のメニューをキャラクターの右クリックで開き、1 段目の窓と行を返す。
    fn open(&mut self, n: usize) -> (Win, Vec<Row>) {
        self.child.right_click_character();
        let shown = wait_line(&self.child.run, SHOWN, n);
        assert!(
            shown.contains("via=\"winui3\""),
            "WinUI3 のメニューで出ていない: {shown}\n{}",
            self.child.run.output()
        );
        let opened = wait_line(&self.child.run, OPENED, n);
        sleep(SETTLE);
        let root = self.child.menus().into_iter().next().unwrap_or_else(|| {
            panic!(
                "開いたメニューの窓が見えない。\n{}",
                self.child.run.output()
            )
        });
        let rows = self.reader.rows(&root);
        self.rec.add(format!("open{} {opened}", n + 1));
        self.rec
            .add(format!("open{} root={:?} rows={rows:?}", n + 1, root.rect));
        assert_eq!(names(&rows), FIRST_LEVEL, "1 段目の読み上げの名前");
        (root, rows)
    }

    /// 1 段目の図形・状態を見て、行ごとの名前と項目名の左端を返す。
    fn first_level(&mut self, at: &str, root: &Win, rows: &[Row], on: bool) -> Vec<LabelLeft> {
        let shot = self.shot(at, root);
        for row in rows {
            self.fault(at, glyph_faults(&shot, row));
            let status = if on && row.name == SWAP { ON } else { "" };
            self.check(
                at,
                row.status == status,
                &format!("{} の状態が「{}」", row.name, row.status),
            );
            if row.name == SWAP {
                self.check(at, shot.shows_check(row) == on, "交代モードの ✓ が違う");
            }
        }
        let lefts = rows
            .iter()
            .map(|row| {
                let left = shot.label_left(row, PAD + SIDE + GAP - 1.0);
                (row.name.clone(), left)
            })
            .collect();
        self.rec.add(format!("{at} label_lefts={lefts:?}"));
        lefts
    }

    /// 見出しに乗せて子のメニューを開き、読み上げの名前が `expected` と合う窓と行を返す。見出しは押さない。
    fn hover_open(
        &self,
        root: &Win,
        rows: &[Row],
        heading: &str,
        expected: &[&str],
    ) -> (Win, Vec<Row>) {
        let row = rows
            .iter()
            .find(|r| r.name == heading)
            .unwrap_or_else(|| panic!("見出し「{heading}」が無い"));
        let (_, y) = middle(row.rect);
        mouse(0, row.rect[0] + (row.rect[2] - row.rect[0]) / 4, y);
        let until = Instant::now() + Duration::from_secs(LIST_SECS);
        let find = || {
            let menus = self.child.menus().into_iter().filter(|w| w.h != root.h);
            menus.map(|w| {
                let rows = self.reader.rows(&w);
                (w, rows)
            })
        };
        while !find().any(|(_, rows)| names(&rows) == expected) {
            assert!(
                Instant::now() < until,
                "「{heading}」の下の読み上げの名前が {expected:?} でない: {:?}\n{}",
                find().map(|(_, rows)| rows).collect::<Vec<_>>(),
                self.child.run.output()
            );
            sleep(Duration::from_millis(100));
        }
        // The rows move while the menu opens, and pictures may still arrive.
        sleep(SETTLE);
        find()
            .find(|(_, rows)| names(rows) == expected)
            .unwrap_or_else(|| panic!("「{heading}」の下のメニューが閉じた"))
    }

    /// 2 つの一覧を開き、行ごとの絵・チェックの印・選べるかを見る。
    fn ghost_lists(&mut self, at: &str, root: &Win, rows: &[Row], fixture: &Fixture, ico: [u8; 3]) {
        for (heading, label) in [(GHOSTS, "ghosts"), (CALL, "call")] {
            let wants = fixture.wants(heading, ico);
            let expected: Vec<&str> = wants.iter().map(|w| w.name.as_str()).collect();
            let (window, list) = self.hover_open(root, rows, heading, &expected);
            let at = format!("{at}-{label}");
            self.rec
                .add(format!("{at} rect={:?} rows={list:?}", window.rect));
            let shot = self.shot(&at, &window);
            for (row, want) in list.iter().zip(&wants) {
                self.fault(&at, picture_faults(&shot, row, want));
            }
        }
    }

    /// Esc で、選ばずに閉じる。
    fn dismiss(&self) {
        let before = lines_with(&self.child.run, DISMISSED).len();
        for _ in 0..3 {
            tap(VK_ESCAPE);
            if wait_new(&self.child.run, DISMISSED, before, 1).is_some() {
                sleep(HOVER_GAP);
                return;
            }
        }
        panic!("Esc でメニューが閉じない。\n{}", self.child.run.output());
    }

    /// 「交代モード」を押す。乗せてから読み直した名前と場所が合わなければ、何も押さずに落ちる。
    fn press_swap(&mut self, root: &Win, rows: &[Row]) {
        let (x, y) = swap_point(rows, &[]).expect("押せる「交代モード」の行が無い");
        mouse(0, x, y);
        sleep(HOVER_GAP);
        let covers: Vec<[i32; 4]> = self
            .child
            .menus()
            .iter()
            .filter(|w| w.h != root.h)
            .map(|w| w.rect)
            .collect();
        assert_eq!(
            swap_point(&self.reader.rows(root), &covers),
            Some((x, y)),
            "押す点が「{SWAP}」でないので、何も押さない（ほかのメニュー {covers:?}）"
        );
        // SAFETY: POINT を値で渡す照会と、窓の値だけを渡す照会。窓が無ければ null を返すだけ。
        let under = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT as u32) };
        assert_eq!(under, root.h, "押す点をほかの窓が覆うので、何も押さない");
        click(x, y);
        let selected = wait_line(&self.child.run, SELECTED, 0);
        assert!(
            selected.contains(SWAP_FRAME),
            "押したのが「{SWAP}」でない: {selected}"
        );
        let entered = wait_new(&self.child.run, SWAP_ENTERED, 0, ANSWER_SECS);
        assert!(
            entered.is_some(),
            "交代モードに入っていない。\n{}",
            self.child.run.output()
        );
        self.rec
            .add(format!("press ({x},{y}) {selected} {entered:?}"));
        sleep(HOVER_GAP);
    }
}

#[test]
fn menu_shows_glyphs_ghost_pictures_and_a_check_that_moves_no_label() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let rec = Records::new(OUT_DIR, "look");
    let reader = Reader::new();
    park_cursor(trial_point().1);
    let fixture = Fixture::stage("look-root");
    let run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Root(fixture.root.clone()))
        .rust_log(LOG)
        .safety_exit(SAFETY_EXIT)
        .deadline(DEADLINE)
        .real_reactor_runtime()
        .spawn();
    let mut look = Look {
        child: Child::ready(run, true),
        reader,
        rec,
        faults: Vec::new(),
    };

    let (root, rows) = look.open(0);
    let lefts = look.first_level("open1", &root, &rows, false);
    look.ghost_lists("open1", &root, &rows, &fixture, ICO_COLOR);
    for (heading, children) in GROUPS {
        let (window, list) = look.hover_open(&root, &rows, heading, &children);
        let at = format!("open1-{}", if heading == "情報" { "info" } else { "reset" });
        let shot = look.shot(&at, &window);
        for row in &list {
            look.fault(&at, glyph_faults(&shot, row));
        }
    }
    look.dismiss();

    replace_unnoticed(
        &fixture.ico,
        &ico_bytes(PICTURE_SIDE, bgra(ICO_COLOR_AFTER)),
    );
    let (root, rows) = look.open(1);
    look.ghost_lists("open2", &root, &rows, &fixture, ICO_COLOR);
    look.press_swap(&root, &rows);

    set_modified(&fixture.ico, SystemTime::now());
    let (root, rows) = look.open(2);
    let lefts_on = look.first_level("open3", &root, &rows, true);
    look.fault("open3", moved_labels(&lefts, &lefts_on));
    look.ghost_lists("open3", &root, &rows, &fixture, ICO_COLOR_AFTER);
    look.dismiss();

    let log = look.child.run.output();
    look.fault("log", record_faults(&log));
    look.rec.save("child.log", &log);
    let Look {
        child,
        mut rec,
        faults,
        ..
    } = look;
    child.end(&mut rec);
    assert!(
        faults.is_empty(),
        "外れた点: {faults:#?}\n記録は target\\{OUT_DIR}\\look.txt"
    );
}

#[cfg(test)]
#[path = "menu_look_tests.rs"]
mod tests;
