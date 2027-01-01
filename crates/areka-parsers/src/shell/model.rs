//! model — 下流共有 I/O 契約型。
//!
//! surfaces.txt を表すシェルサーフェスモデルの正本型を定義する。値は正規化済み
//! （ID/座標は数値・alias 値は数値 ID リスト）であり、下流は再パース不要。
//! 意味解釈を下流へ委ねる値（画像パス・alias キー・collision 名）は
//! 不透明 NewType＋read-only アクセサで保持する。
//!
//! - 公開型の派生は `Clone, Debug, PartialEq` に留める（`serde` / `Eq` / `Hash` は付けない）。
//! - 公開 enum（`Interval` / `AppendTarget`）は `#[non_exhaustive]`。
//! - opaque NewType（`ElementPath` / `AliasKey` / `CollisionName`）はフィールド非公開・
//!   `new()` と `as_str` のみ公開（`ElementPath` は借り口の番号も持つ）。
//! - descript ヘッダ・charset はモデルに保持しない。
//!
//! 依存方向 `model ← lexer ← decode ← parse` の最上流。例外は animation の option の値の型（`AnimationOptions`）・借り口の番号（`LenderId`）と、崩れの記録の重さ `tracing::Level` だけ。

use super::lender::LenderId;

/// surfaces.txt 全体のルート集約（下流共有 I/O 契約）。
/// descript ヘッダ・charset は保持しない。
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    /// surfaceNNN 定義（出現順保持）。
    pub surfaces: Vec<Surface>,
    /// surface.append 追記定義（ターゲット指定を記述子で保持〔展開しない〕・出現順保持）。
    pub appends: Vec<SurfaceAppend>,
    /// 持ち主つきの別名（重複キー保持・出現順保持）。
    pub aliases: Vec<SurfaceAlias>,
    /// `animation-sort` の値（シェルに 1 つ・最後に書いたファイルの値。記述のまま。未指定は None・既定解釈は下流）。
    pub animation_sort: Option<SortOrder>,
    /// `collision-sort` の値（同上・未指定は None・none 既定の解釈も下流）。
    pub collision_sort: Option<SortOrder>,
    /// 登場順の単一定義ストリーム（3 Vec への index 参照・種別間の登場順を保持・データ重複なし）。
    pub definitions: Vec<DefRef>,
}

/// ソート順の値（`animation-sort`／`collision-sort` の記述のまま。既定の適用は下流）。
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortOrder {
    /// 昇順（`ascend`）。
    Ascend,
    /// 降順（`descend`）。
    Descend,
    /// 上の 2 つでない空でない値の原文（転記層は黙って落とさない・扱いは下流）。
    Other(Box<str>),
}

/// 登場順参照ストリームの要素。各 variant の `usize` は対応する Vec 内の位置。
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefRef {
    /// `Shell.surfaces` の index を指す。
    Surface(usize),
    /// `Shell.appends` の index を指す。
    Append(usize),
    /// `Shell.aliases` の index を指す。
    Alias(usize),
    /// お座り位置。持ち主のブレスの項目の直後に並ぶ。
    OsuwariPoint {
        /// 点を書いたブレス。
        host: PointHost,
        /// そのブレスが書いた点。
        point: OsuwariPoint,
    },
}

/// お座り位置を書いたブレス（`usize` は対応する Vec 内の位置）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointHost {
    /// `Shell.surfaces` の index を指す。
    Surface(usize),
    /// `Shell.appends` の index を指す。
    Append(usize),
}

/// お座り位置 `point.osuwaripos`（書かれていない軸は `None`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OsuwariPoint {
    /// サーフェスの左端からの横の位置。
    pub x: Option<i32>,
    /// サーフェスの上端からの縦の位置。
    pub y: Option<i32>,
}

/// 1 個の surfaceNNN 定義。
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    /// ヘッダ記述子の転記（単一形は `[Single(id)]`・多 id 形は列挙/範囲を保持）。
    /// 範囲展開・実 surface ツリーへの転記は下流の責務。
    pub targets: Vec<AppendTarget>,
    /// element定義の `overlay` と `base` の行（どちらも同じ値・レイヤインデックス昇順）。
    pub elements: Vec<Element>,
    /// collision 矩形群（出現順）。
    pub collisions: Vec<Collision>,
    /// SERIKO animation 群（出現順・ID 順序付け実行は下流）。
    pub animations: Vec<Animation>,
}

