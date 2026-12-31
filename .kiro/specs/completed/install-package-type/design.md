# 設計: install-package-type

> 2026-12-23。`requirements.md`（承認済み）と `research.md` をもとに、ソースと突き合わせて書いた。SSP の動きは 2026-12-31 に 2.9.53 で測り、その結果に合わせてある。

## Overview

**Purpose**: `type,package` の書庫を受け入れ、束ねた中身を 1 つずつ、単体の書庫と同じ手順で入れる。結果は 1 回のインストールとしてゴーストへ知らせ、`bootghost` を起動のゴーストの選び方に使う。

**Users**: 束ねた書庫を受け取った利用者と、束ねて配る作者が使う。

**Impact**: `areka-nar` に開く入口を 1 つ足し、`crates/areka/src/install/` の手続きを「開く・中身 1 つ・締め」に切り分ける。単体の書庫も同じ「中身 1 つ」を通るが、入る物・イベント・画面・消す決まりは変えない。

### Goals
- 中身ごとに独立した `NarArchive` を作り、照合・計画・展開・巻き戻し・記録の今のコードをそのまま使う。
- 動きを決める 3 点（続けるか・知らせる時点・順）を、それぞれ関数 1〜2 個に閉じ込める。
- 一部だけ入ったことを、値（`PackageEnd`）1 つで、消す判断・`callghost`・`bootghost`・画面・記録へ渡す。

### Non-Goals
- 先に入った中身まで元へ戻す仕組み。SSP がそう動いても作らず、違いを対応表に書く（要件 8.2）。
- `InstallKind` への種別の追加、新しい依存クレート、新しい一時フォルダ。
- 起動した後に入れたパッケージでのゴーストの切り替え。

## Boundary Commitments

### This Spec Owns
- パッケージの `install.txt` の読み方と、書庫を中身へ分ける決まり（`crates/areka-nar/src/package.rs`）。
- 中身の繰り返し、続けるかの判断、パッケージのイベントの時点、警告の文面、終わり方の型 `PackageEnd`。
- `bootghost` を使うかの判断と、フォルダ名だけで起動のゴーストを指す受け口（`BootRequest::package_ghost`）。
- 一部だけ入ったときに書庫を消すかの判断。

### Out of Boundary
- 単体の書庫の決まり（`accept`・置き場・上書き・`refresh`・利用条件・同梱）。
- 使っている最中のフォルダへの上書きの守り（`install-live-target-hazards`）。
- 書庫を「消す」処理そのもの。今の `delete_sources` を使い、判断と分けたままにする（`msix-app-identity` が消す代わりに印を付けられるように）。
- `plugin`・`headline`・`language`・`calendar skin`・`calendar plugin`、関連付け、`developer_options.txt`。

### Allowed Dependencies
- `areka-nar` → 今と同じ（`areka-parsers`・`encoding_rs`・`miniz_oxide`・`thiserror`・`tracing`）。`areka-nar` は `areka` の型を知らない。
- `install/` → `areka-nar`・`areka-ghost`（`find_ghost`）・`areka-session`（`alert`・`BootRequest`・`seat_closing::is_app_closing`）。
- `areka-session` は `bootghost` もパッケージも知らない。受け取るのは「フォルダ名で指す起動のゴースト」だけにする。
- `crates/areka-kanade/src/schedule/events.rs` には何も足さない。使うイベントは全部、許可表にある。

### Revalidation Triggers
- `ArchiveEnd`・`InstallPorts`・`RefuseReason` の形が変わるとき（`install-live-target-hazards`・`play-package`）。
- `parse_kind` に種別が増えるとき（中身も同じ関数を通るので、パッケージでも受けられるようになる）。
- `initial_install.nar` を消す決まりが変わるとき（`msix-app-identity`）。
- `resolve_boot_with` のゴーストの段の順が変わるとき（`shell-companion-balloon`・`ghost-uuid`）。

## Architecture

### 今の作りと守る約束
- `NarArchive::open` が全エントリを検証・伸長して持ち、`install` は持った物を書くだけである。失敗の記録は `open`・`install` の出口で 1 回だけ出る。
- `run_order` → `run_archive` → `archive_steps` が書庫 1 本を進め、外とのやり取りは `InstallPorts` だけを通る。
- 起動の前は `BootPorts`、起動した後は `DeskPorts` が同じ手続きに答える。

### 構成

```mermaid
graph TD
  Order[procedure run_order] --> Open[areka_nar OpenedNar open]
  Open --> Single[NarArchive]
  Open --> Pack[NarPackage]
  Single --> Content[content run_content]
  Pack --> Loop[package run_package]
  Loop --> Content
  Loop --> Onward[package onward]
  Order --> Announce[announce]
  Loop --> Announce
  Content --> Ports[InstallPorts]
  Announce --> Ports
  Loop --> Notice[package_notice]
  Loop --> End[ends ArchiveEnd Package]
  End --> Startup[startup delete and callghost]
  End --> Boot[bootghost]
  Boot --> Resolve[areka_session resolve_boot_with]
```

- **選んだ形**: `research.md` 4 章の案 A。書庫を 1 回だけ検証・伸長し、中身ごとの `NarArchive` へ中身を**移して**分ける。
- **依存の向き**: `ends`（値の型）→ `announce` → `content` → `package` → `procedure` → `startup` の順に、後の物が前の物を使う。例外は口 `InstallPorts`・`Raised`・`InstalledRecord`・`Overwritten` で、今のまま `procedure.rs` に置く。`procedure.rs` は `ArchiveEnd` を再輸出し、テストの `use` の綴りを変えない。
- **技術**: Rust 2024・`tracing`。新しい依存は無い。

### 設計で決めた 11 件（`research.md` 8 章）

| # | 決めた事 | 理由 |
|---|---|---|
| 1 | 入口 `OpenedNar::open` を足す。今の `NarArchive::open` はパッケージを `UnsupportedType { found: Some("package") }` で断り続ける | `sample-ghost-kit` の `devroot.rs` など、ほかの使い手とテストが変わらない |
| 2 | `RefuseReason::EmptyPackage { folders }` を足す（16 種目）。`failure_word` は `Unsupported` へ写す | `MissingInstallTxt` は「最上位に `install.txt` が無い」と表示され、事実と違う。理由の語は SSP と同じ |
| 3 | `ArchiveEnd::Package(PackageEnd)` を 1 つ足す。`PackageEnd` が中身ごとの結果と、扱わなかった中身を持つ。「一部だけ」は計算で求める | 全部入ったときも `bootghost` が要る。途中でやめても、入った物を失わない |
| 4 | `run_content`（照合から記録まで）を切り出し、単体も同じ関数を通す。`run_content` は断り・失敗を**送らずに値で返し**、単体では呼び手がすぐ送り、パッケージでは全部の中身を扱い終えるまで `PackageEnd` に持つ | 1 つも入らなかったかどうかは、最後の中身が終わるまで決まらない |
| 5 | 続けるかは `onward(&ContentEnd) -> Onward` だけが答える。書く前の検査の一覧は作らない | 中身は繰り返しの前に全部メモリにあり、`judge_accept` は純粋なので、要るとわかったときに繰り返しの前へ関数を 1 つ足せば済む |
| 6 | イベントの名前と送る時点を `announce.rs` に置く | 替える所が 1 ファイルになる |
| 7 | `BootRequest` に `package_ghost: Option<String>` を足し、`install/startup.rs` が写しに詰める。経路の語は `GhostRoute::Pointed` のまま。`main.rs` は触らない | `resolve_boot_with` の引数を増やすと、テストの呼び手 9 か所が変わる。経路は記憶の読み飛ばしと書き込みが `--ghost` と同じで、選んだ理由は直前の記録に残る |
| 8 | `sources_to_delete` に出どころを渡す。`decide_call_ghost` は「最後の書庫の、最後の `ghost` の項目」を探す | 単体の書庫ではゴーストの項目は高々 1 つで先頭にあるので、答えは同じ |
| 9 | `NarArchive` に `content: Option<String>` を持たせ、`areka-nar` と `install/` の記録に欄 `content` を足す。単体の書庫では欄そのものが出ない | `lib_vocabulary_tests.rs` が欄の並びを完全一致で見ている。`tracing` は `None` の欄を出さない |
| 10 | 中身の数に上限を置かない。画面は 1 つの見出しにつき 8 行までにし、残りは件数を書く | 数は書庫の大きさと zip の件数で縛られる。上限で断る動きは要件に無い。画面の外へはみ出すと読めない |
| 11 | 巻き戻しに失敗した中身の後も続ける。画面には、元へ戻せなかったことを書く | 続けるかを失敗の種類で分けない。元の木の場所は今の `install_survivor` が記録し、`.nar-work` の片付けは `old-` を 7 日残す |

