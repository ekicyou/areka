# 設計: popup-menu-shell-look

## Overview

**目的**: 右クリックメニューに「着せ替え」のサブメニューを足し、利用者が、右クリックしたキャラクターの着せ替えをその場で選べるようにする。

**使う人**: 着せ替えのあるシェルを使う利用者と、`sakura.menu`・`sakura.menuitem*`・`sakura.menuitemex*` を書いたシェルの作者。

**変わる所**: メニューの枠が 1 つ増える。シェルの `descript.txt` の 3 種類のキーが読まれるようになる。着せ替えの当て方・イベントの中身・メニューを出す流れ・描き方は変えない。

パスの `menu/`・`parsers/`・`seriko/`・`runtime/`・`kanade/` は、それぞれ `crates/areka/src/menu/`・`crates/areka-parsers/src/package/`・`crates/areka-seriko/src/`・`crates/areka-runtime/src/`・`crates/areka-kanade/src/` を指す。

**確かめていないこと**: この文書は Linux で、コードと文書を読んで書いた。ビルド・テスト・SSP の測り・実機の確かめは、どれも行っていない。S1〜S7 と付 1・付 2 は全部「未確認」である。上流の `dressup-change-events` はまだ実装されていないので、`change_by_user`・`dressed_binds`・`DressItem` の新しい欄は、向こうの設計の文書のとおりと仮定した。

### Goals

- 自動・手書き・非表示の 3 通りを、シェルの指定どおりに出す。
- 今着ている物に印を付け、選ぶと利用者の操作として着せ替える。
- メニューを開くとき、seriko の返事を待たない。待っている知らせ（`OnDressupChanged`）も消さない。
- SSP の測りが仮の答えと違ったとき、直す所が表で分かる。

### Non-Goals

- `menu.*` の色・絵・字（オーナードロー）、サムネイル、おすすめのサイト。
- 着せ替えの保存と「最初の姿に戻す」（`dressup-state-save`）。
- プロパティ `*.bind.menu` の読み書き。

## Boundary Commitments

### This Spec Owns

- `menu`・`menuitem*`・`menuitemex*` の読み（型 `DressMenu`）と、読めない行の記録。
- 枠 `Frame::Dressup` の並び・印・選んだときの動作（`menu/dressup_frame.rs`）。
- メニューの登記の 2 つの口: 枠を今回は出さないと答えられる供給関数と、サブメニューの子に置く区切り線。
- UI のスレッドが待たずに今の着せ替えの一覧を読む口（`dress_menu`）。
- 図形 `hanger.svg`。

### Out of Boundary

- 着せ替えの当て方（排他・`mustselect`・`addid`）、2 つのイベントの Reference と送る時機（`dressup-change-events`）。
- 一覧の範囲・順・同じ名前のまとめ方（`composite-shell` の要件 9）。
- メニューを出す・閉じる流れ（`menu/trigger.rs`）、行の寸法と描き方（`areka-reactor`・`menu/win32.rs`・`menu/describe.rs`）。どれも変えない。
- `main.rs`。枠の登記は `shell_frame::register` から呼ぶ。

### Allowed Dependencies

- 向きは今のまま: `areka-parsers` → `areka-seriko` → `areka-runtime` → `areka`。`Cargo.toml` は変えない。
- `menu/dressup_frame.rs` が着せ替えに触る口は、`areka_runtime::dress_source` の `dress_menu`（読む）と `change_by_user`（選ぶ）の 2 つだけにする。
- UI のスレッドから `take_dress` を呼ばない。頼み方が `List` でも呼ばない（返事を待つので画面が止まり、上流の Allowed Dependencies にも反する）。
- `\![bind,…]` の合図を組まない。
- `areka-kanade` で変えるのは、`ALLOWED_RESOURCE_IDS` の 1 行と、その件数の説明・固定のテストだけである。

### Revalidation Triggers

- 上流の SSP の測りで、`change_by_user`・`DressItem`・`dressed_binds`・`LinkTable` の形が変わる。実装の前に `/kiro-validate-design popup-menu-shell-look` をかけ直す。
- `Frame`・`SECTIONS`・`FRAME_CAPTIONS` を変える spec が先に着地する（`start-menu-entry`・`tasktray-minimize`）。
- 枠の登記の場所か、席の seriko の送り手を引く口が変わる（`crate-tangle-interface`）。
- この spec の `ItemBody::Separator`・`dressup_frame.rs` の子の組み立て・`DressMenu` が変わると、`dressup-state-save` が見直す。

## Architecture

### Existing Architecture Analysis

- 枠は供給関数を `MenuRegistry` へ登記し、メニューを開くたびに `trigger.rs` の `ask` が全部をその場で呼ぶ。供給関数は必ず `MenuItem` を返すので、枠を出さない答えが無い。
- 計画（`PlanEntry`）と 2 つの描き方は、入れ子・チェック・子の区切り線をもう扱える。足りないのは登記の側（`ItemBody`）だけである。
- UI は席ごとの `RuntimeWiring` に、今のシェルの `BindResolver` と `DefaultBinds` を持つ。seriko は、着ている組と最後に出した面の写しを、`SerikoSink::worn_binds`・`last_surface` で待たずに読ませている。
- シェルの `descript.txt` は、起動 1 回で 3 か所から読まれる。`BindResolver` を組むのは `runtime/assets.rs` の `build_shell_assets_with_limits` だけで、ここは 1 回の読み込みで 1 度しか通らない。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Desc[shell descript] --> Parse[resolve bind menu]
    Parse --> Resolver[BindResolver]
    Parse --> Log[assets warn once]
    Resolver --> View[dress menu view]
    Copy[seriko worn copy] --> View
    View --> Frame[dressup frame]
    Frame --> Plan[menu plan]
    Plan --> Show[WinUI or Win32]
    Show -->|picked| Change[change by user]
    Change --> Seriko[seriko inbox]
    Change --> Kanade[kanade signal]
