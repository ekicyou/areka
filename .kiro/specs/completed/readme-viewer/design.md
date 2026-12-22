# 設計: readme-viewer

## Overview

**目的**: 説明書の窓で、`readme.md` を見出し・箇条書き・表・画像・リンクのついた形で出す。`readme.txt` は字のまま出す。どちらのタブでも拡大率を選べ、ファイルの名前と文字コードが窓の下の端に見える。

**利用者**: ゴーストの説明書を読む人と、説明書を Markdown で書くゴーストの作者。

**影響**: 着地済みの `version-info-menu` が作った窓・読み込みのスレッド・線はそのまま使う。文章の窓のタブの中身を「字」か「塊の列」のどちらかにし、塊の列を描くファイルを `areka-reactor` に、Markdown を塊へ直すモジュールを本体（`crates/areka`）に足す。説明書の名前の候補は 2 つから 9 つに増え、Markdown の名前が先になる。

### Goals
- Markdown の処理・画像の絞り・リンクの絞りを、窓なしでテストできる関数にする。
- 説明書に何が書いてあっても、押すまで通信せず、説明書のフォルダの中の JPEG と PNG のほかは読まず、落ちない。
- 同じウェーブの `reactor-cycle-first-open` と `freeshell-install` が触るファイルに触らない。

### Non-Goals
- 利用条件の窓、引数つきの `\![open,readme,…]`、`.rtf` と `.html`、HTML の解釈（`<img>`・`<a>` を含む）。
- 表のマスの中で折り返した文を、行ごとに中央や右へ寄せること。`RichTextBlock` に行の寄せの口が無いので、塊ごとに置く場所だけを寄せる。
- 拡大率を替えた後に、読んでいた位置を保つこと。
- 窓の大きさと位置の記憶、拡大率の記憶、設定の項目。

## Boundary Commitments

### This Spec Owns
- 説明書の名前の候補と、窓と関連付けの道の 2 つの順。
- 1 行目の `charset,` の指定の読み方（`decode_readme`）。
- Markdown から塊への直し、HTML の落とし方、リンクと画像の絞り、上限の数（`crates/areka/src/markdown/`）。説明書に限らない形で、入力は「文」と「画像の基準のフォルダ」の 2 つだけ。
- 文章の窓のタブの中身の型（`TabBody`・`Block`）と、それを描く部品、下の端の表示、拡大率。
- 文章の窓のリンクが押された知らせ（`Notice::LinkPressed`）と、それを今ある開く処理へ渡す口。

### Out of Boundary
- 開く処理そのもの（`opener::execute`・`os_port.rs`）と、開く前の同意の窓。
- 1MB の実機の試験の直し（`reactor_real_run.rs`）。`reactor-cycle-first-open` が受け持つ。
- `catalog.rs` の項目の説明の「無ければ `readme.txt`」の直し。`freeshell-install` の着地の後に直す。
- 上流の部品の中の失敗。areka は、渡す前に数・長さ・画素数を確かめるだけにする。

### Allowed Dependencies
- `crates/areka` → `pulldown-cmark` 0.13.6（新しい依存はこれだけ）・`areka-reactor` の公開の型・`areka-session::readme`・`areka-ghost::catalog`・`areka-parsers`・`areka-nar`。
- `areka-reactor` → `windows-reactor` `=0.101.0` の公開の口。綴るのは `reactor_thread/app.rs` と `reactor_thread/window/` の下だけ。
- `areka-reactor` は Markdown・ファイル・URL の決まりを知らない。受けた塊を描き、押されたリンクの字をそのまま返す。
- 触らないファイル: `crates/areka-reactor/src/{foundation,bridge}.rs`・`reactor_thread/{mod,menu}.rs`・`crates/areka/src/reactor/trial.rs`・`crates/areka/tests/reactor_real_run.rs`・`crates/areka-ghost/src/catalog.rs`・`crates/areka-parsers/src/{sakura,shell}/`。

### Revalidation Triggers
- `TabBody`・`Block`・`Notice::LinkPressed` の形を変えたとき → 文章の窓を使う spec（後の利用条件の窓）。
- `readme_candidates` の順を変えたとき → `areka-ghost` の一覧・`areka-session` の関連付けの道・`dist/README.txt`・網羅台帳。
- `windows-reactor` の版を上げたとき → 部品の数の上限（65,536）、`RichTextBlock`・`HyperlinkButton`・`Image` の口、`Image` の展開の道を読み直す。`RichTextHyperlink` に押した知らせが付いたら、文の中のリンクを押せる形に直せる。

## Architecture

### Existing Architecture Analysis
- `show_readme` → 読み込みのスレッド `areka-readme-load`（`readme_load::load`）→ 主スレッドの `drain_readme_loads` → `Foundation::show_text_window` → reactor のスレッドの `TextWindow`、という道が在る。途中の `bridge.rs`・`foundation.rs`・`app.rs` は `TextWindowDescription` の中身を見ない。`Job` が `Eq` を持つので、足す型も `Eq` を持つ。
- 窓の部品から主スレッドへは、`reactor_thread::send_notice` → `Foundation::take_notices` → `icon_actions::dispatch` の道が在る（`reactor-settings-window`）。
- 開く処理は `opener::submit_for_talk(world, destination, runner)` が、席のゴーストを引かずに 1 件を開く専用のスレッドへ送る。記録は `execute` が `open_external`・`open_external_failed` で残す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph LOADER[areka-readme-load thread]
        Load[readme_load]
        Decode[decode_readme]
        Markdown[markdown]
        Images[markdown images]
    end
    subgraph MAIN[areka main thread]
        Window[readme_window]
        Actions[icon_actions]
        Open[areka-session readme open_link]
    end
    subgraph REACTOR[reactor thread]
        Text[window text]
        Blocks[window blocks]
    end
    Window --> Load
    Load --> Decode
    Load --> Markdown
    Markdown --> Images
    Load --> Window
    Window --> Text
    Text --> Blocks
    Text --> Actions
    Actions --> Window
    Window --> Open
