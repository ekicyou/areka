# 設計書: balloon-font-file

## Overview

**Purpose**: `font.name` と `\f[name,…]` に書いたフォントファイルを読み、そのフォントで台詞を描く。

**Users**: フォントを同梱するバルーンとゴーストの作者。台詞を読む利用者がすることは無い。

**Impact**: 今の areka は `.ttf`・`.otf`・`.ttc` の候補を読み飛ばす。読み飛ばす所（`draw_catalog.rs` の `face_for`）を「探して読む」に替え、選んだ書体に「どのフォント集の書体か」を持たせる。名前の候補の引き方は変えない。

この文書は文書だけのウェーブで書いた。Windows での組み立て・テスト・測定はしていない。確かめたのは、コードの読み取り、Microsoft の文書、束縛の生成、「読む段と組む段」の呼び出しの型検査（後の 2 つは Linux で実行）の 4 つである。Windows でしか分からない事は「最初に測ること」に、仮の答えと「外れたら直す所」を書いた。

コードの行番号は `e563434` のもの。2026-12-23 の `origin/main`（`a083c2d`）で、この spec が触る crate の差分は `areka-runtime/src/special_name.rs` の 1 行だけだった。実装の時は名前で探し直す。

この文書で足す語（ほかは `requirements.md` の語を使う）:

- **フォントの置き場**: 新しい型 `FontFiles`。探す場所の順・読んだフォント・警告の覚えを持つ。普通のバルーン用と箱用の 2 つがある。
- **描き手**: 文字の場所（普通のバルーン・箱）ごとの描画の部品一式 `ActorRender`。拡大率の変化などで作り直される。
- **台帳**: 今ある型 `FontCatalog`。候補の列を順に試して書体を 1 つ選ぶ。描き手ごとに 1 つある。
- **フォント集**: DirectWrite の `IDWriteFontCollection`。

### Goals

- 普通のバルーン・箱・`\f[name,…]` のどれでも、ファイルの候補が同じ 1 つの道で書体になる。
- 計測・描画・`char_width` が、必ず同じフォント集の同じ書体を使う。
- 切り替えと読み直しで、前のフォントと前の探す場所が残らない。
- 使用中のフォントファイルを、作者と更新がいつでも書き換えられる。

### Non-Goals

- フォントのインストール、ネットワークからの取得、メニューのフォント。
- 文字の層がフォントを先に読む仕組み。測った結果が悪かったときの足し方だけを決めておく。
- `.ttc` の書体や可変フォントの太さを選ぶ書き方。

## Boundary Commitments

### This Spec Owns

- フォントの置き場 `FontFiles`: 探す・読む・確かめる・覚える・捨てる。
- 書体 `FontFace` の「どのフォント集か」の欄と、それを書式・区間・控えの鍵へ届ける所。
- 普通のバルーンの探す場所を、結線から文字の層へ渡す道。
- フォルダの中の相対パスだけを認める共通の関数（今はカーソルが持つ決まりの置き場所を移す）。
- 試験用のフォントを組み立てる部品。

### Out of Boundary

- 箱の探す場所の順（`box_font_search_dirs`）。今のまま使う。
- 候補の列を作る所（`draw.rs` の `font.name` の分割、`look.rs` の `apply_name`）。
- 縦書きの字形の選び方・組版（`create_line_layout`）。
- 色つきの字形の絵の覚え（`emo-text-color-glyph-reuse`）。
- `number.font.name` など 3 つの欄を読み始めること。表示を作る spec が行う。

### Allowed Dependencies

- `areka-emo-text` → `areka-sakura`（今ある依存）・DirectWrite（束縛の指示書へ足す）。
- `areka-runtime` → `areka-emo-text`・`areka-sakura`（今ある依存）。
- テストだけ: `areka-emo-text`・`areka-runtime`・`areka` → 新しい `test-font-kit`、`areka-emo-text` → `temp-path-kit`。
- 外部のクレートは足さない。`areka-emo-text` から `areka-runtime`・`areka-ghost` へは依存しない。`TalkMeta` は使わない（要件討議の 9）。

### Revalidation Triggers

- `FontFace` の欄か、`FontCatalog` の公開の口が変わる。
- `TextLayerRuntime` がゴーストの起動ごとに新しくなる、という前提が変わる。
- 台本を実行するゴーストと、バルーンを表示しているゴーストが別になる。
- スコープごとに違うバルーンのフォルダを使えるようになる（今はゴーストに 1 つ）。
- `ghost/master` の決め方が変わる（`master-folder-resolve`）。この spec は `MountModel` の `shiori.dir` を受け取るだけなので、値の出どころが変われば自動で従う。

## Architecture

### Existing Architecture Analysis

- 名前から書体を決める所は `FontCatalog` 1 つである。計測器 `DWriteMetrics` と描画器 `ViewboxExecutor` が同じ台帳を共有する（`actor_decoration.rs:70-72`）。
- 書式を作る所は `try_create_format`（`draw.rs:387`）1 つで、フォント集に `None`（インストール済みの集まり）を渡す。
- 区間の書体を焼く所は `apply_font_ranges`（`viewbox_draw_decoration.rs:181`）1 つで、家族名が違うときだけ `SetFontFamilyName` を呼ぶ。
- 台帳は描き手と一緒に作り直される。台帳に読んだフォントや警告の覚えを持たせると、拡大率が変わるたびに読み直しと同じ警告が起きる。
- `char_width` は文字の層の外（`balloon_props_install.rs:167`）で、自分用の台帳を作って測る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Attach[run_attach_phase] --> Runtime[TextLayerRuntime]
    Switch[finish_balloon] --> Runtime
    Boxes[ShellBoxAssets hand_to] --> Runtime
    Runtime --> BalloonFiles[FontFiles for balloon]
    Runtime --> BoxFiles[FontFiles for boxes]
    BalloonFiles --> Catalog[FontCatalog per render]
    BoxFiles --> Catalog
    Catalog --> Face[FontFace with FontFile]
    Face --> Format[try_create_format]
    Face --> Ranges[apply_font_ranges]
    Face --> Cond[ProbeCond]
    BalloonFiles --> Measure[MeasureTools char_width]
    Files[folder_path candidate_paths] --> BalloonFiles
    Files --> BoxFiles
    Files --> Cursor[shell cursor files]
