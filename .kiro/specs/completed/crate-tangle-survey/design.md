# 設計: crate-tangle-survey

## Overview
**Purpose**: ワークスペースのクレートの構成（依存・型の入口・口・テストの置き場・`src/` の直下）を 1 本のコマンドで数え直す開発の道具 `crate-survey` を足す。
**Users**: areka の開発者と、整理の spec 4 本を進める人。着地の前後で数を比べ、ほどいた所の上限を表に足す。
**Impact**: 新しい葉のクレートを 1 つ足す。今あるクレートのソースは変えない。

ソースは手書きの字句の読み手で読み、モジュールの木を作って `use` をたどる。この骨組みは、設計の前に使い捨ての試作で実物に当て、`syn` と同じ読み取りになることと、口 8 束・34、`TalkId` の 5 通りの道が出ることを確かめた（数は「試作で確かめたこと」）。

### Goals
- `cargo run -p crate-survey -- measure` で、要件 2〜6 の数を全部出す。
- 前の細部のファイルとの差と、許す値の表による門を持つ。
- 数え方の決まりを、手作りの小さなワークスペースのテストで固定する。

### Non-Goals
- 構成を直すこと、絵の出力、`tools/test-all.ps1` への段の追加、`vendors/` と crates.io の依存の調べ。
- 式や型の中に直接書いた道の計数、口の呼ぶ向きの判定、フォルダに分けるべきかの判定。
- 今ある走査の部品（`ukadoc-survey`・`log-capture-kit`）との共通化。3 つ目の重複として受け入れる（理由は「設計の決定」の D-9）。

## Boundary Commitments

### This Spec Owns
- クレート `crates/crate-survey/`（ソース・テスト・許す値の表 `limits.toml`）。
- 数の定義の実装、細部のファイルの形（版 1）、許す値の表の形（版 1）、終了コード。
- 使い方の文書 `doc/crate-survey.md`。

### Out of Boundary
- 許す値の表の行。着地の時点では 0 行で、整理の spec が自分の行を足す。
- 整理の spec が報告する数の選び方と、テストの件数の突き合わせ（`crate-tangle-tests-home` が自分の要件で決める）。
- 今あるクレートの `Cargo.toml` とソース。

### Allowed Dependencies
- 本番の依存: `serde`（derive）・`serde_json`・`toml`・`thiserror`。どれも `Cargo.lock` に在る版を使い、新しいパッケージを増やさない。
- 開発用の依存: `temp-path-kit` だけ。
- 子プロセス: `cargo metadata` だけ。
- ワークスペースのクレートへの本番の依存は 0。ほかのクレートから `crate-survey` への依存も 0。

### Revalidation Triggers
- 細部のファイルの形か、数の定義を変えたとき: 版を上げる。整理の spec は、前の値を新しい道具で測り直す。
- 許す値の表の数の名前か鍵を変えたとき: 表の行を持つ spec が行を直す。
- 終了コードを変えたとき: 道具を呼ぶ手順書を直す。

## Architecture

### Architecture Pattern & Boundary Map
入出力を端に置き、数える部分は読み込み済みの値だけを受け取る。`ukadoc-survey` の 2 層の分け方に倣う。

```mermaid
graph LR
    Cli[cli] --> Workspace[workspace]
    Cli --> Files[source files]
    Files --> Lex[source lex]
    Lex --> Items[source items]
    Cond[source cond] --> Items
    Workspace --> Modules[modules]
    Items --> Modules
    Modules --> Resolve[resolve]
    Resolve --> Count[count]
    Workspace --> Count
    Count --> Report[report]
    Report --> Diff[diff]
    Report --> Gate[gate]
    Limits[limits] --> Gate
    Report --> Summary[summary]
    Diff --> Summary
    Cli --> Gate
    Cli --> Summary
```

**依存の向き**（左だけを参照してよい。逆向きの `use` は誤りとして扱う）:
`error`・`ascii` → `io` → `source::{lex, cond, items, files}`・`workspace` → `modules` → `resolve` → `report`（型だけ） → `count::*` → `diff`・`limits` → `gate`・`summary` → `cli` → `main`

- `count` の 5 つの部分は互いを参照しない。並べて実装できる。
- ファイルを読み書きするのは `io`・`source::files`・`workspace`・`cli` だけ。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI | Rust 2024、標準ライブラリだけの引数の読み取り | 副手続き 2 つ | `ukadoc-survey` と同じく引数の外部ライブラリを入れない |
| 依存の読み取り | `cargo metadata --no-deps --offline --format-version 1` | クレート・依存・ターゲット・feature | `cargo_metadata` クレートは `Cargo.lock` に無いので使わない |
| ソースの読み取り | 手書きの字句の読み手 | 字句・宣言・`use` | `syn` は使わない（D-1） |
| 細部のファイル | `serde` 1・`serde_json` 1 | JSON の書き出しと、前の値の読み込み | 構造体の順と並べ替え済みの列で、出る順を固定する |
| 許す値の表 | `toml`（ワークスペースの版） | 読み取りだけ | 書き出しは持たない（9.10） |
| 失敗の型 | `thiserror`（ワークスペースの版） | `SurveyError` | 全クレート共通の決まり |

## 設計の決定

| 番号 | 決めること | 決め | 理由 |
|---|---|---|---|
| D-1 | ソースの読み方 | 手書きの字句の読み手 1 つで、`use`・`mod`・`struct`・`type`・名前を全部読む | `cargo run` は dev で組み立てる。クラウドの環境で、試作は計測の全部を dev で 1.8〜2.6 秒、`syn` は構文の木を作るだけで dev 33 秒だった。`use`・フィールド・`mod`・宣言の 4 種は `syn` と差 0 だった。併用は、行番号と読み飛ばしの決まりを 2 つ保守することになる |
| D-2 | 持ち主の決め方 | モジュールの木をたどり、最後に着いたクレートを持ち主とする | 名前の表だけでは、`shiori`（areka-kanade のモジュール）や `dola`（wintf の `ecs` のモジュール）をクレートと取り違える |
| D-3 | 項目の見分け | 「持ち主 + 定義しているモジュールの道 + 名前」 | 同じ名前で持ち主の違う項目（3.7）と、同じクレートの中の同名の項目（`code_only`）の両方を分けられる |
| D-4 | テストの条件の評価 | `test` と `feature = "test-support"` を偽、ほかの条件を「不明」と置く 3 値の計算。結果が偽なら、その部分はテスト | 条件の書き方（`any`・`all`・`not`）を 1 つの決まりで扱える |
| D-5 | 両方の道で届くファイル | 1 つでも本番の道があれば本番 | 用語の「…のときだけ組み込まれる」に合わせる |
| D-6 | 口の別名 | 別名も包みも、書いた場所のモジュールから道で引く。名前の一致では決めない | 名前だけで突き合わせると、別名 `Receiver` が無関係の `mpsc::Receiver` に当たる |
| D-7 | 差を取る鍵 | 行番号とファイル名を入れず、クレート・モジュールの道・名前で作る。片方だけに残った物は、モジュールの道を外した鍵で 1 対 1 に組み、`moved` に出す | 行がずれただけでも、ファイルを移しただけでも、増減に見えない |
| D-8 | 許す値の表の置き場 | `crates/crate-survey/limits.toml` | 道具と一緒に見つかり、`doc/` の見張りにも触れない |
| D-9 | 列挙・字句の読み手・書き込みの重複 | 受け入れる。必要な分だけ同じ形で書く | 共通のクレートへ出すと、今あるクレートのソースを変える（Out of scope）。今の 2 つは「文字列の中身を残す」「自分のクレートを除く」など約束が違い、そのままでは使えない |
| D-10 | 理由の欄 | 表の行の `reason` を必須にし、空は表の誤りとする | `file_length_guard_test.rs` の例外の表と同じ扱い |
| D-11 | 再公開と道の門の区分 | 行に `class` を必ず書く。省くと表の誤り | 本番だけを見張るのか、テストも見張るのかの思い違いを防ぐ |