```

- **選んだ形**: 今の窓を広げ、Markdown の処理と描く部品を新しいファイルに置く（research.md 7 章の案 C）。新しい窓を別に作る形は、触らない約束の `bridge.rs`・`foundation.rs`・`mod.rs` を変えることになる。
- **依存の向き**: `areka-parsers`（名前・文字コード）→ `areka-session`（開く口）→ `crates/areka` の `markdown` → `menu/readme_load` → `menu/readme_window` → `areka-reactor` の公開の型。`markdown` は `menu` を知らない。

### 主な決めごと

| # | 決めたこと | 理由 | research.md の番号 |
|---|---|---|---|
| 1 | 案 C で作る | 上のとおり | 10 章の 8 |
| 2 | 画素数は、読んだバイト列の見出しを手で読む。PNG は `IHDR`、JPEG は印をたどって最初の `SOF` | 判定したバイト列をそのまま描くので、間にファイルを差し替えられない。依存も COM も要らない | 10 章の 9 |
| 3 | 塊は入れ子の木にせず、段数（`depth`）を持つ平らな列で運ぶ。入れ子になるのは表のマスの中だけ | 説明書がどれだけ深くても、部品の深さは変わらない（上流の上限は 128 段） | 10 章の 10 |
| 4 | 押した知らせは、記述に載せた行き先の字をそのまま返す | 番号にすると、差し替えの直後の押しを見分ける印も要る。字なら見えている URL と必ず同じ | 10 章の 11 |
| 5 | 「実行するゴースト」（`TalkRunner`）は、説明書を頼んだ時に組み、窓を頼む時に `ReadmeLoads` へ控える | ゴーストが終わった後・切り替わった後も、頼んだ時のゴーストの名前で開ける | 10 章の 12 |
| 6 | 3 つのタブの中身は、今と同じく開く時に全部作る | 選ばれたタブだけを作る形は、タブを替えるたびにスクロールの位置を失うか、見たタブの控えが要る。遅ければ上限の数を下げる | 10 章の 13 |
| 7 | 脚注の読み取りを有効にし、届いた脚注を `[^1]`・`[^1]: 文` の字に戻す | 無効のままだと `[^1]: 文` がリンクの定義として読まれ、画面から消える | 10 章の 14 |
| 8 | そのまま書かれた URL は、つないだ文（`TextMergeStream`）の中から自分で探す | `pulldown-cmark` は拾わない。文は `_` などの所で切れて届く | 10 章の 14 |
| 9 | 表の列の幅は、列のいちばん長いマスの字数の比で分ける。比は 4〜40 に収める | 均等だと「項目」と「説明」の表で説明が狭くなる。`Auto` の列は折り返さない | 10 章の 15 |
| 10 | 1 行目の `charset,` は `decode_readme` の中で読む | 字のままの説明書にも効く | 11 章の 16 |
| 11 | `readme_candidates` は「キーの値、続けて 9 つの名前」を返す。関連付けの道は、後ろの 9 つを Markdown でない名前が先になるように並べ替える | `catalog.rs` に触らずに、落ちる道がシェルとバルーンにも効く | 12 章の 17 |
| 12 | かっこの隣の `**` は、Markdown を読む前に、`**` とかっこの間へ印の文字（U+FDD0）を挟んで太字にする。印は読んだ後に取り除く | 読んだ後に残った `**` を組にする形だと、`**「重要」**です。これは**「別」**です` の間の文が太字になる（CommonMark が 2 つ目と 3 つ目を組にする） | 12 章の 18 |
| 13 | 塊の終わりのリンクを文から省いたら、前に残る字の終わりの空白だけを落とす。押せるリンクはそのすぐ下の行に、字と同じ左端で出す | 「配布サイト：」の次の行に URL が来る。字は作り変えない | 12 章の 19 |
| 14 | HTML は、タグを読み飛ばす小さな読み手 1 つで、塊も文の途中も落とす。閉じていない `<script>`・`<style>`・コメントは、閉じるまで塊をまたいで落とす | CommonMark も、行の頭の `<script>` を閉じるか文書の終わりまで 1 つの塊として読む | 12 章の 20 |
| 15 | 上限の数は `crates/areka/src/markdown/mod.rs` の先頭の定数 10 個に置く | 1 か所で決め直せる | 12 章の 21 |
| 16 | `pulldown-cmark` に渡す前に、行の頭の空白と入れ子の記号の幅を数え、256 を超える行が在れば Markdown として読まない | 読み取りの時間が「深さ × 行の数」で増え、入れ子の上限 16 段は読み終えた後にしか効かない。記号の数だけを数えると、字下げで段を積む書き方がすり抜ける（1 MiB で 4.4 秒・深さ約 2 万段）。幅なら、開いたままの入れ子の数がその値を超えない | 14 章 |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| Markdown | `pulldown-cmark` 0.13.6・`default-features = false` | CommonMark と表の読み取り | MIT。`Cargo.lock` に増えるのは `pulldown-cmark` と `unicase`（MIT OR Apache-2.0）の 2 つ。使う選択肢は `ENABLE_TABLES`・`ENABLE_FOOTNOTES`・`ENABLE_TASKLISTS` だけ |
| UI | `windows-reactor` `=0.101.0`（変えない） | 塊・下の端の表示 | `RichTextBlock`・`TextBlock`・`Image`・`HyperlinkButton`・`Grid`・`Border`・`ComboBox` |

上流の口は、`C:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\windows-reactor-0.101.0\` の次の場所で確かめた。

| 使う口 | 場所 |
|---|---|
| `RichTextBlock::{paragraphs, is_text_selection_enabled, text_wrapping, font_size}`（字の形・色・寄せの口は無い） | `src/generated_declarations.rs` 7023 行目から |
| `RichText::single_paragraph`・`RichTextRun { text, is_bold, is_italic }`・`RichTextInline::{Run, LineBreak}` | `src/declaration.rs` 510〜562 行目 |
| `HyperlinkButton::{content, on_click}`（`navigate_uri` を渡さなければ自分では開かない） | `src/generated_declarations.rs` |
| `Image::{source_data, stretch, on_failed}`・`EncodedImage::new(impl Into<Arc<[u8]>>)` | `src/generated_declarations.rs` 4860 行目から・`src/declaration.rs` 7〜30 行目 |
| 画像の流し込みは、部品が画面に載ってから `SetSourceAsync` で行う | `src/native/winui/images.rs` の `attach`・`start_deferred` |
| `GridLength::{Auto, STAR, Star(f64)}` | `src/declaration.rs` 976〜1010 行目 |
| `Brush::Solid(Color::argb(..))` | `src/declaration.rs` 220〜260・487〜510 行目 |
| `grid_row`・`grid_column`・`min_width`・`max_width`・`height`・`horizontal_alignment`・`automation_name`・`automation_heading_level` | `src/generated_declarations.rs` 1816〜1990 行目 |
| 部品の数 65,536・深さ 128 を超えると `assert!` で panic する | `src/ir.rs` 189〜253 行目 |

## File Structure Plan

### 新しいファイル

```
crates/areka/src/markdown/
├── mod.rs            # 上限の定数 10 個・公開の入口 convert・文の切り方と「途中まで」の文
├── mod_tests.rs      # 上限を超えたときの切り方・途中までの文・検体 3 つの塊
├── builder.rs        # pulldown-cmark の出来事から塊の列を組む・塊と切れ目と段数の数え方
├── builder_tests.rs  # 見出し・箇条書き・引用・コード・表・脚注・太字・リンクの置き方
├── links.rs          # そのままの URL の探し方・見えない字の判定・行き先の分け方・「文字（URL）」
├── links_tests.rs
├── html.rs           # タグを落とす読み手（塊と文の途中の両方・状態を持つ）
├── html_tests.rs
├── images.rs         # 画像のパスの判定・たどらない確かめ・見出しの読み取り・タブごとの合計
└── images_tests.rs   # 危ない検体は target\ の下に作る

crates/areka-reactor/src/reactor_thread/window/
├── blocks.rs         # 塊の列を上流の部品へ直す
└── blocks_tests.rs   # 見出しの大きさ・列の幅・文の部品への分け方

crates/areka/tests/
├── readme_markdown_real_run.rs   # 上限いっぱいの説明書を 3 つのタブで開く実機の試験
└── readme_markdown_real_run/
    └── specimen.rs               # 上限いっぱいの説明書と画像を作る（mod_tests.rs も使う）
