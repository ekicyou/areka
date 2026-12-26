# Design Document: crate-tangle-owners

## Overview

**目的**: 型と関数を持ち主のクレートから直接引く形にそろえ、配置（areka-placement）から areka-ghost への依存を消す。読むのは areka の開発者で、`use` と `Cargo.toml` を見れば本当の依存が分かるようになる。利用者から見える動きは変わらない。

**実装の時期**: ウェーブ C51 で、この spec だけで、Windows の PC の上で行う。それまでに触るファイルは増減するので、この設計は**対象の一覧でなく、当てる決まり**を書く。数は 2026-12-23 の main `42f78cf` の参考で、最初の手順で数え直す。

**確かめた範囲**: リポジトリの外の写しで引っ越しと書き直しを通して行い、x86_64 の Windows（gnu）向けの型検査を全クレートで通した（`research.md` 6 章）。クレートを 1 つずつ組む確かめと、見張りの決まりの試作も同じ写しで済ませた。写しの dola の時刻の型は `dola::time::X` で書いた（D3 の `dola::X` も同じ 3 つの型がクレートの根に在る）。テストの実行、C2 と C4 は、まだ試していない。

### Goals

- 配置の `Cargo.toml` のどの依存の表にも areka-ghost が無い。
- areka-sakura・areka-kanade・areka-ghost が、ほかのワークスペースのクレートの物を外へ再公開しない。
- 引く側の全部が、持ち主のクレートの名前で物を引く。
- 初めの 2 つが元に戻ったら、全体テストが失敗する。
- 今あるテストは、期待する値と数を変えずに通る。

### Non-Goals

- 型と関数の名前・形・持ち主の変更。記憶の根の関数と、配置に入りうる 2 組の部品（C4）だけは置き場を変える。
- 対象の 3 クレートのほかに在る再公開の整理。
- areka-sakura の中の 2 通りの入口（`areka_sakura::X` と `areka_sakura::contract::X`）と、dola の中の複数の道を 1 つにそろえること。
- 配置の依存の段を下げること。areka-emo-present を通る道が同じ長さなので、4 のまま変わらない。

## Boundary Commitments

### This Spec Owns

- 記憶の根の関数 `areka_user_data::profile_areka_root` の置き場。
- 対象の 3 クレートの再公開の削除と、引く側の道と依存の行。
- 見張りのテスト `owner_path_guard_test.rs` と、`crate-survey` の許す値の表の 5 行。
- 「別のクレートの型は持ち主から引く」という決まりの文（`structure.md`）。
- C2 の表に挙げた、ほかの spec の文書の文の直し。

### Out of Boundary

- `crate-survey` の数え方と表の形（`crate-tangle-survey`）。
- C2 に挙げた spec の、置き場と引く道のほかの設計。
- 上の層を呼び返す口（`crate-tangle-interface`）、テストの引っ越し（`crate-tangle-tests-home`）、フォルダ分け（`crate-tangle-src-folders`）。
- この作業の前から使われていない依存の行。

### Allowed Dependencies

- 足してよいのは、持ち主（dola・areka-talk・areka-sakura・areka-shiori-client・areka-sylphya・areka-user-data）への行だけとする。ワークスペースの外のクレートは足さず、版も変えない。
- 配置から areka-ghost・areka-kanade・areka-sakura・areka-talk へは、どの種類の依存も足さない。
- areka-user-data・areka-talk・dola から、ワークスペースの本番のクレートへの依存は足さない。
- 見張りは `log-capture-kit` の `tests/workspace_scan/` の部品だけを使い、依存を足さない。

### Revalidation Triggers

- 対象の 3 クレートに、別のクレートの物を足す spec: 引く側が持ち主から引く。
- 配置に areka-ghost の型を使う部品を足す spec: 部品を areka-runtime に置き、配置は値かトレイトを引数で受ける。
- `profile_areka_root` のパスか引数を変えるとき: 5 クレートの呼び出し元と `app_profile_dir`・`migrate_source`。
- `crate-survey` の `limits.toml` の数の名前か鍵が変わるとき: この spec の 5 行。
- `workspace_scan` の `manifest_lines`・`strip_comments`・`walk_workspace_sources` を変えるとき: 見張り。

## Architecture

### 変える前と後

```mermaid
graph LR
    subgraph before[変える前]
        P1[areka-placement] --> G1[areka-ghost]
        U1[引く側] --> S1[areka-sakura と kanade と ghost の再公開]
        S1 --> O1[dola と areka-talk]
    end
    subgraph after[変えた後]
        P2[areka-placement] --> D2[areka-user-data]
        G2[areka-ghost] --> D2
        U2[引く側] --> O2[dola と areka-talk]
        U2 --> S2[areka-sakura に固有の物]
    end
```

### 決めたこと

| # | 事柄 | 決め | 選ばなかった形と理由 |
|---|---|---|---|
| D1 | 順番 | 引っ越し → 引く側をクレートごとに → 再公開の削除 → 見張りと文書 | 再公開を先に消すと、約 500 ファイルを直し終わるまで組めない。`#[deprecated]` は `pub use` では警告が出ない（小さな見本で確認済み） |
| D2 | 書き直しの方法 | 使い捨ての台本 + `cargo fmt`。台本はコミットしない | 1 度しか使わない。後の見張りは C8 が受け持つ |
| D3 | dola の道 | `time` の型は `dola::X`、合図の型は `dola::cue::X` | 今のソースの `dola::TimePoint` と `dola::time::TimePoint` は約 400 対 30。合図の型は `dola::cue` にしか無い |
| D4 | 見張りの置き場 | `log-capture-kit/tests/` に 1 ファイル | 4 クレートのテストに分けると、決まりが 4 か所に散る |
| D5 | 見張りが見る範囲 | 外へ出す `pub use` だけ。`pub(crate) use` は、最後の数え直しで見る | 要件 7.5 は「外へ」だけを止める。`pub(crate)` まで止めると、認めた例外 `ABSENT_REFERENCE` の表が要る |
| D6 | 配置に入りうる 2 組の部品 | `RootsShellLocator`・`FolderShellFacts`・`actor_swap_ratio` を areka-runtime に置く | 口の型を下の層へ降ろす形は、型の持ち主が変わる |
| D7 | `<土台>/profile/areka` の組み立て | areka-user-data の中の 3 か所と、areka-session の `boot_config.rs` の 1 か所も同じ関数を呼ぶ | 同じクレートに同じ組み立てが 4 つ残ると、要件 1.2 の「1 か所だけ」が読みにくい |