## File Structure Plan

### 新しいファイル

| パス | 責任 |
|---|---|
| `crates/areka-nar/src/package.rs` | `OpenedNar`・`NarPackage`・`PackageContent`。中身への振り分けと並べ替え |
| `crates/areka-nar/src/package_tests.rs` | 振り分け・順・中身が 0・飛ばしたフォルダ・入れ子・記録の回数 |
| `crates/areka-nar/src/package_manifest_tests.rs` | パッケージの `install.txt` の読み |
| `crates/areka/src/install/ends.rs` | 終わり方の値（`ArchiveEnd`・`PackageEnd`・`ContentEnd`・`Miss`・`Completion`）と、値だけから決まる答え |
| `crates/areka/src/install/announce.rs` | イベントの名前・`send`・`Closed`・知らせる時点の関数 |
| `crates/areka/src/install/content.rs` | 中身 1 つ（照合・エイリアス・利用条件・展開・記録）と失敗の記録。`procedure.rs` から移す |
| `crates/areka/src/install/package.rs` | 中身の繰り返し・`onward`・締め・終わりの記録 |
| `crates/areka/src/install/package_notice.rs` | 警告の題名と本文（純粋） |
| `crates/areka/src/install/bootghost.rs` | `bootghost` を使うかの判断と記録 |
| `crates/areka/src/install/package_test_support.rs` | パッケージの書庫を組む道具 |
| `crates/areka/src/install/package_tests.rs` | 入る物・イベント・終わり方 |
| `crates/areka/src/install/package_stop_tests.rs` | 途中でやめたとき（要件 3.7・3.8） |
| `crates/areka/src/install/package_notice_tests.rs` | 警告の本文 |
| `crates/areka/src/install/bootghost_tests.rs` | 判断の表 |
| `crates/areka/src/install/startup_package_tests.rs` | 起動の前の一周（消す・控え・`bootghost`・`callghost`・画面の回数） |
| `crates/areka-session/src/boot_config_package_ghost_tests.rs` | `package_ghost` の選び方 |

### 変えるファイル

| パス（今の行数） | 変える事 |
|---|---|
| `crates/areka-nar/src/lib.rs`（450） | `read` を「読み取り」と「`NarArchive` を作る」に分け、`NarArchive` に `content` を足す。`log_failure` に `content` の欄。`read_entries` と、警告を出す関数もここに置く。公開の再輸出 |
| `crates/areka-nar/src/manifest.rs`（553） | `PackageManifest`・`PACKAGE_KEYS`・`is_package`・`parse_package` |
| `crates/areka-nar/src/error.rs`（350） | `EmptyPackage`（15 → 16 種） |
| `crates/areka-nar/src/{error_tests,lib_vocabulary_tests}.rs` | 16 種目の検体。`EmptyPackage` だけは `OpenedNar::open` で開く |
| `crates/areka/src/install/procedure.rs`（608 → 約 400） | `OpenedNar::open` の分かれ道・`ArchiveEnd::Package`・`InstallPorts` に 4 つ。移した物を除く |
| `crates/areka/src/install/procedure_test_support.rs` | `FakePorts` に足した 4 つの口。`FakePorts`・`Call`・`run_one` を `pub(in crate::install)` へ広げる（`package.rs` の子のテストから使うため） |
| `crates/areka/src/install/judge.rs`・`judge_tests.rs` | `failure_word` の腕を 1 つ |
| `crates/areka/src/install/terms.rs`（72） | `NarArchive` でない物からも引ける `find_terms_in` |
| `crates/areka/src/install/worker.rs`（540） | `DeskPorts` の 4 つの口・`DeskAsk::ExitStarted`・門の名前に中身のフォルダ名 |
| `crates/areka/src/install/desk.rs`（857） | `DeskAsk::ExitStarted` に答える腕 |
| `crates/areka/src/install/desk_exit_tests.rs`（226） | 上の答え（終了の指示の前・後・「すべて終了」の途中で依頼の席が先に降りたとき・門が閉じた後） |
| `crates/areka/src/install/before_boot_ports.rs`（132） | パッケージの警告を溜めて渡す・`ON_INSTALL_REFUSE` の `use` |
| `crates/areka/src/install/startup.rs`（523） | 消す判断・消した後の警告・`callghost`・`bootghost` の受け渡し・`end_word` |
| `crates/areka/src/install/startup_tests.rs`（869） | `sources_to_delete` の引数だけ。新しいテストは足さない |
| `crates/areka/src/install/mod.rs` | `mod` の宣言 |
| `crates/areka-session/src/seat_closing.rs`（591） | `pub fn is_app_closing(world: &World) -> bool` |
| `crates/areka-session/src/boot_request.rs` | `package_ghost` と `Clone` |
| `crates/areka-session/src/boot_config.rs`（799） | `package_ghost` をフォルダ名で引く枝（約 20 行） |
| `crates/areka/src/cli/parse_tests.rs` | `BootRequest` の組み立てに 1 欄 |
| `book/src/{usage-ghosts,trouble,options}.md` | 要件 8.6（実装のときに書く）。`usage-ghosts.md` の「`.nar` を入れる」に、束ねた書庫を入れられることと一部だけ入ったときの動き、`trouble.md` の「`.nar` を落としても入らない」に、警告の画面の見方、`options.md` に、`bootghost` と書庫が消える条件。書き方と版の印（【0.4.5 から】）は `book/AUTHORING.md` に従う |
| `doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/{assets,shiori}.toml` | 要件 8.7（実装のときに書く）。`compat-architecture.md` は、移した関数の場所を「定義点」に書いた 2 行（`archive_steps`・`terms_step`）も直す。`assets.toml` は、書庫を開く関数を `NarArchive::open` と書いた `install.txt` の 11 項目も直す。`shiori.toml` は、`ON_*` の移動で古くなる `procedure.rs` の 8 か所と「拒否の 15 種」を直す |

## Components and Interfaces

| 部品 | 層 | 役目 | 要件 |
|---|---|---|---|
| `OpenedNar` ほか | `areka-nar` | 開いて、単体か中身の列へ分ける | 1.1〜1.8・2.1・2.2・3.4〜3.6 |
| `ends` | `install/` | 終わり方の値と、イベントに載せる並び | 3.7・4.2〜4.5・4.7〜4.9・4.15〜4.17・6.1〜6.4 |
| `announce` | `install/` | イベントの時点と Reference | 4.1〜4.6・4.12・4.14〜4.17 |
| `content` | `install/` | 中身 1 つ | 2.1・2.3・2.5〜2.9・3.3 |
| `package` | `install/` | 繰り返し・続け方・締め・記録 | 2.2・2.10・3.1・3.2・3.7・3.8・4.13 |
| `package_notice` | `install/` | 警告の文面 | 4.10・4.11・6.5 |
| `startup` | `install/` | 消す判断・溜めた警告・`callghost` | 4.12・5.8・6.1〜6.6 |
| `bootghost`・`package_ghost` | `install/`・`areka-session` | 起動のゴースト | 5.1〜5.10 |

### `areka-nar`