```

### 直すファイル

**areka-parsers**
- `crates/areka-parsers/src/package/readme_names.rs`・`readme_names_tests.rs` — 9 つの名前、`readme_candidates` の「キーの後に 9 つ」、`is_markdown_name`。
- `crates/areka-parsers/src/package/mod.rs` — `is_markdown_name` を `pub use` に足す。
- `crates/areka-parsers/src/charset/readme.rs`・`readme_tests.rs` — 1 行目の `charset,`。
- `crates/areka-parsers/src/charset/mod.rs`・`charset/prescan.rs`・`crates/areka-parsers/src/package/resolve_shell_tests.rs` — 説明のコメントだけ（読む順・使う側・名前の数）。

**areka-nar**
- `crates/areka-nar/src/names.rs`・`lib.rs` — 今ある `is_valid_one_level_name` を公開する（中身は変えない）。`freeshell-install` が触る `manifest.rs`・`plan.rs`・`install.rs` には触らない。

**areka-session**
- `crates/areka-session/src/readme.rs`・`readme_tests.rs` — 関連付けの道の順・落ちたときの警告・フォルダを数えない `existing`・`open_link`・`is_openable_link`・`runner_of`。
- `crates/areka-session/src/readme/opener.rs` — `submit` の中の `TalkRunner` を組む所を関数 `runner_of` に分ける（働きは変えない）。
- `crates/areka-session/src/readme/destination.rs`・`destination_tests.rs` — `classify_jump` の `http`・`https`・`mailto` の判定を `classify_link` に分け、両方から呼ぶ。

**areka-ghost**
- `crates/areka-ghost/src/catalog_tests.rs` — 期待値だけ（本番の `catalog.rs` は触らない）。

**areka-reactor**
- `crates/areka-reactor/src/api.rs`・`lib.rs` — 下の「線を渡る型」。
- `crates/areka-reactor/src/reactor_thread/window/mod.rs`・`window_tests.rs` — `mod blocks;` と、窓の中身の全体を包む `whole_window`。
- `crates/areka-reactor/src/reactor_thread/window/settings.rs` — 一番外側の `Border` を `whole_window` に替えるだけ。
- `crates/areka-reactor/src/reactor_thread/window/text.rs`・`text_tests.rs` — タブの中身の分かれ道・拡大率・下の端の表示・リンクと画像の知らせ。
- `crates/areka-reactor/src/lib_tests.rs` — 足した型を `api_types_are_send_and_owned` に載せる。
- `crates/areka-reactor/src/foundation_tests.rs` — 関数 `text_window` の中の `TextTab` の 2 か所（型が変わるため）。

**areka（本体）**
- `crates/areka/Cargo.toml`・`Cargo.lock` — `pulldown-cmark`。
- `crates/areka/src/main.rs` — `mod markdown;`。
- `crates/areka/src/menu/readme_load.rs`・`readme_load_tests.rs` — 名前で道を分ける・下の端の文・落ちたときの警告。
- `crates/areka/src/menu/readme_window.rs`・`readme_window_tests.rs` — `TalkRunner` の控え・頼んだ順の番号・`open_link`。
- `crates/areka/src/menu/version_info.rs`・`version_info_tests.rs` — `TextTab` の形だけ。
- `crates/areka/src/reactor/icon_actions.rs`・`icon_actions_tests.rs` — `Notice::LinkPressed` の腕。
- `crates/areka/tests/support/bindings.rs`・`crates/tool-bindings/src/areka.dev.txt` — 実機の試験が窓の応えを待つ `SendMessageTimeoutW` と、その定数。

**文書**
- `dist/README.txt` の 200 行目。2026-12-23 までに着地できないときは書かず、書く中身を `user-manual-book` の brief へ渡す。
- `doc/ukadoc-coverage/ledger/assets.toml` の `readme` の 3 行と、読む順を書いた `readme.charset` の 3 行。`sakura-script.toml` の `\![open,readme]` の行。報告は `cargo run -p ukadoc-survey -- report`・`report-summary` で作り直す。
- `doc/COMPAT_ARCHITECTURE.md` の 8 章の表に、名前の順・文字コードの順・Markdown の範囲と上限・画像とリンクの絞りの 4 行。
- `THIRD-PARTY-NOTICES.md` は `tools/test-all.ps1 -License` で作り直す。
- `.kiro/steering/tech.md`（`pulldown-cmark` の項・上流に頼る所に部品の数の上限）・`structure.md`（`markdown/` と `window/blocks.rs`）・`doc/testing.md`（新しい実機の試験の 1 行）。
- `.kiro/specs/completed/readme-viewer/research.md` — 実機の測りの記録。

## System Flows

### 選んでから窓が開くまで

```mermaid
sequenceDiagram
    participant U as User
    participant W as readme_window
    participant L as loader thread
    participant M as markdown
    participant R as TextWindow
    U->>W: choose readme
    W->>W: collect sources and TalkRunner
    W->>L: spawn
    L->>L: read file and decode_readme
    alt Markdown name
        L->>M: convert text and folder
        M->>M: parse and limit and read images
        M-->>L: blocks and report
    else other name
        L->>L: plain text
    end
    L-->>W: description
    W->>W: keep TalkRunner
    W->>R: show_text_window
```

### リンクを押したとき

```mermaid
sequenceDiagram
    participant U as User
    participant R as TextWindow
    participant A as icon_actions
    participant W as readme_window
    participant O as opener thread
    U->>R: press link
    R->>A: Notice LinkPressed with url
    A->>W: open_link
    W->>W: take kept TalkRunner
    W->>O: classify_link then submit_for_talk
    O->>O: log open_external and call OS once
```

- 押せるリンクにするかを決める関数と、開く直前に確かめる関数は、同じ `classify_link`。描く側から `http`・`https`・`mailto` でない字が来ても開かない。
- 控えは、窓を頼んだ時に置き換わる。窓の中身が替わり切る前の数ミリ秒に前のリンクを押すと、行き先は正しいまま、記録のゴーストの名前だけが新しい方になる。

## Components and Interfaces

| Component | 場所 | Intent | Req Coverage | 頼る相手 | Contracts |
|---|---|---|---|---|---|
| ReadmeNames | `areka-parsers` `readme_names.rs` | 名前の候補・Markdown の名前か | 1.2, 1.3, 1.6 | — | Service |
| ReadmeDecode | `areka-parsers` `charset/readme.rs` | 1 行目の指定を含む文字コードの読み | 2.14〜2.16 | `encoding_rs` (P0) | Service |
| SessionReadme | `areka-session` `readme.rs`・`readme/` | 関連付けの道の順・リンクを開く口 | 1.6〜1.8, 4.1, 4.5, 4.10, 4.11 | opener (P0) | Service |
| Markdown | 本体 `markdown/` | 文を塊へ直し、絞り、数える | 2, 3, 4, 6 | `pulldown-cmark` (P0) | Service |
| ReadmeLoad | 本体 `menu/readme_load.rs` | 読み・道分け・下の端の文・記録 | 1.8, 2.1, 2.2, 5.1, 5.7, 6.8, 6.9, 7.1 | Markdown (P0) | Batch |
| ReadmeWindow | 本体 `menu/readme_window.rs` | ゴーストの控え・押した知らせの受け | 4.5, 4.11, 7.6 | SessionReadme (P0) | State, Event |
| TabApi | `areka-reactor` `api.rs` | 線を渡る型 | 2〜5 | — | Event |
| TextWindow・BlockView | `areka-reactor` `window/{text,blocks}.rs` | タブ・塊・拡大率・下の端 | 2, 3, 4, 5, 7 | `windows-reactor` (P0) | State |

### areka-parsers

#### ReadmeNames

```rust
/// 説明書の既定のファイル名（窓に出すときに探す順）。
pub const README_NAMES: [&str; 9] = [
    "readme.md", "read me.md", "readme.markdown",
    "readme.txt", "readme.1st", "read me.txt", "README",
    "お読みください.txt", "はじめにお読みください.txt",
];
/// 説明書のファイル名の候補。空でないキーの値、続けて `README_NAMES`。
pub fn readme_candidates(key: Option<&str>) -> Vec<&str>;
/// 名前が `.md` か `.markdown` で終わるか（大文字と小文字は区別しない）。
pub fn is_markdown_name(name: &str) -> bool;
```
- `catalog.rs` の `readme_path` は今のままで、キーのファイルが無ければ 9 つの名前へ進む（候補を前から見て、直下の名前で在る最初のものを返す作りのため）。場所の絞りも今のまま働く。

#### ReadmeDecode

`DecodedReadme` に `pub unknown_first_line: Option<String>`（1 行目に書かれた、知らない文字コードの名前）を足す。`decode_readme` の引数は変えない。

- 1 行目の見分け方は `crates/areka/src/install/terms.rs` と同じ。最初の `,` の前を前後の空白を除いて `charset` と比べ、大文字と小文字は区別しない。
- 決める順: BOM → 1 行目の名前 → 引数の `readme.charset` → UTF-8 として正しければ UTF-8 → Shift_JIS。
- 1 行目の名前が引けない・`replacement`・UTF-16 のときは、知らない名前として次へ進む。1 行目が 1 バイトずつの字で読めているので、UTF-16 の指定は成り立たない。
- 指定の行は、使ったかどうかによらず、読み解いた文から取り除く（BOM が在るときも）。BOM が在るときは、名前が知らないものでも警告の欄に入れない。

### areka-session

#### SessionReadme

```rust
/// 説明書のリンクとして開いてよい行き先か（`http://`・`https://`・`mailto:`）。
pub fn is_openable_link(url: &str) -> bool;
/// 席のゴーストを「実行するゴースト」として組む。席にゴーストが居なければ None。
pub fn runner_of(world: &World, seat: GhostSeatId) -> Option<TalkRunner>;
/// 説明書のリンクを開く処理へ渡す。開いてよい行き先でなければ記録だけ残す。
pub fn open_link(world: &World, url: &str, runner: TalkRunner);