```

決めたこと（`research.md` の 6 章に答える）:

| 番号 | 決め | 理由 |
|---|---|---|
| D1 一覧の道 | UI が持つ定義と seriko の写しから、その場で組む（案 A） | 待たないので、期限も、行を後から足す仕組みも要らない。`trigger.rs` を変えない。`take_dress` を通らないので、待っている知らせを消しようがない |
| D2 指定の道 | `ScopeBinds` に欄を足し、`BindResolver` に載せる（案 甲） | `BindResolver` は起動・切り替え・読み直しで運ばれ、入れ替えも済んでいる。指定と一覧が必ず同じシェルの物になる。別の表（乙）は、運ぶ欄と入れ替える行を 5 か所ほど増やす |
| D3 ID を名前に直す所 | parsers。全部の行を読んだ後、同じスコープの `bindgroup*.name` で直す | `BindResolver::name_of` は使えない。同じカテゴリ名・パーツ名の番号が 2 つ在ると、名前表には後の番号しか残らず、前の番号を引けない |
| D4 枠を出さない口 | `MenuRegistry` に `register_optional` を足し、今の `register` はそれを包む | 今の 17 枠の供給関数を 1 つも変えずに済み、同じファイルを触る spec とぶつからない |
| D5 区切り線の型 | `ItemBody::Separator` を足す | `dressup-state-save` の仮定 P3 と同じ形。名前などの欄は使わないので、`MenuItem::separator()` だけで作る |
| D6 端と連続の始末 | `plan.rs` の `convert` がサブメニューの子に当てる | `dressup-state-save` が末尾に足す区切り線にも、同じ決まりが効く |
| D7 登記の場所 | `shell_frame::register` から `dressup_frame::register` を呼ぶ | `ghost_frame::register` が `call_ghost_frame::register` を呼ぶ形と同じ。`main.rs` と `crate-tangle-interface` の受け手に行を足さない |
| D8 送る時機 | 上流の `settle` の規則のまま。kanade を変えない | 要件 4.6。S1 が違えば報告する |
| D9 選んだ後の照らし直し | しない。名前を受け口へ渡し、無い名前は seriko が断って記録する | 要件 4.7 の「定義に名前が無いときだけ何もしない」を、`apply_named_bind` の `NotFound` がそのまま満たす |

### Technology Stack

今ある Rust のクレートと `tracing` だけを使う。依存・束縛・版の変更はない。

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/package/
├── resolve_bind_menu.rs        # menu・menuitem*・menuitemex* の行を DressMenu にする（純粋）
└── resolve_bind_menu_tests.rs
crates/areka/src/menu/
├── dressup_frame.rs            # 着せ替えの枠: 並び・印・動作・登記
└── dressup_frame_tests.rs
crates/areka/src/runtime_tests/
└── dressup_menu_tests.rs       # 項目を選んでから、姿と SHIORI の要求まで
crates/areka/menu-icons/hanger.svg  # 開発者が選んだ図形の原本（手描き）
```

SSP の測りは `measurements.md`、実機の確かめは `verification.md` として、この spec のフォルダに残す。

### 変えるファイル（本番）

| ファイル | 変えること |
|---|---|
| `parsers/model.rs`・`parsers/mod.rs` | `DressMenu` ほかの型、`ScopeBinds::menu`、再公開 |
| `parsers/resolve_bind.rs` | `menu` に一致するキーと `menuitem` で始まるキーをスコープごとに集める腕と、走査の後に `read_menu` を呼ぶ行 |
| `seriko/bind.rs` | `BindResolver` に自前の `DressMenu` の表と、引く関数 `dress_menu` |
| `seriko/bind_list.rs`・`seriko/lib.rs` | 一覧の計算を借り口と着ている組を受け取る関数に分け、写しから組む入口 `dress_list_from_copy` を足す |
| `runtime/assets.rs` | 使えない行の `warn!` |
| `runtime/dress_source.rs`（上流が作る） | `DressMenuView` と `dress_menu` |
| `kanade/schedule/resources.rs` | `dressuprootbutton.caption` の 1 行、件数の説明（29 → 30）、固定のテスト |
| `menu/mod.rs` | `Frame::Dressup`・`OptionalSupplier`・`register_optional`・`ItemBody::Separator`・`MenuItem::separator` |
| `menu/plan.rs` | 子の区切り線の写しと、端・連続の始末 |
| `menu/layout.rs` | 「シェル」の下に 1 行 |
| `menu/captions.rs` | `(Some("dressuprootbutton.caption"), Frame::Dressup, "着せ替え")` を「シェル」の次に |
| `menu/icons.rs` | `of_frame` に 1 腕 |
| `menu/shell_frame.rs` | `register` の中で `dressup_frame::register` を呼ぶ 1 行 |

直すテストと数は「着手前に測り直す所」に並べた。

**`brief.md` の 2026-12-28 の範囲に無いファイル**: `runtime/assets.rs`・`runtime/dress_source.rs`（D1・D2。写しと定義の両方を引けるのは `areka-runtime` だけ）、`kanade/schedule/resources.rs`（要件 1.5 の例外）、`seriko/bind.rs`（D2）、`menu/shell_frame.rs`（D7）。逆に、範囲に在る `seriko/actor_sink.rs` には触らない。

### 変えるファイル（文書）

- `doc/ukadoc-coverage/ledger/assets.toml`: 着せ替えの 9 行と `menu.*` の 21 行。`ledger/shiori.toml`: `dressuprootbutton.caption`。`roadmap-draft.md` のこの spec の `owner_count`（22 → 10）と理由の文。件数の文書は `ukadoc-survey` で作り直す。
- `doc/compat-architecture.md` §8、`doc/settings-map.md`、`book/src/usage-menu.md`、`doc/pasta-real-run.md` の段 6 の行。
- `.kiro/steering/structure.md` の `menu/` の行（枠の数と `dressup_frame`）、`crates/areka/menu-icons/README.md`。