### 試作で確かめたこと
Linux のクラウド（4 コア・1 スレッド・ファイルはキャッシュ済み）で、枝の今のソース（3,846 ファイル。入れ子の別のワークスペースの 61 を除く）に当てた。目安であり、テストの期待値にはしない（10.2）。

| 測った物 | 結果 |
|---|---|
| `syn` との一致 | `use` 61,155・構造体のフィールド 14,929・`mod` 4,044・宣言 52,304 で差 0 |
| 時間（計測の全部。JSON の書き出しは含まない） | dev 1.8〜2.6 秒、release 0.74 秒 |
| 口 | 8 束・34。`WintfTaskPool` は数えない。要件の表と一致 |
| `TalkId` の道 | 5 通り。要件の表と一致 |
| 再公開 | 本番 55 項目（20 文）、テスト 7 項目（4 文） |
| 本番とテストのファイル | 1,213 と 2,633。どの木にも入らないファイルは 0 |
| 「決められない」になった、別のパッケージからの `use` | `*` が 29（本番 2・テスト 27）。`*` 以外は 0 になる見込み（`#[macro_export]` の決まりだけ未試作で、5 件がこれに当たる） |

再公開の本番の 55 は、要件の目安の 57 より 2 少ない。`crates/wintf/src/ecs/mod.rs` の `pub use dola::{DolaAnimator, tick_dola_animators}` の `dola` が、クレートでなく同じ場所の `pub mod dola` を指すためである。定義（先頭が別のクレートを指す）には 55 が合う。

## File Structure Plan

### Directory Structure
```
crates/crate-survey/
├── Cargo.toml
├── limits.toml                  # 許す値の表（着地の時点では行なし）
├── src/
│   ├── main.rs                  # 引数を cli へ渡し、終了コードへ写す
│   ├── lib.rs                   # モジュールの宣言と measure の入口
│   ├── lib_test_support.rs      # 見本のワークスペースを文字列から TempPath へ書く部品
│   ├── error.rs                 # SurveyError・SourceFault
│   ├── ascii.rs                 # 端末へ出す字を ASCII へ直す・OS の失敗の文
│   ├── io.rs                    # UTF-8 の読み込み・一時ファイルからの置き換え書き・相対パス
│   ├── workspace.rs             # cargo metadata を起こし Workspace へ写す
│   ├── source/
│   │   ├── mod.rs
│   │   ├── lex.rs               # 字句（コメントを捨て、文字列を 1 つの字句にする）
│   │   ├── cond.rs              # cfg の 3 値の計算
│   │   ├── items.rs             # 字句の並びから宣言・use・名前を取り出す
│   │   └── files.rs             # クレートごとの .rs の列挙と読み込み
│   ├── modules.rs               # モジュールの木・ファイルの区分（本番・テスト）
│   ├── resolve.rs               # 道の解決・持ち主
│   ├── report.rs                # 細部のファイルの型・並び順・版
│   ├── count/
│   │   ├── mod.rs               # 5 種類を集めて Report を作る
│   │   ├── deps.rs              # 段・重複・種類・feature の連鎖・使っているファイルの数
│   │   ├── entries.rs           # 再公開・項目・道・決められない use
│   │   ├── hooks.rs             # 口の束
│   │   ├── test_trees.rs        # 持ち主でないクレートにあるテストの木
│   │   └── src_root.rs          # src/ の直下のファイルと接頭辞
│   ├── diff.rs                  # 前の値との差
│   ├── limits.rs                # 許す値の表の読み取りと確かめ
│   ├── gate.rs                  # 表の行ごとの今の値と判定
│   ├── summary.rs               # 要約と門の結果の文
│   └── cli.rs                   # 副手続き・引数・終わり方
└── tests/
    └── cli_run.rs               # 本物の実行ファイルの終了コードと出力先
```

- テストは structure.md の決まりどおり、対象の隣の `<stem>_<モジュール名>.rs` に置き、`#[cfg(test)] #[path = "…"] mod <モジュール名>;` でつなぐ（例: `resolve_tests.rs`、`resolve_glob_tests.rs`、`count/hooks_tests.rs`）。`source/mod.rs` と `count/mod.rs` の `<stem>` は親のフォルダの名前になる。
- どのファイルも 1,000 行を超えない。いちばん長い見込みの `items.rs`（400〜500 行）は、超えそうなら `use` の木の読み取りを `source/use_tree.rs` に出す。
- 見本の `.rs` と `Cargo.toml` はファイルとして置かない。テストの中の文字列から書く。

### Modified Files（実装のとき）
- `Cargo.lock` — `crate-survey` の項目が増える。
- `THIRD-PARTY-NOTICES.md` — 作り直す（自前のクレートの名前も載る）。`cargo about` は CRLF で書くので、`tools/test-all.ps1` の `cargo about generate` の段と同じく LF に直して置く。CRLF のままだと `areka.exe` に CR が埋め込まれ、テストが赤になりうる。
- `doc/crate-survey.md`（新規）と `doc/README.md` の「直下のファイルとフォルダ」の表の 1 行。
- `.kiro/steering/structure.md` — 道具の節を足し、`temp-path-kit` の Consumers の一覧に `crate-survey` を足す。

### Cargo.toml の形
```toml
[package]
name = "crate-survey"
workspace = "../.."
description = "ワークスペースのクレートの構成を数える開発の道具。areka の実行時コードからは参照されない leaf crate"
version.workspace = true
edition.workspace = true
authors.workspace = true
license.workspace = true
publish = false # 開発の道具（areka の外へ出さない）
repository.workspace = true

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = { workspace = true }
toml = { workspace = true }

[dev-dependencies]
temp-path-kit = { path = "../temp-path-kit" }
```
`publish` の行を `[package]` の最後に置かない（`tech.md` の決まり）。

## System Flows

### 計測
```mermaid
sequenceDiagram
    participant Dev
    participant Cli
    participant Cargo
    participant Measure
    participant Disk
    Dev->>Cli: measure
    Cli->>Cli: read arguments
    opt baseline given
        Cli->>Disk: read baseline and check version
    end
    Cli->>Cargo: cargo metadata
    Cli->>Disk: read all sources
    Cli->>Measure: build tree and count
    Measure-->>Cli: Report
    opt baseline given
        Cli->>Cli: add diff to Report
    end
    Cli->>Disk: write temp file and rename
    Cli-->>Dev: summary and exit code
```
- 前の値は、測る前に全部読む。前の値と出力先が同じ場所でも壊れない（8.1）。
- 要約は、細部のファイルを書けた後に出す。途中で失敗したら標準出力には何も出ない（1.6・7.6）。