// destination.rs
pub(crate) fn classify_link(url: &str) -> Option<Target>;
```
- `open_link` は `Destination { target, written: url, tag: "readme:link" }` を組み、`submit_for_talk` を 1 回呼ぶ。開いてよい行き先でないときは `error!(event = "readme_link_refused", destination, ghost)`。
- `ReadmeWiring::existing` の `exists()` を `is_file()` に替える。候補に拡張子の無い `README` が入るので、`readme` という名前のフォルダを説明書と取り違える。
- 関連付けの道（`open_from_world`）は、候補の後ろの 9 つを `is_markdown_name` で安定に並べ替えて（Markdown でない 6 つが先）、最初に在るものを渡す。キーの値（候補の数が 9 を超えるときの先頭）は先頭のまま。
- 関連付けの道でキーのファイルが無く、9 つの名前から選んだときは `warn!(event = "readme_key_missing", seat, written, chosen)`。`is_available` は残さない。

### 本体: markdown

#### Markdown

```rust
// mod.rs の先頭。実機で測って決め直すときは、ここと要件の文を一緒に直す。
const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_BLOCKS: usize = 1_000;
const MAX_BREAKS: usize = 5_000;
const MAX_DEPTH: u8 = 16;
/// 行の頭に続く空白と入れ子の記号の幅。超える行が在れば Markdown として読まない。
const MAX_LINE_PREFIX: usize = 256;
/// 表の短い行を埋める空のマスの合計。超える行の手前で文を切る。
const MAX_PADDED_CELLS: usize = 65_536;
const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 32_000_000;
const MAX_TAB_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TAB_IMAGE_PIXELS: u64 = 64_000_000;
// The upstream panics at 65,536 objects per window; one block draws at most nine, in three tabs.
const _: () = assert!(MAX_BLOCKS * 9 * 3 < 65_536);

/// 文を塊の列へ直した結果。
pub(crate) struct Converted {
    pub blocks: Vec<Block>,
    /// 途中で終えた理由（`bytes`・`blocks`・`breaks`・`unclosed_html`）。空なら全部を出した。
    pub cut: Vec<&'static str>,
    /// 入れ子が上限の段数を超えたか。
    pub too_deep: bool,
    /// 落とした HTML のタグとコメントの数。
    pub html_dropped: usize,
}
/// Markdown の文を塊の列へ直す。`folder` は画像の相対パスの基準。
/// 行の頭の幅が上限を超える行が在れば、読まずに None。
pub(crate) fn convert(text: &str, folder: &Path) -> Option<Converted>;
```

**読む前の支度**
1. 文が `MAX_TEXT_BYTES` を超えたら、その手前の最後の空白か改行で切る。戻るのは 4 KiB までにし、その中に空白が無ければ字の境で切る。字の境で切ったときは、最後の塊のリンクを押せるリンクにせず字で出す（URL が途中で切れて別の行き先になることを防ぐ）。
2. U+FDD0 を全部取り除く（文字として使われない番号で、まともな文には出ない）。幅を数える前に行う。後に回すと、行の頭に在るこの字で数えが止まり、後ろに続く `>` を見落とす。
3. 各行の頭の幅を、左から右への 1 度の読みで数える。行の終わりは `\n`・`\r\n`・単独の `\r`（`pulldown-cmark` と同じ）。空白（垂直タブと改ページを含む）と `>` は 1、タブは 4、直後が空白・タブ・行の終わりのどれかの `-`・`+`・`*` は 1、直後が同じ条件の番号（数字 9 桁まで＋`.` か `)`）はその字数、脚注の中身の始まり `[^名前]:` は名前の長さによらず 1。`pulldown-cmark` は、脚注の名前の後に続く記号も同じ行の中で入れ子にするため、名前の後も数え続ける。どれでもない字で数えるのをやめる。`MAX_LINE_PREFIX` を超える行が在れば None を返す。
4. ちょうど 2 つ続く `*` を見て、直前が `\` でないとき、次のどちらかなら印（U+FDD0）を挟む。「記号」は、空白でも文字・数字でもない字。
   - 直後が記号で、直前が文字か数字 → `**` の直後に挟む（`これは**「重要」**`）。
   - 直前が記号で、直後が文字か数字 → `**` の直前に挟む（`**「重要」**です`）。
5. 空のマスで埋められる表の大きさを、左から右への 1 度の読みで見積もる。`pulldown-cmark` は短い行を見出しの列の数まで空のマスで埋め、表 1 つにつき 262,144 マスまで止まらない。小さい表を並べた 231 KB の文で、`Parser::new_ext` の中だけでメモリの山が 2.0 GB になった（実測）。確保の失敗は panic でなく異常終了なので、読む前に止める。
   - 行の頭の空白と `>` を外した残りが `|`・`:`・`-`・空白だけで、`-` を含む行を、区切りの行と見て列の数を覚える。空の行まで、列の数は大きい方を保つ。
   - 空でない行ごとに「列の数 − その行の `|` の数」（0 より小さければ 0）を足す。合計が 65,536（`MAX_PADDED_CELLS`）を超えたら、その行の手前で文を切り、`cut` に `blocks` を足す。空のマスも塊の数に入るので、ここへ届く表はどれも `MAX_BLOCKS` を超えている。
6. `Parser::new_ext` に 3 つの選択肢を渡し、`TextMergeStream` で文をつなぐ。届いた字（文・コード・行き先・代わりの文字・HTML の文・脚注の名前）からは印を取り除く。U+FDD0 は `pulldown-cmark` の記号の表にも空白にも入っていない（v0.13.6 の `puncttable.rs`）。

**出来事から塊へ**

| 届くもの | 塊 |
|---|---|
| 見出し | `Text`。`heading` に段を入れ、文は全部太字 |
| 段落・箇条書きの文 | `Text` |
| 箇条書きの項目 | 項目の最初の塊に `marker`（`•`・番号・☑・☐）を付ける。番号は始まりの番号から数える。項目の中身が空なら、文の無い `Text` に付ける |
| 箇条書き・引用の入れ子 | `depth` を 1 つ増やす（`MAX_DEPTH` で止め、`too_deep` を立てる）。引用の中の塊は `quoted` |
| コードブロック | `Code`。終わりの改行 1 つは落とす |
| 行内コード | 囲みを外した字を文に足す |
| 1 つだけの改行・強い改行・`<br>` | 文の中の `\n`。`<br>` のすぐ後の改行 1 つは足さない（`行<br>` と書いて改行する書き方で、1 行ごとに空の行が入るのを防ぐ） |
| 表 | `Table`。見出しの行のマスは太字。列の寄せは `Tag::Table` の `Alignment` から写す（指定なしは左） |
| 区切り線 | `Rule` |
| 脚注の印・脚注の中身 | `[^名前]` の字・先頭に `[^名前]: ` を付けた `Text` |
| 打ち消し線など、読み取りを有効にしていない書き方 | 届いた字のまま |

**数え方**（どれもタブ 1 つごと）
- 塊: 列に足した塊 1 つを 1 と数える。押せるリンクも 1 つの塊なので 1。表は、表そのものを数えず、マス 1 つを 1 と数え、マスの中の 2 つ目からの塊も 1 ずつ数える。1,000 個までを出し、次の 1 つを足そうとした所で読むのをやめる（ちょうど 1,000 個なら全部を出したと扱う）。マスは、行や表の終わりを待たずに 1 つごとに数える。表の途中なら、できたマスまでの行を出し、見出しの行の途中で達したら、その行のできたマスまでを出す。`aligns` は、出す行のうちいちばん広い列の数に縮める（窓は `aligns` の数だけ列を作る）。
- 切れ目: 塊の中で隣り合う文の太字か斜体が替わる所と、`\n`（コードブロックの中も）を 1 と数える。5,000 を超える塊は、超える手前で切って足し、読むのをやめる。
- 読み終えた時に `HtmlStripper::is_hiding` が真なら、`cut` に `unclosed_html` を足す。
- `cut` が空でなければ、塊の列の先頭と終わりに「（長いため、途中までを表示しています）」の `Text` を足す。この 2 つは数えない。

**リンクの置き方**
- 行き先の分け方: `<a@b.c>`（`LinkType::Email`）には `mailto:` を補う。見えない字を含まず `is_openable_link` が真なら押せるリンク。`:` も先頭の `#` も無いもの（相対パス）は「文字（行き先）」の字、残りは文字だけ。
- 見えない字: 空白・制御文字・向きを変える字・幅の無い字（U+00AD・U+061C・U+180E・U+200B〜U+200F・U+2028〜U+202E・U+2060〜U+206F・U+FE00〜U+FE0F・U+FEFF・U+FFF9〜U+FFFB・U+E0000〜U+E0FFF など、Unicode で既定では見えないとされる字）。
- 押せるリンクの字は「文字（URL）」で、同じなら URL だけ。文字の側からも見えない字を落とす。向きを変える字が文字に在ると、隣の URL が逆に並んで見えるため。語の切れ目が残るように、全角の空白は残し、ほかの空白と改行は普通の空白 1 字にする。文字（行き先）で出す行き先も同じ。
- 塊の終わりから前へ見て、空白だけを挟んで続く押せるリンクの字を文から省く。文に何も残らなければ、押せるリンクだけを出す。見出しの中身がリンクだけのときは、リンクの塊に `heading` を付け、見出しの大きさの太い字で出す。
- 押せるリンクは、文の塊のすぐ後に、書かれた順に並べる。`marker` は最初の塊に付く。
- そのままの URL: `http://`・`https://`（大文字と小文字は区別しない）から、ASCII の見える字のうち `< > " \ ^ { | }` と逆引用符・`)`・`[`・`]` のほかが続く所まで。`http://[::1]/` のような IPv6 の番地は、そのままの URL としては拾わず、ただの字のまま出す。終わりの `. , : ; ! ?` は URL に含めない。`://` の後に 1 字も無ければただの字。リンクの文字・コード・代わりの文字の中では探さない。
- 画像が文の途中に在れば、前の文（とそのリンク）・画像・後の文の順に塊を分ける。リンクの中の画像は、画像の後に「代わりの文字（URL）」の押せるリンクを出す。