```

依存の向きは、`folder_path`（areka-sakura）→ `draw_font_files` → `draw_catalog` → `draw`・`draw_metrics`・`viewbox_draw*` → `actor*` → areka-runtime の順で、左へ戻らない。

### 設計の決定

| # | 決めたこと | 理由 |
|---|---|---|
| D1 | areka がファイルを読み、中身をメモリから DirectWrite へ渡す（`IDWriteInMemoryFontFileLoader`） | 読み終えた時点でファイルを閉じるので、上書き・削除を妨げない（7.5・7.6）。読み取りの失敗と形式の失敗もログで分かれる。パスを渡す読み方は、ファイルをつかむかどうかが文書に無い |
| D2 | 1 ファイルにつき、書体が 1 つだけのフォント集を 1 つ作る | `.ttc` で必ず先頭の書体になる（4.6）。同じ家族名のファイルが 2 つあっても混ざらない（4.3） |
| D3 | `FontFace` が自分のフォント集を持つ | 書式を作る関数の引数が増えない。フォント集の渡し忘れはエラーにならず別の書体で出るので、書体と一緒に必ず届く形にする |
| D4 | 置き場は作った後に探す場所を変えない。切り替えと読み直しでは、置き場ごと新しい物に替える | 捨て忘れが起きない。古い描き手は古い置き場を持ったまま片付き、新しい描き手は新しい置き場だけを見る |
| D5 | 置き場は `TextLayerRuntime` が普通のバルーン用と箱用に 1 つずつ持つ | 警告を「それぞれで 1 度」にする要件 6.4 と、片方だけを捨てる要件 7.1・7.2 に合う |
| D6 | 読めた結果も読めなかった結果も、置き場が候補ごとに覚える | 警告が自動的に 1 度になる。読み直すまで前の中身で描く（7.6） |
| D7 | 全滅の警告の覚えも、台帳から置き場へ移す | 台帳に残すと、描き手の作り直しと複数のキャラクターで同じ警告が増える（6.4） |
| D8 | ファイルは最初に使うときに UI スレッドで読む。読む段と組む段を別の関数にする | 台本が使わない `\f[name,…]` と箱のファイルを読まない（普通のバルーンの `font.name` は、`char_width` の計測が全部の面の分を先に読む）。遅かったときに、読む段だけを別のスレッドへ移せる（「読む時期」） |
| D9 | 装置の作り直しでは置き場を捨てない | DirectWrite の物は描画の装置に属さない。読み直すと、要件 7.6 の「読み直すまで前の中身」が崩れる |

### Technology Stack

| 層 | 使う物 | 役割 |
|---|---|---|
| 文字の描画 | DirectWrite（`IDWriteFactory5` まで・Windows 11 には必ず在る） | メモリのフォントからフォント集を作る |
| 束縛 | `crates/tool-bindings/src/areka-emo-text.txt` と、新しい `areka-emo-text.font_files.txt` | 行の書式の関数は前者へ、フォントを読む関数は後者へ分けて生成する |
| テスト | 新しい `test-font-kit`（標準ライブラリだけ） | フォントの中身をバイト列で組み立てる |

## File Structure Plan

### 新しいファイル

```
crates/areka-sakura/src/
├── folder_path.rs               # フォルダの中の相対パスだけを認めて、候補のパスを並べる
└── folder_path_tests.rs         # カーソルの側のテストを移し、`/`・`\`・`C:a.ttf` を足す
crates/areka-emo-text/src/
├── draw_font_files.rs           # FontFiles・FontFile・読む段・組む段
├── draw_font_files_tests.rs     # 探す順・壊れた物・.ttc・可変・警告の回数・上書きと削除
├── draw_font_files_look_tests.rs    # 字形と送り幅・同じ名前の別のフォント・太字と斜体・縦書き・無い字
├── actor_fonts.rs               # TextLayerRuntime の置き場の入れ替えと読み口、SharedFonts
└── actor_fonts_tests.rs         # 切り替え・箱・拡大率・装置の作り直し
crates/test-font-kit/
├── Cargo.toml                   # publish = false・依存なし
└── src/{lib.rs, tables.rs, lib_tests.rs}   # 組み立ての口・表の書き出し・バイト列の検査
crates/areka-runtime/src/
├── balloon_font_dirs.rs         # 普通のバルーンの探す場所（BalloonFontDirs）
└── balloon_font_dirs_tests.rs
crates/areka/src/runtime_tests/frame/switch_font_tests.rs   # 切り替えと読み直しの通し
```

emo-text の新しい 5 つは `draw`・`actor` の子として `#[path]` でつなぎ、`lib.rs` の `SOURCES_OUTSIDE_THE_PURE_SCAN` に載せる。`PURE_SOURCES` の数 122 は変えない。

### 変えるファイル

| ファイル（今の行数） | 変更 |
|---|---|
| `emo-text/src/draw_catalog.rs`（382） | `FontFace` に `file` の欄。`face_for` のファイルの枝。`with_files` の口。全滅の警告の覚えを置き場へ移す。モジュールの説明の「読み込まず」を直す |
| `emo-text/src/draw.rs`（518） | 子モジュールの宣言と再輸出。`try_create_format` が書体のフォント集を渡す |
| `emo-text/src/draw_metrics.rs`（735） | `DWriteMetrics::with_font_files` を足す。`new` は空の置き場で呼ぶ。`probe_formats` の宣言を `fonts` より前へ移す |
| `emo-text/src/draw_probe_cache.rs`（533） | `ProbeCond` に読み込みの番号。重みの定数 144 を欄の分だけ増やす |
| `emo-text/src/viewbox_draw_decoration.rs`（397） | `apply_font_ranges` がフォント集も焼く |
| `emo-text/src/actor.rs`（888） | 欄 `balloon_fonts` を足し、`box_font_dirs` を `box_fonts` に替える（+4 行ほど） |
| `emo-text/src/actor_box.rs`（582） | `set_box_layout` が箱の置き場を新しくする。`box_font_dirs()` は置き場の探す場所を返す。TODO の注記を消す |
| `emo-text/src/actor_decoration.rs`（360）・`actor_present.rs`（962） | `build_actor_render` の `probes` の引数を `SharedFonts` に替える |
| `emo-text/src/bindings.rs`・新しい `bindings_font_files.rs`・`lib.rs`・`Cargo.toml` | 作り直した束縛・非公開の `mod bindings_font_files;` と一覧・テストの依存 |
| `tool-bindings/src/areka-emo-text.txt`・新しい `areka-emo-text.font_files.txt`・`main.rs`（指示書の一覧に 1 行） | 「束縛の指示書」 |
| `areka-sakura/src/lib.rs`（54） | `pub mod folder_path;` |
| `areka-runtime/src/shell_cursor_table.rs`（354）・`shell_cursor_assets.rs`・`shell_cursor_table_tests.rs` | `candidate_paths` を消し、`areka_sakura::folder_path` の物を呼ぶ |
| `areka-runtime/src/assets.rs`（702） | `ShellAssets` に `ghost_master`、`BootAssets` に `balloon_fonts` の欄 |
| `areka-runtime/src/lib.rs`（787） | `BootAssets` の欄の受け渡しと `mod` |
| `areka-runtime/src/frame/wiring.rs`（451） | `RuntimeWiring` に `balloon_fonts`（`RuntimeWiring::new` が資産から写す） |
| `areka-runtime/src/frame/attach.rs`（577）・`frame/switch.rs`（937） | 装着と `finish_balloon` が普通のバルーンの置き場を入れ替える |
| `areka-runtime/src/frame/balloon_props_install.rs` | `MeasureTools` が置き場を受け取る |
| `areka-runtime/Cargo.toml`・`areka/Cargo.toml` | テストの依存（`areka` は、`switch_font_tests.rs` をつなぐ `mod` の宣言も足す） |
| 台帳 2 つ・`doc/compat-architecture.md`・`.kiro/steering/structure.md` | 「文書」。`structure.md` には `test-font-kit` の節を足す |

`actor_present.rs` は、`emo-text-color-glyph-reuse` が 8 行ほど足す予定である。この spec は行数を増やさない。

欄が増えて書き足すテストの支え: `BootAssets { … }` は `areka-input/src/balloon_test_support.rs:94`・`areka-runtime/src/frame_test_support.rs:61`・`areka/src/runtime_tests/spine.rs:502`、`ShellAssets { … }` は `skin_facts_copy_tests.rs:56`・`switch_tests.rs:152`、`FontFace { … }` は `draw_catalog_tests.rs`・`draw_metrics_styled_tests.rs:561`（996 行。足せるのは 4 行まで）・`viewbox_draw_decoration_face_tests.rs`。ほかに、`build_actor_render` を直に呼ぶ `actor_decoration_tests.rs:369` と、`BootAssets` をほどく `areka/src/runtime_tests/spine.rs:448` も直す。