**使うもの**: Rust 2024 と今の依存だけ。新しい外部のクレートは無い。

## File Structure Plan

書き直すファイルは決まり（C5）で決まるので、ここには挙げない。形が決まっているファイルだけを書く。

### 新しいファイル

- `crates/log-capture-kit/tests/owner_path_guard_test.rs` — 再公開と配置の依存の見張り（C8。約 300 行）。

### 消すファイル

- `crates/areka-kanade/src/talk.rs` — 中身が再公開だけなので、消すと空になる。

### 変えるファイル

- `crates/areka-user-data/src/lib.rs`（約 240 行） — 関数を足し、`app_profile_dir` から呼ぶ。冒頭の説明に 1 文足す。
- `crates/areka-user-data/src/establish.rs` — `migrate_source` の 2 か所を関数の呼び出しに替える。
- `crates/areka-user-data/src/lib_tests.rs` — 関数のテスト 1 本。
- `crates/areka-user-data/Cargo.toml` — `description` の文。
- `crates/areka-ghost/src/sylphya_wiring.rs` — 関数と、使わなくなった `PathBuf` の取り込みを消す。
- `crates/areka-sakura/src/contract.rs`・`crates/areka-kanade/src/{lib,shiori/real}.rs`・`crates/areka-ghost/src/sink.rs` — 再公開を消す（C7）。
- 引く側の `.rs` と `Cargo.toml` — C5・C6 の決まりで決まる。参考の数は約 500。
- `Cargo.lock` — 自前のクレートの依存の行だけが動く。
- `crates/pilot/examples/pilot-windows-rs-next/` の `Cargo.toml`・`Cargo.lock`・`q7-vertical/Cargo.toml`・`q7-vertical/src/old_side.rs` — 先進坑（C5・C6）。
- `crates/crate-survey/limits.toml` — 5 行（C9）。
- `.kiro/steering/structure.md`・`.kiro/steering/tech.md` — C10。
- C2 の表の spec の `design.md`・`tasks.md` — 未実装の分だけ。

### 条件つき（2 本が先に着地しているときだけ・C4）

- `crates/areka-placement/src/shell_locator.rs` → `crates/areka-runtime/src/shell_locator.rs`
- `crates/areka-placement/src/{shell_facts,actor_swap_ratio}.rs` とそのテスト → `crates/areka-runtime/src/` の同じ名前

## 実装の順

```mermaid
graph TD
    A[C1 数え直しと前の値] --> B[C2 未実装の spec の文書]
    A --> C[C3 関数の引っ越し]
    C --> D[C4 部品の引っ越し 着地済みのときだけ]
    D --> E[C5 と C6 引く側をクレートごとに]
    E --> F[C7 再公開の削除]
    F --> G[C8 見張り]
    F --> H[C10 コメントと文書]
    G --> I[C9 許す値の行と C11 の報告]
    H --> I
```

どの段の終わりでも、ワークスペース全体が組める。C5 はクレートごとに区切り、areka-emo-text・areka-seriko・areka-runtime・areka-input・areka-session・areka・areka-ghost の中・areka-kanade の中・areka-sakura の中・先進坑の順を勧める。持ち主の道は初めから使えるので、この順は組めるかどうかに影響しない。

### チームの組み方

読む・直す・レビューする係を並べ、ビルドする係は 1 人にする。重いビルドを並べるとメモリが足りなくなる（`tech.md` の Testing）ためである。

- 作業場はこのワークツリー 1 つ。`Cargo.toml`・`Cargo.lock`・`tasks.md`・コミットは進行役だけが触る。係は、足りない依存の行を進行役へ伝える。
- 書き直しの台本は、進行役が全クレートに一度に当てて `cargo fmt` を掛ける。係は、台本が場所を出した手直しと差分の見直しを、自分の組のファイルだけで行う。
- `cargo` を走らせるのはビルド係だけとし、`-j 4` を付ける。エラーはファイルの組ごとに分けて返す。
- 係は `git checkout`・`git stash`・`git reset` を使わない。ほかの組の変更を消すためである。
- コミットとレビューはクレートごとに分ける。レビュー係は書いた係と別にする。
- 組は手直しの量を見て増減する。

| 段 | 並べる仕事 | 人数の目安 |
|---|---|---|
| 準備 | C1 の数え直し・前の値・C5 の台本・C2 の文書 | 4〜5 |
| 引っ越し | C3（C4 は当たる物があるときだけ） | 1 |
| 書き直し | C5・C6。組は下の表 | 約 10 |
| 確かめ | ビルド係 1 人と、クレートごとのレビュー係 | 1＋約 8 |
| 仕上げ | C7 の後に、C8・C9・C10 のコメント・C10 の steering | 4 |
| 報告 | C11 | 1〜2 |

| 書き直しの組 | 数 |
|---|---|
| areka-emo-text（約 130 ファイル） | 3 |
| areka-runtime | 2 |
| areka-seriko・areka-session・areka-kanade の中 | 1 ずつ |
| areka と areka-input | 1 |
| areka-ghost の中・areka-sakura の中・先進坑 | 1 |

## Requirements Traceability

| 要件 | 実現するもの |
|---|---|
| 1.1 | C3・C4・C6・C8（配置の依存の行）。届かないことは C11 の `cargo tree` |
| 1.2, 1.4, 1.5 | C3 |
| 1.3 | C3・C8（`pub use` の形の再公開） |
| 1.6 | C4 |
| 1.7 | C2 |
| 1.8 | C1（止めて報告する条件） |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6 | C7 |
| 3.1, 3.2, 3.3, 3.4, 3.5 | C5 |
| 3.6 | C5・C7・C11（`pub(crate) use` の数） |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6 | C6 |
| 5.1, 5.2, 5.3, 5.4 | C1 |
| 6.1, 6.2, 6.4, 6.5 | C11 |
| 6.3 | C3（今は当たるテストが無い。C1 で見直す） |
| 7.1, 7.2, 7.3 | C11 の報告 |
| 7.4 | C9 |
| 7.5, 7.6 | C8 |
| 8.1 | C10・C11（リンクの数） |
| 8.2 | C3 |
| 8.3, 8.4, 8.5 | C10 |

## Components and Interfaces

### C1 数え直しと前の値（要件 1.8・5）

その時点の `main` で、コードを変える前に行う。