## System Flows

```mermaid
sequenceDiagram
    participant U as user
    participant M as menu
    participant R as areka-runtime
    participant S as seriko
    participant K as kanade
    U->>M: right click
    M->>R: dress menu
    R-->>M: spec and list from copies
    U->>M: pick a part
    M->>R: change by user
    R->>S: user dress
    R->>K: DressTouched
    S-->>U: new look
    Note over K: waits until no talk is running
    K->>S: take changes
```

- 開くときに seriko へ送る物は無い。受信箱にまだ残っている着せ替えは印に出ないが、選んだ操作はその後ろに並ぶので、当たる順は送った順になる。
- シェルの差し替えを seriko に頼んでから seriko が処理するまでは、UI の定義だけが新しい。この間に開くと、印が前のシェルの組で付くことがある。次に開けば直り、選んだ項目は新しい定義の名前で当たる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 右クリックしたキャラクターの分だけ | DressupFrame, DressMenuPort | `MenuContext::scope` |
| 1.2 | 「シェル」のすぐ下 | MenuBase | `SECTIONS` |
| 1.3 | アイコンからは本体側 | — | `tray_open.rs` がスコープ 0 で開く（今のまま） |
| 1.4 | 無ければ選べない見出し | DressupFrame | `enabled` |
| 1.5 | `dressuprootbutton.caption` | MenuBase, CaptionName | `FRAME_CAPTIONS`・`ALLOWED_RESOURCE_IDS` |
| 1.6 | 開発者が選んだアイコン | HangerIcon | `of_frame` |
| 1.7 | 行の寸法をそろえる | — | 描く側が全部の行に同じ寸法を当てる（今のまま） |
| 1.8 | 標準のメニューでも同じ | MenuBase | 2 つの描き方が同じ計画を読む |
| 2.1, 2.2, 2.3, 2.4 | `auto`・`hidden`・手書き・指定なし | DressupFrame | 「並びの選び方」の表 |
| 2.5 | キャラクターごと | MenuParse, DressMenuPort | `split_scope`・`BindResolver::dress_menu` |
| 2.6 | 知らない値 | MenuParse, MenuLog | `skipped` |
| 3.1, 3.2 | 自動の並び | DressupFrame | `auto_rows` |
| 3.3, 3.4 | 手書きの並び | MenuParse, DressupFrame | 番号の順・`written_rows` |
| 3.5 | 区切り線 | MenuBase | `ItemBody::Separator`・`tidy_separators` |
| 3.6 | 使えない行 | MenuParse, MenuLog | `skipped` |
| 3.7 | 同じ名前は 1 つ | DressupFrame, DressMenuPort | 段ごとに名前で見る |
| 3.8 | 合成シェルは自身の分だけ | DressMenuPort | `BindResolver` は自前の表だけを持つ |
| 4.1 | 開くたびに作り直し、印を付ける | DressMenuPort, DressupFrame | `dress_list_from_copy` |
| 4.2, 4.3, 4.4 | 着ける・外す・着たまま | DressupFrame | 「選んだときに渡す値」の表 |
| 4.5 | 台本を待たず、止めない | DressupFrame | `change_by_user` は受信箱へ入れるだけ |
| 4.6 | 2 つのイベント | — | 上流の `settle`（変えない） |
| 4.7 | 定義に無い名前 | DressupFrame | seriko の `NotFound` の記録 |
| 5.1 | 一覧を受け取れない | DressMenuPort, DressupFrame | `None` と `dressup_list_unavailable` |
| 5.2 | 待ちの上限 | DressMenuPort | 上限は 0（待たない） |
| 5.3 | 選んだ記録 | DressupFrame | `menu_dressup_selected` |
| 5.4 | 読み込みごとに 1 回 | MenuLog | `build_shell_assets_with_limits` |
| 6.1, 6.2, 6.3, 6.4 | SSP の測り | — | 「仮の答えと直す所」・最初のタスク |
| 7.1, 7.2, 7.3 | テスト | — | Testing Strategy |
| 7.4 | 実機の確かめ | — | Testing Strategy の「実機」 |
| 7.5, 7.6, 7.7 | 台帳・§8・説明 | — | 「文書に書くこと」 |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 |
|---|---|---|---|---|
| MenuParse（`parsers/resolve_bind_menu.rs`・`model.rs`） | parsers・純粋 | 3 種類のキーの読み | 2.5, 2.6, 3.3, 3.6 | `resolve_bind.rs`（P0） |
| DressMenuPort（`seriko/bind.rs`・`bind_list.rs`・`runtime/dress_source.rs`） | seriko・runtime | 指定と一覧を待たずに渡す | 1.1, 3.7, 3.8, 4.1, 5.1, 5.2 | 上流の `dressed_binds` の計算（P0） |
| MenuLog（`runtime/assets.rs`） | runtime | 使えない行を 1 回だけ記録する | 2.6, 3.6, 5.4 | MenuParse（P0） |
| MenuBase（`menu/mod.rs`・`plan.rs`・`layout.rs`・`captions.rs`） | areka | 枠を出さない口・区切り線・枠の表 | 1.2, 1.5, 1.8, 3.5 | なし |
| CaptionName（`kanade/schedule/resources.rs`） | kanade | 名前を 1 つ許す | 1.5 | なし |
| HangerIcon（`menu/icons.rs`・`menu-icons/hanger.svg`） | areka | 図形 | 1.6 | 開発者の選択（P0） |
| DressupFrame（`menu/dressup_frame.rs`） | areka | 並び・印・動作 | 1.1, 1.4, 2.1〜2.4, 3.1〜3.7, 4.1〜4.7, 5.1, 5.3 | DressMenuPort・MenuBase・`change_by_user`（P0） |