```rust
/// 開いた書庫。単体か、中身を束ねたパッケージ。
pub enum OpenedNar {
    Single(NarArchive),
    Package(NarPackage),
}
impl OpenedNar {
    /// 書庫を読み、検証を全部済ませる（1 バイトも書かない）。
    pub fn open(path: &Path) -> Result<OpenedNar, NarError>;
}

/// 検証を終えたパッケージ 1 本。
pub struct NarPackage {
    pub manifest: PackageManifest,
    /// 入れる順に並んだ中身（1 つ以上）。
    pub contents: Vec<PackageContent>,
    /// 直下に `install.txt` を持たない最上位のフォルダ（名前順）。
    pub skipped_folders: Vec<String>,
    top_files: Vec<(String, Vec<u8>)>,
}
impl NarPackage {
    /// 最上位のファイル 1 つの中身（大小を区別しない）。利用条件を引くために使う。
    pub fn top_file(&self, name: &str) -> Option<&[u8]>;
}

/// 中身 1 つ。`install.txt` を読めなかった中身は、断りの理由を持つ。
pub struct PackageContent {
    pub folder: String,
    pub archive: Result<NarArchive, NarError>,
}

/// パッケージの `install.txt` の解釈の結果。
pub struct PackageManifest {
    pub name: String,
    pub bootghost: Option<String>,
    pub warnings: Vec<ManifestWarning>,
}

// manifest.rs（crate の中だけ）
const PACKAGE_KEYS: &[&str] = &["charset", "type", "name", "bootghost"];
pub(crate) fn is_package(bytes: &[u8]) -> bool;
pub(crate) fn parse_package(bytes: &[u8]) -> Result<PackageManifest, RefuseReason>;
// package.rs（crate の中だけ）
fn order_contents(contents: &mut [PackageContent]);
```

**開く順**
1. 今の `read` の前半（読み取り・目次・名前の検証・全エントリの伸長と CRC）を `read_entries` として切り出し、両方の入口が使う。壊れた書庫はここで書庫ごと断る。
2. 最上位の `install.txt` を探し、長さの上限（1 MiB・`MAX_INSTALL_TXT_LEN`）を検査してから `is_package` で復号する。探して長さを見る関数は 1 つで、単体・パッケージの最上位・中身の 3 つが使う。`is_package` が偽なら、今の後半（その関数と、`parse_manifest` と、フリーシェルの `descript.txt` の検査）で `Single` にする。`NarArchive::open` は `is_package` を見ずに後半へ進むので、パッケージを今と同じ理由で断る。
3. 真なら `parse_package` を読む。`name` が無いか空なら `MissingRequiredKey { key: "name" }`、`PACKAGE_KEYS` の外のキーは `IgnoredKey` にする。`directory`・`accept`・`refresh` も読み飛ばした物として記録に残る。
4. エントリを先頭の段（`fold` で畳んだ綴り）ごとに、1 回の走査で、目次に最初に出た順のまま分ける。`A/install.txt` と `a/x` は同じフォルダになる。
5. 直下にファイル `install.txt`（ASCII の大小を区別しない）を持つフォルダだけを中身にし、ほかは `skipped_folders` に入れる。中身が 0 なら `EmptyPackage { folders }` で断る。`folders` は、今の `top_level_names` と同じく先頭 8 件と全件数を並べる。
6. 中身ごとに先頭の 1 段を外し、番号を 0 から振り直し、伸長済みの `Vec<u8>` を移す。フォルダ自身のエントリは落とす。そのうえで 2 の後半を通す。入れ子（`type,package`）は `parse_kind` が断るので、特別な扱いは要らない。
7. `order_contents` が、`fold` で畳んだフォルダ名の順に並べる。文字の番号の順なので、`10` は `2` より前になる。

**守る事**
- 失敗の記録は 1 件につき 1 回。書庫ごとの断りは `OpenedNar::open` の出口、中身の断りは中身を作った所（欄 `content` つき）で出す。パッケージの `warnings` は開けたときに 1 件ずつ警告として出す。
- **`tracing::` と `inflate_entry(` は `lib.rs` にだけ置く**。`lib_tests.rs` の `only_the_public_surface_writes_records` と `the_inflate_call_appears_once_outside_its_definition` が、本番のソースを読んでこれを見張っている。`read_entries` は `lib.rs` に残し、`package.rs` は `lib.rs` の `log_failure`（`content` を受ける形）と、警告を出す関数を呼ぶ。
- 中身の `NarArchive::manifest`・`entry_bytes`・`install` は、中身のフォルダを最上位とする単体の書庫と同じ値を返す。違うのは記録の `content` と、理由に載るエントリの番号だけである。
- 大きさ・パスの長さ・名前の重なりは 1 で書庫全体に当て終えている。中身では当て直さない。

### `install/ends.rs`

どの型も `Debug, Clone, PartialEq, Eq` を持つ（今の `ArchiveEnd` と、含む `InstalledItem`・`SkippedCompanion`・`FailureWord` が持つので導出できる）。

```rust
pub(crate) enum ArchiveEnd {
    Installed(Vec<InstalledItem>), Refused, Declined, Failed(FailureWord), Abandoned,
    /// パッケージの中身を扱い始めた（1 つも入らなかったときもここ）。
    Package(PackageEnd),
}
impl ArchiveEnd {
    // Package は PackageEnd の同名の関数へ渡す。
    pub(crate) fn completion(&self) -> Completion;     // 単体は Installed が All、ほかは None
    pub(crate) fn items(&self) -> Vec<InstalledItem>;  // 入った物の複製（入れた順）
    pub(crate) fn event_items(&self, archive: &Path) -> Vec<InstalledItem>; // 単体は items と同じ
}
impl PackageEnd {
    pub(crate) fn completion(&self) -> Completion;
    pub(crate) fn items(&self) -> Vec<InstalledItem>;
    /// 完了のイベントに載せる並び。先頭は `package`・パッケージの名前・書庫のフルパス、続けて `items`。
    pub(crate) fn event_items(&self, archive: &Path) -> Vec<InstalledItem>;
    /// 1 つも入らなかったときに送る 1 件。入った物があるか、訳が全部 `Declined` なら None。
    /// 失敗の語が `InvalidType` なら `Unsupported` に替えて返す。
    pub(crate) fn summary_miss(&self) -> Option<Miss>;
}

/// パッケージ 1 本の終わり方。
pub(crate) struct PackageEnd {
    pub name: String,
    pub bootghost: Option<String>,
    /// 扱い終えた中身（扱った順）。
    pub contents: Vec<ContentReport>,
    /// 途中でやめたので入らなかった中身のフォルダ名（扱いかけの 1 つと、始めていない物）。
    pub unhandled: Vec<String>,
    pub skipped_folders: Vec<String>,
}
pub(crate) struct ContentReport { pub folder: String, pub end: ContentEnd }
pub(crate) enum Completion { All, Partial, None }

pub(crate) struct InstalledContent {
    /// `install.txt` の `name`。
    pub name: String,
    pub items: Vec<InstalledItem>,
    pub skipped: Vec<SkippedCompanion>,
}
pub(crate) enum ContentEnd {
    Installed(InstalledContent),
    /// `name` は `install.txt` を読めたときだけ。
    Missed { name: Option<String>, miss: Miss },
}
pub(crate) enum Miss {
    /// `refs` は `OnInstallRefuse` の Reference0〜2。
    Refused { accept: String, refs: Vec<String> },
    Declined,
    Failed { word: FailureWord, rolled_back: bool },
}
```

`PackageEnd` の `completion` は、入った中身が 0 なら `None`、入らなかった中身か扱わなかった中身があれば `Partial`、ほかは `All`。飛ばしたフォルダは数えない。`run_order` の `OnInstallCompleteAll` は、全部の書庫が `Completion::All` のときだけ送る。書庫が 2 本以上という条件は変えない。

`event_items` と `summary_miss` は、タスク 3.2 が `ends.rs` に足す。型の欄は増やさない。書庫のパスは `PackageEnd` に持たせず、呼び手が渡す。

- `items` は `package` を含まない。`callghost`・`bootghost`・画面・記録は `items` を使い、イベントだけが `event_items` を使う。
- `summary_miss` は `contents` を後ろから見る。`Refused` があれば、最後の `Refused` の `accept` から `refs` を `[accept, "package", パッケージの name]` に組み直して返す。無ければ、最後の `Failed` の複製を返し、その `word` が `InvalidType` のときだけ `Unsupported` に替える。どちらも無ければ `None`。`contents` の値は変えないので、記録には元の理由が出る。
- 識別子の綴り `"package"` は、`ends.rs` の定数 1 つに置く。`judge.rs` の `kind_word` は入った物の 4 語のままにする。