1. **対象を決める**: 対象の 3 クレートの `src/` から、制限の付かない `pub use` と `pub extern crate` のうち、道の先頭が別のワークスペースのクレートを指す物を全部集める。C8 の判定と同じ決まりである。名前の一覧は使わない。
2. **引く側を数える**: 1 で集めた項目を、C5 の台本を「書き換えずに数える」形で走らせて数える。
3. **関数の呼び出し元**: `profile_areka_root` の語で全部の `.rs` を引く。関数を直接確かめるテストが areka-ghost に増えていれば、期待する値を変えずに C3 で一緒に移す。
4. **配置が areka-ghost から引く物**: `crates/areka-placement` の `areka_ghost` を全部見る。記憶の根の関数と C4 の部品のほかに在れば、**ここで止まり**、物の名前・使う所・移せるかどうかを開発者に報告する（要件 1.8）。
5. **重なり**: 走っているほかの spec の触るファイルと比べる。`Cargo.lock` を変えるので、「依存を足す・外す spec は 1 本だけ」の席も取る。
6. **前の値を取る**: `crate-survey measure --out target/crate-survey/before.json`、`cargo test --workspace -- --list` のテストの名前、`cargo check --workspace --all-targets` の警告の数、C11 の文書のリンクの数、`pub(crate) use` の数。先進坑が今組めるかも見て、組めなければ最初の失敗を控える。

`crate-tangle-survey` の実装が着地していなければ、手順 6 と C9 が成り立たないので、始めずに報告する。

数がこの文書と違えば、数え直したほうに従う。

### C2 ほかの spec の文書（要件 1.7）

着手の時点で**実装が着地していない** spec だけ、次の文を直す。着地していれば文書は直さず、コードを直す（最初の 2 本は C4、残りは表の右端）。行番号は動くので、引用した字で探す。`completed/` の下と、`research.md`・`design-validation.md`・`provisional-*.md` は記録なので触らない。

最初の 2 本は配置の部品の置き場、残る 5 本は再公開を直す。5 本は、文書を直さずに実装すると C8 の見張りが失敗する。**この表は 2026-12-23 の控えである。着手の時点で、下の「探す字」と配置の `areka-ghost` の字で全部の未完了の spec を引き直し、一覧を作り直す。** 増えた spec も同じ決まりで直す。

#### composite-shell

配置の読み手は `prepare_ghost_windows_for_shell` → `prepare_stages_for_shell` → `measure_scope_sizes` → `build_shell_assets` の 1 本で、どれも `&dyn ShellLocator` を引数で受けられる。ただし**口を受けるだけでは足りない**。今の設計の `ShellSource` は、出すシェル自身の `key` と `home` を呼び手に求める。その値を作る `lender_home` と `root_key` は areka-ghost に在るので、配置は組めない。そこで、自分のシェルの置き場も口に聞く形にする。

| 文書の今の字 | 直した後 |
|---|---|
| `design.md`「（`areka-ghost` は `areka-parsers` より後、`areka-placement` より前）」 | 「（`areka-ghost` は `areka-parsers` より後、`areka-runtime` より前。`areka-placement` は `areka-ghost` に依存しない）」 |
| 「相手を探す口は trait `ShellLocator` で受け、`areka-ghost` を知る `areka-placement` が実装する。」 | 「…`areka-ghost` を知る `areka-runtime` が実装する。`areka-placement` は `&dyn ShellLocator` を引数で受ける。」 |
| 新しいファイルの表の `areka-placement/src/shell_locator.rs` | `areka-runtime/src/shell_locator.rs` |
| 変えるファイルの表の `areka-runtime/src/{assets,…,lib}.rs` の行 | `lib.rs` に `shell_locator` の宣言を足す、と加える |
| 見出し「### areka-ghost・areka-placement」 | 「### areka-ghost・areka-emo-present・areka-runtime」 |
| 部品の表の `ShellLocator` の「present・placement」 | 「present・runtime」 |
| `trait ShellLocator` の中身 | `fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome);` を足す。値は、同じフォルダかを比べる字と、属する入れ物。`NoLocator` は `shell_dir` の字と `ShellHome::Ghost(ghost_dir)` を返す |
| `ShellSource<'a>` の 4 つの欄 | `{ pub dir: &'a Path, pub ghost_dir: &'a Path, pub locator: &'a dyn ShellLocator }`。取り込みの入口が、合成シェルのときだけ `locator.own_home` を 1 回呼ぶ。今の 3 つの入口は `ghost_dir` に `dir` を入れる（`NoLocator` は何も見つけないので使われない） |
| 「`areka-placement` の `RootsShellLocator { roots: BasewareRoots }` が `find_lender` を呼ぶ。」 | 「`areka-runtime` の `RootsShellLocator` が `find_lender` と `lender_home` を呼ぶ。同じフォルダかを比べる字は、areka-ghost の `root_key` を `pub` にして使う。」 |
| 「起動の測り」の行の「引数を足す」 | 「引数 `locator: &dyn ShellLocator` を足す。`measure_scope_sizes` と `build_shell_assets` へは、ゴーストのフォルダ（`ShellSource` の `ghost_dir`）も一緒に渡す。`areka-session` が `BootContext.roots` から `RootsShellLocator` を作って渡す。`BootContext` が無いときと、シェルを指さない入口・テスト用の入口は `NoLocator` を渡す」 |
| `tasks.md` 4.1「根の並びで探す口を、相手のフォルダを探す 3.3 の関数で実装する。」 | 後ろに「実装は areka-runtime に置く。」を足す |
| `tasks.md` 6.1「起動の測りの道へ根の並びを渡し、測りでも相手が見つかるようにする。」 | 「起動の測りの道へ、相手を探す口を引数で渡し、測りでも相手が見つかるようにする。配置は根の並びを知らない。」 |

残る 3 つの道は、配置を通らないので今の設計のまま成り立つ。

| 道 | 確かめたこと |
|---|---|
| 起動の表示（`RuntimeInputs`） | 欄は areka-runtime に在り、`BasewareRoots` を値で持てる |
| 切り替え（`SwitchBuildRequest::Shell`） | 別のスレッドへ渡す値なので、根の並びを値で持ち、`build_swap` の中で口を作る。配置の `measure_char_native` は読み終えた表だけを受け、口は要らない |
| `--offline-dump` | `load_shell` は areka に在る。最初に探すときに根を求める関数を、`RootsShellLocator` へ渡す。areka-runtime は `resolve_roots` を知らなくて済む。`own_home` は合成シェルのときだけ呼ばれるので、普通のシェルで根を読まない決まりも守れる |

#### ghost-material-metadata