**HTML の落とし方**（`html.rs`）

```rust
/// HTML のタグを落とす読み手。閉じていない `<script>`・`<style>`・コメントを覚えて、次の文へ持ち越す。
pub(super) struct HtmlStripper { /* 閉じるのを待つ終わりの綴り・落とした数 */ }
impl HtmlStripper {
    /// HTML の塊か文の途中のタグから、タグを落とした文を返す。
    pub(super) fn strip(&mut self, html: &str) -> String;
    /// 普通の文を通す。閉じるのを待っている間は、終わりの綴りまでを落とす。
    pub(super) fn text<'a>(&mut self, text: &'a str) -> &'a str;
    pub(super) fn is_hiding(&self) -> bool;
}
```
- `<` の後が英字・`/`・`!`・`?` ならタグとして `>` まで落とす。引用符の中の `>` では終わらない。`>` が無ければ、渡された文の終わりまでを落とす。1 度の左から右への読みで終わり、閉じ忘れでも止まる。
- 隠している間は、塊の種類によらず中身（文・画像・リンク・線）を足さない。
- HTML の塊は 1 行ずつ別の出来事で届く。`Tag::HtmlBlock` の始まりから終わりまでの行をつないでから、1 度だけ `strip` へ渡す（1 行ごとに渡すと、行をまたぐタグの続きが字として窓に出る）。
- HTML の塊の文は、行の前後の空白を落とし、タグを落として空になった行を除いて、1 つの `Text` にする。Markdown として読み直さない。`&amp;` などの綴りも字のまま（SSP と同じ）。そのままの URL は探す。
- 落としたタグ 1 つ・コメント 1 つを 1 と数える。

**画像の絞り**（`images.rs`）

```rust
/// タブ 1 つ分の画像の読み手。読んだ大きさと画素数の合計を持つ。
pub(super) struct TabImages<'a> { /* folder・読んだもの・合計 */ }
impl TabImages<'_> {
    /// 指し先の画像を読む。出せなければ理由を返す。
    pub(super) fn load(&mut self, written: &str) -> Result<LoadedImage, Refused>;
}
/// PNG か JPEG の見出しから幅と高さを読む。どちらでもない・見出しが壊れているときは None。
fn pixel_size(bytes: &[u8]) -> Option<(u32, u32)>;
```

確かめる順（前で断れば、後のことはしない。1〜2 はファイルに触らない）:
1. `%` の符号化を戻す。UTF-8 にならなければ断る。
2. `/` か `\` で始まれば断る。`/` と `\` で分け、空の部分と `.` を飛ばし、残りが全部 `areka_nar::is_valid_one_level_name` を通らなければ断る。この関数は `:`（ドライブ名・スキーム・別ストリーム）・`..`・装置の名前・使えない字をどれも断る。
3. 前に読んだものが在れば、ファイルはそれを使う（鍵は、分けた部分を小文字にしてつないだもの）。
4. 説明書のフォルダから 1 段ずつ `std::fs::symlink_metadata` を見て、`is_symlink()` が真なら断る。この判定はジャンクションにも真を返し、先をたどらない。
5. 普通のファイルでない・`MAX_IMAGE_BYTES` を超える → 断る。
6. 見た大きさを限りとして読む。`pixel_size` が None か、幅か高さが 0 → 断る。`MAX_IMAGE_PIXELS` を超える → 断る。画素数は `u64` で掛ける。JPEG の区切りは、長さが 2 に満たないか残りより長ければ None にする。JPEG の向きの印が横倒し（5〜8）なら、幅と高さを入れ替える。
7. 出す回数ごとに、ファイルの大きさと画素数をそれぞれの合計に足す（上流は、画像の部品 1 つごとにバイト列を写す）。`MAX_TAB_IMAGE_BYTES` か `MAX_TAB_IMAGE_PIXELS` を超える → 断り、以後の画像も全部断る。読む前にも、見た大きさを足すと `MAX_TAB_IMAGE_BYTES` を超えるなら、読まずに同じく断る。読んだ後に断ったファイル（PNG でも JPEG でもない・画素数の超過・途中の読み取りの失敗）の大きさも、読んだ 1 回だけ合計に足す。足さないと、大きなファイルをいくつも指すだけで、読む量が上限を超えて増え続ける。

- 断ったら、その位置に「名前（画像を表示できません）」の `Text` を置く。名前は代わりの文字で、無ければ指し先の最後の部分。長い `data:` に備えて、名前と記録の指し先は先頭の 100 字で切る。
- 記録は `warn!(event = "readme_image_refused", source, reason, folder)`。同じ指し先は 1 度だけ残す。

### 本体: 窓と読み込み

#### ReadmeLoad
- `read_one` は、ファイルの名前が `is_markdown_name` なら `TabBody::Blocks`、ほかは `TabBody::Plain` を作る。画像の基準はファイルの入っているフォルダ。
- `markdown_body(kind, path, text, convert: impl FnOnce(&str) -> Option<Converted>) -> TabBody` が `catch_unwind` で `convert` を包む（`load_or_empty` と同じ形）。panic なら `error!(event = "readme_markdown_failed", kind, path, detail)`（`detail` は先頭の 200 字）、None なら `warn!(event = "readme_markdown_refused", kind, path, reason = "line_prefix")` を残し、どちらも「Markdown として表示できませんでした。理由は areka の記録にあります。」と空行を先頭に付けた字のままの文にする。
- 下の端の文: 「`README.md`　`UTF-8`」。名前は、フォルダの一覧（`read_dir`）から大文字と小文字を区別せずに一致した綴り。一覧を読めなければ探した綴り。読めなかったタブは名前だけ。
- キーのファイルが無いときの警告: 3 つの種類のどれも、descript を `areka_parsers` の `decode`＋`parse_kv_lowercased` で読み、空でない `readme` の値が在って、選んだ道がその値で終わらなければ（`Path::ends_with`）`warn!(event = "readme_key_missing", kind, written, chosen)`。`catalog.rs` に口を足さないための読み直しで、窓を開くときに 1 度だけ走る。
- 足す記録: `readme_markdown_cut`（`warn!`・`limits`）・`readme_markdown_too_deep`（`warn!`）・`readme_markdown_html_dropped`（`info!`・`count`）・`readme_first_line_charset_unknown`（`warn!`・`label`）。どれも `kind` と `path` を付ける。

#### ReadmeWindow
- `Request` に `runner: Option<TalkRunner>`、`ReadmeLoads` に `shown: Option<TalkRunner>` を足す。`request_load` が `readme::runner_of` で組み、`drain_readme_loads` が窓を頼む腕で `shown` へ移す。
- 後から頼んだ説明書を残す。`Request` に頼んだ順の番号 `serial`、`ReadmeLoads` に最後に配った番号 `last_serial` と最後に出した番号 `shown_serial` を持つ。読み込みは頼みごとに別のスレッドなので、先に頼んだ重い説明書が後から届くことがある。`shown_serial` より前の番号の結果は、窓にも関連付けの道にも出さず、`debug!(event = "readme_window_outdated", seat, serial, shown)` を残す。預かった前面の戻しは、出さないときも送る。窓を頼む道でタブの無い記述だったときと、土台が止まっていて何も出さなかったときは、`shown_serial` を進めない。読み込まずに OS へ渡す道（`open_now_by_os`）も番号を配って進めるので、まだ読んでいる前の頼みは後から開かない。
- 窓を閉じても、最後の記述（画像のバイト列を含む）は `app.rs` の `texts` に残り、次の説明書を出したときに入れ替わる。閉じたときに `texts` から外すと、上流は待っている「窓を出す」頼みも一緒に捨てる。閉じている途中に届いた頼みを、開いた窓を前へ出す頼みと見分ける公開の口が無いので、外さない。
- `pub(crate) fn open_link(world: &World, url: &str)`: 控えを写して `readme::open_link` を呼ぶ。控えが無ければ `error!(event = "readme_link_dropped", destination)`。
- `icon_actions::dispatch` の腕: `Notice::LinkPressed { url } => readme_window::open_link(world, &url)`。

### areka-reactor

#### TabApi（線を渡る型）

```rust
/// 文章の窓のタブ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTab {
    pub heading: String,
    pub body: TabBody,
    /// 窓の下の端に出す文。在れば拡大率の選択も出す。
    pub status: Option<String>,
    /// 文章の上に出す写すボタン。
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockBody {
    Text(Vec<TextRun>),
    Code(String),
    Image(BlockImage),
    Rule,
    /// `aligns` は列の寄せ、`rows` は行・マス・マスの中の塊。最初の行は見出し。
    Table { aligns: Vec<CellAlign>, rows: Vec<Vec<Vec<Block>>> },
    /// 押すと `url` を `Notice::LinkPressed` で返す。
    Link { text: String, url: String },
}