### 門
表を読んで形を確かめる → 測る → 行のクレートの名前を確かめる → 行ごとに比べる → 結果を出す。細部のファイルは書かない（9.1）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 全クレートを 1 回で数える・入れ子の別ワークスペースを除く | workspace, source::files, count | `measure` | 計測 |
| 1.2 | 机で 1 分以内 | source::lex, source::items | 手で測る（Performance） | 計測 |
| 1.3 | コンパイルもネットワークも使わない | workspace | `cargo metadata --no-deps --offline` | 計測 |
| 1.4 | 細部のファイルのほかを変えない | io, cli | `write_replacing` | 計測 |
| 1.5 | 同じ入力なら同じ内容 | report, io | `Report::to_json` | 計測 |
| 1.6 | 読めないときは失敗 | error, source::files, modules | `SourceFault` | 計測 |
| 1.7 | コメントと文字列を数えない | source::lex | `lex` | — |
| 2.1 | クレートごとの段・依存・重複 | count::deps | `CrateRow` | — |
| 2.2 | 全体の合計 | count::deps, summary | `Totals` | — |
| 2.3 | ほかの種類の依存を分ける | workspace, count::deps | `DepKind` | — |
| 2.4 | 相手の名前を書いているファイルの数 | source::items, resolve, count::deps | `DependencyRow` | — |
| 2.5 | feature の連鎖 | workspace, count::deps | `FeatureLink`, `EnabledFeature` | — |
| 3.1 | 再公開の一覧 | count::entries | `ReexportRow` | — |
| 3.2 | `*` は 1 件 | count::entries | `ReexportRow.glob` | — |
| 3.3 | 項目ごとの道とファイルの数 | resolve, count::entries | `ItemRow`, `RouteRow` | — |
| 3.4 | 持ち主からの道とそれ以外 | count::entries | `RouteRow.from_owner` | — |
| 3.5 | 波かっこは項目ごと | source::items | `UseItem` | — |
| 3.6 | `as` は元の名前 | source::items, resolve | `UseItem.alias` | — |
| 3.7 | 同名で持ち主違いは別 | resolve | `ItemId` | — |
| 3.8 | 決められない use | resolve, count::entries | `UndecidedRow` | — |
| 3.9 | 本番とテストを分ける | source::cond, modules, count::entries | `Class` | — |
| 3.10 | 直接書いた道は数えない | count::entries, doc page | 文書に書く | — |
| 4.1 | 口の束の一覧 | count::hooks | `HookBundleRow` | — |
| 4.2 | 口の合計 | count::hooks, summary | `Totals`, `CrateRow.hooks` | — |
| 4.3 | 名前の無いフィールドも数える | source::items, count::hooks | `FieldDecl` | — |
| 4.4 | 関数ポインタの包みと別名 | count::hooks, resolve | `is_hook` | — |
| 4.5 | クロージャの箱 | count::hooks | `is_hook` | — |
| 4.6 | 列の端を除く | count::hooks | 包みの一覧 | — |
| 4.7 | `Resource` でない構造体を除く | source::items, count::hooks | `StructDecl.resource` | — |
| 4.8 | 向きを判定しない | doc page | 文書に書く | — |
| 5.1 | テストの木の見分け | count::test_trees | `TestTreeRow` | — |
| 5.2 | 木ごとの数 | count::test_trees | `TestTreeRow` | — |
| 5.3 | ファイルごとの名指すクレート | count::test_trees, resolve | `TestTreeFile` | — |
| 5.4 | 合計 | count::test_trees, summary | `Totals` | — |
| 5.5 | 合わないフォルダを数えない | count::test_trees | — | — |
| 6.1 | 直下のファイルの数 | count::src_root, modules | `SrcRootCount` | — |
| 6.2 | 接頭辞の集まり | count::src_root | `PrefixGroup` | — |
| 6.3 | 判定しない | count::src_root | 数だけを出す | — |
| 7.1 | 20 行以内の要約 | summary | `render_measure` | 計測 |
| 7.2 | ASCII だけ | ascii, summary, error | `to_ascii` | — |
| 7.3 | 全部を細部のファイルに書く | report, cli | 細部のファイルの形 | 計測 |
| 7.4 | 出力先 | cli | `--out` | 計測 |
| 7.5 | 順と相対パス | report, io | 並び順の表 | — |
| 7.6 | 書けないときは失敗 | io, error | `SurveyError::Write` | 計測 |
| 8.1 | 要約の数の差 | diff, summary, cli | `--baseline` | 計測 |
| 8.2 | 変わった値の一覧 | diff | `Diff.changed` | — |
| 8.3 | 片方だけに在る物・移った物 | diff | `Diff.added`, `Diff.removed`, `Diff.moved` | — |
| 8.4 | 指定が無ければ差なし | cli, report | `Report.diff` は無し | 計測 |
| 8.5 | 前のファイルの誤り | cli, error | `SurveyError::Baseline` | 計測 |
| 8.6 | 差で合否を変えない | cli | 終了コード | — |
| 9.1 | 測り直して比べ、書かない | gate, cli | `gate` | 門 |
| 9.2 | 上限以下なら成功 | gate, cli | 終了コード 0 | 門 |
| 9.3 | 超えた行を全部出す | gate, summary | `Verdict::Over` | 門 |
| 9.4 | 下げられる知らせ | gate, summary | `Verdict::Lower` | 門 |
| 9.5 | 門の対象の数 | limits, gate | 数の名前の表 | 門 |
| 9.6 | 名前が無い行 | gate, summary | `in_source` | 門 |
| 9.7 | 知らないクレートと数 | limits, gate, error | `SurveyError::Limits` | 門 |
| 9.8 | 表を読めない | limits, error | `SurveyError::Limits` | 門 |
| 9.9 | 理由 | limits | `reason` | — |
| 9.10 | 自動で書き換えない | limits | 書く口を持たない | — |
| 9.11 | 行なしの表 | limits.toml | 初めの中身 | — |
| 9.12 | 終了コード | cli, main | 終了コードの表 | 計測・門 |
| 10.1 | 決まりのテスト | lib_test_support ほか | Testing Strategy | — |
| 10.2 | 実際の数を期待値にしない | Testing Strategy | — | — |
| 10.3 | 実行時から依存されず、公開しない | Cargo.toml | `publish = false` | — |
| 10.4 | 使い方の文書 | doc page | `doc/crate-survey.md` | — |
| 10.5 | 案内と structure.md | Modified Files | — | — |
| 10.6 | 全体テストを壊さない | 通る見張りの表 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| workspace | 入力 | クレート・依存・ターゲットを読む | 1.1, 1.3, 2.3, 2.5 | cargo (P0) | Service |
| source | 入力 | 字句・条件・宣言・ファイル | 1.6, 1.7, 3.5 | io (P0) | Service |
| modules | 解決 | モジュールの木とファイルの区分 | 3.9, 6.1 | source, workspace (P0) | Service |
| resolve | 解決 | 道から項目と持ち主を決める | 3.3〜3.8 | modules (P0) | Service |
| count | 数える | 5 種類の数 | 2〜6 | resolve (P0) | Service |
| report | 出力 | 細部のファイルの形 | 1.5, 7.3, 7.5 | serde (P0) | State |
| diff | 出力 | 前の値との差 | 8.1〜8.3 | report (P0) | Service |
| limits・gate | 門 | 表の読み取りと判定 | 9 | report, toml (P0) | Service |
| summary・ascii | 出力 | 端末の文 | 7.1, 7.2 | report, diff, gate (P0) | Service |
| cli・main | 入口 | 引数・順序・終了コード | 7.4, 8.4, 9.12 | 全部 (P0) | Batch |