/// element定義の画像の行 elementN,語,PATH,X,Y[,オプション…]。
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// element の N（レイヤインデックス）。
    pub layer: u32,
    /// 無加工画像パス（区切り含む）。
    pub path: ElementPath,
    /// X 座標。
    pub x: i64,
    /// Y 座標。
    pub y: i64,
    /// 書かれた描画メソッドの語の原文。
    pub method: DrawMethod,
    /// 座標の後の並びの原文（無ければ空）。
    pub options: ElementOptions,
}

/// element定義の座標の後の並びの原文（意味は下流が読む）。
#[derive(Clone, Debug, PartialEq)]
pub struct ElementOptions(String);

impl ElementOptions {
    /// 無加工のオプションの並びを保持する `ElementOptions` を構築する。
    pub fn new(inner: String) -> Self {
        ElementOptions(inner)
    }

    /// オプションの並びの原文を読み取る。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// element 画像パスの opaque 中身と、画像を持つシェルの借り口（読込・検証しない）。
#[derive(Clone, Debug, PartialEq)]
pub struct ElementPath {
    inner: String,
    lender: LenderId,
}

impl ElementPath {
    /// 無加工の画像パス文字列を保持する、自前（借り口 0）の `ElementPath` を構築する。
    pub fn new(inner: String) -> Self {
        Self::lent(inner, LenderId::default())
    }

    /// 借り口 `lender` のシェルが持つ画像の `ElementPath` を構築する。
    pub fn lent(inner: String, lender: LenderId) -> Self {
        ElementPath { inner, lender }
    }

    /// 画像パスの opaque 中身を読み取る（改変不可）。
    pub fn as_str(&self) -> &str {
        &self.inner
    }

    /// 画像を持つシェルの借り口。
    pub fn lender(&self) -> LenderId {
        self.lender
    }
}

/// SERIKO animation（interval＋pattern 群を animation ID で束ねる）。
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    /// animation ID。
    pub id: u32,
    /// interval 指定。interval 行が無いときは既定 `Interval::Bind`。
    pub interval: Interval,
    /// pattern index を明示保持する pattern 群（疎許容）。
    pub patterns: Vec<Pattern>,
    /// option 行の語の集合。option 行が無いときは既定（option なし）。
    pub options: super::AnimationOptions,
}

/// interval 語彙（拡張は non_exhaustive シーム）。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum Interval {
    /// `interval,bind`。
    Bind,
    /// `interval,random,K`。
    Random {
        /// 頻度パラメータ K。
        k: u32,
    },
    /// `interval,bind+random,K`。
    BindRandom {
        /// 頻度パラメータ K。
        k: u32,
    },
    /// `interval,runonce`（第 3 欄以降は読まない）。
    Runonce,
    /// `interval,periodic,秒`（`secs >= 1` を構築時に保証する）。
    Periodic {
        /// 周期の秒数（1 以上）。
        secs: u32,
    },
    /// `interval,talk,文字数`（`n >= 1` を構築時に保証する）。
    Talk {
        /// 何文字ごとに鳴らすか（1 以上）。
        n: u32,
    },
    /// 列挙に無い interval 語彙の原文（sometimes/rarely/always 等）。読み替えは seriko の表が持つ。
    /// `talk`／`periodic` で数値が 1 以上の整数として読めないとき（欠落・0・非数値）は
    /// 第 2 欄以降を `,` で繋いだ原文（例 `talk,abc`・`periodic`）を運ぶ。
    Other(Box<str>),
    /// `+` でつないだ動く組み合わせ（`bind+random,K` は `BindRandom` のまま）。
    Combined(Box<CombinedInterval>),
    /// 動かさない組み合わせ（元の綴りと理由を運ぶ。記録は下流が出す）。
    RefusedCombination(Box<RefusedCombination>),
    /// `interval,hover,名前`・`interval,hover+runonce,名前`（areka 独自）。
    Hover(Box<HoverInterval>),
}