/// 表の列の寄せ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellAlign { Left, Center, Right }

/// 同じ形の続く文。`\n` は改行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun { pub text: String, pub bold: bool, pub italic: bool }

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

// Notice に足す腕
/// 文章の窓のリンクが押された。`url` は記述に載せた行き先のまま。
LinkPressed { url: String },
```

#### TextWindow
- 状態に `zoom: usize`（`ZOOMS = [50, 75, 100, 125, 150, 200, 300, 400]` の番号・作るとき 100%）と `failed: BTreeSet<(usize, String)>`（展開に失敗した画像の、タブの番号と指し先）を足す。`input_changed` は `zoom` を残し、`failed` を空にする。窓を閉じると部品ごと捨てられ、次は 100% から始まる。
- `Message` に `ZoomSelected(usize)`・`LinkPressed(String)`・`ImageFailed(usize, String)` を足す。リンクは `send_notice(Notice::LinkPressed { url })`、画像は `error!(event = "reactor_text_window_image_failed", window, source)` を残して `failed` に入れる。
- 根の `Border` の中身を `Grid`（行は `STAR` と `Auto`）にし、上に今の `TabView`、下に「拡大率の `ComboBox`（読み上げの名前は「拡大率」）と下の端の文」を置く。下の行は、選ばれたタブの `status` が在るときだけ出す。バージョン情報の窓は `status` が無いので、見た目は変わらない。
- `Plain` は今の `TextBlock`。`status` が在るときだけ文字の大きさ 14 × 率を付ける。`Blocks` は `blocks.rs` へ渡す。どちらも、Esc を受ける今の `Border` と `ScrollViewer` の中に置く。`ScrollViewer` には窓の題を鍵に付け、別のゴーストの説明書に替わったら作り直して先頭から見せる。同じゴーストの説明書の読み直しでは、読んでいた位置が残る。同じ名前のゴーストが 2 つ在ると題も同じになるので、片方からもう片方の説明書に替わっても位置が残る。
- 文章の窓（説明書とバージョン情報）を開いたときと、窓を開いたまま中身が替わったときは、選ばれているタブの本文の `Border` に焦点を頼む（`ElementRef::request_focus_result`）。頼まないと、WinUI は焦点を拡大率の選択へ置き、↓ や Page Down や Home がスクロールでなく拡大率の選択に届くため。拡大率の選択が無いバージョン情報の窓では、題の帯を押した後に Esc も届かない。本文の `Border` には、読み上げのためにタブの見出しを名前として付ける。中身は画面に載るまで焦点を断るので、50 ミリ秒おきに 20 回まで頼み、それでも取れなければ `warn!(step = "focus")` を残す。タブの見出しを押して切り替えたときは頼まない（`version-info-menu` の決めのまま。焦点は見出しに残り、Tab か本文のクリックで本文へ移る）。
- Esc を受ける一番外側の `Border` は、題の帯も含む窓の中身の全体を包む（`window/mod.rs` の `whole_window`）。この `Border` は、中のどの部品も受けなかったマウスのボタンの離しも受ける。受けないと、題の帯や何も無い所を押したときに、WinUI が焦点を窓の一番外側の `ScrollViewer`（こちらの部品の外）へ移し、Esc がこちらに届かなくなるため（WinUI のソースから読んだ原因。`research.md` 15 章）。文章の窓と設定の窓が同じ関数を使う。
- `body_bytes` の記録は、塊のタブでは文とコードの長さの和にする。

#### BlockView
- 塊 1 つの部品: 字下げ（`depth` × 20）と引用の左の線を持つ `Border`。`marker` が在れば、中を `Grid`（`Auto`・`STAR`）にして記号の `TextBlock`（`min_width` 20）を左の列に置き、`Border` の字下げを 1 段減らす。記号の無い塊は、同じ段の記号つきの塊の文と左端がそろう。字下げは拡大率に合わせて広げない（400% の 16 段が窓の幅を超えるため）。
- `Text`: `RichTextBlock` 1 つ。`\n` で分けて `Run` と `LineBreak` を並べる。大きさは段落 14・見出し 1〜6 が 28・22・18・16・16・16 で、率を掛ける。見出しは `automation_heading_level` も付ける。
- `Link`: `HyperlinkButton` に `on_click` だけを付け、中身は折り返す `TextBlock`。`automation_name` に同じ字を付ける。
- `Code`: 地の色のある `Border` と、`font_family("Consolas, MS Gothic")`・折り返し・選択つきの `TextBlock`。
- `Image`: `Stretch::Uniform`・左寄せ・`max_width`（幅 × 率）・`automation_name`・`on_failed`。`failed` に在れば `fallback` の字。
- `Table`: `Grid`。列は `GridLength::Star(列の比)`、行は `Auto`。マスは線のある `Border` と縦の `StackPanel`。見出しの行は地の色つき。列の寄せは、マスの中の塊それぞれのいちばん外の `Border` の `horizontal_alignment` で付ける（部品は増えない）。
- `Rule`: 高さ 1 の `Border`。
- 色は半透明の灰色 2 つ（地 `argb(0x20, 0x80, 0x80, 0x80)`・線 `argb(0x80, 0x80, 0x80, 0x80)`）。下地の明るさによらず見分けがつく見込みで、明暗の切り替えを追わなくてよい。
- 塊 1 つの部品は 9 つまで。ふつうの塊は 2〜5 で、いちばん多いのは、箇条書きの項目の中の 1 マスだけの表にリンクが在るとき（字下げの `Border`・記号の `Grid`・記号・表の `Grid`・マスの `Border`・`StackPanel`・塊の `Border`・ボタン・字）。3 つのタブで 27,000 なので、上流の 65,536 に届かない。塊に部品を足すときは、`markdown/mod.rs` の確かめの式も直す。

## Error Handling

| 起きること | 窓に出すもの | 記録 |
|---|---|---|
| 説明書を読めない | 今の「〜を読めませんでした」 | `readme_window_unreadable`（今のまま） |
| 上限を超えた・閉じ忘れた HTML | 先頭と終わりに「途中まで」の文 | `readme_markdown_cut` |
| Markdown の処理の panic | 短い断りと字のままの文 | `readme_markdown_failed` |
| 行の頭の幅が上限を超えた | 短い断りと字のままの文 | `readme_markdown_refused` |
| 画像を出せない（areka の絞り） | 名前と断り | `readme_image_refused` |
| 画像を出せない（OS の展開） | 名前と断り | `reactor_text_window_image_failed` |
| リンクを OS が開けない | 出さない | `open_external_failed`（今のまま） |

- どれもメッセージボックスを出さない。
- わざと遅くなる綴りのうち、入れ子を深くするものは、読む前の幅の確かめで断る。幅が 250 の説明書は、試した 6 つの形がどれも 1 MiB で 0.2 秒以内に読み終えた（`pulldown-cmark` v0.13.6・最適化 `z`）。ほかの約 55 通りの意地の悪い綴りも 0.3 秒以内（`design-validation.md`）。残る遅れは読み込みのスレッドだけが受ける。

### Security Considerations
- 通信する口を持たない。画像は確かめたバイト列だけを渡し、`Image` の URI の口と `HyperlinkButton::navigate_uri` と `RichTextHyperlink` は使わない。
- 読むファイルは、`images.rs` の `load` を通った画像だけ。リンクの先は在るかも見ない。
- 開く行き先は、押す前に見えている字と同じ字。開く直前にもう一度 `classify_link` を通す。

## Testing Strategy

兄弟ファイルの単体テスト。危ない検体は `TempPath` で `target\test-roots\` の下に作り、ジャンクションは `icon_image_tests.rs` と同じ `mklink /J` で作る。

| テスト | 確かめること | 要件 |
|---|---|---|
| `readme_names_tests` | 9 つの順・キーが在っても後に 9 つ・空のキー・`.MD`／`.Markdown` | 1.1, 1.2, 8.3 |
| `catalog_tests` | 両方を置くと `readme.md`・キーの指すファイルが無いと 9 つの名前へ・`sub\x.txt` は受けないまま・「えも？？」は `readme.md` | 1.1〜1.3, 1.5, 8.5 |
| `readme_tests`（areka-session） | 関連付けの道は Markdown でない名前が先・キーが先頭のまま・`README` という名前のフォルダを選ばない・警告は開くときだけ・`open_link` が控えのゴーストの名前で 1 件だけ送る・`file:` は送らない | 1.6〜1.8, 4.1, 4.5, 4.11 |
| `readme_script_e2e_tests` | 関連付けの道は `readme.txt` のまま（期待値を変えない。説明書を消す支度が両方の名前を消すことを確かめる） | 8.5 |
| `charset/readme_tests` | 1 行目の指定が `readme.charset` に勝つ・BOM に負ける・行が消える・知らない名前・UTF-16 の指定 | 2.14〜2.16 |
| `builder_tests` | 上の表の塊すべて・かっこの隣の `**`（2 組が並ぶ文・`\**`・`2 ** 3`・組の無い `値は2**（a）です。**注意**です` の今の出方）・HTML と脚注の名前に印が残らないこと・番号の始まり・☑☐・脚注・打ち消し線・表の列の寄せ・20 段の入れ子・リンクの位置（途中・終わり・1 つだけ・見出し・マスの中・画像のリンク） | 2.1, 2.3〜2.12, 3.9, 4.3, 6.7 |
| `links_tests` | `（URL ）`・全角の字の手前・終わりの句読点・`<a@b.c>`・見えない字・文字の側の向きを変える字・相対パスと `#` と `file:` | 4.1, 4.2, 4.4, 4.7, 4.8 |
| `html_tests` | 塊と文の途中のタグ・`<br>`・`<script>`／`<style>`／コメントの中身・空行をまたぐ閉じ・閉じ忘れ・引用符の中の `>`・複数の行にまたがるタグ・数 | 6.3, 6.4 |
| `images_tests` | 断る綴りの一覧（ファイルに触る前に断る）・`%20` と `%2e%2e`・ジャンクション（中を指すものも）・名前と中身の食い違い・PNG と JPEG の寸法・壊れた区切り・極端な縦横（1 × 32,000,000）・1 枚と合計の上限・16 MiB のファイルを 5 回指すと 5 回目から出さない | 3.1〜3.7, 6.2, 8.4 |
| `mod_tests` | 4 つの上限の手前と 1 つ超え・行の頭の幅（256 と 257・1 行に並べる形・字下げで積む形・タブ・字のままに進む）・閉じ忘れた HTML の「途中まで」の文・空白の無い長い 1 行の切り方・先頭と終わりの文・検体 3 つ（えも？？・クローディア・紺野ややめ）の塊の並び | 6.5, 6.6, 6.11 |
| `readme_load_tests` | 名前で道が分かれる・`.txt` の中の記号が字のまま・1 MiB を超える `.txt` を切らない・下の端の文の綴り・panic と行の頭の幅で字のまま・画像だけが変わると記述が違う | 2.2, 5.1, 5.7, 6.8, 6.9, 7.6 |
| `text_tests`・`blocks_tests` | 拡大率の段と既定・入力が替わっても率が残る・見出しの大きさの順・列の比・文の部品への分け方 | 2.3, 5.2, 5.4, 5.5 |
| `icon_actions_tests`・`readme_window_tests` | 知らせが `open_link` へ届く・控えが無いときの記録・後から頼んだ説明書が残る | 4.5, 4.11 |