### 入力

#### workspace
現在のフォルダで `cargo metadata --no-deps --offline --format-version 1` を起こす。実行ファイルは環境変数 `CARGO` があればそれ、無ければ `cargo`。

```rust
pub struct Workspace { pub root: PathBuf, pub packages: Vec<Package> }
pub struct Package {
    pub name: String, pub dir: PathBuf, pub lib_name: Option<String>,
    pub targets: Vec<Target>, pub deps: Vec<InternalDep>,
    pub feature_links: Vec<FeatureLink>,
}
pub struct Target { pub kind: TargetKind, pub name: String, pub root_file: PathBuf }
pub enum TargetKind { Lib, Bin, Example, Test, Bench, BuildScript }
pub struct InternalDep { pub to: String, pub code_name: String, pub kind: DepKind, pub features: Vec<String> }
pub enum DepKind { Normal, Dev, Build, Optional }
pub fn load(current_dir: &Path) -> Result<Workspace, SurveyError>;
```
- `packages` は名前の順に並べる。
- `TargetKind` は `cargo metadata` の `kind` から写す。`lib`・`rlib`・`cdylib`・`dylib`・`staticlib`・`proc-macro` のどれかを含めば `Lib`、`custom-build` は `BuildScript` とする。`cdylib` だけのクレート（`areka-shiori-testdll`・`areka-shiori-testdll-loadu`）もライブラリの名前とモジュールの木を持つ。知らない `kind` は `Metadata` の失敗にする。
- 内部依存は、`path` を持ち、名前がワークスペースのクレートと同じもの。`path` の無い同名の依存は外の依存とする。
- `optional` が真なら、種類は `Optional` とする。同じ相手へ種類の違う行があれば、種類ごとに 1 つずつ持つ。ターゲットの条件は見ない。
- `code_name` はソースの中での名前で、`rename` があればそれ、無ければ相手の `lib_name`。`lib_name` は `targets` の名前から取り、パッケージの名前から作らない（`shiori`・`shiori_loadu`・`shiori_v4` のため）。どちらも `-` を `_` に直す。
- 入れ子の別のワークスペースは `packages` に出ないので、数えない。

#### source::files
クレートのフォルダを歩いて `.rs` を読む。`Cargo.toml` を持つ下のフォルダ、`Cargo.toml` の隣の `target`、シンボリックリンクには入らない。結果は、ワークスペースの根からの相対パス（`/` 区切り）の順に並べる。UTF-8 の BOM は落とす。読めない・UTF-8 でないファイルは、全部集めてから失敗にする（1.6）。

#### source::lex
```rust
pub enum TokenKind { Ident, Literal, Lifetime, Punct }
pub struct Token<'a> { pub kind: TokenKind, pub text: &'a str, pub line: u32, pub mate: u32 }
pub fn lex(text: &str) -> Result<Vec<Token<'_>>, LexFault>;
```
- コメント（入れ子を含む）は捨てる。文字列・バイト列・C 文字列・生の文字列・文字・数は `Literal` 1 つにする。`r#name` は `name` にする。
- `mate` は、かっこの相手の番号。かっこの対が合わないファイルは `LexFault` にし、計測の失敗とする。
- `::`・`->`・`=>` は 1 つの字句にする。`->` と `=>` の `>` を、山かっこの閉じと取り違えないためである。

#### source::cond
```rust
pub enum Truth { True, False, Unknown }
pub fn eval(predicate: &[Token<'_>]) -> Truth;
```
`test` と `feature = "test-support"` は `False`、ほかの名前は `Unknown`。`not`・`any`・`all` は 3 値の決まりで計算する。結果が `False` の部分をテストとする。

| 条件 | 結果 | 区分 |
|---|---|---|
| `test`、`all(test, windows)`、`all(test, not(feature = "test-support"))` | False | テスト |
| `any(test, feature = "test-support")` | False | テスト |
| `not(test)`、`not(feature = "test-support")` | True | 本番 |
| `windows`、`any(doc, test)`、`any(test, windows)` | Unknown | 本番 |

`#[cfg]` は項目・文・フィールドに、`#![cfg]` はファイルかモジュールの全体に効く。同じ所に何個かあれば、1 つでも `False` ならテスト。`cfg_attr` は、条件が `False` でなければ中の `derive` を読む。`cfg_attr` の中の `path` は扱わず、計測の失敗にする（今は 0 件）。

#### source::items
字句の並びを 1 回なめて、モジュールの中身を取り出す。

```rust
pub struct ModBody { pub decls: Vec<Decl>, pub uses: Vec<UseItem>, pub mods: Vec<ModDecl>,
    pub externs: Vec<ExternCrate>, pub structs: Vec<StructDecl>, pub aliases: Vec<TypeAlias>,
    pub resource_impls: Vec<Vec<String>>, pub macro_names: BTreeSet<String>, pub heads: Vec<NameHead> }
pub struct UseItem { pub vis: Vis, pub absolute: bool, pub segments: Vec<String>, pub glob: bool,
    pub alias: Option<String>, pub line: u32, pub test: bool, pub in_block: bool }
pub struct StructDecl { pub name: String, pub line: u32, pub test: bool, pub resource: bool, pub fields: Vec<FieldDecl> }
pub struct FieldDecl { pub name: String, pub ty: Range<usize>, pub test: bool }
pub struct NameHead { pub name: String, pub test: bool }
pub enum Vis { Private, Restricted, Public }
```
- `use` は波かっこを開いて項目ごとに 1 つにする。`a::{self}` は `a` を指す。関数などのブロックの中の `use` も拾い、`in_block` を立てる。ブロックの中の `use` は、モジュールの名前としては使わない。
- `resource` は、`derive` に並ぶ道の最後の名前が `Resource` のとき真。`impl … Resource for <道>` は `resource_impls` に道を残し、count::hooks が `resolve` で構造体へ結び付ける。
- `macro_names` は、項目の位置のマクロの呼び出しと `macro_rules!` の中身に出る名前の集まり。マクロで作る型の定義の場所に使う。`#[macro_export]` の付いた `macro_rules!` は、クレートの根の `Public` の宣言にする。
- `heads` は、内部依存の `code_name` と同じ字句のうち、道の先頭になる物（次が `::` で、前が `::` でも `.` でもない物、`use` の先頭、`extern crate` の名前）。マクロの引数の中も拾う（2.4）。
- `const X: u32 = 1 << 20;` のように山かっこと同じ字を演算に使う所があるので、`;` は山かっこの深さによらず文の終わりとする。

### 解決

#### modules
```rust
pub struct ModuleTree { pub modules: Vec<Module>, pub files: Vec<FileClass>, pub unlinked: Vec<String> }
pub enum Class { Prod, Test }
pub fn build(ws: &Workspace, sources: &Sources) -> Result<ModuleTree, SurveyError>;
impl ModuleTree { pub fn name_index(&self) -> NameIndex; }
```
ターゲットごとに根のファイルから木を作る。