`shell_facts.rs` のほかに、`actor_swap_ratio.rs` も移す。`ratio_for` が areka-ghost の `CastDecision` を引数に取り、測る関数が `side_exists` を使うからである。2 つが配置から使うのは `DefaultSurfaces` と `measure_char_native` で、後者は今も公開されている。

| 文書の今の字（`design.md`） | 直した後 |
|---|---|
| 「クレートの向き: `areka-parsers` ← `areka-ghost` ← `areka-placement` ← `areka-runtime` …」 | 「`areka-parsers` ← {`areka-ghost`, `areka-placement`} ← `areka-runtime` …。`areka-placement` は `areka-ghost` に依存しない」 |
| 構成図の `subgraph placement[areka-placement]` | `subgraph runtime[areka-runtime]` |
| 「シェルの中身（表情・高さ）を知るのは `areka-emo-present` と `areka-placement`。」 | 「…`areka-emo-present` と `areka-runtime`。高さを測る部品は `areka-placement` に在る。」 |
| 決めの表の 8「`areka-ghost` を知る上の層（`areka-placement` より上）」 | 「（`areka-runtime` より上）」 |
| ファイルの木の `crates/areka-placement/src/` の 4 ファイル | `crates/areka-runtime/src/` の下 |
| 「`DefaultSurfaces` に、スコープごとの値から作る `pub(crate)` の作り手を 1 つ足す。」 | `pub(crate)` を `pub` にする。areka-runtime から呼ぶため |
| 「`crates/areka-placement/src/lib.rs` — 新しいモジュールの宣言」 | `crates/areka-runtime/src/lib.rs` |
| 部品の表の `shell_facts`・`actor_swap_ratio` の層、見出し「### areka-placement」、口の説明「実装は areka-placement。」 | areka-runtime |
| 「出すシェルの比（areka-placement の ratio_for をそのまま見せる）」と `areka_placement::actor_swap_ratio::ratio_for` | areka-runtime・`areka_runtime::actor_swap_ratio::ratio_for`。areka-session は対象の 3 クレートでないので、出し直しは残す |
| 「`areka-sylphya`（`profile_areka_root` 経由）」 | 「`areka-user-data`（`profile_areka_root`）」 |

`tasks.md` には置き場のクレートが書かれていないので、直す文は無い。

#### 再公開を足す 5 本

| spec | 文書の今の字 | 直した後 | 着地済みのときのコード |
|---|---|---|---|
| `balloon-markers` | `design.md`「SSTP の値は `areka_sakura::contract` の再公開で受ける。」 | 「SSTP の値は `areka_talk::SstpShow` を直接引く。」 | areka-emo-text に areka-talk の本番の行を足し、`contract.rs` から消す |
| 〃 | 「外の crate は足さない（`Cargo.toml` の依存・`Cargo.lock` は動かない）。」 | 「外の crate は足さない。areka-emo-text に areka-talk の行を足す（既に在れば足さない）。」 | 〃 |
| 〃 | ファイルの表の `areka-sakura/src/contract.rs`「`SstpShow` の再公開」 | 行を消す | 〃 |
| 〃 | `tasks.md` 3.2「`SstpShow` を `areka-sakura` の契約からも名指しで再公開する。文字の層は `areka-talk` に依存せず、ここから引く」 | 「文字の層は `areka-talk` から直接引く。`areka-sakura` では再公開しない」 | 〃 |
| `click-wait-tag` | `design.md`「`contract.rs`（102）: `SakuraMsg::ResolveWait` と再公開。」 | 「と再公開」を消す。待ちの型は、使う所が `areka_talk` から引く | `contract.rs` の再公開を消し、使う所の道を直す |
| `ghost-uuid` | `design.md` D10「`areka-ghost::uuid` が再公開する」 | 「使う所が `areka_sylphya::key` から引く」 | 使う所の道を直す |
| 〃 | `pub use areka_sylphya::key::is_uuid_shape;` | `use areka_sylphya::key::is_uuid_shape;` | 〃 |
| `mcp-shiori-query` | `design.md`「`areka_shiori_client` の名前を書いてよいのは、今までどおり `shiori/real.rs` だけ。頭の文字列は `real.rs` から再び公開する（先例は `ABSENT_REFERENCE`）。」 | 「通信の型（`Shiori3Client` など）を引いてよいのは、今までどおり `shiori/real.rs` だけ。頭の文字列と `has_prefix` は、使うファイル（`pass_thru.rs`・`real.rs`）が持ち主から引く。」 | `real.rs` の再公開を消し、`pass_thru.rs` が持ち主から引く |
| 〃 | 変えるファイルの `real.rs` の「頭の文字列と `has_prefix` の再公開」と、PassThruValue の「頭の文字列と `has_prefix` は、`shiori/real.rs` が再び公開した物を使う。」 | 前者は消し、後者は「持ち主から引く。」にする | 〃 |
| 〃 | 「頭の文字列は`areka_kanade::pass_thru::MCP_PASS_THRU` としても公開する。」 | 「外へは文字列を出さず、`PassThru::mcp(pairs)` を公開する。中で `PassThru::new(MCP_PASS_THRU, pairs)` を呼ぶ。」 | 同じ関数を足し、定数の公開をやめる |
| 〃 | QueryHandler の「`PassThru::new(MCP_PASS_THRU, …)`」 | 「`PassThru::mcp(…)`」 | 〃 |
| 〃 | `tasks.md` 3.1「線の層の物を SHIORI の回り役のファイルから再び公開して使う」 | 「線の層から直接引いて使う。MCP の頭で組を作る入口 `PassThru::mcp` を公開する」 | 〃 |
| `shiori-capability-notify` | `design.md`「`areka_shiori_client` の名前を書いてよいのは、今までどおり `shiori/real.rs` だけ。」 | 「通信の型を引いてよいのは `shiori/real.rs` だけ。`announced_references` は `events_baseware.rs` が持ち主から引く。」 | `real.rs` の再公開を消し、`events_baseware.rs` が引く |
| 〃 | 向きの文と構成図の `real.rs` の段、変えるファイルの `real.rs` の行 | 消し、`capability.rs` から `events_baseware.rs` へ直接つなぐ | 〃 |

**探す字**: 再公開は、`areka-sakura`・`areka-kanade`・`areka-ghost` の近くの「再公開」「再輸出」「再び公開」「`pub use`」と、`contract.rs`・`sink.rs`・`real.rs` である。