## System Flows

### 候補 1 つを書体にするまで

```mermaid
graph TB
    Start[candidate] --> IsFile{font file name}
    IsFile -->|no| Name[family name then GDI name]
    IsFile -->|yes| Memo{remembered in FontFiles}
    Memo -->|yes| Answer[same answer]
    Memo -->|no| Path{inside folder}
    Path -->|no| Outside[warn outside]
    Path -->|yes| Dirs[try each folder in order]
    Dirs --> Load{read and build}
    Load -->|ok| Loaded[remember font]
    Load -->|broken| Broken[warn unreadable and try next folder]
    Broken --> Dirs
    Dirs -->|no file anywhere| Missing[warn not found]
    Outside --> None[remember none and next candidate]
    Missing --> None
    Dirs -->|only broken files| None
```

- 前の候補が当たれば、後ろのファイルは探しも読みもせず、警告も出さない（3.1・3.2）。
- 縦書きか横書きかは、この流れに入らない（5.3）。

### バルーンの切り替えと読み直し

```mermaid
sequenceDiagram
    participant S as run_switch_phase
    participant R as TextLayerRuntime
    participant M as MeasureTools
    participant T as run_text_scale_phase
    participant P as present_frame
    S->>R: replace_balloon_fonts new dirs
    R->>R: retire balloon renders
    S->>M: char_width with new FontFiles
    T->>R: refresh_actor_scale with new slot
    P->>R: discard retired renders
    P->>R: build renders with new FontFiles
    Note over R: old FontFiles drops with last render
```

`finish_balloon` は切り替えと読み直しの両方が通る。同じフォルダの読み直しでも置き場を新しくするので、ファイルの今の中身と、増えたファイルが使われる（7.4）。

## Components and Interfaces

| Component | 層 | 役割 | Requirements | 主な依存 |
|---|---|---|---|---|
| `folder_path::candidate_paths` | areka-sakura | 相対パスの確かめと候補のパス | 2.3, 2.5 | — |
| `FontFiles`・`FontFile` | emo-text COM 層 | 探す・読む・覚える・捨てる | 1.4, 2.1〜2.7, 4.1, 4.3, 4.6, 4.7, 6.1〜6.5, 7.4〜7.6 | DirectWrite（P0） |
| `FontCatalog`・`FontFace` | emo-text COM 層 | 候補を順に試し、フォント集つきの書体を返す | 1.1〜1.3, 1.5, 3.1〜3.6, 4.2, 5.3 | `FontFiles`（P0） |
| 書式・区間・控え | emo-text COM 層 | 選んだ書体で測り、描く | 4.3〜4.5, 5.1, 5.2 | `FontFace`（P0） |
| `TextLayerRuntime` の置き場 | emo-text | 置き場 2 つの持ち主 | 6.4, 7.1〜7.4, 8.1 | — |
| `BalloonFontDirs` と結線 | areka-runtime | 普通のバルーンの探す場所を渡す | 2.1, 7.1, 7.3 | `TextLayerRuntime`（P0） |
| `MeasureTools` | areka-runtime | `char_width` を同じフォントで測る | 4.4, 6.4 | `FontFiles`（P0） |
| `test-font-kit` | テスト専用 | 試験用のフォント | 9.1〜9.4 | — |

### areka-sakura

#### folder_path

```rust
/// `name` を `dirs` それぞれの下のパスにして、同じ順で返す。フォルダの外を指しうる名前
/// （絶対パス・ドライブ名付き・区切りから始まる・`..` を含む）は `None`。
pub fn candidate_paths(name: &str, dirs: &[impl AsRef<Path>]) -> Option<Vec<PathBuf>>;
```

- 今の `shell_cursor_table.rs:337` の中身をそのまま移す。呼び手は、カーソル（`shell_cursor_assets.rs:146`）と `FontFiles` の 2 つになる。
- `areka-sakura` に置くのは、`areka-emo-text` と `areka-runtime` の両方が今も依存しているためである。隣の `talk_path::resolve` は絶対パスを認めるので使わない。
- 在る無しは確かめない。サブフォルダの中も探さない（2.4）。

### areka-emo-text: 読んで覚える

#### FontFiles

```rust
/// フォントファイルの置き場（探す場所の順・読んだフォント・警告の覚え）。
pub struct FontFiles {
    dirs: Vec<PathBuf>,
    loader: RefCell<Option<Rc<RegisteredLoader>>>,
    fonts: RefCell<HashMap<String, Option<FontFace>>>,
    all_missing: RefCell<BTreeSet<Vec<String>>>,
}

impl FontFiles {
    /// 探す場所の順だけを持つ空の置き場（ファイルにも DirectWrite にも触らない・失敗しない）。
    pub fn new(dirs: Vec<PathBuf>) -> Rc<FontFiles>;
    pub fn dirs(&self) -> &[PathBuf];
    /// ファイルの候補 1 つを書体にする。`candidate` は前後の空白を取った物。2 度目からは覚えた答えを返す。
    pub(super) fn face(&self, factory: &IDWriteFactory2, candidate: &str) -> Option<FontFace>;
    /// 候補の列の全滅を初めて知らせるときだけ真。
    pub(super) fn first_all_missing(&self, candidates: &[String]) -> bool;
}

/// 読んだフォント 1 つ（書体が 1 つだけのフォント集と、読み込みの番号）。
#[derive(Clone)]
pub struct FontFile(Rc<LoadedFont>);

struct LoadedFont {
    id: u64,
    path: PathBuf,
    collection: IDWriteFontCollection,
    _loader: Rc<RegisteredLoader>,
}

/// 工場へ登録した読み込み器。落ちるときに登録を外す。
struct RegisteredLoader { factory: IDWriteFactory5, loader: IDWriteInMemoryFontFileLoader }
```

**読む段と組む段**

```rust
/// ファイルの中身を全部読む（DirectWrite に触らない・どのスレッドからも呼べる）。
fn read_font(path: &Path) -> Result<Vec<u8>, FontFileError>;
/// 中身から先頭の書体だけのフォント集を作る（UI スレッド）。
fn build_font(loader: &Rc<RegisteredLoader>, path: &Path, bytes: &[u8]) -> Result<FontFace, FontFileError>;

#[derive(Debug, thiserror::Error)]
enum FontFileError { Read(std::io::Error), Unsupported, TooLarge, DirectWrite { step: &'static str, hresult: i32 } }
```

`build_font` は次の順に確かめ、1 つでも失敗したら「読めない」とする。

1. 大きさが `u32` に収まる。
2. `CreateInMemoryFontFileReference` に `ownerObject` なしで渡す。DirectWrite が中身を複製するので、`bytes` は呼び出しの後に捨てる。
3. `Analyze` が「対応する形式で、書体が 1 つ以上ある」と答える。
4. `CreateFontFaceReference`（ファイル・書体の番号 0・`DWRITE_FONT_SIMULATIONS_NONE`）。`.ttc` は先頭の書体、可変フォントは既定の形になる（4.6・4.7）。
5. `CreateFontFace` が成功する。太さ・幅・斜体は、この書体の `GetWeight`・`GetStretch`・`GetStyle` から読む（4.1）。フォント集の家族から読まないのは、DirectWrite が作る太字や斜体が家族の列に混ざりうるためである。
6. `AddFontFaceReference2` → `CreateFontSet` の書体の数が 1。
7. `CreateFontCollectionFromFontSet` でフォント集にし、0 番の家族の `GetFamilyNames` の先頭を家族名にする。ファイル名からは推測しない。