1. `mod x { … }` は、同じファイルの中の子にする。
2. `mod x;` は `#[path]` があれば、そのファイルのフォルダ（中身を持つ `mod` の中ならモジュールの道の分だけ下）からの相対で探す。無ければ `x.rs`、`x/mod.rs` の順に探す。`#[path]` で読んだファイルの子は、そのファイルのフォルダから探す。
3. ファイルが見つからない `mod` は、計測の失敗にする（今は 0 件）。黙って飛ばすと、数が減ったのか読めないのか分からないためである。
4. 同じ名前の `mod` が同じファイルを指して 2 つあるとき（feature で公開の範囲だけを変える形）は 1 つにまとめ、公開の範囲は広い方、区分はどちらかが本番なら本番とする。違うファイルを指すときは両方を持ち、本番、書いた順で引く。

ファイルの区分は、上から当てて決める。
1. クレートの直下の `tests/`・`examples/`・`benches/` の下はテスト。
2. ライブラリ・bin・ビルドスクリプトのどれかの木で、条件が `False` にならずに届くなら本番。`tests/`・`examples/`・`benches/` の木から届く分は、本番の道に数えない。
3. それ以外の道だけで届くならテスト。
4. どの木にも入らないファイルは本番とし、`unlinked_files` に場所を出す。中の `use` と口は数えない。

項目の区分は、ファイルがテストならテスト、そうでなければ、そのファイルの中の条件で決める。2 つの木に入るファイル（`#[path]` で共有する物）は 1 回だけ数え、本番の木、クレートの名前、モジュールの道の順で最初の場所で解決する。

#### resolve
```rust
pub struct ItemId { pub owner: String, pub module: Vec<String>, pub name: String }
pub enum Target { Item { id: ItemId, definition: Definition }, Associated(ItemId), Undecided(UndecidedReason) }
pub enum Definition { Declared, Module, Crate, MacroMade, NotFound, External }
pub fn resolve_use(&self, module: ModuleId, item: &UseItem) -> Resolved;
pub struct Resolved { pub start: Start, pub route: Vec<String>, pub target: Target }
pub enum Start { OwnPackage, OtherPackage(String), OutsideWorkspace }
```

**先頭の名前**は、次の順で決める。
1. `crate`・`self`・`super` は自分のクレートの中。
2. `::x` は、下の 4 から始める。
3. 今のモジュールの、道の先頭になれる物（子のモジュール・型・`use` したモジュールか型かクレート。`*` で入った物を含む）。同じ名前の関数・定数は飛ばす。`*` の先が外のクレートで中身を読めないだけなら、見つからなかったものとして 4 へ進む（例: `use bevy_ecs::prelude::*;` と `use areka_talk::TalkId;` が並ぶファイル）。`shiori` や `dola` のような、クレートと同じ名前のモジュールはここで決まる。
4. 自分のパッケージの依存の `code_name`、または自分のライブラリの名前（bin・`tests/` から引くとき）。`extern crate self as x` の `x` は自分のクレート。依存していないクレートの名前は、ここで当たらない。
5. どれでもなければワークスペースの外。

先頭が、同じモジュールの `use` で名付けた名前（例: `use areka_sakura::contract;` の後の `use contract::TalkId;`）なら、その `use` の道に置き換えてから数える。

**名前を 1 段引く**ときは、モジュール M の中を次の順で探す。別のパッケージから引くときは、どの段でも `pub` の物だけを見る。Rust では、モジュールと関数が同じ名前を持てる（例: areka-emo-compose の `pub mod pattern_word;` と `pub use pattern_word::{…, pattern_word};`）。そこで、道の途中の名前と最後の名前で探し方を分ける。
- 道の途中の名前は、モジュールか型だけに当てる。
- 道の最後の名前は、モジュールでない物を 1・3・4 の順に先に探し、無いときだけモジュールに当てる。

1. 宣言。
2. 子のモジュール。
3. 名前を付けた `use`。その先をたどる。
4. `*` の `use`。先のモジュールで同じ順に探す。
5. M の `macro_names` に在れば、M で定義された物（`MacroMade`）。
6. 見つからないとき、M から `*` がワークスペースの別のクレートか外のクレートへ出ていれば `Undecided`。出ていなければ `NotFound` とし、M のクレートを持ち主にする。

3 と 4 は、通った（モジュール、名前）の組を覚え、同じ組に戻ったらその枝をやめる。項目に着いた後に道が残る物（列挙型の中身など）は `Associated` とし、再公開の項目としては数えない。

**持ち主**は、最後に着いたモジュールか項目の属するクレート。`pub use shiori4_host::protocol` のように外へ出たら、外のクレートの名前を持ち主とし、`External` を付ける。項目のモジュールの道と名前は、外へ出た `pub use` に書いてある並びから取る。

### 数える

#### count::deps
- 段と重複は、`Normal` だけのグラフで計算する。輪があれば計測の失敗にする（計算が終わらなくなるため）。
- 使っているファイルの数は、`heads` の先頭を `resolve` で確かめ、相手のクレートを指すファイルだけを区分ごとに数える。
- feature は、自分の feature の値のうち `dep:x`・`x`（任意の依存）・`x/f`・`x?/f` で `x` が内部依存の物を出す。依存の行の `features` は `DependencyRow` に出す。

#### count::entries
1. **再公開**: `Vis::Public` で、`Start::OtherPackage` の `use`。公開でないモジュールの中でも数える。`*` は 1 件。
2. **再公開されている項目**: (a) 1 で名指した項目、(b) 1 の `*` が出す項目（先のモジュールの `pub` の名前を全部開く）、(c) 別のパッケージの `use` が持ち主でないクレートの道から引いた、持ち主がワークスペースにある項目（再公開したモジュールの中の物）の和。外のクレートの `pub use`（例: `wintf::ecs` から引ける `bevy_ecs` の型）は、再公開の定義に入らないので (c) に入れない。
3. **道**: 2 の項目を引く、`Start::OtherPackage` の `use`。道は「先頭のクレート::…」の文字列で、項目の名前と `as` は含めない。道ごとに、違うファイルの数を区分ごとに数える。
4. **決められない**: `Start::OtherPackage` で、`*` の `use`（1 で数えた `pub use …::*` も含む）と、`Undecided` の `use`。1 件ずつ理由（`glob`・`unresolved`）を付ける。

#### count::hooks
`Class::Prod` の構造体のうち、`resource` が真の物と `resource_impls` が指す物について、テストでないフィールドを `is_hook` で調べる。口が 1 つ以上なら束とする。口の名前は、フィールドの名前か、名前が無ければ `0` からの番号。

型の判定は、左から次のどれに当たるかで決める。

| 型の形 | 判定 |
|---|---|
| `fn(…)`（`for<'a>`・`unsafe`・`extern "C"` が前に付く物を含む） | 口 |
| `dyn Fn`・`dyn FnMut`・`dyn FnOnce`（`+ Send` などの付く物を含む） | 口 |
| `&T`・`[T]`・`[T; N]`・`(A, B)` | 中のどれかが口なら口 |
| 道が型の別名を指す | 別名の中身を、別名を書いたモジュールで判定する。型の引数は渡された型で置き換える |
| 道が、別名でないワークスペースの項目を指す | 口でない |
| 道の最後の名前が包みの一覧に在る | 型の引数のどれかが口なら口 |
| そのほか | 口でない |