impl Interval {
    /// 着せ替えが有効な間だけ成り立つか。
    pub fn needs_bind(&self) -> bool {
        match self {
            Interval::Bind | Interval::BindRandom { .. } => true,
            Interval::Combined(combined) => combined.bind,
            Interval::RefusedCombination(refused) => refused.is_bind_random(),
            Interval::Random { .. }
            | Interval::Runonce
            | Interval::Periodic { .. }
            | Interval::Talk { .. }
            | Interval::Other(_)
            | Interval::Hover(_) => false,
        }
    }

    /// 見えている間ずっと再生中か（`always`・`bind+always`）。
    pub fn is_always(&self) -> bool {
        match self {
            Interval::Other(word) => &**word == "always",
            Interval::Combined(combined) => combined.word.is_always(),
            Interval::Bind
            | Interval::Random { .. }
            | Interval::BindRandom { .. }
            | Interval::Runonce
            | Interval::Periodic { .. }
            | Interval::Talk { .. }
            | Interval::RefusedCombination(_)
            | Interval::Hover(_) => false,
        }
    }

    /// 着せ替えと抽選の語だけか（外形に最小の番号の pattern 1 つだけを数える種類）。
    pub fn is_bind_lottery(&self) -> bool {
        match self {
            Interval::BindRandom { .. } => true,
            Interval::Combined(combined) => {
                combined.bind && !combined.once && combined.word.is_lottery()
            }
            Interval::RefusedCombination(refused) => refused.is_bind_random(),
            Interval::Bind
            | Interval::Random { .. }
            | Interval::Runonce
            | Interval::Periodic { .. }
            | Interval::Talk { .. }
            | Interval::Other(_)
            | Interval::Hover(_) => false,
        }
    }

    /// hover の語なら中身を返す。
    pub fn hover(&self) -> Option<&HoverInterval> {
        match self {
            Interval::Hover(hover) => Some(hover),
            _ => None,
        }
    }

    fn is_lottery(&self) -> bool {
        match self {
            Interval::Random { .. } => true,
            Interval::Other(word) => matches!(&**word, "sometimes" | "rarely"),
            Interval::Bind
            | Interval::BindRandom { .. }
            | Interval::Runonce
            | Interval::Periodic { .. }
            | Interval::Talk { .. }
            | Interval::Combined(_)
            | Interval::RefusedCombination(_)
            | Interval::Hover(_) => false,
        }
    }
}

/// 当たり判定に乗っている間だけ動く interval の語。
#[derive(Clone, Debug, PartialEq)]
pub struct HoverInterval {
    /// 結び付ける当たり判定の名前（書いたまま）。
    pub region: CollisionName,
    /// 乗るたびに 1 回（`hover+runonce`）か。偽なら乗っている間ループ。
    pub once: bool,
}

/// `+` でつないだ interval の、動く組み合わせ。
#[derive(Clone, Debug, PartialEq)]
pub struct CombinedInterval {
    /// `bind` を含むか。
    pub bind: bool,
    /// 繰り返し始める語の前に 1 回だけ再生するか（`runonce` と繰り返し始める語をつないだとき）。
    pub once: bool,
    /// 始める語を単独で書いたときと同じ値（`Combined`・`RefusedCombination` は入らない）。
    pub word: Interval,
}

/// 動かさない interval の組み合わせの、元の綴りと理由。
#[derive(Clone, Debug, PartialEq)]
pub struct RefusedCombination {
    /// `interval` の語の後ろの欄を全部 `,` でつないだ元の綴り（数値の欄を含む）。
    pub spelling: String,
    /// 動かさない理由。
    pub fault: CombinationFault,
}

impl RefusedCombination {
    /// 語の欄がちょうど `bind+random` か（数値が読めず動かないが、外形と読み込みの警告には数える）。
    fn is_bind_random(&self) -> bool {
        self.spelling.split(',').next() == Some("bind+random")
    }
}

/// interval の組み合わせを動かさない理由（複数に当たるときは並びの先のものを採る）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombinationFault {
    /// 空の語を含む（`bind+`）。
    EmptyWord,
    /// 組み合わせに使えない語か知らない語を含む（`bind+never`）。
    UnknownWord,
    /// 同じ語を 2 度書いた。
    DuplicateWord,
    /// `always` に `bind` のほかの語をつないだ。
    AlwaysWithOther,
    /// 数値を取る語（`random`・`periodic`・`talk`）が 2 つ以上在る。
    NumberedWordsTwice,
    /// `runonce` でない始める語が 2 つ以上在る。
    StartWordsTwice,
    /// 数値の欄に `+` と語が続く（`random,5+bind`）。
    WordAfterNumber,
    /// 数値が無い・0・数字でない。
    BadNumber,
    /// `hover` の名前の欄が無い・空。
    HoverWithoutName,
    /// `hover` の名前の欄の後ろにさらに欄が在る。
    HoverExtraField,
    /// `hover` に `runonce` のほかの語をつないだ。
    HoverWithOther,
}