### `install/announce.rs`

```rust
/// 口が「閉じた」を返した。以後は送らない。
pub(super) struct Closed;

pub(super) fn send(ports: &mut dyn InstallPorts, id: &'static str, refs: Vec<String>) -> Result<Raised, Closed>;
/// 書庫を開く前。
pub(super) fn begun(ports: &mut dyn InstallPorts) -> Result<(), Closed>;
/// 利用条件が受諾された（最上位・中身・単体の共通）。
pub(super) fn terms_accepted(ports: &mut dyn InstallPorts) -> Result<(), Closed>;
/// 入らなかった物 1 つ（断り・失敗・拒否のどれか 1 件）。単体の書庫と、書庫ごとの断りと、下の 2 つが使う。
pub(super) fn missed(ports: &mut dyn InstallPorts, miss: &Miss) -> Result<(), Closed>;
/// 締め。`OnInstallCompleteEx` に返事が無いときだけ `OnInstallComplete` を続ける。
pub(super) fn completed(ports: &mut dyn InstallPorts, first_name: &str, items: &[InstalledItem]) -> Result<(), Closed>;
/// 依頼の全部が入った。
pub(super) fn all_completed(ports: &mut dyn InstallPorts, items: &[InstalledItem]) -> Result<(), Closed>;
/// パッケージの中身を 1 つ扱い終えた時点。利用条件を拒まれたときだけ `missed` を呼ぶ。断りと失敗は送らない。
pub(super) fn after_content(ports: &mut dyn InstallPorts, end: &ContentEnd) -> Result<(), Closed>;
/// パッケージの全部の中身を扱い終えた時点。入った物が在れば `completed` を 1 回、
/// 無ければ `summary_miss` の 1 件を `missed` で送る。どちらも無ければ何も送らない。
pub(super) fn after_package(ports: &mut dyn InstallPorts, archive: &Path, end: &PackageEnd) -> Result<(), Closed>;
```

- Reference の組み立ては今の `complete_ex_refs`・`complete_legacy_refs`・`refuse_refs` を使う。`first_name` は、単体では今と同じ `outcome.name`、パッケージでは `PackageEnd::name` を渡す。
- パッケージの `completed` には `event_items` を渡す。`complete_legacy_refs` は 1 件目の識別子と 2 件目の名前を載せるので、直さずに `package`・パッケージの名前・最初に入った中身の名前になる。
- 依頼の全部が入ったときは、`run_order` が書庫ごとの `event_items` を扱った順につないで `all_completed` へ渡す。
- `ON_*` の定数は、上に付いている `// ukadoc:` の URL の行と一緒に移す。網羅台帳の検査がこの行を探すため、`bootghost` の URL も `manifest.rs` の `PACKAGE_KEYS` の上に書く。
- 起動の前は `BootPorts::raise` が `Unsent` を返す。`announce.rs` は出どころで分けない。

### `install/content.rs`

```rust
/// 記録に載せる「どの書庫の、どの中身か」。単体の書庫では `content` が None。
pub(super) struct Source<'a> { pub archive: &'a Path, pub content: Option<&'a str> }

/// 照合から入れた後の記録まで。断り・失敗・拒否は記録して値で返し、イベントは送らない
/// （利用条件の受諾だけは、展開の前に送るのでここで送る）。
pub(super) fn run_content(source: &Source<'_>, archive: NarArchive, ports: &mut dyn InstallPorts) -> Result<ContentEnd, Closed>;
/// 開けなかった書庫・中身を記録して、入らなかった理由にする。
pub(super) fn open_failed(source: &Source<'_>, error: &NarError) -> Miss;
/// 利用条件の画面と受諾の知らせ。真なら進む。
pub(super) fn ask_terms(source: &Source<'_>, name: &str, notice: &TermsNotice, ports: &mut dyn InstallPorts) -> Result<bool, Closed>;
```

- 中の順は今の `archive_steps` と同じ（素性を尋ねる → `accept` → エイリアス → 最上位の `shell/` の有無 → 利用条件 → エイリアスをもう一度 → 展開 → 記録）。
- **素性は `run_content` の先頭で毎回 `ghost_facts` から取り、前の中身の値を渡さない**。`overwrite_running` の後は、起こし直したゴーストの `sakura.name` と、増えた置き場を見られる。`DeskPorts` も尋ねるたびに `roots`・`running`・`ghost_dir` を覚え直す。
- **`accept` は `judge_accept` に素性だけを渡して照合する**。同じパッケージで入ったゴーストの一覧を `run_content` に渡す引数が無いので、取り違えは起きない。
- 単体の書庫では、値を返した直後に `procedure.rs` が `announce::missed` を呼ぶ。記録 → イベントの順は今と同じである。知らせで口が閉じれば今と同じ `Abandoned` にする。

### `install/package.rs`

```rust
enum Onward { Next, Stop }
/// 中身を 1 つ扱った後、残りへ進むか。今はいつも `Next`。
fn onward(end: &ContentEnd) -> Onward;

/// パッケージ 1 本。2 つ目の値が真なら、以後の書庫を扱わない（口が閉じた）。
pub(super) fn run_package(path: &Path, package: NarPackage, ports: &mut dyn InstallPorts) -> Result<(ArchiveEnd, bool), Closed>;
```

`run_package` の手順:

1. `install_package_opened` を記録する。
2. 最上位の利用条件があれば `ask_terms` を 1 回呼ぶ。拒否なら `Miss::Declined` を `announce::missed` で送り、全部の中身を `unhandled` として記録し、`ArchiveEnd::Declined` で終える。受諾か拒否の知らせで口が閉じたときも、全部の中身を `unhandled` にして `install_package_done` を残してから `Closed` を返す。
3. 中身ごとに `ports.begin_content` → `run_content`（開けなかった中身は `open_failed`）→ `announce::after_content` → `onward`。結果は `ContentReport` として `PackageEnd` に足し、断りと失敗の知らせは 4 まで送らない。
   - `run_content` が `Closed` なら、その中身と残りを `unhandled` に入れて抜ける。
   - `after_content`（拒否の知らせ）が `Closed` なら、その中身の理由は残し、残りだけを `unhandled` に入れて抜ける。
   - `onward` が `Stop` なら残りを `unhandled` に入れて抜けるが、口は開いているので 4 へ進む。
4. `ports.contents_done()` で、最後の中身の名前を門から手放す。続けて、口が開いていれば `announce::after_package`。途中で口が閉じていれば、1 つも入っていなくても何も送らない。ここで閉じたら「止める」にする。
5. `install_package_done` を記録する。
6. 警告が要れば `package_notice::notice` で組み、`ports.warn_package` へ渡す。口が閉じていたときは、先に `ports.exit_started()` を尋ね、真なら出さない。

**終了か、ゴーストが居なくなっただけか（要件 3.7・3.8）**: どちらも `Closed` として届くので、手続きは同じ形で止まる。違うのは画面だけで、止まった後に 1 回だけ窓口へ尋ねる。中身の記録（`install_package_done` の `unhandled`）は、どちらでも画面より先に残す。

口が閉じて依頼をやめるとき、まだ始めていない書庫は今の `install_abandoned` に残る。その文の「前の書庫は入れ終えたが」は、パッケージでは正しくないので「前の書庫の途中か締めで口が閉じたので」に直す（`event` と欄は変えない）。

### 足す口（`InstallPorts`）

```rust
/// 2 つ目からの中身も「書く前の段」として記録できるように、中身を扱い始めると知らせる。
fn begin_content(&mut self, path: &Path, folder: &str);
/// 中身を全部扱い終えた（途中でやめたときも呼ぶ）。
fn contents_done(&mut self);
/// パッケージの警告（OK だけの画面）。
fn warn_package(&mut self, archive: &Path, notice: PackageNotice);
/// 口が閉じた後に 1 回尋ねる: アプリの終了が始まったか。
fn exit_started(&mut self) -> bool;
```