包みの一覧: `Option`・`Vec`・`VecDeque`・`Box`・`Rc`・`Arc`・`Weak`・`Pin`・`Cell`・`RefCell`・`OnceCell`・`Mutex`・`RwLock`・`OnceLock`・`LazyLock`・`HashMap`・`BTreeMap`・`HashSet`・`BTreeSet`・`ManuallyDrop`・`SyncCell`。

- `mpsc::Receiver`・`mpsc::Sender` などの列の端は一覧に無いので、中を見ない（4.6）。
- 別のクレートの別名も `resolve` で引ける。別名どうしの輪は、通った別名を覚えて止める。
- `Resource` の中の別の構造体が持つ関数（`ExitGates` の `GateEntry`）、型の引数で受けるクロージャ、マクロで作る構造体は数えない。使い方の文書に書く。

#### count::test_trees
`src/` の下のどの深さでも、名前が `<名>_tests` のフォルダを調べる。`_` を `-` に直した `<名>` と同じ名前のクレートを先に、無ければ `areka-<名>` を探す。それが置いてあるクレートと違えば木とする。木の中に別の木があれば、内側のファイルは内側だけで数え、2 重に足さない。行数は `str::lines` の数で、改行コードの違いに左右されない。ファイルごとに、`use` の先頭が指すワークスペースのクレートの一覧（`crate::` は含まない）を出す。

#### count::src_root
`src/` の直下の `.rs` を、modules の区分で数える。`src/` が無いクレートは 0。接頭辞は、`.rs` を除いた名前を `_` で区切った先頭からの並びを全部作り（名前の全体を含む）、2 ファイル以上が共有する物を出す。

### 出力

#### report（細部のファイル、版 1）
JSON・UTF-8・LF・2 字の字下げ・最後に改行 1 つ。時刻・絶対パス・道具の版は書かない。

| 欄 | 中身 | 並び順 |
|---|---|---|
| `format_version` | `1` | — |
| `totals` | 要約の 15 個の数 | 決まった順 |
| `crates[]` | `name`・`dep_level`・`internal_deps[]`・`redundant_deps[]`・`other_deps{dev[],build[],optional[]}`・`feature_links[]{feature,to,to_feature,activates}`・`reexports{prod,test}`・`hooks`・`src_root{total,prod,test}`・`prefix_groups[]{prefix,files}` | `name`、中は名前 |
| `dependencies[]` | `from`・`to`・`kinds[]`・`redundant`・`files_prod`・`files_test`・`features[]{kind,name}` | `from`,`to` |
| `reexports[]` | `crate`・`module`・`name`・`exported_as`・`route`・`glob`・`owner`・`item`・`definition`・`class`・`file`・`line` | `file`,`line`,`name` |
| `items[]` | `item`・`owner`・`name`・`routes_owner{prod,test}`・`routes_non_owner{prod,test}`・`routes[]{route,from_owner,files_prod,files_test}` | `item`、中は `route` |
| `undecided[]` | `crate`・`file`・`line`・`use`・`reason`・`class` | `file`,`line`,`use` |
| `hook_bundles[]` | `crate`・`module`・`name`・`file`・`line`・`hooks[]` | `crate`,`module`,`name`。`hooks` は書いた順 |
| `test_trees[]` | `crate`・`folder`・`owner`・`files`・`lines`・`uses[]{file,crates[]}` | `crate`,`folder` |
| `unlinked_files[]` | どの木にも入らないファイル | パス |
| `diff` | 前の値を指定したときだけ | 下 |

- `item` は `持ち主::モジュールの道::名前`（例: `areka-talk::TalkId`）。持ち主はパッケージの名前で書く。
- `routes_owner.prod` は、本番のファイルが 1 つ以上使う道の数。同じ道が本番とテストの両方で使われれば、両方に数える。
- 並べ替えはバイトの順。同じ鍵が残るときは、残りの欄も順に比べる。

#### diff
`Report` を「区分 + 鍵 → 名前の付いた数」の対応表へ写し、前と今の 2 つを比べる。写し方は区分ごとの表 1 つで持ち、比べる部分は 1 つにする。

| 区分 | 鍵（行番号とファイル名を含まない） | 数 |
|---|---|---|
| `crate` | `name` | 段・依存・重複・再公開（本番・テスト）・口・`src/` の直下（合計・本番・テスト） |
| `dependency` | `from`,`to`,`kind` | 重複（0／1）・使っているファイル（本番・テスト） |
| `reexport` | `crate`,`module`,`exported_as`（`*` は `route::*`）,`class` | 件数 |
| `item` | `item` | 道の数 4 つ |
| `route` | `item`,`route` | ファイル（本番・テスト） |
| `hook_bundle` | `crate`,`module`,`name` | 口の数 |
| `test_tree` | `crate`,`folder` | ファイル・行 |

```json
"diff": {
  "totals": [{ "name": "hooks", "before": 34, "after": 33, "change": -1 }],
  "changed": [{ "section": "crate", "key": ["areka"], "field": "redundant_deps", "before": 16, "after": 12 }],
  "added":   [{ "section": "dependency", "key": ["areka", "areka-talk", "normal"] }],
  "removed": [],
  "moved":   [{ "section": "hook_bundle", "key": ["areka-session", "ScopeRectReadSeam"],
                "from": "ghost_session_scope_rect", "to": "scope::rect" }]
}
```
- `totals` は変わらなかった数も全部出す。`changed` は変わった物だけ。`added`・`removed`・`moved` は区分、鍵の順。
- **移った物**: 比べた後で片方だけに残った物を、モジュールの道を外した鍵（`reexport` は `crate`,`exported_as`,`class`、`item` は持ち主と名前、`hook_bundle` は `crate`,`name`）で組む。残った物の中で前と今が 1 つずつのときだけ組にし、`added`・`removed` から外して `moved` に出す。組の中で数が変わっていれば `changed` にも出す（鍵は今の物）。`route` は、組になった `item` の下で道どうしを比べる。前か今に同じ鍵の物が 2 つ以上残れば組にせず、`added` と `removed` のままにする。クレートをまたぐ移動は組にしない。
- 前のファイルは、まず `format_version` だけを読む。1 でなければ理由を出して失敗にし、残りは読まない（8.5）。前のファイルの `diff` は使わない。

#### summary・ascii
要約は 19 行で、差があっても行数は同じ（7.1）。`before` と `diff` の列は、前の値を指定したときだけ出す。下の数は形の例である。

```
crate-survey: format 1
metric                      now   before     diff
crates                       45       45        0
dep_levels                    9        9        0
internal_deps               121      124       -3
redundant_deps               70       73       -3
reexports_prod               40       55      -15
reexports_test                7        7        0
reexported_items             50       65      -15
non_owner_route_items        30       49      -19
undecided_uses               29       29        0
hook_bundles                  8        8        0
hooks                        34       34        0
test_trees                    4        4        0
test_tree_lines           41480    41480        0
src_root_files_prod         900      900        0
src_root_files_test        1200     1200        0
diff entries: 12 changed, 3 added, 5 removed, 2 moved
detail: target/crate-survey/survey.json
```
- `reexported_items` は `items[]` の数、`non_owner_route_items` は、本番かテストのどちらかに、持ち主でないクレートから始まる道が 1 つ以上ある項目の数、`undecided_uses` は `undecided[]` の数（本番とテストの和）。
- 前の値が無いとき、`diff entries` の行は `diff entries: no baseline` にする。
- 端末へ出す文は全部 `to_ascii` を通す。ASCII でない字は `\u{…}` にする。OS の失敗は文を使わず、`ErrorKind` の名前と番号だけを出す（OS の文は日本語になりうる）。`cargo` の標準エラーは、先頭の 5 行を同じ関数に通して出す。
- `detail` のパスは、ワークスペースの中なら根からの相対、外なら渡されたとおりに出す。