- **`MCP_PASS_THRU` を使うのは誰か**: areka-kanade の外で使うのは、areka の `mcp/query_shiori.rs` だけである。areka は頭の字を知らなくてもよい。areka-kanade が自分の関数 `PassThru::mcp` を出せば、再公開も、areka から areka-shiori-client への本番の依存も要らない。`sstp-receive` は、同じ形の関数を 1 つ足せばよい。
- **`real.rs` に絞る決まり**: 今の `shiori/mod.rs` の説明が絞っているのは「areka-shiori-client 型」である。文字列の定数と、値だけの関数を別のファイルが引いても、この説明とは食い違わない。

### C3 記憶の根の関数（要件 1.2〜1.5・8.2）

`crates/areka-user-data/src/lib.rs` の `app_profile_dir` の直前に置く。名前・引数・戻り値・中身は変えない。

```rust
/// 記憶の根（`<base>/profile/areka/`）を組む。フォルダは読まず、作らない。
///
/// `base` は、記憶を持つ物のフォルダ。ゴーストは `<MountModel.shiori.dir>`、シェルは
/// `<ShellMount.dir>`、areka 自身は書ける根か実行ファイルのフォルダを渡す。
pub fn profile_areka_root(base: &Path) -> PathBuf {
    base.join("profile").join("areka")
}
```

- `app_profile_dir` の最後の式と、`establish.rs` の `migrate_source` の 2 か所（`root`・`exe_dir`）も、この関数を呼ぶ。3 か所とも同じ `join` を 2 回重ねるだけなので、返る値は変わらない。`app_profile_dir` の今のテストは期待する値を字で組んでいるので、そのまま確かめになる。
- 冒頭の説明に「ゴースト・シェル・バルーンの記憶の根も、同じ関数 [`profile_areka_root`] で組む」の 1 文を足す。`Cargo.toml` の `description` は「記憶の置き場」を「記憶の置き場と、記憶の根の組み立て」にする。
- areka-ghost の定義は消し、`pub use` も残さない。呼び出し元は `use areka_user_data::profile_areka_root;` にする。
- areka-sylphya は変えない。今と同じく根を受け取るだけである。
- 呼び出し元のクレートの行も、この段で足す: areka-placement と areka-ghost（`[dependencies]`）、areka-runtime（任意の依存とテストの依存の 2 行）。配置の areka-ghost の行もこの段で消す。C4 で移す部品が在るときだけ、C4 の終わりに消す。
- areka-session の `boot_config.rs` の `app_profile_dir_for` にも、逃げ道の `"."` に `profile/areka` を継ぐ同じ組み立てが 1 つ在る。これも `profile_areka_root(Path::new("."))` にする。返る値は変わらない。
- **足すテスト**（`lib_tests.rs`、1 本）: `profile_areka_root_joins_without_touching_the_disk`。`TempPath` の下の無いフォルダを渡し、返る値が `<base>\profile\areka` と等しく、`base` が作られていないことを見る。

### C4 配置に入った部品の引っ越し（要件 1.6）

C1 の時点で配置に在る部品だけを移す。無ければ何もしない。

- ファイルを丸ごと areka-runtime の `src/` へ移し、テストも一緒に移す。型の名前と判断は変えない。
- 配置の側は C2 の表の「直した後」の形にする。口を引数で受け、`RootsShellLocator` を組むのは areka-session・areka-runtime・areka になる。
- 部品が使っていた配置の `pub(crate)` の物は、要る物だけを `pub` にする。`swap_default_surfaces` は `ghost-material-metadata` の部品と一緒に移す。
- 引っ越しの前に `areka-placement` のテストの名前を控え、移した分が areka-runtime で同じ数だけ走ることを確かめる。

### C5 引く側の書き直し（要件 3）

**持ち主の決め方**: 台本の初めに、ソースから表を作る。手で名前を書かない。

1. C1 の手順 1 で集めた再公開の項目ごとに、「入口の道 → 持ち主の道」の組を作る。`*` は、持ち主のクレートの根に在る公開の名前に広げる。
2. 同じクレートの中の `pub use`（`contract::*`・`talk::{…}`）をたどり、クレートの根の入口も組に足す。
3. 引く側が対象の 3 クレート自身のときは、`crate::contract::X`・`crate::talk::X`・`crate::sink::X`・`crate::X` と、それに当たる `super::`・`self::` の道も入口とみなす。
4. 表に無い名前は、そのクレートに固有の物なので触らない。

**書き直しの決まり**

| 場面 | すること |
|---|---|
| 1 つの `use` に持ち主の違う物が混ざる | 持ち主ごとの `use` に分ける。固有の物は、書かれている入口（根か `contract`）のまま残す |
| `use` の外の道（`areka_sakura::contract::TalkCue` など・20〜30 か所） | 道だけを持ち主の道へ替える |
| 入口のモジュールを取り込む形（`use areka_sakura::contract;` の後の `contract::X`） | 台本は場所を出すだけにし、手で直す |
| 同じ物が既に持ち主から取り込まれている | 重なる分を消す |
| `as` の付いた取り込み | 付いている別名は残す。新しい別名は足さない |
| dola の道 | D3 のとおり。今ある `dola::time::X` は、同じ文を直すときのほかは変えない |
| areka-talk の道 | `areka_talk::X` |
| `use super::*` で親の取り込みを使うテスト | 親が非公開の `use` を持てば見えるので、足りない名前だけを足す |
| 文字列と、記録の `target` の字 | 変えない |

- 対象は `crates/` の下の全部の `.rs`。`tests/`・`examples/`・条件つきのソース・先進坑も含む。`cfg` を見て外すことはしない。
- 使う所で持ち主から引く。自分のクレートの中に、別のクレートの物の `pub use` も `pub(crate) use` も作らない（要件 3.6）。
- クレートを 1 つ直すたびに `cargo fmt`、C6、`cargo check -p <クレート> --all-targets` を行い、1,000 行の上限を見る。近いのは `areka-emo-text/tests/visual_tree_answer_test.rs`（995 → 996）。超えたら、このファイルの `use` をまとめる。まとめても超えるときは、`structure.md` の形で 2 つに割る。

**残りが無いことの確かめ**（C7 の前に行う）

1. 台本を数えるだけの形で全部の `.rs` に走らせ、C7 で消す文を除いた残りが 0 になる。
2. C7 の削除を作業ツリーに当て、`cargo check --workspace --all-targets` が通る。止まったら、再公開は戻さず、引く側を直す。
3. 2 は x86_64 の Windows で組まれるソースしか見ない。そのほかの条件つきのソースは 1 で見る。変えた行が `target_arch` などの条件の中に在れば、その対象でも `cargo check` する。