**決まり**

- 読み込みの番号 `id` は、プロセスで 1 つの増える数から取り、使い回さない。番地を鍵にすると、捨てた後に同じ番地が使われて取り違える。
- `FontFile` の `PartialEq` は `id` で比べる。`Debug` は番号とパスだけを出す。
- 読み込み器は置き場に 1 つで、最初のファイルを読むときに作って登録する。Microsoft の文書は「使っている間は登録を保ち、使い終わったら外す」と定める。`FontFile` も `Rc` で読み込み器を持つので、置き場が先に落ちても、`FontFile` が残る間は登録が外れない。
- ただし、書式・行の TextLayout・`IDWriteFontFace` は `Rc` を持たない。登録を外した後も、次の 2 つが前のフォントの物を持ち続ける。⑴ `DWriteMetrics` の `probe_formats`（`fonts`・`bound_face` より後に宣言されているので、後から片付く）。`probe_formats` の宣言を前へ移して、先に片付ける。⑵ `emo-text-color-glyph-reuse` の字の絵の覚えが持つ `IDWriteFontFace`。登録を外した後の使用・比較・解放がどうなるかは文書に無いので、M8 で測る。
- 登録を外せなかったときは、`warn!`（`reason = "unregister_failed"`・`hresult`）を残して続ける。
- 同じファイルを `a.ttf` と `A.TTF` のように違う綴りで書くと、2 回読む。綴りをそろえる処理は足さない。
- フォントファイルが見つかったかは `Path::is_file` で決める。同じ名前のフォルダは「無い」とする。

#### 記録

| いつ | 段 | 欄 | 回数 |
|---|---|---|---|
| 読めた | `info!` | `reason = "loaded"`・`candidate`・`path`・`family`・`bytes`・`elapsed_ms` | 置き場ごと・候補ごとに 1 度 |
| 読まない場所を指している（2.5） | `warn!` | `reason = "outside"`・`candidate`・`searched` | 同上 |
| どこにも無い（6.1） | `warn!` | `reason = "not_found"`・`candidate`・`searched`（探した場所の列） | 同上 |
| 開けない・フォントでない（6.2） | `warn!` | `reason = "unreadable"`・`candidate`・`path`・`error` | 同上。場所ごとに 1 件 |
| 候補の全滅（3.4） | `warn!` | `candidates` | 置き場ごと・候補の列ごとに 1 度 |

- 6.3 の 3 つは `reason` の値と文の両方で見分ける。壊れたファイルが見つかったときは、「どこにも無い」を重ねて出さない。
- 全滅の警告は、名前だけの列でも置き場ごとに 1 度になる。今は描き手を作り直すたびに出るので、件数は減る。選ばれる書体は変わらない（3.6）。

### areka-emo-text: 選んで届ける

#### FontFace と FontCatalog

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    pub family: String,
    pub weight: i32,
    pub stretch: i32,
    pub style: i32,
    /// どのファイルの書体か（`None` はインストール済みの書体）。
    pub file: Option<FontFile>,
}

impl FontFace {
    /// 書式へ渡すフォント集（`None` はインストール済みの集まり）。
    pub(crate) fn collection(&self) -> Option<&IDWriteFontCollection>;
}

impl FontCatalog {
    pub fn new<T: Interface>(factory: &T) -> Result<FontCatalog, TextLayerError>;   // 空の置き場で with_files を呼ぶ
    pub fn with_files<T: Interface>(factory: &T, files: Rc<FontFiles>) -> Result<FontCatalog, TextLayerError>;
    /// 区間へ焼くフォント集（ファイルの書体はその物・ほかはインストール済みの集まりそのもの）。
    pub(crate) fn collection_for<'a>(&'a self, face: &'a FontFace) -> Option<&'a IDWriteFontCollection>;
}
```

- `face_for`・`face_or`・`face_or_default`・`pick`・`family_for` の引数と戻り値は変えない。
- `face_for` は、候補の前後の空白を取った文字列が `is_font_file` のときだけ `FontFiles::face` を呼ぶ。名前の候補には、書かれたままの文字列を渡す（2.7・3.6）。
- ファイルに入っている家族名は、名前の候補の引き先に足さない（3.5）。
- 台帳は工場を 1 つ持つ。偽の集まりを使うテストの口 `with_faces` は、空の置き場を持つ。偽の家族名と本物のファイルを混ぜる試験のために、工場と置き場も渡せるテスト専用の口を 1 つ足す。
- `FontCatalog::new` の呼び手（`draw_metrics.rs:128` と `viewbox_draw.rs:172` と、テスト）は直さない。本番の `build_actor_render` だけを `with_files` に替える。

#### 書式・区間・控えの鍵

| 所 | 変更 |
|---|---|
| `try_create_format`（`draw.rs:387`） | `CreateTextFormat` の 2 つめに `face.collection()` を渡す。引数と、2 つの呼び手（`draw.rs:368`・`draw_metrics.rs:301`）は変わらない |
| `text_format`・`create_text_format` | 変更なし。`ResolvedFont.face` がフォント集を連れてくる |
| `apply_font_ranges`（`viewbox_draw_decoration.rs:181`・呼び手は `viewbox_draw_render.rs:422`） | `face.file != bound.file` のとき、`SetFontCollection(collection_for(face))` と `SetFontFamilyName` の両方を呼ぶ。同じなら今のまま |
| `measure_font_metrics`（`draw_metrics.rs:551`） | 変更なし。書式の `GetFontCollection` から引く |
| `ProbeCond`（`draw_probe_cache.rs:70`） | `file: Option<u64>`（読み込みの番号）を足す |
| `FontKey`・`FormatKey`・行の覚え | 変更なし。描き手の中だけの鍵で、置き場が替わるときは描き手ごと捨てる |
| 字の走りを描く所・色つきの字形・下線 | 変更なし。行の TextLayout が渡す `fontFace` を使う |

- 区間の変更は両方向に効く。バルーンがインストール済みの書体で区間がファイルのとき、区間へファイルのフォント集を焼く。バルーンがファイルで区間が `\f[name,メイリオ]` のとき、区間へインストール済みの集まりを焼く。後の方を焼かないと、ファイルのフォント集からメイリオを探して見つからない。
- 家族名が同じでも `file` が違えば焼く。同じ名前の別のフォントを取り違えない（4.3）。
- 太字と斜体は今の `weight_with`・`style_with` をそのまま使う（4.2）。書体が 1 つのフォント集では、DirectWrite が線を太らせた字と傾けた字になる見込みである。可変フォントでも、太さの軸は使わない。
- 控え `ProbeCache` はバルーンを替えても残る。番号は使い回さないので、前のフォントの幅は当たらない。残った件は、今ある上限の仕組みが捨てる。

#### 代わりの書体（4.5）

書式と区間に、代わりの書体の一覧を渡さない。DirectWrite は、渡さなければシステムの一覧を使う。独自のフォント集でも同じかは測る（M3）。

#### 縦書き（5.1・5.2）

`create_line_layout` は変えない。縦書き用の字形は、書体の持つ `vert` を DirectWrite が当てる今の作りに任せる。areka には標準ゴシックへ差し替える処理が無く、足さない。

### areka-emo-text: 置き場の持ち主

```rust
/// 描き手を作るときに渡す、場所をまたいで共有する物。
pub(super) struct SharedFonts { pub probes: Rc<ProbeCache>, pub files: Rc<FontFiles> }