/// animationN.patternM,描画メソッド,SURFACE_ID,WAIT,X,Y。
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// patternM の M（疎・連番前提を置かない）。
    pub index: u32,
    /// 描画メソッド（method）の原文（意味解釈は下流・`DrawMethod` 参照）。
    pub method: DrawMethod,
    /// 参照 surface ID。負値はレイヤクリア/停止センチネル（下流解釈）。`import` では欄 2 を読まない（0）。
    pub surface_id: i64,
    /// 欄 2 の原文（`(` で始まる並びは `)` まで継ぎ直した原文）。8 語の相手の欄として下流が読む。`import` では画像のファイル名。
    pub target: String,
    /// WAIT（ミリ秒・値保持のみ）。
    pub wait: PatternWait,
    /// X 座標。
    pub x: i64,
    /// Y 座標。
    pub y: i64,
}

/// pattern 定義のウェイト（ミリ秒の最小と最大・固定は両端が同じ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternWait {
    min: u32,
    max: u32,
}

impl PatternWait {
    /// 固定のウェイト。
    pub const fn fixed(ms: u32) -> Self {
        Self { min: ms, max: ms }
    }

    /// 範囲のウェイト（小さい方を最小に並べ直す）。
    pub fn range(a: u32, b: u32) -> Self {
        Self {
            min: a.min(b),
            max: a.max(b),
        }
    }

    /// 最小（ミリ秒）。
    pub const fn min(self) -> u32 {
        self.min
    }

    /// 最大（ミリ秒）。
    pub const fn max(self) -> u32 {
        self.max
    }

    /// 最小と最大が同じか。
    pub const fn is_fixed(self) -> bool {
        self.min == self.max
    }
}

/// コマ描画メソッドの opaque 中身（意味解釈しない）。
///
/// - **新形式** `animation*.pattern*,描画メソッド,サーフェス番号,ウェイト,X,Y`
///   ＝method は第 1 位置（現行 lexer の対象）。
/// - **旧形式**（SERIKO 1.x）`NpatternM,サーフェス番号,ウェイト,描画メソッド,X,Y`
///   ＝method は第 3 位置。読み手が新形式と同じ `Pattern` へ写す（ウェイトは 10 ミリ秒単位から換算）。
///
/// 語彙（overlay/base/move/scaling/start/stop/alternativestart/alternativestop/
/// parallelstart/parallelstop/insert/auto 等）は全て原文のまま保持する。
/// 同義写像・実装可否の判定は下流の責務。
#[derive(Clone, Debug, PartialEq)]
pub struct DrawMethod(String);

impl DrawMethod {
    /// 無加工の描画メソッド文字列を保持する `DrawMethod` を構築する。
    pub fn new(inner: String) -> Self {
        DrawMethod(inner)
    }

    /// 描画メソッドの opaque 中身を読み取る（改変不可）。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 当たり判定 1 件（番号・形・名前）。`collision*` と `collisionex*` を同じ型で持つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Collision {
    /// collisionN・collisionexN の N。
    pub index: u32,
    /// 形（collision* は常に矩形）。
    pub shape: CollisionShape,
    /// 領域名 opaque（Head/Bust 等）。
    pub name: CollisionName,
}

/// 当たり判定の形。ukadoc が閉じて定める 5 つの集合なので `#[non_exhaustive]` を付けない
/// （使い手の match をワイルドカードなしの網羅に保つ）。
#[derive(Clone, Debug, PartialEq)]
pub enum CollisionShape {
    /// 矩形。
    Rect(CollisionBounds),
    /// 楕円（囲みの長方形）。
    Ellipse(CollisionBounds),
    /// 円（中心と半径・負も運ぶ）。
    Circle { x: i64, y: i64, radius: i64 },
    /// 多角形（書いた順の頂点）。
    Polygon(Vec<(i64, i64)>),
    /// 画像で塗った領域。
    Region(CollisionRegion),
}