| 口 | `DeskPorts` | `BootPorts` |
|---|---|---|
| `begin_content` | フォルダ名を覚え、`gate.begin("<書庫> の中身 <フォルダ>")` を呼ぶ。`gate_label` にも足す。`begin_archive` で消す | 何もしない。`install_refused_no_ghost` は、1 つも入らなかったパッケージの `OnInstallRefuse` を送ろうとしたときに書庫ごとに 1 回だけ出る。中身ごとの断りは、`content` つきの `install_refused` に残る |
| `contents_done` | フォルダ名を消し、`gate.end()` を呼ぶ。呼ばないと、締めを待つ間に終了したとき、扱い終えた中身が `exit_wait_abandoned` に載る | 何もしない |
| `warn_package` | その場で `alert::warn_ok` を出す | **出さずに溜める**。`take_notices` で `startup.rs` へ渡す |
| `exit_started` | `DeskAsk::ExitStarted { reply: ReplySender<bool> }` を窓口へ尋ねる。返事が無ければ真 | 偽（起動の前に口は閉じない） |

窓口は `areka_session::seat_closing::is_app_closing(world)` で答える。これは今の `refusal_all` を呼ぶだけの新しい `pub` 関数で、アプリの終了（`FirstExit` を含む）と「すべて終了」の途中のどちらでも真になる。`FirstExit` だけを見ると、ゴーストが 2 体以上のときの「すべて終了」で、最後の席が止まるまで「終了ではない」と読み違える。`begin_close` の後は今の `ask if closing` の腕が返信端を落とすので、答えは真になる。門（`WorkGate::is_closing`）も、`begin_close` まで閉じないので使わない。

### `install/package_notice.rs`

```rust
pub(crate) struct PackageNotice { pub title: String, pub body: String }
/// 書庫を消した結果。
pub(crate) enum SourceResult { Deleted, Failed }
/// 出すべきとき（要件 4.10・3.8）だけ組む。1 つも入らなければ None。
pub(super) fn notice(archive: &Path, end: &PackageEnd) -> Option<PackageNotice>;
/// 書庫を消した結果を本文の末尾に足す。
pub(super) fn with_source_result(notice: PackageNotice, result: SourceResult) -> PackageNotice;
```

出す条件は、入った物が 1 つ以上あり、かつ「入らなかった中身・扱わなかった中身・飛ばしたフォルダ・飛ばした同梱」のどれかがあること。一部だけ入ったときの断りと失敗はイベントに載らないので、`PackageEnd::contents` の `Missed` を 1 つ残らず数えて並べる（8 行を越えた分は件数だけにし、名前は `install_package_done` に残る）。題名は `インストールの警告 - <パッケージの name>`。本文の例:

```text
書庫: set.nar
入った物: ゴースト あたらしい
入った物: バルーン まるい
入らなかった物: きがえ（dress）— 今のゴーストに宛てた物ではないため（宛先: さくら）
途中でやめたため、入れなかった物: extra
install.txt が無いため、飛ばしたフォルダ: docs
```

理由の文は `Miss` から決める。`Refused`＝上の例。`Declined`＝「利用条件が受け入れられなかったため」。`Failed` は `InvalidType`＝「install.txt の書き方に不備があるため」、`Unsupported`＝「areka が扱わない種類か、入れられない置き場のため」、`Extraction`＝「中身を読めないため」、`FileIo`＝「ファイルに書けなかったため」。`rolled_back` が偽なら「（元の中身を戻せませんでした。場所は記録にあります）」を足す。飛ばした同梱には、今の `skipped_notice` と同じ行を使う。見出しごとに 8 行まで、名前は 40 文字までにし、越えた分は「ほか N 件」と書く。単体の書庫の `skipped_notice` と `warn_skipped` は変えない。

### `install/startup.rs`

```rust
/// 純粋: 消す書庫。`initial_install.nar` は 1 つでも入れば、`--install` は全部入ったときだけ。
pub(crate) fn sources_to_delete(origin: InstallOrigin, archives: &[PathBuf], ends: &[ArchiveEnd]) -> Vec<PathBuf>;
fn delete_sources(origin: InstallOrigin, archives: &[PathBuf]) -> Vec<(PathBuf, SourceResult)>;
```

- `deletesource` を見るのは、今と同じく呼び手（`!is_args || delete_source`）である。出どころごとの条件は `sources_to_delete` の中に 1 か所だけ置く。同じパスを 2 回書いたときの「どれか 1 回でも条件を満たせば消す」は今のまま。
- **パッケージの警告を 1 回だけ出す順（要件 4.10・6.5）**: `run_order` → `sources_to_delete` → `delete_sources` → `ports.take_notices()` を取り出し、消そうとした `initial_install.nar` なら結果の行を足して画面を出す。溜めた物を取り出すと空になるので、2 回は出ない。足す行は「この書庫は消しました。もう一度入れるには、書庫を用意し直してください。」か「この書庫を消せませんでした。次の起動でもう一度入ります。」。`--install` の書庫には足さない（一部だけなら消さず、全部入って消すのは利用者の指定どおりのため）。
- `decide_call_ghost` は `ends` を後ろから見て、`end.items()` の後ろから最初の `kind == "ghost"` を選ぶ。単体の書庫は、本体がいつも先頭にあるので、今までどおり先頭だけを見る（結果は同じ）。一部だけ入ったパッケージも見る。先頭の `package` を含む `event_items` は使わない。`boot_target` には今までどおり利用者の指定だけを渡し、`bootghost` は指定に数えない。
- `end_word` は `Package` を `installed`・`partial`・`none_installed` の 3 語にする。

### `install/bootghost.rs` と `areka-session`

```rust
pub(crate) enum BootGhost {
    /// 目録の綴りのフォルダ名。
    Choose { folder: String },
    Skip(BootGhostSkip),
    /// `bootghost` のあるパッケージが 1 つも入っていない（記録を出さない）。
    NotGiven,
}
pub(crate) enum BootGhostSkip { BootTargetGiven(BootTarget), InvalidName, NotFound }

/// `ends` は扱った順（`initial_install.nar` が先・`--install` が後）の全部の書庫の終わり方。
pub(crate) fn decide_boot_ghost(
    boot_target: Option<BootTarget>,
    ends: &[&ArchiveEnd],
    find: impl FnOnce(&str) -> Option<String>,
) -> BootGhost;
```

判断の順:
1. 1 つ以上入ったパッケージのうち、`bootghost` を持つ**最後の 1 つ**を選ぶ。無ければ `NotGiven`。
2. 利用者の指定（`BootTarget::of`）があれば `BootTargetGiven`。`--ghost` の指した先が見つからないときも同じ。
3. `areka_nar::is_valid_one_level_name` を通らない値（絶対パス・区切り・`..`）は `InvalidName`。
4. `find`（本番は `find_ghost(roots, value)` のフォルダ名）が無ければ `NotFound`。`find_ghost` は `descript.txt` の `name` を見ない。前のパッケージの値へは戻らず、いつもの選び方へ進む。

`StartupInstall::run_before_boot` は、全部の `ends` を見て決めた値を `self.boot_ghost` に残す。戻り値（`callghost` の相手）は変えない。`resolve_boot_with_env` は `BootRequest { package_ghost, ..request.clone() }` を `resolve_boot_with` へ渡す。読み取りだけのときは書庫を開かず、`ends` が空なので `NotGiven` になる。

```rust
pub struct BootRequest {
    // 今の 5 欄はそのまま
    /// 置き場のフォルダ名だけで指す起動のゴースト（起動の前に入れたパッケージの `bootghost`）。
    pub package_ghost: Option<String>,
}
```

`resolve_boot_with` は、`ghost` が無く `package_ghost` があるときだけ `find_ghost` で引き、`Pointed::Name` にする。以後は `--ghost` の名前の指し先と同じ道なので、記憶と並びの復元を飛ばし、書ける置き場への写し（`prepare_ghost`）と次の起動のための記憶は今のまま働く。落ちた印があっても `package_ghost` が先になる。`point_ghost` は通さない（あちらは `name` を先に見て、絶対パスも受けるため）。

## System Flows

### イベントの並び（起動した後・返事はどれも無い例）