### 門

#### limits.toml（版 1）
```toml
version = 1

[[limit]]
metric = "non_owner_routes"
crate = "areka-talk"
item = "TalkId"
class = "all"
max = 0
reason = "crate-tangle-owners で持ち主から引く形に揃えた"
```
着地の時点では `version = 1` と、行の足し方を指すコメントだけを置く（9.11）。

| `metric` | 鍵 | 今の値 |
|---|---|---|
| `internal_deps`・`redundant_deps` | `crate`（省くと全体） | 通常の内部依存・重複の数 |
| `dep_level` | `crate` | 依存の段 |
| `dep_edge` | `crate`・`to`・`kind`（`normal`・`dev`・`build`・`optional`） | 在れば 1、無ければ 0 |
| `reexports` | `crate`（省くと全体）・`class` | 再公開の項目の数 |
| `non_owner_routes` | `crate`（持ち主）・`item`・`class` | 持ち主でないクレートから始まる道の数 |
| `hooks` | `crate`（省くと全体）・`bundle` | 口の数 |
| `test_tree_lines` | `crate`・`tree`（両方省くと全体） | 行数 |
| `src_root_files` | `crate` | `src/` の直下の `.rs` の数 |

- `class` は `prod`・`test`・`all` で、`reexports` と `non_owner_routes` では必ず書く。`all` は、`reexports` では本番とテストの和、`non_owner_routes` では違う道の数。
- `item` と `bundle` は名前だけを書く。同じクレートに同名の物が何個かあれば足す。モジュールの間で動かしても行が外れないためである。`tree` はクレートのフォルダからの相対パス（例: `src/runtime_tests`）で、`crate` は置いてあるクレート。
- 表の誤りにする物: 読めない・TOML でない・`version` が 1 でない・知らない欄・知らない `metric`・要る鍵が無い・その数に使えない鍵がある・`reason` が空・同じ数と鍵の行が 2 つ・ワークスペースに無いクレート。誤りは行の番号（1 から）と `metric` を付けて全部出す。
- 持ち主がワークスペースの外の項目（`shiori4_host` など）は、`crate` に書けないので門の対象にならない。`reexports` の行で見張れる。

```rust
pub enum Verdict { Over, Lower, Met }
pub struct RowResult<'a> { pub row: &'a LimitRow, pub now: u64, pub verdict: Verdict, pub in_source: bool }
pub fn judge<'a>(report: &Report, names: &NameIndex, table: &'a LimitTable) -> Result<Vec<RowResult<'a>>, SurveyError>;
```
- `NameIndex` は、クレートごとの宣言とマクロの中の名前の集まりで、`modules` が作る。`lib.rs` の `measure` は `Report` と `NameIndex` の組を返す。
- `in_source` は、`item` と `bundle` ではその名前が `crate` に在るか、`tree` ではその木が `Report.test_trees` に在るかで決める。`dep_edge` は、依存が無いのが守れている状態なので、いつも在るものとする（クレートの名前の誤りは表の誤りになる）。再公開をやめただけの項目や、口が 0 になった構造体は、値は 0 でも `ABSENT` にしない。

出力（標準出力）:
```
OVER   hooks crate=areka-runtime bundle=SessionHooks max=12 now=13
LOWER  redundant_deps crate=areka max=16 now=12
ABSENT non_owner_routes crate=areka-talk item=TalkID class=all max=0 now=0
gate: 5 limits, 1 over, 1 can be lowered, 1 not in source
```
- `OVER` を先に、次に `LOWER`、`ABSENT` の順に、中は表の順で出す。1 つの行が `LOWER` と `ABSENT` の両方に当たれば両方出す。
- 全体とクレートごとの数の行と `dep_edge` の行は、`ABSENT` にならない。
- `reason` は日本語になりうるので端末に出さず、行を示すだけにする。

### 入口

#### cli・main
| 呼び方 | すること |
|---|---|
| `crate-survey measure [--out <path>] [--baseline <path>]` | 測って細部のファイルと要約を出す |
| `crate-survey gate [--limits <path>]` | 測り直して表と比べる |
| `crate-survey --help` | 使い方を標準出力に出す |

- `--out` を省くと `<ワークスペースの根>/target/crate-survey/survey.json`。`--limits` を省くと `<ワークスペースの根>/crates/crate-survey/limits.toml`。渡したパスは今のフォルダからの相対で読む。`CARGO_TARGET_DIR` は見ない。
- 同じ引数の 2 回目・値の無い引数・知らない引数・副手続きなしは、使い方の誤り。
- `io::write_replacing` は、親のフォルダを作り、隣の一時ファイルに書いてから名前を変える。失敗したら一時ファイルを消す。

| 終了コード | 意味 |
|---|---|
| 0 | 成功（`--help` を含む） |
| 1 | 門の失敗（上限を超えた行がある） |
| 2 | 使い方の誤り |
| 3 | 計測か表の誤り（前の値を読めない・細部のファイルを書けない、を含む） |

```rust
pub enum Exit { Success, GateFailed, Usage, Failed }
pub fn run(args: &[OsString], current_dir: &Path, out: &mut dyn Write, err: &mut dyn Write) -> Exit;
```
標準出力に書けないとき（パイプが閉じたとき）は、パニックさせず 3 にする。

## Error Handling
```rust
pub enum SurveyError {
    Metadata { detail: String },
    Sources(Vec<SourceFault>),
    DependencyCycle { crates: Vec<String> },
    Baseline { path: String, reason: String },
    Limits { path: String, faults: Vec<String> },
    Write { path: String, reason: String },
    Stdout { reason: String },
}
pub struct SourceFault { pub path: String, pub line: Option<u32>, pub reason: SourceReason }
pub enum SourceReason { Unreadable(String), NotUtf8, Unbalanced, UnclosedLiteral, ModuleNotFound(String), PathInCfgAttr }
```
- 文は英語の ASCII で、標準エラーに `crate-survey: error: …` の形で出す。`Sources` は 1 件 1 行で全部出す。
- 失敗したときは標準出力に数を出さず、細部のファイルも書かない。前の細部のファイルが在れば、そのまま残る。
- 使い方の誤りは `SurveyError` にせず、`Exit::Usage` と使い方の文で返す。

## Testing Strategy

見本は `lib_test_support.rs` の `Fixture`（標準ライブラリと `temp-path-kit` だけを使い、`crate::` を引かない。`tests/cli_run.rs` は `#[path = "../src/lib_test_support.rs"]` で取り込む）が、`("パス", "中身")` の列から `TempPath` の下に書く。見本の根の `Cargo.toml` は `[workspace]` を持つので、areka のワークスペースとは別に扱われる。期待値は手で書いた数だけを使い、今のワークスペースの数は使わない（10.2）。