**先進坑**: `q7-vertical` の `old_side.rs` は根のワークスペースの型検査に出ないので、台本の答えを目で確かめる。`cluster` は areka-sakura に固有なので残る。

### C6 依存の行（要件 4）

クレート C と持ち主 D の組ごとに、D の名前を書いているソースを次の順で見て、最初に当たった行だけを当てる。

| 順 | D を使うソース | `Cargo.toml` の行 |
|---|---|---|
| 1 | 条件の付かない本番のソースが 1 つでもある | `[dependencies]`。テストの側の行は、機能を足すためのもの（`dola` の `test-support` など）だけ残す |
| 2 | 本番に無く、`any(test, feature = "test-support")` で開くソースにある | `optional = true` の行と、`test-support` の `"dep:<D>"`。**`[dev-dependencies]` の行も要る** |
| 3 | `#[cfg(test)]`・`tests/`・`examples/` だけにある | `[dev-dependencies]` |
| 4 | どこにも無い | この作業で使わなくなったのなら行を消す |

- 順 2 で 2 行が要るのは、機能を付けずに `cargo test -p <C>` を走らせると、`cfg(test)` でソースは開くのに任意の依存は付かないからである。今の areka-runtime の `areka-shiori-client`・`crash-report-kit` が同じ 2 行の形になっている。
- 前から使われていなかった行は消さず、見つけたら報告に書く。
- コメントに D の名前が在るだけの行は、使っているとみなさない。`Cargo.toml` のコメントが古い理由（例: areka-seriko の「areka-sakura は re-export」）を書いていれば直す。

**当てた結果の見込み**（main `42f78cf`。着手のときに上の決まりで決め直す）

| クレート | 足す行 | 消す行 |
|---|---|---|
| areka-placement | areka-user-data | areka-ghost |
| areka-ghost | areka-user-data | — |
| areka-runtime | areka-talk、areka-user-data（任意の依存とテストの 2 行） | — |
| areka-session | areka-talk、areka-sakura（`talk_path`） | areka-sakura（テストの側） |
| areka-input | areka-talk、dola | areka-sakura |
| areka | areka-talk | — |
| areka-seriko | areka-talk（テスト） | — |
| areka-emo-text | —（`balloon-markers` が着地していれば areka-talk） | —（areka-sakura は残る） |
| 先進坑 | 根の `[workspace.dependencies]` と `q7-vertical` に dola。`Cargo.lock` の `q7-vertical` の一覧に `"dola"` の 1 行を手で足す | — |

先進坑の `Cargo.lock` を手で直すのは、`cargo` に任せると、ほかの依存の版まで動きうるためである。

### C7 再公開の削除（要件 2）

| ファイル | すること |
|---|---|
| `areka-sakura/src/contract.rs` | areka-talk と dola の `pub use` を消す。自分が使う型には非公開の `use` を足す。`pub use crate::sysvar::SystemVarSnapshot` は同じクレートの物なので残す |
| `areka-sakura/src/lib.rs` | 変えない。`pub use contract::*` の中身が固有の物だけになる |
| `areka-kanade/src/talk.rs`・`lib.rs` | ファイルと `pub mod talk;`、根の `pub use talk::{…}` を消す |
| `areka-kanade/src/shiori/real.rs` | `ABSENT_REFERENCE` を `pub(crate) use` にし、説明の「再輸出する」を「クレートの中だけの名前として出す」に直す |
| `areka-ghost/src/sink.rs` | `talk_path` と areka-talk の `pub use` を消す。自分が使う型には非公開の `use` を足す |
| C1 で見つかった、表に無い再公開 | 同じ決まりで消す |

`pub(crate) use` で別のクレートの物を引く形は、`ABSENT_REFERENCE` の 1 つだけが増える。対象の 3 クレートが自分で定義した物の道は変えない。

### C8 見張り（要件 7.5・7.6）

`crates/log-capture-kit/tests/owner_path_guard_test.rs`。先例の `bindings_visibility_guard_test.rs` と同じく、`mod workspace_scan;` の部品と純粋な関数で組む。

```rust
const REEXPORT_FREE_CRATES: [&str; 3] = ["areka-sakura", "areka-kanade", "areka-ghost"];
const PLACEMENT_MANIFEST: &str = "crates/areka-placement/Cargo.toml";

/// `crates/**/Cargo.toml` の `[package]` の `name`（`-` は `_` に直す）。`[lib]` の `name` は集めない。
fn workspace_crate_names() -> BTreeSet<String>;
/// 別のクレートの物を外へ出す宣言の `(1 始まりの行番号, 出している道)`。
fn foreign_reexports(src: &str, crates: &BTreeSet<String>) -> Vec<(usize, String)>;
/// 依存の表のどれかで `package` を名指す行。
fn dependency_lines_on(manifest: &str, package: &str) -> Vec<ManifestLine>;
```

**`foreign_reexports` の決まり**

1. `strip_comments` を通した字を読む。
2. 単語としての `pub` を探す。次が `(` なら範囲つきなので飛ばす。
3. `pub use` は `;` までを 1 つの文として読み、波かっこの木を広げて、項目ごとの道の最初の名前を見る。先頭の `::` と `self::` は外す。改行は空白と同じに扱う。
4. 最初の名前がワークスペースのクレートなら違反とする。`pub use {areka_talk::X, crate::y}`・`pub use areka_talk as t`・`pub use dola::cue::*` のどれも当たる。
5. `pub extern crate <ワークスペースのクレート>` も違反とする。
6. 同じファイルの中で、公開でない `use` か `extern crate` がワークスペースのクレートの物に付けた名前（`use areka_talk as t;` の `t`、`use areka_talk::meta;` の `meta`）を集める。`pub use` の最初の名前がこれに当たっても違反とする。
7. 見るファイルは、3 クレートの `src/` の下の全部の `.rs`。非公開のモジュールの中の `pub use` も違反とする。モジュールが後で公開されると、そのまま外へ出るからである。

`use areka_talk::TalkId; pub use self::TalkId;` のように、非公開か `pub(crate)` の取り込みを名指しで `pub use` する形は、コンパイラが断る（E0364。小さな見本で確かめた）。別名やモジュールを 1 段はさむ形（決まり 6）は通るので、見張りが受け持つ。

**捕まえない物**（ファイルの冒頭の説明に書く）

- 別のファイルやモジュールの別名を通した `pub use super::t::X`。
- `pub type X = areka_talk::X;`、値を写した `pub const`、中で呼ぶだけの関数。
- マクロが作る `use` と `include!`。
- `pub(crate) use`。C11 で数え、レビューで見る。
- `Cargo.toml` で名前を変えた依存（`t = { package = "areka-talk" }`）と、`r#` の付いた名前。