| 場面 | ゴーストへ送るイベント（順） | 画面 | `Completion` |
|---|---|---|---|
| 全部入った（ゴースト a・バルーン b） | `OnInstallBegin` → `OnInstallCompleteEx`（`package␁ghost␁balloon`・`束の名前␁a␁b`・`書庫のパス␁a の場所␁b の場所`）→ `OnInstallComplete`（`package`・束の名前・a） | なし | `All` |
| 一部だけ（a 入る・b は `accept` 違い・c 書けない・d 入る） | `OnInstallBegin` → `OnInstallCompleteEx`（`package` と a と d）→ `OnInstallComplete`。b と c は載らない | 1 回（b と c を並べる） | `Partial` |
| 一部だけ（a 入る・b は利用条件を拒否） | `OnInstallBegin` → `OnGhostTermsDecline` → `OnInstallCompleteEx`（`package` と a）→ `OnInstallComplete` | 利用条件 1 回と、警告 1 回 | `Partial` |
| 1 つも入らない（a・b とも `plugin`） | `OnInstallBegin` → `OnInstallFailure`（`unsupported`）× 1 | なし | `None` |
| 1 つも入らない（a は書けない・b は扱わない種別） | `OnInstallBegin` → `OnInstallFailure`（最後の b の `unsupported`） | なし | `None` |
| 1 つも入らない（a は扱わない種別・b は `install.txt` に `type` が無い） | `OnInstallBegin` → `OnInstallFailure`（b の `invalid type` を替えた `unsupported`） | なし | `None` |
| 1 つも入らない（a は扱わない種別・b は書けない） | `OnInstallBegin` → `OnInstallFailure`（b の `fileio`） | なし | `None` |
| 1 つも入らない（a と b は別の `accept` 違い・c は扱わない種別） | `OnInstallBegin` → `OnInstallRefuse`（b の `accept`・`package`・束の名前） | なし | `None` |
| 1 つも入らない（a の利用条件を拒否・b は `accept` 違い） | `OnInstallBegin` → `OnGhostTermsDecline` → `OnInstallRefuse`（b の `accept`・`package`・束の名前） | 利用条件 1 回 | `None` |
| 1 つも入らない（a も b も利用条件を拒否） | `OnInstallBegin` → `OnGhostTermsDecline` → `OnGhostTermsDecline` | 利用条件 2 回 | `None` |
| 開く段の断り（`name` 無しは `invalid type`・中身が 0 は `unsupported`・壊れている物は `extraction`） | `OnInstallBegin` → `OnInstallFailure` | なし | `None` |
| 最上位の利用条件を拒んだ | `OnInstallBegin` → `OnGhostTermsDecline` | 利用条件 1 回 | `None` |
| 最上位と a に利用条件・どちらも受諾 | `OnInstallBegin` → `OnGhostTermsAccept` → `OnGhostTermsAccept` → （締め） | 利用条件 2 回 | `All` |
| a が入った後、b の途中でゴーストが居なくなった | `OnInstallBegin` →（以後なし） | 1 回（b と残りを並べる） | `Partial` |
| a が入った後、終了が始まった | `OnInstallBegin` →（以後なし） | なし（記録だけ） | `Partial` |
| 起動の前（`initial_install.nar`・一部だけ） | なし（`Unsent`） | 消した後に 1 回 | `Partial` |

中身が起動中のゴーストへ入るときは、その中身の `overwrite_running` が終わる（起こし直して定常に着く）まで次の中身へ進まない。

```mermaid
sequenceDiagram
  participant S as startup
  participant P as run_package
  participant B as BootPorts
  participant R as resolve_boot_with
  S->>P: run_order initial_install.nar
  P->>B: record each installed content
  P->>B: warn_package stores notice
  P-->>S: ArchiveEnd Package
  S->>S: sources_to_delete then delete_sources
  S->>B: take_notices
  S->>S: show notice with delete result
  S->>S: decide_boot_ghost and decide_call_ghost
  S->>R: BootRequest with package_ghost
```

## 仮の答えと、外れたら直す所

2026-12-31 に SSP 2.9.53 で測り、下のとおりに決めた（結果は `verification/ssp-measure.md`）。

| 要件 | 決めた動き | SSP 2.9.53 | 決める所 |
|---|---|---|---|
| 1.5 | 中身が 0 なら `unsupported` | 同じ | `install/judge.rs` の `failure_word` |
| 2.2 | フォルダ名の順 | 同じ | `areka-nar/src/package.rs` の `order_contents` |
| 2.3・2.4 | 最上位で 1 回と、中身ごとに 1 回 | **違うまま残す**。SSP は書庫 1 本に 1 回だけ | `install/package.rs` の `run_package` の手順 2、`install/content.rs` の `ask_terms` を呼ぶ 1 行 |
| 2.6 | 起動中のゴーストとだけ照合 | 同じ | `install/content.rs` の `run_content` |
| 2.10 | 後の中身で上書きし、尋ねない | 上書きは同じ。尋ねない所は**違うまま残す**。SSP は先に画面で尋ねる。尋ねないのは単体の書庫と同じ決まり | `install/package.rs` の繰り返し |
| 3.1 | 残りを続ける | 同じ | `install/package.rs` の `onward` |
| 3.2 | 先に入った中身を戻さない | 同じ | 戻す処理を持たない |
| 3.3 | 書き込みに失敗した中身の入れ先を元へ戻し、失敗に数える | **違うまま残す**。SSP は戻さず、入った物として知らせる | `areka-nar` の `commit_all` |
| 3.4 | 飛ばして続ける | 同じ | `PackageEnd::completion`・`package_notice.rs` |
| 3.5 | 入れ子は断る | 同じ | `areka-nar/src/package.rs` |
| 4.1・4.2・4.5・4.15・4.16 | 始まりと締めは 1 回。断りと失敗は、1 つも入らないときだけ 1 件。失敗の理由は最後に失敗した中身の物で、`invalid type` だけは `unsupported` に替える | 同じ（`all-refused`・`fail-` で始まる 10 の場面）。測った 4 種類の失敗では、どれも `unsupported` が載る。`fileio` は比べられない。測った書き込みの失敗では、SSP は入った物として知らせた（`write-fail`） | `install/announce.rs` の `after_package`・`ends.rs` の `summary_miss` |
| 4.6・4.14・4.17 | 受諾と拒否のたびに、答えた時点でイベントを送る | **違うまま残す**。SSP はどちらも送らない。拒否では `OnInstallBegin` も送らない | `install/announce.rs` の `terms_accepted`・`after_content` |
| 4.3・4.4 | 先頭に `package`・名前・書庫のフルパスを載せる | 同じ | `ends.rs` の `event_items` |
| 4.8・4.9 | `OnInstallCompleteAll` は、書庫が 2 本以上で全部入ったときだけ | **違うまま残す**。SSP は 1 本でも、一部だけでも送る | `install/procedure.rs` の `run_order` |
| 4.10 | 一部だけなら画面を出す | **違うまま残す**。SSP は出さない | `install/package_notice.rs` の `notice` |
| 5.2 | `initial_install.nar` と `--install` の両方 | 同じ | `install/startup.rs` で `decide_boot_ghost` に渡す `ends` |
| 5.4（引く名前） | 入れた後のフォルダ名 | 同じ | `install/bootghost.rs` の `decide_boot_ghost` |
| 5.5 | 見つからなければ、いつもの選び方 | **違うまま残す**。SSP は最後に入ったゴーストを起こす | `install/bootghost.rs` の `decide_boot_ghost` |
| 5.6 | 最後に扱ったパッケージの `bootghost` を使う | 同じ | `install/bootghost.rs` の `decide_boot_ghost` の手順 1 |
| 5.7 | 前回の並びを復元せず、選んだゴーストを次の起動のために記憶する | 同じ | `areka-session/src/boot_config.rs` の `resolve_boot_with` で記憶を読む条件 |
| 6.1 | 1 つでも入れば消す | **違うまま残す**。SSP は `initial_install_complete.nar` へ名前を変える | `install/startup.rs` の `sources_to_delete` の出どころごとの条件 |

3 つの分け方のまとめ: **続けるか**は `onward`、**時点**は `announce.rs` の `after_content` と `after_package`、**順**は `order_contents` が持つ。互いの引数にほかの 2 つは現れない。