impl TextLayerRuntime {
    /// 普通のバルーンの置き場を新しくし、普通のバルーンの描き手を全部引退させる。
    /// 装着・切り替え・読み直しの結線が、バルーンの値を入れる前に 1 度呼ぶ。
    pub fn replace_balloon_fonts(&mut self, dirs: Vec<PathBuf>);
    pub fn balloon_fonts(&self) -> Rc<FontFiles>;
    pub fn box_fonts(&self) -> Rc<FontFiles>;
    pub(super) fn shared_fonts(&self, place: &PlaceKey) -> SharedFonts;
}
```

**寿命**

| 出来事 | 普通のバルーンの置き場 | 箱の置き場 | 呼ぶ所 |
|---|---|---|---|
| ゴーストの起動・切り替え・読み直し | 新しい | 新しい | `TextLayerRuntime` ごと作り直し、装着の相が入れる |
| バルーンの切り替え・読み直し | **新しい** | 残す | `finish_balloon` → `replace_balloon_fonts` |
| シェルの切り替え・読み直し | 残す | **新しい** | `finish_shell` → `hand_to` → `set_box_layout` |
| スコープの追加・削除 | 残す | 残す | 何も呼ばない |
| 拡大率・画面の大きさの変化、`\s` での箱の付け直し | 残す | 残す | 描き手だけを作り直す |
| 装置の作り直し | 残す | 残す | 描き手だけを作り直す（D9） |

- 引退させた描き手は、今ある列 `retired_renders` に入れる。次の `present_frame` の頭が、差し込み口から外して片付ける。再追従（`actor_attach.rs:407`）と同じ道である。
- `replace_balloon_fonts` が自分で描き手を引退させるのは、再追従が違いに気付くことに頼らないためである。今は差し込み口の entity が必ず新しくなるので気付くが、その前提が崩れると、前のフォントのまま描き続ける。
- 置き場を替えた後に新しいバルーンの表示が失敗すると、次の提示が無くなった差し込み口へ描き手を付けようとして `error!` が 1 件増える。同じ失敗は今ある `surface_failed` の印が抑え、描画は止まらない。
- 箱の描き手は、`set_box_layout` が今も全部捨てている。
- 両方の置き場から同じゴーストのフォルダのファイルを使うと、2 つの置き場がそれぞれ読む。バルーンだけの読み直しでは、普通のバルーンが使うゴーストのフォルダのフォントも読み直される（7.4 が許す動き）。
- 装置の作り直しの後は、新しい工場で作る書式に、前の工場で作ったフォント集を渡す。`RegisteredLoader` が前の工場を持ち続ける（M4）。

### areka-runtime: 探す場所を渡す道

```rust
/// 普通のバルーンのフォントを探すフォルダ（バルーンのフォルダ → ゴーストの master のフォルダ）。
#[derive(Clone, Default)]
pub struct BalloonFontDirs { pub balloon: PathBuf, pub ghost_master: PathBuf }
impl BalloonFontDirs {
    /// 探す順。空のパスは入れない（空のまま使うと、今の作業フォルダを探してしまう）。
    pub fn search_order(&self) -> Vec<PathBuf>;
}
```

| 段 | 何をするか |
|---|---|
| 起動 | `build_shell_assets` が `model.shiori.dir` を `ShellAssets::ghost_master` に入れ、`build_boot_assets_with_shell` が `balloon_root` と合わせて `BootAssets::balloon_fonts` にする |
| 装着 | `run_attach_phase` が、`boxes.hand_to` の隣（スコープの繰り返しの前）で `replace_balloon_fonts` を 1 度呼ぶ。`RuntimeWiring::new` は同じ値を `wiring.balloon_fonts` に写しておく |
| スコープの追加 | 同じ `TextLayerRuntime` を使うので、渡す物は無い（`char_width` は `scope_add.rs:452` が同じ `attach_scope` を通して測る） |
| バルーンの切り替え・読み直し | `finish_balloon` が、スコープの繰り返しの前に `wiring.balloon_fonts.balloon` を `target.dir` に替え、`replace_balloon_fonts` を呼ぶ。`char_width` の計測より前でなければならない |
| シェルの切り替え・読み直し | 今の `font_dirs` の道のまま |

`ghost/master` のパスは組み立て直さず、`MountModel` の値を運ぶ。

#### MeasureTools

`install_scope_props`（呼び手は `attach.rs`・`switch.rs`）は、`wiring.runtime` から `balloon_fonts()` を取って `MeasureTools::advance` へ渡す。`make_tool` は `DWriteMetrics::new` の代わりに次を呼ぶ。

```rust
pub fn with_font_files<T: Interface>(factory: &T, font: &ResolvedFont, mode: WritingMode,
    config: &TextLayerConfig, files: Rc<FontFiles>) -> Result<DWriteMetrics, TextLayerError>;