### 単体テスト（ファイルを使わない）
- `lex`: 入れ子のコメント、生の文字列、`'a` と `'a'`、`r#type`、対の合わないかっこ（1.7・1.6）。
- `cond`: 上の条件の表の全部の行と、`not` の入れ子（3.9）。
- `items`: 波かっこの入れ子・`self`・`as`・`*`（3.5・3.6）、ブロックの中の `use`、`1 << 20` の後の宣言を落とさないこと、名前の無いフィールド（4.3）。
- `limits`: 表の誤りの 1 種類ずつ、行なしの表（9.7〜9.9・9.11）。
- `diff`: 増えた・無くなった・変わった、行番号だけが違うときに差が 0、置き場だけを変えた再公開・項目・口の束が `moved` に 1 件ずつ出ること、移って数も変わった物、同名が複数残って 1 対 1 に組めない物が `added` と `removed` に出ること、クレートをまたぐ移動が `moved` にならないこと（8.1〜8.3）。
- `summary`: 差の有無と、9 桁の数で 20 行以内、ASCII だけ（7.1・7.2）。

### 見本のワークスペースのテスト
- 依存: 段・重複、開発用・任意・ビルド用・ターゲットの条件付き、ライブラリの名前がパッケージと違うクレート、`cdylib` だけのクレート、feature の連鎖（2.1〜2.5）。
- 入口: 2 段の再公開の持ち主、`pub use 自分のモジュール::*` と `pub use 別のクレート::*` の中継、クレートと同名のモジュール、関数と同名のモジュールを通した再公開（公開と非公開の `mod` の両方）、外のクレートの `*` とワークスペースのクレートの `use` が並ぶファイル、同名で持ち主の違う項目、マクロで作る型、`#[macro_export]`、`*` と決められない `use`、同じパッケージの `tests/` を数えないこと（3.1〜3.10）。
- 区分: `#[path]`、feature で 2 つある `mod`、本番とテストの両方から届くファイル、ファイルの中の `#[cfg(test)] mod`（3.9・6.1）。
- 口: 判定の表の全部の行、別のクレートの別名、同名の無関係の別名、列の端、`Resource` でない構造体、テストの構造体（4.1〜4.7）。
- 置き場と直下: `_tests` の木・入れ子の木・合わないフォルダ、接頭辞の集まり（5.1〜5.5・6.1・6.2）。
- 入れ子の別のワークスペースを数えないこと（1.1）。
- 失敗: 依存の輪、ファイルの無い `mod`、`cfg_attr` の中の `path`（1.6）。
- 出力: 2 回測って同じバイト、CRLF のソースで同じ結果、前の値と出力先が同じ場所（1.5・8.1）、壊れた前のファイルと版の違い（8.5）、読めないソースで細部のファイルを書かないこと（1.6）。
- 書き込みの範囲: 測る前と後で、見本のファイルの一覧と中身が細部のファイルのほかは同じ。門では何も増えない（1.4・9.1）。
- 門: 数の名前ごとに、上限と同じ・超え・下回り。`item`・`bundle`・`tree` を持つ行では、名前が無い場合も（9.1〜9.6）。再公開をやめただけの項目と、守れている `dep_edge` の行が `ABSENT` にならないこと。

### 実行ファイルのテスト（`tests/cli_run.rs`）
- 4 つの終了コードを 1 つずつ（9.12）。
- リポジトリの `limits.toml` を読めること。行の数や中身は確かめない（整理の spec が行を足すため）。

### 通る見張り（10.6）
| 見張り | この設計での満たし方 |
|---|---|
| `tools/crates-io.ps1` | `publish = false # 理由` を `[package]` の途中に置く |
| `file_length_guard_test` | どのファイルも 1,000 行以下 |
| `temp_path_guard_test` | テストの置き場は `TempPath` だけ |
| `with_default_guard_test` ほかの字面の見張り | ログの部品を使わない。見本の文字列に、見張りの語を書かない |
| `doc_tree_guard_test` | `doc/crate-survey.md` と `doc/README.md` の行を同じ変更で足す |
| `cargo fmt --check`・`cargo deny`・`cargo about`・`cargo metadata --locked` | 整形、許可済みの依存だけ、`Cargo.lock` と `THIRD-PARTY-NOTICES.md` の更新 |

## Performance & Scalability
- 目標は、ビルド済みの道具で 1 分以内（1.2）。スレッドは使わない。
- クラウドの dev で 1.8〜2.6 秒なので、机で 10 倍かかっても収まる見込み。

### 確かめていないこと
| こと | 仮の答え | 外れたら直す所 |
|---|---|---|
| 開発者の Windows の机での時間（dev と release） | 1 分以内 | `source::files` の読み込みと `source::lex` を、ファイルの単位で `std::thread::scope` に分ける。数え方は変わらない |
| `cargo deny` と `cargo about` | 新しいパッケージが無いので通る | 依存の版の指定。許可の一覧は広げない |
| Windows の全体テスト | 通る | 上の見張りの表の当たった行 |
| `#[macro_export]` の決まり | 5 件の `crate_source` が決まる | `source::items` の宣言の置き場 |
| 型の引数を持つ別名の置き換え | 今の実物に当たる口は無い | `count::hooks` の置き換え。見本のテストで固定する |

## 文書（`doc/crate-survey.md`）
載せる物: 計測・差・門の回し方と終了コード、15 個の数の定義、数えない物（直接書いた道、口の向き、`Resource` の中の別の構造体の関数、`Component` の構造体の関数〔例: wintf の `OnCloseRequest`〕、`Resource` を付けずに `insert_non_send` で入れる構造体の関数、独自のトレイトの箱〔`Box<dyn 自前のトレイト>`〕、マクロで作る構造体、マクロが作る `use`、`include!`、`pub extern crate`）、`limits.toml` の行の足し方と数の名前の表、整理の spec の手順。口の数だけが減っても、数えない形へ移しただけかもしれないので、口を減らした spec は移した先も報告に書くこと。`*` の `use` は `non_owner_routes` に出ないので、その行は `reexports` の行と組にすること。

整理の spec の手順:
1. 着地の前の main で `measure --out target/crate-survey/before.json` を回す。
2. 着地の後で `measure --baseline target/crate-survey/before.json` を回し、要約を報告に貼る。
3. ほどいた所の行を `limits.toml` に足すか、上限を下げ、`gate` が 0 で終わることを確かめる。

## 実装の順の案
1. クレートの骨組み（`Cargo.toml`・`error`・`ascii`・`io`・`Fixture`）。
2. `source::{lex, cond, items, files}`。
3. `workspace` と `modules`。ここで開発者の机で読み取りの時間を測る（1.2 の早い確かめ）。
4. `resolve`。
5. `report` の型と、`count` の 5 つ。`deps`・`entries`・`hooks`・`test_trees`・`src_root` は並べて進められる。
6. `diff`・`summary`・`measure` の副手続き。
7. `limits`・`gate`・`limits.toml`・終了コードのテスト。
8. 文書・`structure.md`・`THIRD-PARTY-NOTICES.md`・机での時間の記録・全体テスト。

## Open Questions / Risks
設計の議題 4 件は 2026-12-23 に決まり、未決の点は無い（根拠は `research.md` の「設計の話し合いの決定」）。

- 危険: 数え方を後で変えると、前の値と比べられなくなる。形か定義を変えたら版を上げ、古い前の値を断る。