### areka-parsers

#### MenuParse

```rust
/// 着せ替えのメニューの指定（スコープ 1 つ）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DressMenu {
    /// `menu` の値。無いか、`auto` でも `hidden` でもなければ `None`。
    pub mode: Option<DressMenuMode>,
    /// `menuitem*`・`menuitemex*` の使える行（番号の順）。どちらも 1 行も書かれていなければ `None`。
    pub rows: Option<Vec<DressMenuRow>>,
    /// 使わなかった行。
    pub skipped: Vec<SkippedMenuLine>,
}
pub enum DressMenuMode { Auto, Hidden }
pub struct DressMenuRow {
    /// `menuitemex*` のメニュー名（`menuitem*` なら `None`）。
    pub heading: Option<String>,
    pub entry: DressMenuEntry,
}
pub enum DressMenuEntry { Separator, Part { category: String, part: String } }
pub struct SkippedMenuLine { pub key: String, pub value: String, pub line: usize, pub reason: &'static str }

/// 1 つのスコープの行（スコープの頭を除いたキー・元のキー・値・行）を読む。
pub(super) fn read_menu(lines: &[MenuLine<'_>], names: &[BindGroupName]) -> DressMenu;
```

どの型にも `Clone, Debug, PartialEq, Eq` を付ける。

- `menuitemex` を `menuitem` より先に見る。キーの番号は今の `decimal_u32` で読み、（番号、`menuitem` が先）の順に並べ直す。
- `menuitemex*` の値は、最後のカンマで切る。前がメニュー名、後ろが ID になる（付 2）。カンマが無い値（`sakura.menuitemex0,-` など）は「メニュー名が空」として飛ばす。メニュー名は 1 段の見出しとして扱う（付 1）。
- `-` の行も同じ順に入れる。端と連続の始末はしない（D6）。
- 使えない行の理由は、「値が auto でも hidden でもない」「キーの番号を読めない」「メニュー名が空」「ID が番号でも - でもない」「ID に名前が無い」の 5 つ。
- 使えない行しか無くても、`rows` は `Some(空)` にする。書いた行が在るシェルで自動の並びへ戻すと、作者の指定と違う物が出るからである。
- `read_menu` は `warn!` も `broken_row!` も出さない。何度読んでも記録が増えないようにするためである。
- `char0.`・`char1.` の行は、ほかの着せ替えのキーと同じに読まない。

### areka-seriko と areka-runtime

#### DressMenuPort

```rust
// seriko/bind.rs
impl BindResolver {
    /// 自前の `descript.txt` の、着せ替えのメニューの指定（書かれていなければ `None`）。
    pub fn dress_menu(&self, scope: u32) -> Option<&DressMenu>;
}
// seriko/bind_list.rs
/// UI が持つ定義と seriko の写しから、返事を待たずに一覧を組む。
pub fn dress_list_from_copy(
    resolver: &BindResolver, defaults: &DefaultBinds, sink: &SerikoSink, scope: u32,
) -> Vec<DressItem>;

// runtime/dress_source.rs
/// メニューの 1 回の表示に使う、指定と一覧の写し。
pub struct DressMenuView { pub menu: DressMenu, pub items: Vec<DressItem> }
/// 席の `scope` の写し。席の結線か seriko の送り手が無ければ記録して `None`。
pub fn dress_menu(world: &World, seat: GhostSeatId, scope: u32) -> Option<DressMenuView>;
```

- `BindResolver` は、`with_lenders` で `groups` の `menu` だけを写す。借りた相手の表 `lent` には入れないので、借りた指定は引けない（3.8）。
- `dress_list_from_copy` の着ている組は、`sink.worn_binds(scope)` に連れを足した組とする。一度も着せ替えていなければ、連れまで入れた既定の組を使う。どちらも上流が `DefaultBinds` に持たせる計算（`LinkTable::close`・`dressed_for_scope`）を呼び、ここで連れをたどらない。
- 今の借り口は、`sink.last_surface(scope)` と `DefaultBinds::lenders()` で決める。`ScopeStates::current_lender` と同じ決まりである。
- `dress_list`・`dress_list_with`・`dress_list_from_copy` は、（借り口、着ている組）を受け取る 1 つの関数を呼ぶ。並びと同じ名前のまとめ方を 1 か所に保つためである。
- `dress_menu` は `RuntimeWiring` の `bind_resolver`・`static_binds` と、席の `SerikoSink` を読む。どちらかが無ければ `warn!(event = "dressup_list_unavailable", seat, ghost, scope, reason)` を残す。供給関数は `Input` の系で動き、`RuntimeWiring` が席の表から外れるのは `Update` の `frame_system` の中だけなので、開いた席の結線は表に在る。

#### MenuLog

`build_shell_assets_with_limits` が、`resolve_with_shell` の結果の `skipped` を 1 行ずつ `warn!(event = "dressup_menu_line_skipped", shell_dir, scope, key, value, line, reason)` で残す。窓の置き方の解決・実行系の起動・読み直しの下調べも同じファイルを読むが、そこでは記録しない。

### areka

#### MenuBase

```rust
/// 枠の項目をその場で作る供給関数。`None` なら、今回はその枠を出さない。
pub(crate) type OptionalSupplier = Rc<dyn Fn(&World, &MenuContext) -> Option<MenuItem>>;
impl MenuRegistry {
    pub(crate) fn register_optional(&mut self, frame: Frame, supplier: OptionalSupplier);
}
/// World 越しの入口（結線の前なら記録して何もしない。今の `register` と同じ）。
pub(crate) fn register_optional(world: &mut World, frame: Frame, supplier: OptionalSupplier);

pub(crate) enum ItemBody {
    // Action・Choice・Submenu は今のまま
    /// サブメニューの子の間に引く区切り線。
    Separator,
}
impl MenuItem { pub(crate) fn separator() -> MenuItem; }
```