```

- 描くのと同じ置き場なので、同じ書体で測り、ファイルも警告も 1 度で済む（4.4・6.4）。
- `DWriteMetrics::new` は、テストと example のために残す。「本番の呼び手は 0」という注記は、この変更で正しくなる。
- `char_width` は、今も全部のスコープの全部の面について測る（`balloon_props_install.rs:109` の `install_derived`）。そのため、普通のバルーンの `font.name` のファイルは、まだ表示していない面の分も、台詞の前（装着か切り替えの中）に UI スレッドで読まれる。同じ候補は置き場が覚えるので、読むのは違うファイルの数だけである。台詞の途中で読むのは、箱の `font.name` と `\f[name,…]` の分だけになる。

### 後の機能が使う口（8.1・8.2）

`number.font.name` などを表示する spec は、次の 2 行で同じ決まりを使う。

```rust
let fonts = FontCatalog::with_files(factory, runtime.balloon_fonts())?;
let picked = fonts.pick(&resolved_number_font);
```

- `balloon_fonts()` の値を長く持つときは、`Rc::ptr_eq` で今の置き場と比べ、違えば作り直す。
- `text-ruby` は、親の文字と同じ場所の台帳（`ActorRender` が共有する `Rc<FontCatalog>`）を使う。新しい口は要らない。
- この spec は 3 つの欄を読まない。欄を読むコードが今も無いので、警告も出ない。

### テスト専用: test-font-kit

```rust
pub struct FontSpec { /* 家族名（英語と日本語）・太さ・幅・斜体・字の列 */ }
pub struct GlyphSpec { pub ch: char, pub advance: u16, pub rect: [i16; 4], pub vertical_rect: Option<[i16; 4]> }
pub fn build(spec: &FontSpec) -> Vec<u8>;                  // TrueType 1 つ
pub fn build_collection(specs: &[FontSpec]) -> Vec<u8>;    // .ttc
pub fn build_variable(spec: &FontSpec, range: (i16, i16, i16)) -> Vec<u8>;   // 太さの軸（最小・既定・最大）
pub fn truncated(bytes: &[u8], keep: usize) -> Vec<u8>;    // 途中で切れたファイル
```

- 字形は塗った四角 1 つにする。位置・大きさ・送り幅を字ごとに変え、画素と幅の両方で見分ける。
- 書く表は `cmap`・`glyf`・`head`・`hhea`・`hmtx`・`loca`・`maxp`・`name`・`OS/2`・`post`。縦書き用の字形があるときは `GSUB` の `vert`、可変フォントのときは `fvar` と `gvar` を足す。
- `temp-path-kit` と同じく `publish = false`・依存なしで、`[dev-dependencies]` からだけ引く。フォントのファイルはリポジトリに置かないので、ライセンスの表記は要らない（9.3 の条件に当たらない）。配布の zip は決まったファイルだけを入れるので、試験用の物は入らない（9.4）。

### 束縛の指示書

`CreateFontFaceReference` と `AddFontFaceReference` は、同じ名前の関数が 2 つずつ生成され、名前では片方に絞れない。`tech.md` の「`--filter` で外せない生成物」の決まりに従い、フォントを読む関数は別の指示書と非公開のモジュールへ分ける（`areka-emo-text.font_face4.txt` と同じ形）。

`crates/tool-bindings/src/areka-emo-text.txt` に足す名前:

```
IDWriteTextLayout::{…今の一覧…, SetFontCollection, GetFontCollection}
```

新しい `crates/tool-bindings/src/areka-emo-text.font_files.txt`（出力先は `bindings_font_files.rs`・約 820 行。`mod bindings_font_files;` だけに理由つきの `dead_code` の allow を付ける）:

```
--out crates/areka-emo-text/src/bindings_font_files.rs
--dead-code
--filter
  DWRITE_FONT_FACE_TYPE
  DWRITE_FONT_FILE_TYPE
  DWRITE_FONT_SIMULATIONS::{DWRITE_FONT_SIMULATIONS_NONE}
  IDWriteFactory::{RegisterFontFileLoader, UnregisterFontFileLoader}
  IDWriteFactory3::{CreateFontCollectionFromFontSet, CreateFontFaceReference, CreateFontSetBuilder}
  IDWriteFactory5::{CreateInMemoryFontFileLoader}
  IDWriteFontCollection::{GetFontFamily}
  IDWriteFontCollection1::{}
  IDWriteFontFace3::{GetStretch, GetStyle, GetWeight}
  IDWriteFontFaceReference::{CreateFontFace}
  IDWriteFontFile::{Analyze}
  IDWriteFontSet::{GetFontCount}
  IDWriteFontSetBuilder::{AddFontFaceReference, CreateFontSet}
  IDWriteInMemoryFontFileLoader::{CreateInMemoryFontFileReference}
```

- この 2 枚の生成と、`build_font` の 2〜7 の呼び出し（家族名の読み取りを除く）と `SetFontCollection` の型検査が、Linux で Windows 向けに通ることを確かめた。動かしてはいない。
- 使うのは、ファイルを受け取る `CreateFontFaceReference`（末尾に数字の無い方）と、性質の列を渡さない `AddFontFaceReference2` である。
- 2 つのモジュールの型は別の型になる。境目は 2 か所で、`IDWriteFactory2` → `IDWriteFactory5` と、できたフォント集 → 今の `bindings` の `IDWriteFontCollection` を `cast` で渡す。`LoadedFont::collection` は今の `bindings` の型にする。家族名も今の `bindings` の型で読む。
- `GetFontCollection`（区間の物）はテストだけが使う。`tech.md` のとおり、`src` の単体テストが使う名前は lib の束縛に残し、lib だけの組み立てに出る警告は数と名を記録する。

## 読む時期

最初に使うときに、UI スレッドで読む（D8）。普通のバルーンの `font.name` は、全部の面の分を起動か切り替えのときに読む。箱と `\f[name,…]` の分は台詞の途中で読む。日本語のフォントは数 MB から十数 MB あり、掛かる時間は測っていない。どちらも 1 フレームを越える可能性がある。

**この時間が長くても、骨組みは変わらない。** 長かったときは次を足す。

1. 資産を作る別のスレッド（`build_boot_assets_with_shell`・`switch_assets.rs`）が、全部の面の `font.name` のファイルの候補を `read_font` で読み、中身の列を資産に載せる。
2. `FontFiles::new` の隣に、その列を受け取る口を 1 つ足す。`face` は、先に読んだ中身があればそれを組み、無ければ今どおり読む。

置き場の持ち主・寿命・台帳・書体の欄・警告は、どれもそのままである。`\f[name,…]` のファイルは台本が来るまで分からないので、この場合も最初の 1 回は UI スレッドで読む。

仮の目安は、10 MB 前後のフォントで「読む＋組む＋最初の行の計測」が 50 ミリ秒以内とする。越えたら上の 2 つを足す。組む段と計測だけで越えたときは、先に読んでも縮まないので、数を開発者に示して決めてもらう。

## 最初に測ること

どれも Windows でしか分からない。束縛・`draw_font_files.rs`・`test-font-kit` を作った直後に、ほかの変更より先に測る。M1・M3・M7・M8 を最初に行う。

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|
| M1 | メモリから読んだフォントで、書式・区間・D2D の描画（命令の列の再生を含む）が通るか | 通る | `draw_font_files.rs` の組む段。パスを渡す読み方に替え、使用中の上書きと削除を測る。それも通らなければ、自作の読み込み器にする | 変わらない |
| M2 | 壊れたファイル（でたらめ・途中切れ・0 バイト）が、7 つの確かめのどこかで止まるか | 止まる | `build_font` の確かめを足す | 変わらない |
| M3 | 独自のフォント集で、無い字が今と同じ代わりの書体になるか | なる | 書式と区間へ、システムの代わりの書体の一覧を明示して渡す | 変わらない |
| M4 | 前の工場で作ったフォント集を、新しい工場の書式に渡せるか | 渡せる | 置き場がファイルの中身も持ち、工場が替わったら組み直す。ファイルは読み直さない | 変わらない |
| M5 | 太字と斜体を重ねた字が、インストール済みの 1 書体のフォントと同じ描かれ方か（可変フォントも） | DirectWrite が作る字になる | 4.2 と食い違えば、開発者に見本を示す | 変わらない |
| M6 | 可変フォントが既定の太さと幅で描かれるか。`test-font-kit` の `fvar`・`gvar` を DirectWrite が受け取るか | どちらも成り立つ | 前の方は `build_font` の 4、後の方は `test-font-kit` | 変わらない |
| M7 | `msgothic.ttc`・`YuGothM.ttc` の写しで、読む・組む・最初の行の計測の時間。面ごとに違うフォント 4 つを使うバルーンの、切り替え 1 回の時間も測る | 1 ファイル 50 ミリ秒以内 | 「読む時期」の 2 つを足す | 変わらない |
| M8 | ⒜ 読み込み器の登録を外した後に、前の書式・TextLayout・`IDWriteFontFace` を使う・比べる・放しても、落ちず結果も変わらないか ⒝ 切り替えを 20 回繰り返して、前のフォントのメモリが放されるか | ⒜ 落ちない ⒝ 放される | ⒜ 登録を areka の終了まで外さない（読み直すたびにフォントの大きさだけメモリが増える） ⒝ `RegisteredLoader` を置き場ごとからファイルごとにする | 変わらない |
| M9 | `GetFamilyNames` の先頭の名前で `CreateTextFormat` と `SetFontFamilyName` がフォントを見つけるか（日本語の名前を持つフォント） | 見つける | `build_font` の 7 で、`FindFamilyName` が当たる名前を選ぶ | 変わらない |

## Requirements Traceability

| Requirement | 実現する所 | 確かめるテスト |
|---|---|---|
| 1.1 | `BalloonFontDirs`・`replace_balloon_fonts`・`face_for`・`try_create_format` | L1, A1 |
| 1.2 | `set_box_layout` の箱の置き場 | A2 |
| 1.3 | `apply_font_ranges` | L2 |
| 1.4 | `FontFiles`（メモリのフォント集だけを使い、OS に登録しない） | L1, F9 |
| 1.5 | 変更なし（`look.rs` の `apply_name`） | 今あるテスト |
| 2.1 | `BalloonFontDirs::search_order` | F1, R1 |
| 2.2 | `box_font_search_dirs`・箱の置き場 | F1, A2 |
| 2.3 | `candidate_paths` | P1, F2 |
| 2.4 | 同上（並べたパスだけを見る） | F2 |
| 2.5 | `candidate_paths` の `None`・`reason = "outside"` | P1, F3 |
| 2.6 | `FontFiles::face` の場所の繰り返し | F4 |
| 2.7 | `face_for` の空白の扱い | C1 |
| 3.1 | `face_for` の繰り返し | C2 |
| 3.2 | 同上 | C2 |
| 3.3 | 同上 | C2 |
| 3.4 | `face_or_default`・`face_or`・`first_all_missing` | C3 |
| 3.5 | 名前の候補はインストール済みの集まりだけを引く | C4 |
| 3.6 | 名前の枝は変更なし | 今ある `draw_catalog_tests.rs` |
| 4.1 | `build_font` の 5 | F5, L1 |
| 4.2 | `weight_with`・`style_with` | L3 |
| 4.3 | `FontFace::file`・`ProbeCond::file`・`apply_font_ranges` | L4 |
| 4.4 | 書体がフォント集を運ぶ形・`MeasureTools` | L5, R3 |
| 4.5 | 代わりの書体の一覧を渡さない | L6 |
| 4.6 | `build_font` の 4 | F6 |
| 4.7 | 同上 | F7 |
| 5.1 | `create_line_layout` は変更なし・差し替えの処理が無い | L7 |
| 5.2 | 同上 | L7 |
| 5.3 | `face_for` は書字方向を見ない | L7 |
| 6.1 | 記録 `not_found` | F3 |
| 6.2 | 記録 `unreadable` | F4 |
| 6.3 | 欄 `reason` | F3, F4 |
| 6.4 | 置き場の覚え・`MeasureTools` の共有 | F8, A3, R3 |
| 6.5 | `face_or_default`・`face_or` | C3, A4 |
| 7.1 | `finish_balloon`・`replace_balloon_fonts` | A1, S1 |
| 7.2 | `set_box_layout` | A2, S2 |
| 7.3 | `TextLayerRuntime` の作り直し | R2 |
| 7.4 | 切り替えと同じ道 | S3 |
| 7.5 | `read_font`（読み終えたら閉じる） | F9 |
| 7.6 | 置き場の覚え | F9, A3 |
| 8.1 | `FontCatalog::with_files`・`balloon_fonts` | C5 |
| 8.2 | 3 つの欄を読むコードを足さない | C5 |
| 9.1 | `test-font-kit` | 全部 |
| 9.2 | 同上 | 全部 |
| 9.3 | フォントのファイルを置かない | `git ls-files` で確かめる |
| 9.4 | `publish = false`・`tools/package.ps1` は変更なし | 配布の zip の一覧を見る |
| 9.5 | 「文書」の台帳 2 項目 | `cargo test -p ukadoc-survey` と目視 |
| 9.6 | 同上 | 目視 |
| 9.7 | 「文書」の §8 の 2 行 | 目視 |
| 9.8 | 「文書」の §8 の新しい行 | 目視 |

## Error Handling

- フォントの失敗で、台詞も描画も止めない。どの失敗も「その候補は使えない」に落とし、次の候補、最後は既定の書体で描く（6.5）。
- 読み込み器を作れない・登録できないときは、`unreadable` の警告にする。覚えるのは候補の答えだけなので、次の候補は作り直しを試す。
- 書体を選んだ後の書式の失敗（`CreateTextFormat`）は、今と同じ `error!` と `TextLayerError::Device` にする。選ぶ段で書体を作れることまで確かめてあるので、壊れたファイルはここへ届かない。
- `unsafe` は、中身の番地と長さを渡す所と、区間へフォント集を渡す所に増える。どちらも `// SAFETY:` に、呼び出しの間 `bytes`・フォント集が生きていることを書く。