### 実機の確かめ

`readme_markdown_real_run.rs`（`AREKA_REACTOR_REAL_RUN` が在るときだけ動く・筋書き `AREKA_REACTOR_TRIAL=readme:0,0`・束縛と窓の列挙は `reactor_menu_real_run.rs` と同じく既存の支えを `#[path]` で使う）の 1 本:
- 検体 `emo2` の写しの、ゴースト・シェル・バルーンの 3 か所に上限いっぱいの `readme.md` を置く。文は 256 KiB、塊は文 500 と押せるリンク 500、切れ目 5,000、画像は画素数の合計と大きさの合計がそれぞれ上限に届く組。3 か所のうち 1 つは、塊の代わりに 1,000 マスの横に長い表（1,000 列 × 1 行）にする。
- 窓が組んで描くのは選ばれているタブだけなので、置く場所を回して 3 回起こす。いちばん長く応えなかった置き方は、もう 2 回起こす。
- 落ちずに開く・開くまでの時間（`open_ms`）・その間の描画の tick が途切れない・開いた窓が 5 秒を超えて応えないことが無い・終了コード 0 を確かめる。最適化したビルド（`--release`）で走らせる。
- 目標は、開いた窓が応えない時間が約 2 秒以内、頼んでから読めて応えるまでが約 4 秒以内。上限いっぱいの説明書の実測は、この線の前後。応えない時間は、文の説明書の 8 回で 1.13〜2.57 秒（4 回が 2 秒を超えた）。応えるまでは、表も入れた 10 回で 1.1〜4.7 秒（1 回が 4 秒を超えた。research.md の「実機の測り」）。5 秒は、ほかの仕事の重なりを見込んだ赤の線。

手で確かめて research.md に日付つきで残すもの:
1. 「えも？？」とクローディアの「説明書」を選んでから先頭が読めるまで（`readme_window_requested` から `reactor_text_window_opened` までの記録の時刻の差と、画面の録画）。上限 1 秒。
2. 3 つの検体の見た目。明るい画面と暗い画面で、引用・コード・表の見出しが見分けられるか。
3. 拡大率の 8 段・窓の幅を替えたときの折り返しと画像の縮み・拡大した画像の鮮明さ・スマートフォンの縦の写真（EXIF の回転）の大きさ。
4. Tab と Enter でリンクを開く・塊を選んで Ctrl＋C・リンクを選んだままの Esc・拡大率の一覧が開いているときの Esc。
5. リンクを押した結果と `open_external` の記録。ゴーストを切り替えた後も押す。
6. 上限いっぱいの窓で 3 つのタブを順に選び、画像の展開の間に窓とキャラクターが止まらないか・メモリの大きさ（上流は、画像の部品が画面に載ってから展開するので、上の試験では選ばれているタブの画像しか展開されない）。極端な縦横の画像も 1 枚入れる。