### 測る手順（要件 8.1・実装の最初）
Windows の PC の SSP で、受けたイベントと Reference を全部書き出すゴーストを起こし、下の書庫を投げ込む。結果は `.kiro/specs/completed/install-package-type/verification/ssp-measure.md` に、書庫の作り・SSP の版・見えた順で残す。

| 書庫 | 見る事 |
|---|---|
| フォルダ名の順と目次の順が逆のゴースト 2 体＋バルーン | 入れる順・`OnInstallBegin` と完了の回数・Reference・識別子 `package` |
| 先頭・中ほど・末尾の 1 つが断られる物（3 本） | 残りの扱い・先に入った中身・`OnInstallCompleteEx` の有無 |
| 中身の途中で書けない物（宛先のファイルを別のプログラムで開いておく） | 書いた後の失敗で先の中身まで戻すか |
| 入れ子・`install.txt` の無いフォルダ・同じ置き場の 2 つ | それぞれの扱い |
| 最上位と中身の両方に `terms.txt` | 画面と `OnGhostTermsAccept` の回数 |
| ゴースト A と、A を `accept` に書いたシェル | 入るか |
| 中身のフォルダ名と `directory` が違うゴースト＋`bootghost` | 引く名前。`initial_install.nar` と関連付けの両方で |
| 一部だけ断られる `initial_install.nar` | 消えるか・利用条件の画面が出るか |
| `bootghost` のあるパッケージ 2 本を 1 回の起動で（`--install` に 2 本・`initial_install.nar` と `--install`） | どちらの `bootghost` が起きるか |
| `accept` の違いが無く、中身が 2 つとも失敗する物（同じ種類どうしと、違う種類を両方の順に） | `OnInstallFailure` の件数と、載る理由 |
| 前回 2 体が動いていた置き場へ、`bootghost` つきの `initial_install.nar` | 前回の 2 体も起きるか。書庫が無いときに 2 体とも起きることを先に確かめる |

## Error Handling

| 失敗 | 範囲 | 続き |
|---|---|---|
| 書庫が壊れている・安全でない名前・大きすぎる・`name` 無し・中身が 0 | 書庫ごと。1 バイトも書かない | 次の書庫へ |
| 中身の `install.txt` の不備・扱わない種別・入れ子・`accept` 違い・利用条件の拒否 | その中身だけ。1 バイトも書かない | 次の中身へ |
| 展開・確定の失敗 | その中身の入れ先だけを、今の `commit_all` が元へ戻す | 次の中身へ |
| 巻き戻しの失敗 | 元の木は `.nar-work` に 7 日残る（今と同じ） | 次の中身へ。画面と記録で伝える |
| 口が閉じた | 残りを扱わない。入った中身は残る | 依頼をやめる |

### 記録

| `event` | 段階 | 欄 |
|---|---|---|
| `install_package_opened` | info | `archive`・`name`・`contents`（フォルダ名の列）・`skipped_folders`・`bootghost` |
| `install_package_done` | `All` で飛ばしが無ければ info・ほかは warn | `archive`・`name`・`end`（`installed`／`partial`／`none_installed`）・`installed`（フォルダと置いた先）・`missed`（フォルダと理由の語）・`unhandled`・`skipped_folders`・`stopped` |
| `startup_bootghost_chosen` | info | `folder`・`value` |
| `startup_bootghost_skipped` | info。`InvalidName` と `NotFound` は warn | `value`・`reason`（`boot_target_given`／`invalid_name`／`not_found`）・`target` |
| `startup_source_deleted`・`startup_source_delete_failed` | 今と同じ | 今と同じ |
| `install_accept`・`install_refused`・`install_failed`・`install_survivor`・`install_terms`・`install_terms_nested_skipped`・`install_done`・`install_alias_target_refused` と `areka-nar` の失敗・警告 | 今と同じ | 今の欄に `content` を足す（単体の書庫では出ない） |

### 安全
新しいパスは作らない。検証を終えた相対パスから先頭の 1 段を外すだけなので、外へ出る形にはならない。`bootghost` は 1 階層の名前だけを受け、置き場の目録にあるゴーストにしか当たらない。

## Testing Strategy

どのテストも決定論で、Windows でだけ動く（`areka-nar` が `std::os::windows` を使う）。この段では 1 本も走らせていない。新しいテストは上の新しいファイルに置き、名前とコメントに要件の番号を書かない。

**`areka-nar`**
- `package_tests.rs`: 振り分け（`A/` と `a/` が同じ中身・フォルダのエントリが無い書庫・最上位のファイルを入れない）、順（目次が逆順・大小の混ざった名前・`10` と `2`）、中身が 0 で `EmptyPackage` とフォルダ名、入れ子が `UnsupportedType`、中身の 1 つが壊れた `install.txt` でもほかは `Ok`、CRC の合わない 1 件で書庫ごと断ること、`install.txt` が 1 MiB を越える中身だけが `TooLarge` で断られること。
- 中身から作った `NarArchive` と、同じ中身の単体の書庫を別々の根へ入れ、できた木と `InstallOutcome` が一致すること（要件 2.1。フリーシェルと同梱つきも）。
- 失敗の記録が 1 回で、`content` の欄が中身にだけ付くこと。`NarArchive::open` が今もパッケージを断ること。
- `package_manifest_tests.rs`: `directory` 無しで通る・`name` 無しと空で断る・`accept`・`refresh`・`directory` を読み飛ばして記録する・`bootghost` の空の値。

**`install/`（偽の口 `FakePorts`）**
- `package_tests.rs`: 「イベントの並び」の表の行を 1 件ずつ（要件 8.3 の 6 種を含む）。一部だけ入ったときに断りと失敗のイベントが 0 件で、画面に全部並ぶこと、1 つも入らないときに 1 件だけで、`accept` 違いが後の失敗より先に選ばれること、最後の失敗が `invalid type` なら `unsupported` に替わり、`fileio` なら替わらないこと、全部が利用条件の拒否なら拒否のほかに送らないことも見る。素性を中身ごとに尋ねること（1 つ目の上書きで `sakura.name` が替わる偽の口）、同じパッケージのゴースト宛ての `accept` が断られること、同じ置き場の 2 つが両方数えられること、パッケージ＋単体の 2 本で `OnInstallCompleteAll` が出る／出ないことと、その並びの先頭に `package` の 1 件が載ること。
- `package_stop_tests.rs`: 閉じる場所（素性・受諾の知らせ・拒否の知らせ・展開・締め）ごとに、`unhandled` と、`exit_started` の真偽で画面が 0 回／1 回になること。
- `package_notice_tests.rs`: 本文の例・8 行の上限・理由ごとの文・書庫を消した結果の行。
- `bootghost_tests.rs`: 判断の表（指定 3 種・見つからない・`..` と絶対パス・`name` だけが一致する別のゴースト・2 本以上・1 つも入らない）。
- `startup_package_tests.rs`: 一部だけ入った `initial_install.nar` が消えて画面が 1 回、`--install` は残る、読み取りだけで何も起きない、`bootghost` と `callghost` の組み合わせ、控えの順。

**`areka-session`**: `boot_config_package_ghost_tests.rs` で、記憶・落ちた印・並びの復元より先に選ぶこと、`name` では引かないこと、見つからなければいつもの選び方へ進むこと。

**単体の書庫が変わらない確かめ（要件 7）**: 今の `procedure_tests`・`procedure_branch_tests`・`procedure_skip_tests`・`procedure_alias_tests`・`freeshell_tests`・`worker_tests`・`before_boot_ports_tests` を、期待値を変えずに通す。変えてよいのは `FakePorts` の口と `sources_to_delete` の引数だけ。サブフォルダの `install.txt` をただのファイルとして入れるテストが無ければ、`package_tests.rs` に 1 件足す。

**実機（要件 8.5）**: ゴースト 2 体のパッケージの投げ込みと、空の置き場への `bootghost` つき `initial_install.nar` での起動。起動中のゴーストを含むパッケージの見え方も見る。

## Requirements Traceability