/// 囲みの長方形（ukadoc の順序 始点X/始点Y/終点X/終点Y = left/top/right/bottom・並べ直さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollisionBounds {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

/// `region` の欄と画像を置く位置。
#[derive(Clone, Debug, PartialEq)]
pub struct CollisionRegion {
    /// 書いたまま（区切りも大小文字も変えない・開かない）。
    pub file: ElementPath,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    /// 領域反転（欄が無ければ false）。
    pub invert: bool,
    /// 画像を置く位置（読みでは 0,0・持ち込みでずれる）。
    pub x: i64,
    pub y: i64,
}

/// collision 領域名の opaque 中身（意味解釈しない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollisionName(String);

impl CollisionName {
    /// 領域名文字列を保持する `CollisionName` を構築する。
    pub fn new(inner: String) -> Self {
        CollisionName(inner)
    }

    /// 領域名の opaque 中身を読み取る（改変不可）。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// surface.append 追記定義（ターゲット指定は記述子で保持・展開しない）。
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceAppend {
    /// ターゲット指定（ヘッダ数値を第1要素とする単一/範囲の順序付きリスト）。
    /// 範囲の個別 ID 展開・実 surface ツリーへの転記は下流の責務。
    pub targets: Vec<AppendTarget>,
    /// 追記 element 群（レイヤ昇順）。
    pub elements: Vec<Element>,
    /// 追記 collision 群（通常 surface と同一表現）。
    pub collisions: Vec<Collision>,
    /// 追記 animation 群（通常 surface と同一表現）。
    pub animations: Vec<Animation>,
}

/// surface.append のターゲット指定要素（parse 時展開しない）。
/// `surface.append10,2100-2110` → `[Single(10), Range{start:2100,end:2110}]`。
/// ヘッダ数値も列挙要素と同格の第1要素。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum AppendTarget {
    /// 単一 surface ID。
    Single(u32),
    /// 範囲指定 `a-b`（両端含む・展開は下流のツリー構築側が担う）。
    Range {
        /// 範囲始点（含む）。
        start: u32,
        /// 範囲終点（含む）。
        end: u32,
    },
    /// 除外指定 `!N`（記述子のまま保持・減算適用は下流の展開時）。
    Exclude(u32),
    /// 除外範囲指定 `!a-b`（両端含む・記述子のまま保持・減算適用は下流）。
    ExcludeRange {
        /// 除外範囲始点（含む）。
        start: u32,
        /// 除外範囲終点（含む）。
        end: u32,
    },
}

/// 別名の 1 エントリ KEY,[id,...] と持ち主。
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceAlias {
    /// alias キー opaque（数値・日本語いずれも）。
    pub key: AliasKey,
    /// 順序付き数値 ID。
    pub ids: Vec<u32>,
    /// どの面の指定から引ける別名か。
    pub owner: AliasOwner,
}

/// 別名の持ち主（キャラクターの番号か、surface ブレスの name）。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasOwner {
    /// `sakura.`＝0・`kero.`＝1・`char<N>.`＝N の別名のブレス。
    Character(u32),
    /// surface ブレスの `name,定義名`（どのキャラクターからも引ける）。
    SurfaceName,
    /// 頭の無い `surface.alias` のブレス（どのキャラクターからも、その別名より先に引ける）。
    Shared,
}

/// alias キーの opaque 中身（意味解釈しない）。
#[derive(Clone, Debug, PartialEq)]
pub struct AliasKey(String);

impl AliasKey {
    /// alias キー文字列を保持する `AliasKey` を構築する。
    pub fn new(inner: String) -> Self {
        AliasKey(inner)
    }