**閉じる申し送り**: brief の「書式を ＭＳ ゴシックで作り直すと、計測と描画が前の書体を覚えたままになる」は、今のコードでは起きない。`text_format` は作り直しをしない（`draw.rs:365-366`）。この設計も作り直しを足さないので、直す物は無い。

**安全**: 読むのは決まったフォルダの下のファイルだけである。壊れたフォントを DirectWrite が areka のプロセスの中で読む点は、インストール済みのフォントと同じである。フォントを置けるゴーストは SHIORI の DLL も動かせるので、新しい危険は増えない。

## Testing Strategy

画素と DirectWrite を使うテストは Windows で走る。フォルダは `temp-path-kit`、フォントは `test-font-kit`、警告の数は `log-capture-kit` を使う。

**P: `folder_path_tests.rs`**

- P1: `a.ttf`・`fonts/a.ttf`・`fonts\a.ttf`・`a..b.ttf` は場所の順に並ぶ。`C:\a.ttf`・`C:a.ttf`・`\a.ttf`・`/a.ttf`・`..\a.ttf`・`fonts/../a.ttf` は断る。

**F: `draw_font_files_tests.rs`**

- F1: 2 つの場所に中身の違う同名のファイルを置くと、前の場所の物を使う。前から消すと、後ろの物を使う。
- F2: `fonts/a.ttf` は当たる。`a.ttf` だけでは `fonts` の中の物に当たらない。
- F3: 無いファイルと、外を指すパスで、`not_found` と `outside` が 1 件ずつ、探した場所つきで出る。
- F4: 前の場所が壊れていて後ろが正しければ、`unreadable` 1 件で後ろを使う。両方壊れていれば `unreadable` 2 件で `not_found` は 0 件。でたらめ・途中切れ・0 バイトで行う。
- F5: 太さ 300・幅 狭い・斜体のフォントから、その値の書体が得られる。
- F6: 家族が同じで太さと字形の違う 2 つの書体の `.ttc` で、先頭が選ばれる。先頭の太さを 700、次を 400 にして、太さで引いた結果でないことを確かめる。
- F7: 既定 400・最小 100・最大 900 の可変フォントが、既定の太さと送り幅になる。
- F8: 同じ候補を 3 回引いても、読むのも警告も 1 度。新しい置き場では、もう 1 度読む。
- F9: 読んだ後でファイルを上書き・改名・削除でき、同じ置き場は前の書体を返し続ける。Windows のフォントのフォルダとインストール済みの集まりに、その家族名が現れない。

**C: `draw_catalog_tests.rs`（628 行）に足す**

- C1: 空白つきの ` a.ttf ` はファイルとして当たる。空白つきの名前の結果は今と同じ。
- C2: 「名前, ファイル」の列で、名前が在れば名前を選んでファイルを読まない。無ければファイルを選ぶ。「ファイル, 名前」では逆になる。
- C3: 全滅で既定の書体に戻り、警告に候補が全部載る。台帳を作り直しても、同じ置き場なら 2 件目が出ない。
- C4: フォルダに在るフォントの家族名を名前の候補に書いても、当たらない。
- C5: `with_files` と `pick` が、別に作った `ResolvedFont`（カウンタの欄を想定）で同じ書体を返す。バルーンの定義に `number.font.name,a.ttf` だけがあるとき、読み込みも警告も 0 件。