- 登記の表は `OptionalSupplier` を持つ。今の `register` は、供給関数を `Some` で包んで `register_optional` へ渡す。
- `None` の枠は `snapshot` に入らない。項目名の照会にも計画にも現れず、余分な区切り線も出ない（登記の無い枠と同じ）。
- `convert` は、`Separator` を `PlanEntry::Separator` に写す。識別子は使わない。サブメニューの子の列には `tidy_separators` を当て、先頭と末尾を落とし、続いた物を 1 本にする。
- `Frame::Dressup` は、`Frame::ALL` と `FRAME_CAPTIONS` の「シェル」の次、`SECTIONS` の `Row::Frame(Frame::Shell)` の次に置く。

#### HangerIcon

ハンガーを手描きの SVG で 2〜3 案作り、16×16 の実寸と拡大を並べた絵を開発者に見せて、選んでもらう。**選ばれるまで `hanger.svg` と `of_frame` に入れない。** 案はまだ描いていない。

決まりは `menu-icons/README.md` の画風に従う: 16×16 に収める・長い方の辺は 15・線の太さ 0.9〜1.2・端と角は丸める・1 色・偶奇の規則。`bell.svg` と同じく `convert.py` は通さない。

`of_frame` は全部の枠に図形を求めるので、`Frame::Dressup` を足すコミットには選ばれた図形が要る。選ぶ待ちの間は、枠を足さない部分（MenuParse・DressMenuPort・MenuLog・区切り線と `register_optional`）を進める。

#### DressupFrame

```rust
/// 「着せ替え」の枠を登記する。呼び手は「シェル」の枠の登記。
pub(crate) fn register(world: &mut World);
fn dressup_item(world: &World, menu: &MenuContext) -> Option<MenuItem>;
/// 子の並び。`None` は枠を出さない（hidden）。
fn children(view: &DressMenuView) -> Option<Vec<MenuItem>>;
fn auto_rows(items: &[DressItem]) -> Vec<MenuItem>;
fn written_rows(rows: &[DressMenuRow], items: &[DressItem]) -> Vec<MenuItem>;
fn part_row(item: &DressItem, label: String) -> MenuItem;
```

**並びの選び方**（上から順に当てる）:

| `mode` | `rows` | 出す物 |
|---|---|---|
| `Hidden` | どれでも | 枠を出さない |
| `Auto` | どれでも | `auto_rows` |
| `None` | `Some` | `written_rows` |
| `None` | `None` | `auto_rows` |

写しを受け取れないときは、`children` を呼ばずに、子の無い選べない見出しを返す（5.1）。`hidden` かどうかも分からないので、枠は出す。

**並び**:

- `auto_rows`: カテゴリを一覧に出た順にまとめる。パーツが 2 つ以上なら、カテゴリ名の見出しの下にパーツ名で並べる。1 つなら「カテゴリ名 - パーツ名」の 1 行にする。
- `written_rows`: 行を順に見て、`heading` の無い行はすぐ下に、在る行はその名前の見出しに入れる。見出しは最初の行の位置に 1 つだけ作る。区切り線しか入らない見出しは作らない。同じ段に同じ（カテゴリ名、パーツ名）が 2 度来たら、後を飛ばす。印は、名前で一覧を引いて付ける。
- 見出しの `enabled` は、パーツの行が 1 つでも在るかで決める。
- 子を組む所は `children` の 1 か所だけにする。`dressup-state-save` は、その結果の末尾に区切り線と「最初の姿に戻す」を足す。

**選んだときに渡す値**（`change_by_user` の `on`。メニューを開いた時の印で決める）:

| `policy` | 印なし | 印あり |
|---|---|---|
| `MustSelect`（`mustselect` だけ） | `Some(true)` | `Some(true)` |
| `Default`（オプションなし） | `Some(true)` | `Some(false)` |
| `Multiple`（`multiple` か、両方） | `Some(true)` | `Some(false)` |

- `must_select` の欄ではなく `policy` で分ける。`must_select` は両方書いたカテゴリでも真なので、要件 4.4 に反する。
- `None`（今の反対）は渡さない。開いている間に台本が同じ項目を脱がせていると、外すつもりの操作で着てしまう。
- 連れとしてだけ着ている項目に `Some(false)` を渡すと、seriko は姿を変えずに記録だけを残す（上流の要件 11.6）。`MustSelect` のカテゴリでは `Some(true)` を渡すので、連れだった項目がじかに着ている物になり、じかに着ていた別のパーツが外れる（要件 4.4 の例外）。
- 選んだら `info!(event = "menu_dressup_selected", seat, ghost, scope, category, part, on, sent)` を 1 件残す。`sent` は `change_by_user` の返り値で、受信箱へ入れたかだけを表す。

行は `ItemBody::Action` にする。`Choice` にすると、サムネイルを出す仕組みの対象になる。

## 仮の答えと直す所

**S1〜S7 と付 1・付 2 を SSP で測ることが、実装の最初のタスクである**（要件 6.1）。どれも未確認である。付 1 と付 2 は `research.md` の 8 章に残っていた正典の不明点で、同じ写しのシェルで一緒に測る。