    /// alias キーの opaque 中身を読み取る（改変不可）。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 範囲の幅の合計の上限（シェル全体）。ukadoc が MATERIA の制限として載せる番号の数（0〜8192）を借りた。
/// 番号の値にはかけない。emo-compose の fold の範囲の展開はこの上限だけに頼るので、緩めるときは先に伝える。
pub const RANGE_WIDTH_CAP: u64 = 8193;

/// 読みの崩れ 1 件。見出しは原文、行の番号は見出し行の 1 始まりの番号。
#[derive(Clone, Debug, PartialEq)] // #[non_exhaustive] を付けない
pub enum ShellIssue {
    /// 終わりで閉じていないブレス（中身は落とした）。
    UnclosedAtEnd { heading: String, line: usize },
    /// `}` が抜け、次の `{` で区切り直したブレス（中身は残した）。
    ClosedByNextBrace { heading: String, line: usize },
    /// 読めない数の記述子・項目を飛ばした（0 にしない）。`text` は飛ばした行の欄を `,` で繋いだもの。
    UnreadableNumber { heading: String, text: String },
    /// シェル全体の範囲の幅の合計が上限を越える範囲の記述子を飛ばした。
    RangeTooWide { heading: String, text: String },
    /// ウェイトの欄が数でも `最小-最大` でもない（片側が数でない範囲・`u32` に入らない数を含む）ので 0 にした。`text` は欄の原文。
    WaitUnreadable { heading: String, text: String },
    /// ブレスの外の `}` だけの行・見出しの無い `{` だけの行を読み飛ばした。1 始まりの行の番号。
    StrayBrace { line: usize },
    /// collisionex の行を使わなかった、または前から求める数だけを使った（理由つき）。`text` は行の欄を `,` で繋いだもの。
    CollisionEx {
        heading: String,
        text: String,
        fault: CollisionExFault,
    },
    /// element定義のオプションの崩れ。`element` は element の番号、`text` は名指す原文。
    ElementOption {
        heading: String,
        element: u32,
        text: String,
        fault: ElementOptionFault,
    },
    /// 数字で始まるキーの行が旧書式の 3 形のどれでもないので飛ばした。`text` は行の原文。
    LegacyLine { heading: String, text: String },
    /// animation の option の行に働かせられない書き方がある（理由の列つき）。`text` は行の原文。
    AnimationOption {
        heading: String,
        text: String,
        faults: Box<[super::animation_options::AnimationOptionFault]>,
    },
    /// 10 倍した待ちが上限を越えるので上限に留めた。`text` は行の原文。
    WaitClamped { heading: String, text: String },
    /// 旧書式と新しい書式の行が混ざっている（両方読んだ）。宣言の食い違いもこの 1 件で知らせる。
    MixedFormats {
        declared: DeclaredVersion,
        legacy: SourceLine,
        modern: SourceLine,
    },
    /// `version` の宣言（無しは 0）と行の書式が食い違う（読んだ）。
    VersionMismatch {
        declared: DeclaredVersion,
        line: SourceLine,
    },
    /// `version` の値が 0・1 でないので 0 として読んだ。`text` は descript の行の原文。
    VersionUnreadable { text: String },
    /// `animation-sort` の値が `ascend`／`descend` でないので `descend` として組む。`value` は値の原文。
    UnknownAnimationSort { value: String },
    /// 後に読んだファイルが違う順を書いているので、このファイルの `animation-sort` を使わない。
    OverriddenAnimationSort,
}

/// 崩れの名指しに使う行: ブレスの見出しと行の原文。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLine {
    pub heading: String,
    pub text: String,
}

/// descriptブレスの `version` の宣言（無し・0・1）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeclaredVersion {
    #[default]
    Absent,
    Legacy,
    Modern,
}

impl DeclaredVersion {
    fn describe(self) -> &'static str {
        match self {
            DeclaredVersion::Absent => "宣言なし（0 として読む）",
            DeclaredVersion::Legacy => "`version,0`",
            DeclaredVersion::Modern => "`version,1`",
        }
    }
}

/// `collisionex` の行を使わなかった（または一部だけ使った）理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)] // #[non_exhaustive] を付けない（ShellIssue と同じ）
pub enum CollisionExFault {
    UnknownShape,
    MissingCoordinates,
    OddCoordinates,
    NotInteger,
    BadRegion,
    /// この理由だけは行を使う（前から求める数だけ）。
    ExtraFields,
}

/// element定義のオプションを使わなかった（または一部だけ使った）理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementOptionFault {
    /// `--clipping` の値が 4 つに足りない（書かれていないものとして扱う）。
    ClipTooFew,
    /// `--clipping` の値に整数として読めない欄がある（0 として読む）。
    ClipNotInteger,
    /// 使う矩形の幅か高さが 0 以下（描かない）。
    ClipEmpty,
    /// `--clipping` が 2 つ以上（最後のものを使う）。
    ClipRepeated,
    /// サーフェスを置く element定義の `--clipping`（使わずに置く）。
    NestedSurface,
    /// areka が描画に映さない欄（使わない）。
    NotDrawn,
}

