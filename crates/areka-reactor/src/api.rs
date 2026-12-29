//! 土台の公開の型。

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// 土台の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundationState {
    Starting,
    Usable,
    Unavailable(UnavailableReason),
    Stopped,
}

/// 「使えない」の理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnavailableReason {
    /// Windows App Runtime が無い。
    RuntimeMissing,
    /// 版が足りない（要る版は `REQUIRED_RUNTIME`）。
    RuntimeTooOld { found: RuntimeVersion },
    /// reactor のスレッドを起こせなかった。
    StartFailed(StartFailure),
    /// 走っている途中で終わった。
    EndedWhileRunning,
}

/// reactor のスレッドを起こせなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFailure {
    /// 在否の確かめそのものの失敗。
    RuntimeCheckFailed,
    /// 通知領域が無い・登録を受け付けない。
    NotificationAreaMissing,
    /// 絵を用意できない。
    NotifyIconUnavailable,
    /// 上流の入口が失敗を返した・「使える」になる前に戻った。
    EntryFailed,
    /// 起動の上限。
    TimedOut,
    /// プロセスで 2 回目の start。
    AlreadyStarted,
}

/// Windows App Runtime の版（表示は `2.6.4.0`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuntimeVersion(pub [u16; 4]);

impl fmt::Display for RuntimeVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

/// 要る Windows App Runtime の版。
pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);

/// 画面の座標（物理ピクセル）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// 画面の矩形（物理ピクセル）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 呼び手が決める項目の id。土台は意味を解釈しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub u32);

/// 部品の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartDescription {
    Menu(MenuDescription),
    Tooltip(TooltipDescription),
}

/// 前面もマウスも取らない、文字だけの小さな窓の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipDescription {
    /// 出す文字。改行の文字だけを改行として扱う。
    pub text: String,
    /// 重ねてはならない範囲。
    pub avoid: ScreenRect,
}

/// メニューの記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuDescription {
    pub entries: Vec<MenuEntry>,
    pub bounds: PopupBounds,
}

/// メニューの要素。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItemDescription),
    Submenu(SubmenuDescription),
    Separator,
}

/// 行の左に出す絵。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuIcon {
    /// 16×16 の座標の図形。文字と同じ色で塗る。
    Glyph(&'static str),
    /// ファイルの絵。元の色で出す。
    Picture(MenuPicture),
}

/// ファイルの絵の指定。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuPicture {
    /// ファイルを探す元のフォルダ。
    pub dir: PathBuf,
    /// 書かれたままのファイルの指定。
    pub file: String,
}

/// メニューの項目の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemDescription {
    pub id: ItemId,
    pub label: MenuLabel,
    pub enabled: bool,
    pub checked: bool,
    pub icon: Option<MenuIcon>,
}

/// サブメニューの記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmenuDescription {
    pub label: MenuLabel,
    pub enabled: bool,
    pub entries: Vec<MenuEntry>,
    pub icon: Option<MenuIcon>,
}

/// 表示の文字（`&` の綴りを含まない）とアクセスキーの 1 文字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLabel {
    pub text: String,
    pub access_key: Option<char>,
}

/// メニューを収める範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupBounds {
    /// 作業域（タスクバーを除く）。
    WorkArea,
    /// 画面全体。
    Monitor,
}

/// メニューで指している項目。矩形は知らせた時点のもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointedRow {
    pub id: ItemId,
    pub row: ScreenRect,
    /// 開いている段の、影を含む窓の矩形。
    pub stages: Vec<ScreenRect>,
}

/// 部品を開いた結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Selected(ItemId),
    /// 何も選ばれなかった。
    Dismissed,
    Failed {
        detail: String,
    },
    Unavailable(UnavailableReason),
    Stopped,
}

/// 土台を起こすときの指定。
#[derive(Debug, Clone)]
pub struct FoundationConfig {
    pub notify_icon: NotifyIconSource,
    pub tray: TraySource,
    /// メニューの一覧の絵の読み手。
    pub menu_pictures: PictureSource,
    pub runtime_check: RuntimeCheck,
    pub start_limit: Duration,
}

/// 通知領域のアイコンの元。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyIconSource {
    /// `.ico` のファイルの中身。
    pub ico_bytes: &'static [u8],
    /// 書き出す先（呼び手が決める）。
    pub ico_path: PathBuf,
    /// 固定の文言。
    pub tooltip: String,
}