| 要件 | 実現する所 |
|---|---|
| 1.1 | `procedure.rs` の `OpenedNar::open`（5 つの入口は全部 `run_order` に集まる。窓への投げ込みの `peek_install_txt` は変えない） |
| 1.2・1.3・1.7 | `parse_package`・`PACKAGE_KEYS` |
| 1.4・1.5 | `package.rs`（nar）の振り分け・`EmptyPackage` → `failure_word` の `Unsupported` |
| 1.6 | `read_entries`（書庫全体の検証） |
| 1.8 | `top_files`（どの中身にも入らない） |
| 2.1・2.7 | 中身ごとの `NarArchive`・`run_content` |
| 2.2 | `order_contents` |
| 2.3・2.4 | `ask_terms`・`run_package` の手順 2・`find_terms_in` |
| 2.5 | `run_content` の `overwrite_running`（今の一周） |
| 2.6 | `run_content` → `judge_accept`（素性だけを渡す） |
| 2.8・2.9 | `run_content` の `record`（中身ごと。窓口と控えの今の処理） |
| 2.10 | 繰り返しで後の中身が上書き・`PackageEnd::items` |
| 3.1 | `onward` |
| 3.2 | 確定した中身に触れる処理を持たない |
| 3.3 | 今の `commit_all` の巻き戻し |
| 3.4 | `skipped_folders`・`package_notice`・`install_package_done` |
| 3.5・3.6 | 中身の `parse_kind`（`UnsupportedType` → `unsupported`） |
| 3.7 | `run_package` の手順 3・`unhandled` |
| 3.8 | `exit_started`・`package_notice` |
| 4.1 | `announce::begun`（書庫 1 本に 1 回） |
| 4.2・4.3・4.4 | `event_items` → `after_package` → `completed` |
| 4.5 | `after_content`（断りと失敗を送らない）・`PackageEnd::contents` |
| 4.6 | `open_failed`・手順 2 の拒否 → `missed` |
| 4.7・4.8・4.9 | `run_order` と `ArchiveEnd::completion`・`ArchiveEnd::event_items` |
| 4.10・4.11 | `package_notice::notice` |
| 4.12 | `BootPorts::raise`（`Unsent`）・溜めた警告 |
| 4.13 | `install_package_done` |
| 4.14 | `ask_terms` → `terms_accepted` |
| 4.15・4.16 | `summary_miss` → `after_package` → `missed` |
| 4.17 | `after_content` → `missed`（`Declined`）・`summary_miss` の `None` |
| 5.1・5.2・5.6 | `decide_boot_ghost`・`BootRequest::package_ghost` |
| 5.3 | `BootGhostSkip::BootTargetGiven` |
| 5.4 | `is_valid_one_level_name`・`find_ghost` |
| 5.5 | `BootGhostSkip::{InvalidName, NotFound}` |
| 5.7 | `Pointed::Name` の道（記憶を読まず、書く） |
| 5.8 | `decide_call_ghost`・今の `startup_call::run` の「もう動いていれば呼ばない」 |
| 5.9 | `bootghost` を読むのは `startup.rs` だけ（`worker.rs` は `PackageEnd` の `bootghost` を使わない） |
| 5.10 | 今の `KNOWN_KEYS`（変えない） |
| 6.1・6.2・6.3・6.4 | `sources_to_delete` と、`deletesource` を見る今の呼び手 |
| 6.5 | `with_source_result`・`startup_source_deleted` |
| 6.6 | 書庫を開く前の今の断り（`submit`・`run_before_boot`） |
| 7.1・7.2・7.3 | `NarArchive::open`・`run_content` の順・今のテスト |
| 8.1・8.2 | 「測る手順」「仮の答えと、外れたら直す所」 |
| 8.3・8.4 | `package_tests`・`package_stop_tests`・`bootghost_tests`・`startup_package_tests` |
| 8.5 | 実機の確かめ |
| 8.6・8.7 | `book/src/{usage-ghosts,trouble,options}.md`・`doc/compat-architecture.md`（拒否の種類の数も 16 に直す）・`assets.toml` |

## 実装の順と、ほかの spec との重なり
順は、SSP の測定 → `areka-nar` → `ends.rs`・`announce.rs`・`content.rs` の切り出し（単体のテストが通ることを確かめる）→ `package.rs` と画面 → `startup.rs`・`bootghost.rs`・`areka-session` → 文書と実機。`areka-nar` と `areka-session` の部分は互いに触るファイルが無いので、並べて進められる。

`install-live-target-hazards`（`procedure.rs`・`judge.rs`・`desk.rs`）・`shell-companion-balloon`（`boot_config.rs`）・`double-boot-guard`（`desk.rs`・`worker.rs`・`startup.rs`）とは同時に実装しない。

`crate-tangle-tests-home` は同時に走ってよい。あちらは `crate::session_tests` に在るテストの支え（`write_descript` ほか・`install/` のテストの 31 か所が使う）を移すので、後に着地する方が取り込んで `use` の道を合わせる。

## 設計の討議で決めた事

2026-12-23 に、開発者が 6 件とも下の案で承認した。

| # | 決めた事 | 理由 | 採らなかった案 |
|---|---|---|---|
| 1 | 中身の数に上限を置かない | 要件に上限で断る動きが無い | `MAX_COMPANIONS` と同じ 64 で書庫ごと断る（要件の追記が要る） |
| 2 | 起動の前のパッケージの警告は、その依頼の全部の書庫を扱って消した後に出す | 消えたかどうかを、確かめてから 1 回で伝えられる | 消す前に「消します」と出す（消せなかったときに嘘になる） |
| 3 | ゴーストが止まった知らせが窓口に着く前に `exit_started` を尋ねると、終了の直前に画面が一瞬出うる | 画面は背景のスレッドにあり、終了を妨げない。記録は先に残っている | 少し待って尋ね直す |
| 4 | `bootghost` は、開発中のフォルダ（エイリアス）のゴーストにも当たる | `find_ghost` は目録の全部を見る。`--ghost` の名前の指し先と同じ範囲になる | 置き場のフォルダだけに絞る |
| 5 | 最後のパッケージの `bootghost` が見つからなくても、前のパッケージの値は使わない | 要件 5.6 の「最後に扱ったパッケージを使う」と 5.5 の「いつもの選び方で続ける」を字義どおりに読んだ | 見つかるまで前へさかのぼる |
| 6 | 巻き戻しに失敗した中身の後も、残りの中身を続ける | 元の中身は 7 日残り、残りの中身は別の置き場へ入ることが多い | そこでやめる（`onward` だけの直しで済む） |

2026-12-31 に、`main`（`69fb9a8e7`）と突き合わせ、開発者が下の案で承認した。

| # | 決めた事 | 理由 | 採らなかった案 |
|---|---|---|---|
| 7 | マニュアルは `usage-ghosts.md`・`trouble.md`・`options.md` の 3 つの頁に分けて書く | 落として入れる人、入らなかった人、起動オプションを使う人が、それぞれ読む頁に書く | `options.md` だけに書く（落として入れる人が気付けない） |
| 8 | 完了のイベントの先頭に、`package`・パッケージの名前・書庫のフルパスを載せる | SSP と同じになり、SSP 向けの台本で受けられる | 入った物だけを載せる |
| 9 | 断りと失敗は、1 つも入らないときに 1 件だけ送る | 件数が SSP と同じになる（`all-refused`・`fail-` で始まる 10 の場面）。理由の語は、この決めの中で設計が選んだ。測った失敗では SSP と同じ `unsupported` になり、書けなかったとき（`fileio`）は見分けられる。一部だけのときは、警告の画面と記録が全部を伝える | 中身ごとに送る |
| 10 | 中身が 0 のときの理由は `unsupported` | SSP と同じになる | `invalid type` |
| 11 | 利用条件の回数とイベント・上書きの前に尋ねないこと・一部だけのときの画面・書き込みの失敗の巻き戻し・`bootghost` が見つからないときの選び方・`initial_install.nar` を消すことは、SSP と違うまま残す | 要件の決めのほうが、利用者が条件を読め、入らなかった物に気付け、中身が混ざらない。違いは `doc/compat-architecture.md` に書く | SSP に合わせる |
| 12 | `OnInstallCompleteAll` は、書庫が 2 本以上のときだけ送るまま残す | 単体の書庫と同じ決まりで、単体と一緒に決め直す事である | パッケージだけ 1 本でも送る |