**`[lib]` の `name` を集めない理由**: 試験用の DLL `areka-shiori-testdll` は `[lib] name = "shiori"` で、areka-kanade の自分のモジュール `shiori` と同じ名前である。集めると、`pub use shiori::{ShioriBackend, …}`（`areka-kanade/src/lib.rs:75`）などに 8 件誤って当たる（検証の試作で確かめた）。`[package]` と違う `[lib]` の名前を持つのは、`use` で引けない試験用の DLL だけなので、集めなくても漏れない。

**誤って当たる形**（どちらも今は 1 つも無い。ファイルの冒頭の説明に書く）

- 3 クレートに、ワークスペースのクレートと同じ名前の自分のモジュール（wintf の `ecs::dola` のような物）を置いたとき。
- 決まり 6 はファイルの全体で名前を集めるので、`mod tests` の中の `use areka_talk::meta;` と、外の自分のモジュールの `pub use meta::X;` が同じファイルに在るとき。

**配置の依存**: `manifest_lines` のうち、節の名前に `dependencies` を含む行を見る。`[dependencies]`・`[dev-dependencies]`・`[build-dependencies]`・`[target.….dependencies]`・`[dependencies.areka-ghost]`・`x = { package = "areka-ghost" }` が当たる。直接の行だけを見るので、別のクレートを通した依存は C11 の `cargo tree` で確かめる。

**失敗の文**（該当する所を `render` で `パス:行` の形に並べる）

```text
別のクレートの物を再公開している。型と関数は、使う所が持ち主のクレートから直接引くこと（structure.md の「Import Organization」）:
  crates/areka-sakura/src/contract.rs:52 （語: areka_talk::TalkId）
```

配置の側は「areka-placement は areka-ghost に依存しない。areka-ghost の物は持ち主のクレートから直接引き、areka-ghost の型を使う部品は areka-runtime に置いて、配置は値かトレイトを引数で受けること」とする。

**テスト**

| 名前 | 確かめること |
|---|---|
| `the_three_crates_reexport_nothing_from_other_crates` | 本番の判定 |
| `placement_does_not_depend_on_ghost` | 本番の判定 |
| `foreign_reexports_are_found_in_every_form` | 決まり 3〜6 の形が 1 件ずつ当たる。入れ子の波かっこ・複数行・`as`・先頭の `::`・`extern crate`・別名を含む |
| `own_and_private_uses_are_ignored` | `pub use contract::*`・`pub use shiori::ShioriBackend`・`pub use crate::…`・`pub use self::…`・`pub(crate) use areka_talk::X`・非公開の `use`・コメント・`std` の物が当たらない |
| `dependency_lines_are_found_in_every_table` | 上の 6 つの表の形が当たり、コメントの行と `areka-user-data` が当たらない |
| `the_scan_sees_real_sources_and_names` | 名前の集まりに `dola`・`areka_talk`・`areka_shiori_client` が在って `shiori` が無く、3 クレートとも 1 ファイル以上を読み、`contract.rs` の終わりに 1 行足すとその行だけが当たる |

最後の 1 本は、走査が空振りして緑になるのを防ぐ。

### C9 許す値の表（要件 7.4）

`crates/crate-survey/limits.toml` に 5 行を足す。`class` は `reexports` で必ず書く欄で、`all` は本番とテストの和である。`reason` も必ず書く。

```toml
[[limit]]
metric = "reexports"
crate = "areka-sakura"
class = "all"
max = 0
reason = "型は持ち主のクレートから直接引く（crate-tangle-owners）"

[[limit]]
metric = "reexports"
crate = "areka-kanade"
class = "all"
max = 0
reason = "型は持ち主のクレートから直接引く（crate-tangle-owners）"

[[limit]]
metric = "reexports"
crate = "areka-ghost"
class = "all"
max = 0
reason = "型は持ち主のクレートから直接引く（crate-tangle-owners）"

[[limit]]
metric = "dep_edge"
crate = "areka-placement"
to = "areka-ghost"
kind = "normal"
max = 0
reason = "配置は会話と SHIORI の通信の層を知らない（crate-tangle-owners）"

[[limit]]
metric = "dep_edge"
crate = "areka-placement"
to = "areka-ghost"
kind = "dev"
max = 0
reason = "配置は会話と SHIORI の通信の層を知らない（crate-tangle-owners）"
```

- 足した後に `crate-survey gate` が 0 で終わることを確かめる。
- `non_owner_routes` の行は足さない。3 クレートの再公開が 0 なら、そこから始まる道もコンパイルできない。
- 欄の名前は 2026-12-23 に `main` へ入った `crate-tangle-survey` の設計による。着地した道具と違えば、道具に合わせる。

### C10 コメントと文書（要件 8）

- **コメント**: C5 の入口の道と、`sylphya_wiring::profile_areka_root` を、コメントの中で字で探して直す。リンクでない説明（`contract.rs` の冒頭の「下流は `areka_sakura::contract::*` のパスで参照する」など）は、`cargo doc` に出ないので字でしか見つからない。直すのは、消えた道を書いた文だけとする。
- **解けないリンク**: `contract.rs`・areka-kanade の `lib.rs`・`msg.rs`・`schedule/types.rs`・`sink.rs` に約 20 件出る。リンクのためだけに `use` を足さず、`` [`CueSink`](dola::cue::CueSink) `` の形で道を書く。
- **`tech.md`** の「dola を引く crate」: `areka-input` を本番の依存の並びへ移し、「`areka-input` は `[dev-dependencies]` でだけ引き、型は `areka_sakura::contract` の再輸出で名指す。」の文を消す。
- **`structure.md`** の依存の一覧: 本体・Placement・Runtime・Input・Session の各節の `**Dependencies**` を、着地した `Cargo.toml` に合わせる。配置の節には「`areka-ghost` に依存しない」を足す。
- **`structure.md`** の User Data Crate: Purpose・Modules・Public API に `profile_areka_root` を足し、「依存の向き」の文に areka-placement・areka-ghost・areka-runtime を足す。
- **決まり**は `structure.md` の「Import Organization」の 1 か所に書く: 「別のクレートの型・関数・定数は、定義しているクレートから直接引く。areka-sakura・areka-kanade・areka-ghost では、ほかのワークスペースのクレートの物を `pub use` しない（`log-capture-kit/tests/owner_path_guard_test.rs` が見張る）。」
- 完了した spec の文書と `roadmap-history.md` は書き換えない。