**L: `draw_font_files_look_tests.rs`**

- L1: ファイルのフォントで描いた 1 行の画素と送り幅が、フォントの四角と送り幅の値に合う。
- L2: 区間の切り替えを両方向で確かめる。インストール済み → ファイルと、ファイル → インストール済み。`GetFontCollection` と画素の両方を見る。
- L3: 太字と斜体の指定が、インストール済みの書体と同じ値で書式と区間に届き、描いた線が太く、傾く。
- L4: 家族名を「ＭＳ ゴシック」にした試験用のフォントで、ファイルの字形と送り幅になる。同じ家族名で中身の違う 2 つのファイルを、1 行の中と、同じ `ProbeCache` で使い分けても混ざらない。
- L5: 計測した送り幅と、行の TextLayout の送り幅が 1 字ずつ一致する。行の高さと下線の位置も、同じ書体の値から決まる。選択肢の当たりの四角の幅も合う。
- L6: フォントに無い字が、インストール済みの書体に無い字と同じ代わりの書体で描かれる（`fontFace` を比べる）。
- L7: 縦書きの 2 方向で、`vert` を持つ字は縦書き用の四角、持たない字は元の四角で描かれる。横書きと同じ `FontFile` の番号になる。

**A: `actor_fonts_tests.rs`**

- A1: 描いた後に `replace_balloon_fonts` で別のフォルダへ替えると、次の提示が新しいフォントで描く。前のフォルダにだけ在る候補は `not_found` になる。箱の置き場は変わらない。
- A2: `set_box_layout` で同じことを箱で確かめる。普通のバルーンの置き場は変わらない。
- A3: 拡大率の変化・箱の付け直し・装置の作り直しの後も、置き場が同じ `Rc` で、読み込みと警告が増えない。途中でファイルを消しても、同じ字形で描く。
- A4: フォントが 1 つも読めない列で、台詞が最後まで出る。

**R: areka-runtime のテスト**

- R1（`frame_attach_tests.rs` に足す）: 装着の後の普通のバルーンの探す場所が、バルーンのフォルダ → `ghost/master` の順になる。
- R2（`balloon_font_dirs_tests.rs`）: 空のパスは入らない。ゴーストを替えて組んだ資産は、新しい `ghost/master` だけを持つ。
- R3（`balloon_props_install_tests.rs` に足す）: `char_width` が、ファイルのフォントの `A`〜`Z` の送り幅の平均を四捨五入した値になる。試験用のフォントは `A`〜`Z` の送り幅をそろえない（全部同じだと等幅とみなされ、字の高さの半分になって見分けられない）。2 つのスコープと描画を合わせても、同じ候補の警告は 1 件。

**S: `switch_font_tests.rs`**

- S1: バルーンを切り替えると、同じ `font.name,a.ttf` で新しいフォルダの字形になる。`char_width` も新しい値になる。
- S2: シェルを切り替えると、箱だけが新しい字形になる。
- S3: ファイルを差し替え、足りなかったファイルを足してから同じバルーンを読み直すと、どちらも使われる。読み直す前は前の字形のまま。

## 文書（実装のとき）

- **網羅台帳** `assets.toml` の `font.name`: 「⒜ フォントファイルは指定できない」を、探す場所・順番・読めないときの記録に書き直す。正典どおりでない点はこれだけだったので、状態は `degraded` から実装済みにする。`sakura-script.toml` の `\f[name,フォント名]` も、「読み飛ばす」を書き直す。
- 同じ台帳の `number.font.name`・`sstpmessage.font.name`・`communicatebox.font.name` は、状態を変えない。
- **`doc/compat-architecture.md` §8**:
  - 「`\f[name,…]` にフォントファイル名が混じっていたときの扱い」の行を、「読む」動きに書き直す。
  - 「フォント縦書き異体の挙動等価」の行に、同梱フォントも標準ゴシックへ差し替えないことを足す。
  - 新しい行に、探す順番・サブフォルダ・絶対パスと `..`・`.ttc` の先頭の書体・可変フォントの既定の形を書く。

## ほかの spec との約束

- `emo-text-color-glyph-reuse` は、設計が先に `main` へ入った。その決めに従い、場所の絵を捨てる時機（装置の替わり・actor を忘れる・箱の定義の入れ替え）は増やさない。鍵は書体の COM の物そのものなので、同じ名前の別のフォントと取り違えない。ただし、色つきの字形を持つ同梱フォントを使った後にバルーンを切り替えると、その絵の覚えが上限で追い出されるまで、前のフォントのメモリが残る。
- その spec と重なるファイルは `actor.rs`・`actor_decoration.rs`・`actor_present.rs`・`lib.rs` である。`build_actor_render` の引数は両方が触るので、後に入る方が合わせる。
- `balloon-inline-image` も、設計が先に `main` へ入った（2026-12-23）。画像を探す場所は `talk_path::resolve_in` と台本の付帯情報で決め、フォントの探し方とは交わらない。`FontFace`・`FontCatalog`・`try_create_format` にも触らないので、従って直す所は無い。同じファイルは `areka-emo-text.txt`・`bindings.rs`・`lib.rs`・`actor_present.rs` など（足す行が別）で、後に実装する方が合わせる。
- `text-typesetting`・`text-ruby`・`balloon-markers` は、2026-12-23 の時点で設計が無い。この設計が先に `main` へ入れば、「書体が自分のフォント集を持つ（`FontFace::file`）」と「`try_create_format` の引数は増やさない」に従ってもらう。

## 設計の話し合いで決めたこと

2026-12-23 に、開発者が 8 件とも推奨案で承認した。

| # | 決めたこと | 理由 |
|---|---|---|
| 1 | 読み込み器の登録は、置き場と `FontFile` が無くなったら外す。M8 で危険と分かれば、areka の終了まで外さない | Microsoft の文書は、使い終わったら外すと定める。外さないと、読み直すたびにメモリが増える |
| 2 | フォントは UI スレッドで読む。目安は 10 MB 前後の 1 ファイルで 50 ミリ秒以内（測定の裏付けの無い仮の値）。越えたら、`font.name` の分を別のスレッドで先に読む | 要るか分からない仕組みを先に作らない |
| 3 | 相対パスの関数を `areka-sakura` へ移し、カーソルと共用する | 同じ決まりが 2 か所に在ると、片方だけが直る |
| 4 | 試験用のフォントを組む部品を、新しいクレート `test-font-kit` にする | 使うクレートが 3 つある |
| 5 | 名前だけの候補の全滅の警告も、置き場ごとに 1 度にする | 選ばれる書体は変わらず、同じ警告の繰り返しだけが減る |
| 6 | 普通のバルーンと箱が同じゴーストのフォントを使うとき、2 回読む | 片方だけを捨てる決まりが単純になる |
| 7 | 可変フォントの太字は、DirectWrite が太らせた字にする | 要件 4.7 は既定の太さだけを定める |
| 8 | 色つきの同梱フォントのメモリは、切り替えの後も、字の絵の覚えが追い出すまで残ってよい | 先に `main` に入った `emo-text-color-glyph-reuse` の設計に従う |