上限いっぱいの走りがこの目標を大きく超えるなら、定数と要件 3.6・6.5 の数を一緒に下げる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | キーのファイルを使う | ReadmeNames, SessionReadme | `readme_candidates` | 選んでから |
| 1.2 | 9 つの名前の順 | ReadmeNames | `README_NAMES` | 選んでから |
| 1.3 | 3 つの種類で同じ | ReadmeNames | `catalog::readme_file`（今のまま） | — |
| 1.4 | 順と表示を同じ版で | 全部を 1 つの PR で着地 | — | — |
| 1.5 | 場所の絞りは今のまま | 変えない（`resolve_shell.rs`・`catalog.rs`） | — | — |
| 1.6 | 関連付けの道の順 | SessionReadme | `open_from_world` | — |
| 1.7 | 選べるかの決め方 | SessionReadme | `is_available` | — |
| 1.8 | 落ちたときの警告 | ReadmeLoad, SessionReadme | `readme_key_missing` | 選んでから |
| 2.1 | CommonMark と表 | Markdown | `convert` | 選んでから |
| 2.2 | 字のままの説明書 | ReadmeLoad | `TabBody::Plain` | 選んでから |
| 2.3 | 見出しの大きさ | BlockView | `Block::heading` | — |
| 2.4 | 太字と斜体 | Markdown, BlockView | `TextRun` | — |
| 2.5 | 箇条書き・番号・☑☐ | Markdown, BlockView | `Block::marker`・`depth` | — |
| 2.6 | 引用 | BlockView | `Block::quoted` | — |
| 2.7 | コードブロック | BlockView | `BlockBody::Code` | — |
| 2.8 | 行内コード | Markdown | `TextRun` | — |
| 2.9 | 表 | Markdown, BlockView | `BlockBody::Table` | — |
| 2.10 | 区切り線 | BlockView | `BlockBody::Rule` | — |
| 2.11 | 1 つだけの改行 | Markdown | `TextRun` の `\n` | — |
| 2.12 | 決まりに無い書き方は字のまま | Markdown | 選択肢 3 つ・脚注の戻し | — |
| 2.13 | 選んで写す | BlockView, TextWindow | `is_text_selection_enabled` | — |
| 2.14 | 文字コードの順 | ReadmeDecode | `decode_readme` | 選んでから |
| 2.15 | 1 行目を出さない | ReadmeDecode | `decode_readme` | — |
| 2.16 | 知らない名前の警告 | ReadmeDecode, ReadmeLoad | `unknown_first_line` | — |
| 3.1 | 相対パスの画像 | Markdown | `TabImages::load` | 選んでから |
| 3.2 | `%20` を戻す | Markdown | `TabImages::load` の 1 | — |
| 3.3 | 断るパス | Markdown | `TabImages::load` の 2 | — |
| 3.4 | リンクとジャンクション | Markdown | `TabImages::load` の 4 | — |
| 3.5 | 中身で見分ける | Markdown | `pixel_size` | — |
| 3.6 | 画像の上限 | Markdown | 定数・`TabImages::load` の 5〜7 | — |
| 3.7 | 代わりの文字と記録 | Markdown, TextWindow | `BlockImage::fallback` | — |
| 3.8 | 比と大きさ | BlockView | `BlockImage::width` | — |
| 3.9 | 文の途中の画像 | Markdown | 塊の分け方 | — |
| 3.10 | 読み上げの名前 | BlockView | `BlockImage::name` | — |
| 4.1 | 押せる行き先 | Markdown, SessionReadme | `is_openable_link` | リンク |
| 4.2 | 「文字（URL）」 | Markdown | `BlockBody::Link` | — |
| 4.3 | リンクの位置 | Markdown | 塊の並び | — |
| 4.4 | そのままの URL | Markdown | `links.rs` | — |
| 4.5 | 開く処理と記録 | ReadmeWindow, SessionReadme | `open_link`・`Notice::LinkPressed` | リンク |
| 4.6 | 押すまで開かない | BlockView | `on_click` だけ | リンク |
| 4.7 | 押せないリンク | Markdown | `links.rs` | — |
| 4.8 | 見えない字 | Markdown | `links.rs` | — |
| 4.9 | Tab と Enter | BlockView | `HyperlinkButton` | — |
| 4.10 | 開けなかったとき | 今の `opener::execute` | `open_external_failed` | リンク |
| 4.11 | ゴーストが替わった後 | ReadmeWindow | `ReadmeLoads::shown` | リンク |
| 5.1 | 下の端の表示 | ReadmeLoad, TextWindow | `TextTab::status` | — |
| 5.2 | 8 つの段と既定 | TextWindow | `ZOOMS` | — |
| 5.3 | 3 つのタブに効く | TextWindow, BlockView | `zoom` | — |
| 5.4 | 率を保つ | TextWindow | `input_changed` | — |
| 5.5 | 閉じたら忘れる | TextWindow | 部品の状態 | — |
| 5.6 | タブに合わせて替える | TextWindow | `selected` | — |
| 5.7 | 読めないときは名前だけ | ReadmeLoad | `TextTab::status` | — |
| 6.1 | 通信しない | Markdown, BlockView | Security の節 | — |
| 6.2 | 読むのは画像だけ | Markdown | `TabImages::load` | — |
| 6.3 | HTML を落とす | Markdown | `HtmlStripper` | — |
| 6.4 | 落とした数 | Markdown, ReadmeLoad | `html_dropped` | — |
| 6.5 | 4 つの上限 | Markdown | 定数・数え方 | — |
| 6.6 | 途中までの印 | Markdown, ReadmeLoad | `cut` | — |
| 6.7 | 深い入れ子 | Markdown, ReadmeLoad | `too_deep` | — |
| 6.8 | 字のままには当てない | ReadmeLoad | `TabBody::Plain` | — |
| 6.9 | 失敗したら字のまま | ReadmeLoad | `markdown_body` | — |
| 6.10 | メッセージボックスなし | Error Handling | — | — |
| 6.11 | 上限いっぱいで落ちない | Markdown, BlockView | 確かめの式・実機の試験 | — |
| 6.12 | 数は 1 か所 | Markdown | `mod.rs` の定数 | — |
| 7.1 | スレッドを待たせない | ReadmeLoad, BlockView | 読み込みのスレッド・`SetSourceAsync` | 選んでから |
| 7.2 | キャラクターが止まらない | 今の reactor のスレッド | 実機の試験 | — |
| 7.3 | 1 秒以内 | 全部 | 実機の測り 1 | 選んでから |
| 7.4 | スクロール | TextWindow | `ScrollViewer`（今のまま） | — |
| 7.5 | 幅に合わせる | BlockView | 折り返し・`Stretch::Uniform` | — |
| 7.6 | 読み直しと差し替え | ReadmeLoad | `replaces`（今のまま）・`BlockImage::bytes` | 選んでから |
| 7.7 | Esc | TextWindow | `on_preview_key_down`（一番外側は `whole_window`） | — |
| 8.1 | `dist/README.txt` | 文書 | — | — |
| 8.2 | 網羅台帳 | 文書 | — | — |
| 8.3 | 決定論のテスト | Testing Strategy | — | — |
| 8.4 | 危ない検体 | `html_tests`・`images_tests`・`mod_tests`・`builder_tests` | `TempPath` | — |
| 8.5 | 期待値 | `catalog_tests`・`readme_script_e2e_tests` | — | — |
| 8.6 | 測りの記録 | 実機の確かめ | research.md | — |
| 8.7 | ライセンスの表示 | 文書 | `THIRD-PARTY-NOTICES.md` | — |

## Open Questions / Risks

開発者に聞くものは残っていない（設計の議題 6 つは 2026-12-22 に推奨案で決まり、要件の文末の表に書いた）。

**知っておくこと**
1. 塊の終わりに空白だけを挟んで続くリンクは、最後の 1 つだけでなく全部を文から省く。
2. そのままの URL の終わりの句読点（`.` や `,` など）は URL に含めない。
3. 窓の中身が替わる瞬間に押したリンクは、記録のゴーストの名前が新しい方になることがある（行き先は正しい）。
4. 組になっていない `**` がかっこの前に在ると、その後ろの太字の位置がずれる（`値は2**（a）です。**注意**です`）。まれなので直さず、テストで今の出方を固定する。

**実機で確かめるもの**
5. 上限いっぱいの説明書が開くまでの時間（目標を大きく超えるなら、上限の数を下げる）。
6. 表の折り返し・半透明の灰色の見分けやすさ・拡大した画像の鮮明さ。
7. 縦に撮った写真（EXIF の回転）。実機で元の幅の 300 でなく 400 で出たので、JPEG の向きの印（EXIF の Orientation）を読み、横倒しの 5〜8 なら幅と高さを入れ替えて数える。印が読めないときは入れ替えない。
8. 横に長い表と極端な縦横の画像。1,000 列の表は、読めないが、落ちも待たせもしないので、列の数に上限を置かない。極端な縦横の画像で落ちるか待たされるなら、1 辺の長さの上限を決める。
9. 拡大率の一覧が開いているときの Esc（設定の窓では一覧だけが閉じた）。