/// 在否の確かめの道。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeCheck {
    Os,
    /// 確かめの走りだけで使う。
    PretendAbsent,
    /// パッケージの依存で結ばれているので確かめない。
    SkipPackaged,
}

/// アイコン 1 つの鍵（呼び手が決める・使い回さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IconId(pub u32);

/// 通知領域に出すアイコン 1 つの中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    /// 重ねたときの文言（長さと制御文字は受け手が整える）。
    pub tip: String,
    /// 記録に載せる名前。
    pub label: String,
    /// 絵のファイル。`None` は標準のアイコン。
    pub image: Option<PathBuf>,
}

/// 左上から隙間なく並ぶ、α を掛けた BGRA8 の画素（行の余りは読み手が詰める）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPixels {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// 通知領域のアイコンの元。
#[derive(Debug, Clone)]
pub struct TraySource {
    /// 標準のアイコンの、exe のリソースの組の番号。
    pub standard_icon: u16,
    /// Windows のアイコンとして読めないファイルの読み手（reactor のスレッドで呼ぶ・COM は初期化済み）。
    pub decode: fn(&Path) -> Result<IconPixels, String>,
}

/// 一覧の絵の読み手。どちらも絵の読み手のスレッドで呼ぶ（COM は初期化済み）。
#[derive(Debug, Clone, Copy)]
pub struct PictureSource {
    /// 元のフォルダと書かれたままの指定を、ファイルに解く。
    pub resolve: fn(&Path, &str) -> Result<PathBuf, UnusablePicture>,
    /// Windows のアイコンとして読めないファイルの読み手。
    pub decode: fn(&Path) -> Result<IconPixels, String>,
}

/// ファイルに解けなかった絵の、最後に見た場所と理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusablePicture {
    pub file: PathBuf,
    pub reason: String,
}

/// 結果を待つ相手の居ない知らせ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// 左クリック・Enter・スペース。
    IconActivated { id: IconId },
    /// 右クリック・メニューを開くキー。
    IconMenu { id: IconId, at: ScreenPoint },
    /// 見えない窓に届いた閉鎖要求。
    CloseRequested { window: HiddenWindow },
    /// 設定の窓から届いた知らせ。
    Settings(SettingsNotice),
    /// 文章の窓のリンクが押された。`url` は記述に載せた行き先のまま。
    LinkPressed { url: String },
}

/// 閉鎖要求を受ける見えない窓。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenWindow {
    /// 土台の窓。
    Host,
    /// 通知領域の知らせを受ける窓。
    IconReceiver,
}

/// 文章の窓の鍵（呼び手が決める・窓は鍵ごとに高々 1 つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextWindowId(pub u32);

/// 文章の窓の記述。土台は文字列の意味を知らない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWindowDescription {
    /// 窓の題。
    pub title: String,
    /// 左から並ぶタブ。開いたときは最初のタブを選ぶ。空なら窓を開かない。
    pub tabs: Vec<TextTab>,
}

/// 文章の窓のタブ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTab {
    pub heading: String,
    pub body: TabBody,
    /// 窓の下の端に出す文。在れば拡大率の選択も出す。
    pub status: Option<String>,
    /// 窓の下の端に出す写すボタン。
    pub copy: Option<CopyButton>,
}

/// タブの中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabBody {
    /// 1 つの文章として、選んで写せる。
    Plain(String),
    Blocks(Vec<Block>),
}

/// 縦に並ぶ塊 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// 字下げの段数。
    pub depth: u8,
    /// 左に線を引く。
    pub quoted: bool,
    /// 見出しの段（1〜6）。0 は見出しでない。
    pub heading: u8,
    /// 左に出す記号か番号。空なら出さない。
    pub marker: String,
    pub body: BlockBody,
}

/// 塊の中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockBody {
    Text(Vec<TextRun>),
    Code(String),
    Image(BlockImage),
    Rule,
    /// `aligns` は列の寄せ、`rows` は行・マス・マスの中の塊。最初の行は見出し。
    Table {
        aligns: Vec<CellAlign>,
        rows: Vec<Vec<Vec<Block>>>,
    },
    /// 押すと `url` を `Notice::LinkPressed` で返す。
    Link {
        text: String,
        url: String,
    },
}

/// 表の列の寄せ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellAlign {
    Left,
    Center,
    Right,
}

/// 同じ形の続く文。`\n` は改行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