impl ShellIssue {
    /// 記録の重さ（`RangeTooWide` は error、ほかは warn）。
    pub fn severity(&self) -> tracing::Level {
        match self {
            ShellIssue::RangeTooWide { .. } => tracing::Level::ERROR,
            ShellIssue::UnclosedAtEnd { .. }
            | ShellIssue::ClosedByNextBrace { .. }
            | ShellIssue::UnreadableNumber { .. }
            | ShellIssue::WaitUnreadable { .. }
            | ShellIssue::StrayBrace { .. }
            | ShellIssue::CollisionEx { .. }
            | ShellIssue::ElementOption { .. }
            | ShellIssue::LegacyLine { .. }
            | ShellIssue::AnimationOption { .. }
            | ShellIssue::WaitClamped { .. }
            | ShellIssue::MixedFormats { .. }
            | ShellIssue::VersionMismatch { .. }
            | ShellIssue::VersionUnreadable { .. }
            | ShellIssue::UnknownAnimationSort { .. }
            | ShellIssue::OverriddenAnimationSort => tracing::Level::WARN,
        }
    }

    /// 記録の文言（`surfaces.txt` の崩れとして）。
    pub fn message(&self) -> String {
        self.message_in("surfaces.txt")
    }

    /// 記録の文言（`file` は崩れの出たファイルの名前。見出しと、行の番号または欄の原文を名指す）。
    pub fn message_in(&self, file: &str) -> String {
        match self {
            ShellIssue::UnclosedAtEnd { heading, line } => format!(
                "shell: {file} の {line} 行目のブレス `{heading}` が終わりまで閉じていないので中身を読まない"
            ),
            ShellIssue::ClosedByNextBrace { heading, line } => format!(
                "shell: {file} の {line} 行目のブレス `{heading}` の `}}` が抜けているので、次の `{{` の手前で閉じた"
            ),
            ShellIssue::UnreadableNumber { heading, text } => format!(
                "shell: {file} のブレス `{heading}` の `{text}` は番号が読めないので飛ばした"
            ),
            ShellIssue::RangeTooWide { heading, text } => format!(
                "shell: {file} のブレス `{heading}` の範囲 `{text}` を足すとシェル全体の範囲の幅の合計が上限 {RANGE_WIDTH_CAP} を越えるので飛ばした"
            ),
            ShellIssue::WaitUnreadable { heading, text } => format!(
                "shell: {file} のブレス `{heading}` のウェイト `{text}` が読めないので 0 にした"
            ),
            ShellIssue::StrayBrace { line } => format!(
                "shell: {file} の {line} 行目の括弧はブレスの見出しに続かないので読み飛ばした"
            ),
            ShellIssue::CollisionEx {
                heading,
                text,
                fault,
            } => {
                let (reason, effect) = match fault {
                    CollisionExFault::UnknownShape => ("形の名前を知らない", "当たり判定にしない"),
                    CollisionExFault::MissingCoordinates => {
                        ("座標が足りない", "当たり判定にしない")
                    }
                    CollisionExFault::OddCoordinates => {
                        ("多角形の座標の数が奇数", "当たり判定にしない")
                    }
                    CollisionExFault::NotInteger => {
                        ("整数として読めない欄がある", "当たり判定にしない")
                    }
                    CollisionExFault::BadRegion => ("region の欄が不正", "当たり判定にしない"),
                    CollisionExFault::ExtraFields => ("欄が多い", "前から求める数だけを使った"),
                };
                format!(
                    "shell: {file} のブレス `{heading}` の collisionex の行 `{text}` は{reason}ので{effect}"
                )
            }
            ShellIssue::ElementOption {
                heading,
                element,
                text,
                fault,
            } => {
                let (reason, effect) = match fault {
                    ElementOptionFault::ClipTooFew => (
                        "`--clipping` の値が 4 つに足りない",
                        "その `--clipping` は書かれていないものとして扱う",
                    ),
                    ElementOptionFault::ClipNotInteger => (
                        "`--clipping` の値に整数として読めない欄がある",
                        "その値を 0 として読む",
                    ),
                    ElementOptionFault::ClipEmpty => (
                        "切り抜きの矩形の幅か高さが 0 以下",
                        "この element定義を描かない",
                    ),
                    ElementOptionFault::ClipRepeated => {
                        ("`--clipping` が 2 つ以上ある", "最後のものを使う")
                    }
                    ElementOptionFault::NestedSurface => (
                        "サーフェスを置く element定義の `--clipping` を含む",
                        "切り抜かずに置く",
                    ),
                    ElementOptionFault::NotDrawn => ("areka が描画に映さない", "使わない"),
                };
                format!(
                    "shell: {file} のブレス `{heading}` の element{element} のオプション `{text}` は{reason}ので{effect}"
                )
            }
            ShellIssue::LegacyLine { heading, text } => format!(
                "shell: {file} のブレス `{heading}` の `{text}` は旧書式の行として読めないので飛ばした"
            ),
            ShellIssue::AnimationOption {
                heading,
                text,
                faults,
            } => {
                use super::animation_options::AnimationOptionFault as F;
                let mut reasons = Vec::with_capacity(faults.len());
                let mut effects: Vec<&str> = Vec::with_capacity(faults.len());
                for fault in faults.iter() {
                    let (reason, effect) = match fault {
                        F::UnknownWord(word) => {
                            (format!("知らない語 `{word}` がある"), "その語を使わない")
                        }
                        F::EmptyWord => ("空の語がある".to_string(), "その語を使わない"),
                        F::UnclosedList => (
                            "ID の並びの括弧が閉じていない".to_string(),
                            "`exclusive` を働かせない",
                        ),
                        F::EmptyList => (
                            "ID の並びの中身が無い".to_string(),
                            "`exclusive` を働かせない",
                        ),
                        F::ListWithoutExclusive => (
                            "`exclusive` の無い行に ID の並びがある".to_string(),
                            "並びを使わない",
                        ),
                        F::UnreadableTarget(target) => (
                            format!("並びの `{target}` が ID として読めない"),
                            "その要素を飛ばす",
                        ),
                        F::ExclusiveOnBind => (
                            "着せ替えの animation の `exclusive` は ukadoc で定めが無い"
                                .to_string(),
                            "`exclusive` を働かせない",
                        ),
                        F::ExtraFields => (
                            "並びの後ろに余分な欄がある".to_string(),
                            "余分な欄を使わない",
                        ),
                    };
                    reasons.push(reason);
                    if !effects.contains(&effect) {
                        effects.push(effect);
                    }
                }
                format!(
                    "shell: {file} のブレス `{heading}` の `{text}` は{}ので{}",
                    reasons.join("・"),
                    effects.join("・")
                )
            }
            ShellIssue::WaitClamped { heading, text } => format!(
                "shell: {file} のブレス `{heading}` の `{text}` は 10 倍した待ちが上限を越えるので上限に留めた"
            ),
            ShellIssue::MixedFormats {
                declared,
                legacy,
                modern,
            } => format!(
                "shell: {file} は旧書式の行（ブレス `{}` の `{}`）と新しい書式の行（ブレス `{}` の `{}`）が混ざっているので両方読んだ（版の宣言は{}）",
                legacy.heading,
                legacy.text,
                modern.heading,
                modern.text,
                declared.describe()
            ),
            ShellIssue::VersionMismatch { declared, line } => format!(
                "shell: {file} の版の宣言（{}）とブレス `{}` の `{}` の書式が食い違うが読んだ",
                declared.describe(),
                line.heading,
                line.text
            ),
            ShellIssue::VersionUnreadable { text } => format!(
                "shell: {file} の descript の `{text}` は version の値が 0・1 でないので 0 として読んだ"
            ),
            ShellIssue::UnknownAnimationSort { value } => format!(
                "shell: {file} の animation-sort の値 `{value}` が ascend／descend でないので descend として組む"
            ),
            ShellIssue::OverriddenAnimationSort => format!(
                "shell: {file} の animation-sort は、後に読んだファイルが違う順を書いているので使わない"
            ),
        }
    }
}

/// 旧書式の読みと版の宣言の崩れの重さと文言を固定する兄弟テスト。
#[cfg(test)]
#[path = "model_format_issue_tests.rs"]
mod format_issue_tests;