| 番号 | 仮の答え | 設計の中の所 | 外れたら直す所 | 先に開発者へ報告するか |
|---|---|---|---|---|
| S1 | 2 つのイベントが届く。台本が流れていれば終わりを待ち、台本の分と 1 つにまとまる | この spec にコードは無い。上流の `kanade/schedule/dressup.rs` の `settle`（D8） | すぐ届くなら、`settle` の引き取る条件と、返事の台本が今の台本を置き換えるかの決め。届かないなら、`change_by_user` が送る合図 | **する。返事が来るまで kanade を変えない**（要件 4.6・6.3） |
| S2 | カテゴリもパーツも書かれた順・区切り線なし | `auto_rows` | 並べ替えか、カテゴリの間の `MenuItem::separator()` | しない（正典に文が無い） |
| S3 | パーツが 1 つのカテゴリは「カテゴリ名 - パーツ名」の 1 行 | `auto_rows` の分かれ目 | その分かれ目 | しない |
| S4 | 手書きの行はパーツ名だけ | `written_rows` が渡す名前 | その 1 行 | する（正典の例と違うことになる） |
| S5 | 同じメニュー名は最初の位置の 1 つの見出し。同じ番号なら両方出し、`menuitem*` が先 | 前半は `written_rows`、後半は `read_menu` の並べ直し | それぞれの 1 か所 | しない。正典の「*の位置に」と合わないときだけする |
| S6 | `mustselect` は着たまま。`mustselect+multiple` は着脱が替わる | 「選んだときに渡す値」の表（`part_row`） | 渡す値だけで済むなら、この表。最後の 1 つを外させないなら、seriko の当て方 | する。当て方を変えるのは要件の範囲の外なので、返事を待つ |
| S7 | 選べない見出しで出す | `dressup_item` の `enabled` | 見出しごと出さないなら、`None` を返す 1 行 | しない。選べる見出しで出るなら、ヘルプの文と違うのでする |
| 付 1 | メニュー名は 1 段。区切りの字で 2 段以上を指すことは無い | `DressMenuRow::heading`・`written_rows` | `heading` を段の列に変え、`written_rows` で見出しを入れ子にする。要件 3.4 も直す | しない（正典の「階層以下」と合う） |
| 付 2 | メニュー名にカンマを書ける（最後のカンマで切る） | `read_menu` | 切る所の 1 行 | しない |

**骨組みへの影響**: どれが外れても、部品の分け方・一覧の道（D1）・指定の道（D2）・枠を出さない口と区切り線は変わらない。注意が要るのは次の 3 つである。

- **S1** が外れると、直す所が kanade に移り、この spec に決めた範囲（表の 1 行だけ）を超える。S1 に頼らない作業は、返事を待つ間も進めてよい。
- **S6** の後半が外れると、直す所が seriko の当て方に移り、`\![bind,…]` の動きにも効く。
- **付 1** が外れると、型 `DressMenuRow` が変わる。`DressMenu` を作る前に答えを得る。

測り方:

- 写しのシェルを使い、元のシェルは変えない。SSP の版・手順・結果を `measurements.md` に書く。イベントの中身は `ssp_shiori_log.txt` で読む。
- 写し 1（`sakura.menu,auto`）: 名前の順・番号の順・書いた順がどれも違うようにする。パーツが 1 つのカテゴリと、オプションの 4 種を入れる。S1・S2・S3・S6 に使う。
- 写し 2（手書き）: 離れた番号の同じメニュー名、同じ番号の `menuitem*` と `menuitemex*`、カンマや `/`・`\` を含むメニュー名、先頭・末尾・連続の `-` を入れる。S4・S5・付 1・付 2 に使う。端と連続の `-` の見え方が要件 3.5 と違えば、違いとして `doc/compat-architecture.md` §8 に書く。
- 写し 3（着せ替えなし）: S7 に使う。
- S1 は、長く待つ台本を流しておいて選ぶ場合と、`\![bind,…]` を含む台本の途中で選ぶ場合の両方を見る。
- 測れない項目は「未確認」と書く。測った値に合わせて、要件・仮の答えの表・この表を直す。

## Error Handling

| 起きること | 動き | 記録 |
|---|---|---|
| 席の結線か seriko の送り手が無い | 選べない見出し。ほかの枠は変わらない | `warn!` `dressup_list_unavailable`（開くたびに 1 件） |
| 使えない行・知らない `menu` の値 | その行だけを飛ばす | `warn!` `dressup_menu_line_skipped`（読み込みごとに 1 行 1 件） |
| 手書きの行が全部使えない | 選べない見出し | 同上 |
| 選んだ名前が今の定義に無い | 姿は変わらない | seriko の今の `error!`（名前と理由） |
| seriko が止まっている | 開ける。選んでも変わらない | `menu_dressup_selected` の `sent = false` |

**5.2 の上限**: 返事を待つ所が無いので、上限は 0 である。止まりうるのは写しの読みの鍵だけで、書く側が鍵を持つのは写しを書く間だけである。

## Testing Strategy

どのテストも、画面・実物の SHIORI・実際の時刻に頼らない。`descript.txt` は作り物を使う（検体のシェルに `menuitem*` を書いた物は無い）。並びは `plan::build` を通した `PlanEntry` で比べる。

**`resolve_bind_menu_tests.rs`**
1. `sakura.`・`kero.`・`char2.` の `auto`・`hidden`・知らない値を読み、スコープが混ざらない（2.5・2.6）。
2. `menuitem10`・`menuitem2`・`menuitemex2`・`menuitem0` が、0 → 2（`menuitem`）→ 2（`menuitemex`）→ 10 の順になる（3.3）。
3. 使えない行の 5 つの理由が `skipped` に残り、残りの行は使える。全部が使えなければ `Some(空)` になる（3.6）。
4. 同じ名前の番号が 2 つ在るとき、前の番号も名前に直る（D3）。

**`seriko/bind_list_tests.rs`**
5. 既定のまま・着せ替えた後・連れだけを着た後で、`dress_list_from_copy` と `dress_list` が同じ値になる。合成シェルで面を替えた後も同じ（3.8・4.1）。
6. 受信箱を誰も処理しない `SerikoSink` でも一覧が返り、受信箱に何も入らない（5.2。待っている知らせを消さないこと）。
7. 借りた相手の `menu` と `menuitem*` は、`BindResolver::dress_menu` に出ない（3.8）。

**`runtime`**
8. 使えない行の在るシェルを 1 回起動して、記録が 1 行につき 1 件だけ出る。シェルを替えると、替えた先の分だけが出る（5.4）。
9. 結線が無い席と seriko が無い席で、`dress_menu` が `None` を返し、理由を記録する（5.1）。

**`menu/plan_tests.rs`・`menu/mod_registry_tests.rs`**
10. 子の区切り線は、先頭・末尾・連続が始末され、入れ子の中でも同じになる（3.5）。
11. `None` を返す枠は `snapshot` に出ず、リソース名も問い合わせない（2.2）。

**`menu/dressup_frame_tests.rs`**
12. スコープ 0・1・2 のそれぞれで、`auto`・`hidden`・手書き・指定なしの並び。`auto` は手書きより勝つ（1.1・2.1〜2.4・3.1〜3.4）。
13. 手書きの同じ名前は同じ段に 1 つ。カテゴリの違う同じパーツ名は 2 行（3.7）。
14. カテゴリの 4 種 × 印の有無の 8 通りで、渡す値が表のとおり。連れとしてだけ着ている項目も同じ値になる（4.2〜4.4・7.2）。
15. 着せ替えが無いとき・写しが無いときは、選べない見出し（1.4・5.1）。
16. `dressuprootbutton.caption` の返事が見出しの名前になる（1.5）。

**`runtime_tests/dressup_menu_tests.rs`**（上流の `dressup_events_tests.rs` の土台を使う）
17. 項目を選ぶと姿が変わり、`OnDressupChanged`（Reference4 は `user`）と `OnNotifyDressupInfo` が届く。4 種のカテゴリで、選んだ後の一覧も見る。連れとしてだけ着ている項目は、`MustSelect` ではじかに着て別のパーツが外れ、ほかでは姿が変わらない（4.2〜4.4・4.6・7.2）。
18. 台本の途中で選ぶと、姿はすぐ変わり、台本は止まらず、イベントは台本の後に届く（4.5・4.6）。
19. 開いている間にシェルを替え、新しい定義に無い名前を選ぶと、姿が変わらず記録が残る。合成シェルで一覧から消えただけの名前は当たる（4.7）。
20. 台本の `\![bind,…]` の後、イベントが送られる前にメニューを開いても、`OnDressupChanged` は届く。

**既存のテスト**
21. `layout_tests.rs` に、`Frame::Dressup` だけを除いた計画の姿が今と同じになるテストを足す（7.3）。
22. 数と並びは「着手前に測り直す所」のとおりに直す。

**実機**（`verification.md` に記録する）
1. ぱすたで「着せ替え」→「目」→「びっくり」を選び、直後の写しで姿が変わる。もう一度選ぶと外れる（7.4。毎分の応答で着せ直されるので、写しは直後に撮る）。
2. 手書きの作り物のシェルを、WinUI のメニューと Windows の標準のメニューの両方で開き、並び・印・区切り線・行の高さを見る（1.7・1.8）。
3. 項目が画面の高さを越えるシェルで、下の項目まで選べるかを見る。選べなければ、直さずに開発者へ報告する。

## 着手前に測り直す所

先に着地させるのは `dressup-change-events` だけである。次の順と数は `main` の `849c32b` で読んだ。行番号ではなく名前で探し、始める前に測り直す。

**枠の数**: `start-menu-entry` は `Frame::StartMenu` を「通知を受け取る」の下に、この spec は `Frame::Dressup` を「シェル」の下に足す。位置は重ならず、互いを先に要らない。重なるのは数だけなので、後から着地する側が数え直す。

| 所 | 今 → この spec の後 | `start-menu-entry` が先のとき |
|---|---|---|
| `Frame::ALL`・`FRAME_CAPTIONS`・`mod_registry_tests.rs`・`captions_tests.rs`・`layout_tests.rs` の `(0..17)` | 17 → 18 | 18 → 19 |
| `layout_tests.rs` の 1 段目の行と区切り線 | (14, 4) → (15, 4) | (15, 4) → (16, 4) |
| `layout_tests.rs` の `FULL_OUTLINE`（見出しと子 1 つを足す）と項目の数 | 31 → 33 行・18 → 19 | 32 → 34 行・19 → 20 |
| `icons_tests.rs` の `FIXED` と図形の数・1 段目の行 | 21 → 22・14 → 15 | 22 → 23・15 → 16 |
| `tests/reactor_real_run/menu_look.rs` の `FIRST_LEVEL` | 14 → 15 | 15 → 16 |
| `doc/settings-map.md` の今の項目・1 段目の行 | 21 → 22・14 → 15 | 22 → 23・15 → 16 |
| `kanade` の `ALLOWED_RESOURCE_IDS` | 29 → 30 | 同じ（向こうは触らない） |

- `layout_tests.rs` は上の表のほかに、識別子の並び `[6, 7, 10, 11, 12]`、「19 案内」の札、問い合わせる名前の一覧、`[10..17]` の範囲とその行の番号もずれる。
- `start-menu-entry` が足す「`Frame::StartMenu` だけを除いた計画の姿が今と同じ」テストは、期待の並びに「着せ替え」の行を足す。この spec が先なら、向こうが同じことをする。
- 登記の一覧を固定した 4 か所（`shell_frame_tests.rs`・`ghost_session_restart_tests.rs` の 2 か所・`ghost_session_switch_tests.rs`）は、`Frame::Shell` の次に 1 つ増える。`shell_frame::register` が 2 つを登記するからである。
- `ItemBody` を全部の腕で分けている所は、本番では `plan.rs` だけ。テストでは `ghost_frame_tests.rs`・`info_frame_tests.rs` の 2 か所・`mod_wiring_tests.rs` の 2 か所・`seat_pair_tests.rs`・`roots_frame_tests.rs`・`shell_balloon_switch_session_tests.rs`。
- `ScopeBinds` を全部の欄で組む所は、`resolve_bind_tests.rs` の `NO_BINDS`。上流の `addid` も同じ所を直す。
- `tasktray-minimize` も `menu/` に枠を足す。着地の順に数え直す。

**`crate-tangle-interface` が先に着地したとき**（走っているので、先になる見込みである）:

| 所 | 今 | 着地の後 |
|---|---|---|
| `shell_frame::register` を呼ぶ所 | `main.rs` の `wire_body_after_runtime` | 知らせ `RuntimeWired` を受ける `menu/` の受け手。この spec の行は `shell_frame.rs` の中なので動かない |
| `dress_menu` が seriko の送り手を引く口 | `SessionHooks::seriko_sink` | 席のゴースト `SeatGhost` を直接読む。`change_by_user` と同じ引き方にそろえる |
| テストで seriko の送り手を据える支え | `runtime/session_hooks_test_support.rs` | `SeatGhost` を席の表へ置く形 |

**`dressup-change-events` の着地の後に確かめること**: `change_by_user` の引数と置き場、`DressItem::policy` が残っているか、`LinkTable::close` と `dressed_for_scope` を `bind_list.rs` から呼べるか、`dress_list_with` の形、`dressup_events_tests.rs` の土台を分け合えるか。

## 文書に書くこと

- **網羅台帳**: 着せ替えの 9 行と `dressuprootbutton.caption` の `owner` は、実装を始めるときにこの spec にする。終わったら状態と根拠を書く。`menu.*` の 21 行は `owner` を空に戻し、オーナードローが予約であることを備考に書く。
- **§8**: S1〜S7・付 1・付 2 の決めと根拠、`-` の端と連続を省くこと、`auto` が手書きより勝つこと、使えない行だけのシェルで選べない見出しになること、サムネイルを出さないこと、`menuitemex*` のメニュー名の読み方（1 段・最後のカンマで切る）、区切り線しか入らない見出しを作らないこと、直前の変化とシェルの替え際は開き直すまで印に出ないことがあること。
- **`usage-menu.md`**: 表の「シェル」の次に「着せ替え」の行を足し、版の印を付ける。今の姿の印の説明と、着せ替えの無いキャラクターでは選べないこと、シェルの作者が隠せること、ゴーストが名前を変えられることも書く。写しの絵 `img/menu.png` は、撮り直すか、「通知を受け取る」と同じ形で「絵に写っていない」と書く。
- **`settings-map.md`**: 「予定の項目」の行を「今の項目」へ移し、7.4 節の出どころ ⑴ の数と名前も直す。
- **`pasta-real-run.md`**: 段 6 の行から、メニューの色と絵を待つ文を外す（オーナードローは予約のまま）。

## 作業の並び

1. SSP の測り（S1〜S7・付 1・付 2）と、台帳の `owner` の登記・「着手前に測り直す所」の確かめ。
2. ハンガーの案を描き、開発者に選んでもらう。
3. MenuParse。
4. DressMenuPort の seriko の側。
5. DressMenuPort の runtime の側と MenuLog。
6. MenuBase のうち、枠を足さない部分（区切り線と `register_optional`）。
7. DressupFrame の並びと渡す値。
8. 枠を足して結線する（`Frame::Dressup`・図形・`dressuprootbutton.caption`・数のテスト）。
9. 端から端までのテスト（17〜20）。
10. 文書。
11. 実機の確かめ。

2 と 3〜6 は並べて進められる。7 は 3〜6 の後、8 は 2 と 7 の後に始める。

## 次の棚卸へ渡すこと

このウェーブでは隣の spec の文書を書き換えないので、次の棚卸（`/kiro-next`）で渡す。

- **`dressup-state-save`**: 仮定 P1〜P6 は、この設計で全部満たす。P3 の区切り線は `MenuItem::separator()` で作り、端と連続は `plan.rs` が始末する。P4 の「`mustselect` は `Some(true)`」は、`multiple` も書かれたカテゴリには当てはまらず、印の反対を送る。着せ替えが無いか、手書きの行が全部使えないシェルでは見出しが選べないので、「最初の姿に戻す」も選べない。要れば、向こうが見出しの `enabled` を決め直す。
- **`dressup-change-events`**: M9 は、この spec の S1 として測る。`dress_list` の中身を（借り口、着ている組）を受け取る関数に分けておくと、この spec の直しが減る。
- **`start-menu-entry`・`tasktray-minimize`**: 枠の数は、後から着地する側が数え直す。
- **`crate-tangle-interface`**: `dress_menu` は `change_by_user` と同じ引き方にそろえる。メニューの受け手に足す登記は無い。
- **`*.popupmenu.type` の 3 行**（`shiori.toml`）: 見直す条件は「この spec がオーナードローを入れたら」である。入れないので、見直さない。備考の文は次に触る spec が直す。

## 決めたことと未決

設計の話し合い（2026-12-30）で、次の 5 つと、連れの例外（要件 4.4）、S1 が外れたら開発者の返事まで kanade を変えないことを確定した。開発者が承認の判断を `/kiro-wave` の親セッションに任せ、親セッションが承認した:

1. 使えない手書きの行しか無いシェルは、自動の並びへ戻さず、選べない見出しにする。
2. 区切り線しか入らない `menuitemex*` の見出しは作らない。
3. メニュー名は 1 段とし、最後のカンマで切る（付 1・付 2）。
4. 受信箱に残っている着せ替えと、シェルの差し替えの最中の食い違いは、印に出ないことを受け入れる。
5. ハンガーの案は 2〜3 枚とし、枠を足すコミットの前に開発者が選ぶ。

未決:

- S1〜S7・付 1・付 2 の測り。
- ハンガーの図形。
- 項目が画面の高さを越えたときの見え方。