/// 呼び手が確かめた PNG か JPEG。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockImage {
    pub bytes: Arc<[u8]>,
    /// 元の幅（画素）。100% のときの最大の幅。
    pub width: u32,
    /// 読み上げの名前。
    pub name: String,
    /// 展開に失敗したときに代わりに出す文。
    pub fallback: String,
    /// 記録に載せる指し先。
    pub source: String,
}

/// 押すと決まった文字列をクリップボードへ写すボタン。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyButton {
    pub label: String,
    /// 写す文字列。
    pub text: String,
    /// 写せた後にボタンの隣へ出す文言。
    pub done: String,
    /// 写せなかった後にボタンの隣へ出す文言。
    pub failed: String,
}

/// 設定の窓のページの鍵（呼び手が決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SettingsPageId(pub u32);

/// 設定の項目の鍵（呼び手が決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SettingId(pub u32);

/// 利用者の変更 1 回ごとの通し番号（窓が振る・窓を開き直しても単調に増える）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EditSerial(pub u64);

/// 設定の窓の記述。土台は文字列と鍵の意味を知らない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsWindowDescription {
    pub title: String,
    /// 空なら窓を開かない。
    pub pages: Vec<SettingsPage>,
    /// 窓の上に出す知らせ（読み取りだけの走りなど）。
    pub banner: Option<SettingsBanner>,
}

/// 窓の上に出す知らせ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsBanner {
    pub title: String,
    pub message: String,
}

/// 設定の窓のページ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsPage {
    pub id: SettingsPageId,
    pub label: String,
    /// ページの上の「値を出している相手」。無ければ出さない。
    pub subject: Option<SettingsSubject>,
    pub sections: Vec<SettingsSection>,
}

/// ページが値を出している相手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSubject {
    /// 選び替えの読み上げの名前と見出し。
    pub label: String,
    /// 選べる相手の名前。2 つ以上のときだけ選び替えの部品を出す。
    pub options: Vec<String>,
    /// 外なら 0 と読む。
    pub selected: usize,
    /// 相手を区別する鍵。変わると窓は項目の下書きを全部捨てる。
    pub key: u64,
    pub acked: EditSerial,
}

/// 見出しと項目のまとまり。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSection {
    pub heading: String,
    pub notes: Vec<String>,
    pub items: Vec<SettingsItem>,
}

/// 設定の項目 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsItem {
    pub id: SettingId,
    pub label: String,
    pub control: SettingControl,
    pub enabled: bool,
    /// 項目のそばに出す文（環境変数・下げて描いている値）。
    pub notes: Vec<String>,
    /// ツールチップで伝える補足の文（注とは別で、行の下には出さない）。
    pub hint: Option<String>,
    /// この項目について呼び手が受け終えた最後の通し番号。
    pub acked: EditSerial,
}

/// 項目の種類。新しい種類が要るときだけ足す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingControl {
    Toggle {
        on: bool,
        on_label: String,
        off_label: String,
    },
    /// `min <= value <= max`・`presets` は `min..=max` の中で小さい順。
    Slider {
        min: u32,
        max: u32,
        value: u32,
        suffix: String,
        presets: Vec<u32>,
    },
    Integer {
        value: u64,
        unit: String,
    },
}

/// 設定の窓が送る知らせ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsNotice {
    Opened,
    Closed,
    PageSelected(SettingsPageId),
    SubjectSelected {
        page: SettingsPageId,
        index: usize,
        serial: EditSerial,
    },
    Changed {
        item: SettingId,
        value: SettingValue,
        serial: EditSerial,
    },
    /// バーを動かし終えた（記録の区切りにだけ使う）。
    Settled {
        item: SettingId,
    },
}

/// 項目の値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Toggle(bool),
    Slider(u32),
    Integer(IntegerEntry),
}

/// 整数の欄の入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegerEntry {
    Value(u64),
    NotInteger,
}

/// 整数の欄が受ける最大の値（10 桁。上流の `NumberBox` は 11 桁以上を丸めて出す）。
pub const MAX_INTEGER_ENTRY: u64 = 9_999_999_999;

/// 設定の窓を出すときのページの要求。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageRequest {
    /// 開いている窓はページを変えない。新しく開くときはこのページ。
    Keep(SettingsPageId),
    /// 開いていてもこのページを選ぶ。
    Select(SettingsPageId),
}