### C11 確かめと報告（要件 1.1・6・7.1〜7.3）

| 段 | すること | 合格 |
|---|---|---|
| クレートごと（C5 の各段） | 触ったクレートで `cargo check -p <C>` と `cargo check -p <C> --all-targets`。`test-support` を持つものは `--features test-support` を付けた形も | 新しい警告が 0 |
| 再公開を消した後 | `cargo check --workspace --all-targets` と、触った全クレートをもう 1 度 1 つずつ | 同上 |
| 依存の先 | `cargo tree -p areka-placement -e normal,dev` に areka-ghost が無い。`Cargo.lock` の差に、外のクレートの増減が無い | 0 行 |
| テストの数 | `cargo test --workspace -- --list` の名前を前と比べる | 減った名前が 0（C4 で移した分は、モジュールの道の変わった同じ名前が在る）。増えたのは C3 の 1 本と C8 の分だけ |
| 文書のリンク | `cargo doc --workspace --no-deps --document-private-items` の解けないリンクの警告を、前後とも同じ PC で数える | 前より増えない（参考 239） |
| `pub(crate) use` | 別のワークスペースのクレートを引く `pub(…) use` を前と比べる | 増えたのは `ABSENT_REFERENCE` の 1 つ |
| 先進坑 | 着手の前に組めていたなら、組めることを見る。組めなかったなら、前と同じ理由で止まることを見る | 新しい理由の失敗が無い |
| 全体テスト | `tools/test-all.ps1`（`/kiro-complete` の 1 回） | 赤が 0 |

クレートを 1 つずつ組むのは、ワークスペース全体で組むと `test-support` が必ず付き、依存の行の不足が隠れるためである。

**報告に書く物**: `crate-survey measure --baseline target/crate-survey/before.json` の要約に加えて、対象の 3 クレートの再公開の数、再公開されていた物（`TalkId`・`CueCommand` など）を引く道の数、配置の下のクレートの数、配置の依存の段、重複した依存の数。重複が増えた行には、使っているソースを 1 つずつ添える。見込みは、配置の下が 15 → 10、段が 4 → 4、重複が 73 → 77 前後である。式の中に直接書いた道は道具が数えないので、台本の 0 件も添える。

## Error Handling

実行時の失敗の扱いは変えない。実装の途中で起きることと、その時にすることは次のとおりである。

| 起きること | すること |
|---|---|
| 配置が、決まりに無い areka-ghost の物を引いている | 開発者に報告し、決めを待つ（要件 1.8） |
| `crate-survey` の実装が着地していない | 始めずに報告する |
| 走っている spec と触るファイルが重なる | 開発者に報告する（要件 5.4） |
| 再公開を消すと引く側が組めない | 再公開を戻さず、引く側を直す |
| 今あるテストの期待する値を変えないと通らない | 書き直しの誤りとみなし、その変更を戻して原因を探す |
| 依存の輪ができる | 行を足さずに報告する |

## Testing Strategy

足すテストは、C3 の 1 本と C8 の 6 本である。ほかは今あるテストが、期待する値を変えずに通ることで確かめる。

- **1.4**: C3 のテスト。`app_profile_dir`・`migrate_source` を通る今のテストが、同じ関数を通した後も通る。
- **6.1・6.2**: 全体テストと、テストの名前の前後の比べ。
- **7.5**: C8 の本番の判定を赤にする手を 1 つずつ当てて戻す。`contract.rs` に `pub use areka_talk::TalkId;`、`sink.rs` に `use areka_talk as t; pub use t::TalkId;`、配置の `[dev-dependencies]` に areka-ghost の行。
- **7.6**: C8 の `own_and_private_uses_are_ignored` と、areka-runtime などに今在る再公開で緑のままであること。

実機の確かめは求めない。変わるのは道と依存の行だけで、画面・記憶・記録の文を作る式は同じためである。C4 で部品を移したときは、その部品の spec が置いたテストをもう 1 度走らせる。

### Linux で済ませた確かめと、残る確かめ

| 確かめ | 状態 |
|---|---|
| 引っ越し・書き直し・削除の後の全クレートの型検査（x86_64 の gnu 向け） | 写しで通った（main `42f78cf`） |
| 1,000 行の上限 | 写しで超過なし |
| テストの実行（areka-sakura を除く）・msvc 向けのビルド・リンク | 未確認。Windows で行う |
| クレートを 1 つずつ組む確かめ | 写しで、触る 12 クレートが通った（gnu 向け・`--all-targets` と `test-support` の形も） |
| arm64 と i686 | 未確認 |
| 見張りのテスト | 未作成。判定の決まりは試作で確かめた（今の `main` で 9 文 37 項目に当たり、書き直した写しで 0） |
| C2 と C4 の形 | 文書と今のコードを読んで確かめただけ |

## 見積もり

末端のタスクは **16** で、上限の 30 に収まる（`tasks.md`）。brief の 5〜8 より多いのは、約 500 ファイルをクレートごとに区切ることと、ほかの spec の文書を直す分である。

内訳: 着手前の数え直し・前の値・台本 3、関数と部品の引っ越し 2、引く側 5、再公開の削除と見張り 2、コメントと steering・ほかの spec の文書・許す値の行 3、前後の比べと報告 1。

## 話し合いで決めたことと危険

2026-12-23 の設計の話し合いで、3 件を推奨案で決めた。承認は、開発者の指示（親セッションが条件に従って承認する）による。

| # | 決め | 選ばなかった形 |
|---|---|---|
| 1 | `composite-shell` の口 `ShellLocator` に `own_home` を足す（C2） | areka-session が `key` と `home` を先に求めて配置へ渡す。シェルのフォルダを解く処理が 2 か所に要る |
| 2 | 文書を直す相手を 7 本に広げる（C2・要件 1.7） | 再公開を足す 5 本を各 spec の実装に任せる。見張りで漏れは防げるが、実装の途中で設計と食い違う |
| 3 | areka-kanade の「`shiori/real.rs` だけ」の決まりは、通信の型に限ると読む。文字列の定数と値だけの関数は、使うファイルが持ち主から引く（C2） | 要件 3.6 の例外を広げて `pub(crate) use` を認める。例外が増える |

- **危険: ほかの spec との差分のぶつかり**。この spec だけのウェーブで実装すれば起きない。前提が崩れたら C1 の重なりの報告で気付く。
- **危険: 条件つきのソースの漏れ**。x86_64 のコンパイラは見つけない。台本の 0 件で補う。
