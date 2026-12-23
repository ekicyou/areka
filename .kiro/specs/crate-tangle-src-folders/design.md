# Design Document: crate-tangle-src-folders

## Overview

**Purpose**: areka の開発者が、`src/` の一覧からモジュールを選び、そのフォルダの中だけを読めば済むようにする。

**Impact**: 直下のファイルが 100 本以上のクレートで、4 本以上のかたまりを `src/<モジュール名>/` へ移す。変わるのはファイルの場所と、場所を書いた字だけである。モジュールの道・公開の範囲・振る舞い・テストの数は変わらない。

**実装の時期**: 実装は、`crate-tangle-interface` と `crate-tangle-tests-home` の着地の後に Windows の PC で行う。それまでにファイルは増減するので、この設計は**決まりと手順**を定める。「今の値」と書いた一覧と数は、main `42f78cf` で測った例である（測り方と試しの移動の記録は `research.md`）。着手するときに作り直し、作業の一覧には使わない。

### Goals

- 対象の表・対応表・見張りの一覧を、着手したときの `main` から決まりだけで作る。
- 見張り（ソースの字面を読むテスト）が読むファイルの集まりを、分ける前と後で同じに保ち、同じであることを示す。
- フォルダを切る基準を `structure.md` に残す。

### Non-Goals

要件の Out of scope のとおり。改名・ファイルの分割・テストの追加・フォルダの中の分け直し・コメントの名前だけの参照（`draw.rs` など）の直しはしない。

## Boundary Commitments

### This Spec Owns

- 対象のクレートの `src/` の直下から `src/<モジュール名>/` への移動と、それに伴う道の書き直し。
- 見張りの列挙と絞り込みを、フォルダに分けた後も同じファイルを読む形へ直すこと。
- 要件 5.1 の範囲の古い道の直しと、`structure.md` の「`src/` のフォルダの切り方」の節。
- 許す値の表 `crates/crate-survey/limits.toml` のうち、対象のクレートの `src_root_files` の行。

### Out of Boundary

- 型・関数・テストの中身、クレートの分け方、クレートをまたぐ引っ越し。
- 道具 `crate-survey`（`crate-tangle-survey` が作る）の中身と、許す値の表のほかの数の行。例外は、折り返しと見張りの直しで増えた `test_tree_lines` の上限だけ（「許す値の表の行」）。
- 過去の記録（決め 7）の中の道。`.kiro/specs/` にある他の spec の設計の古い道は、その spec が実装を始めるときに対応表 `moved-files.tsv` で読み替える（読み替え方を `structure.md` に書く）。

ほかの spec へ引き渡す作業は無い。

### Allowed Dependencies

- 先に着地していること: `crate-tangle-survey`・`crate-tangle-interface`・`crate-tangle-tests-home`。
- 道具: Python 3.11 以上（標準ライブラリだけ・全体テストが既に使う）・git・cargo・rg。
- `Cargo.toml`・`Cargo.lock` は変えない。クレートの依存も足さない。

### Revalidation Triggers

- 対象のクレートに触る spec が、着手の後に `main` へ着地した → 取り込み、`plan` からやり直す（「止める条件と戻し方」）。
- `crate-survey` の細部のファイルか許す値の表の版が変わった → 前の値を採り直し、行の形を合わせる。
- 見張りの共通の部品（`log-capture-kit` の `tests/workspace_scan/`・`areka-placement` の `test_support` など）の形が変わった → 見張りの一覧を作り直す。
- この spec の着地の後は、対象のクレートのファイルを名指す spec の設計が古くなる → その spec の `/kiro-validate-design` で読み替える。

## Architecture

### 今の形

- `src/` の直下にフォルダを持つモジュールは、`<名>/mod.rs` が 51、`<名>.rs` と `<名>/` の組が 9（今の値）。
- テストは `#[path = "…_tests.rs"]` で兄弟のファイルを引く。基準は宣言を書いたファイルのフォルダなので、一緒に移せば行を書き換えずに届く。
- `foo.rs` を `foo/mod.rs` にしても、素の `mod x;` が探す所（`src/foo/x.rs`）は変わらない。`super::`・`pub(super)`・記録の出所の名前も、モジュールの木で決まるので変わらない。

### 作業の流れ

```mermaid
graph TB
    Precheck[前提の確かめ] --> Plan[対象の表と対応表を作る]
    Plan --> Gate{タスクが30以下か}
    Gate -->|いいえ| Stop[開発者に諮る]
    Gate -->|はい| Baseline[分ける前の記録を採る]
    Baseline --> Guards[見張りを直すコミット]
    Guards --> Move[クレートごとに移すコミット]
    Move --> Docs[道具と文書の道を直すコミット]
    Docs --> Proof[前後の比べとわざとの違反]
    Proof --> Rule[structureと許す値の表のコミット]
    Rule --> Complete[kiro-completeで全体テスト]
```

### 設計の判断

| 番号 | 決めたこと | 理由 |
|---|---|---|
| D1 | 列挙する見張りの鍵と名簿の左の名前を、`src/` からの相対の道（`actor/mod.rs`）に揃える。`PURE_SOURCES` の左の名前も同じ | ファイル名だけでは、複数の `mod.rs` が 1 件に重なり、名簿に載っていないファイルに気付けない |
| D2 | `mod.rs` を名前で見分けるときは、親のフォルダの名前を使う（下の「見分けの名前」） | `golden_tests/mod.rs` などのテストを、本番のファイルとして読まないため |
| D3 | D2 を足すと今まで読んでいたファイルが外れる見張りでは、外れるファイルを名前で並べて読み続ける。`_test` だけの末尾には D2 を当てない | 今のコードに D2 だけを当てると、`placement_tests/mod.rs` など 4 本と、本番の `wintf/src/ecs/layout/hit_test/mod.rs` が外れる（`research.md` の 14 章）。要件 4.2・4.3 に反する |
| D4 | 見張りの直しを、移す前に済ませる。移すコミットには混ぜない | 今の配置のまま、読む集まりが変わらないことを確かめられる。移すコミットの差分が道の字だけになる |
| D5 | `lib.rs` が `#[path]` で宣言する先頭のモジュールも、4 本以上なら移す。フォルダの名前はモジュールの名前にし、`lib.rs` の `#[path]` の行を消す | 要件 2.1・2.4 をそのまま当てた形。`#[path]` を残すと、フォルダの中が `mod.rs` にならない。今は当てはまる物が無い |
| D6 | 移動の道具は使い捨てとし、この spec のフォルダに置く。`tools/` と全体テストには足さない | 後の spec が切るのは 1 度に 1 フォルダで、手で足りる。`.kiro/specs/completed/` に残るので読み返せる |
| D7 | クレートは、一緒に直す所が少ない順に移す | スクリプトの誤りが早く見つかる。今の値では emo-present → seriko → emo-compose → emo-text → placement → runtime → session で、試しの移動はこの順で型検査が毎回通った |
| D8 | 全体テストは `/kiro-complete` の 1 回だけ。実装の終わりには「実装が済み、全体テストはまだ」と報告し、完了は `/kiro-complete` の全体テストが緑になってから報告する | `workflow.md` の「全体テストは spec 1 本につき 1 回」と要件 6.6 の両方を満たす |

**見分けの名前**: ファイル名から `.rs` を除いた字。ファイル名が `mod.rs` のときは、親のフォルダの名前。`golden_tests.rs` も `golden_tests/mod.rs` も `golden_tests` になる。

**先頭のモジュールの道**: `src/` からの相対の道から、末尾の `/mod.rs` か `.rs` を除いた字。`draw.rs` も `draw/mod.rs` も `draw` になる。

どちらも、フォルダに分ける前と後で同じ値になる。見張りの中に数行で書き、共通の関数は作らない（クレートをまたぐ公開の関数と、そのテストが増えるため）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 移動と比べの道具 | Python 3.11 以上・標準ライブラリだけ | `src-folders.py` | `python -I` で走らせる。画面へ出す文は ASCII だけ |
| 確かめ | cargo・`cargo fmt`・`tools/test-all.ps1` | 型検査・テスト・全体テスト | 今の版のまま |
| 数の比べ | `crate-survey`（細部のファイルの版 1・表の版 1） | 直下のファイルの数と、ほかの数が動いていないこと | 設計だけが `main` にあり、実装はまだ無い |

## File Structure Plan

### 対象のクレート（決まり）

```
crates/<直下が 100 本以上のクレート>/src/
├── lib.rs                  # 動かさない（main.rs・bindings*.rs も同じ）
├── <3 本以下のかたまり>.rs   # 動かさない
└── <先頭のモジュール>/        # かたまりが 4 本以上
    ├── mod.rs              # もとの <先頭のモジュール>.rs
    ├── <もとの名前>.rs       # かたまりの残り（本番・テスト・支え）
    └── <もとからあるファイル>  # 場所も名前も変えない
```

### 新しいファイル（`.kiro/specs/crate-tangle-src-folders/`）

| ファイル | 役割 |
|---|---|
| `src-folders.py` | MoverScript。対象の表・移動・道の書き直し・前後の比べ |
| `target-table.md` | TargetTable。クレートごとの数、動かさないかたまりと理由、3 本のかたまりの一覧 |
| `moved-files.tsv` | TargetTable の対応表。1 行が `クレート<TAB>前の道<TAB>後の道`（道はリポジトリの根から・`/` 区切り） |
| `guards.toml` | GuardInventory。見張りの一覧と、読むファイルの条件 |
| `landing-report.md` | LandingReport。前後の数と、確かめの結果 |

一時の記録は `target/src-folders/` に置き、コミットしない。

### 変えるファイル（決まり）

| 範囲 | 変え方 | コミット |
|---|---|---|
| `guards.toml` で `rewrite = true` の見張り | 列挙・見分け・絞り込みを D1〜D3 の形にする | 見張り |
| 対象のクレートの `src/` | 移動と、道の字の書き直し | そのクレート |
| 移すファイルの道を持つ、ほかのクレートのソース | 道の字の書き直しだけ | 読む相手のクレート |
| `tools/`・`.github/`・`.claude/`・`doc/`・`.kiro/steering/`・`crates/**/*.md` のうち古い道がある物 | 道の字の書き直しだけ。決め 7 の過去の記録は除く | 文書 |
| `.kiro/steering/structure.md` | 節の追加と、実物に合わなくなる文の直し | `structure.md` |
| `crates/crate-survey/limits.toml` | 対象のクレートの `src_root_files` の行を足す。すでにあれば上限を下げる | `structure.md` |

## Components and Interfaces

| Component | Intent | Req Coverage | 置き場 |
|---|---|---|---|
| MoverScript | 決まりから表を作り、移し、比べる | 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 6.5 | `src-folders.py` |
| TargetTable | 動かす物の一覧を残す | 1.1, 1.3, 1.4, 1.5, 1.6 | `target-table.md`・`moved-files.tsv` |
| GuardInventory | 場所か名前に頼るテストを並べる | 4.1 | `guards.toml` |
| GuardFixes | 見張りを、同じファイルを読む形に直す | 4.2, 4.3, 4.4, 4.5, 4.6 | 一覧の見張りのファイル |
| RefFixes | 古い道を直す | 5.1, 5.2, 5.3, 5.4, 5.6 | 「変えるファイル」の表 |
| StructureRule | 基準を残し、`structure.md` を実物に合わせる | 5.5, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | `.kiro/steering/structure.md` |
| LandingReport | 前後の数と確かめの結果を残す | 4.7, 6.1, 6.2, 6.3, 6.4, 6.6 | `landing-report.md` |

### MoverScript

呼び方は、リポジトリの根で `python -I .kiro/specs/crate-tangle-src-folders/src-folders.py <命令>`。根は `git rev-parse --show-toplevel` で決める。どの命令も `--root <フォルダ>`（読むソースの根）と `--guards-file <道>`（見張りの一覧）を取り、道具も一覧も無い `main` の写しを測れる。

**命令**

| 命令 | 入力 | 出力 |
|---|---|---|
| `plan` | 追跡中の `crates/*/src/**/*.rs` | `target-table.md`・`moved-files.tsv` |
| `apply <クレート>` | `moved-files.tsv`・`guards.toml` の `labels` | 移動と書き直しを済ませた作業ツリー。機械で決められなかった字の一覧（`target/src-folders/todo-<クレート>.txt`） |
| `refs [--write]` | `moved-files.tsv`・要件 5.1 の範囲 | 残っている古い道の一覧。`--write` では、指すファイルが 1 つに決まる物を直す |
| `snapshot <名> --guards old\|new [--guard-reads <出力のファイル>] [--deps <target のフォルダ>] [--tests <一覧のファイル>]` | 今の作業ツリー・`guards.toml` | `target/src-folders/<名>.json` |
| `compare <前> <後>` | 2 つの記録・`moved-files.tsv` | 食い違いの一覧。同じファイルは対応表で引き当てる。両方に在る欄だけを比べ、片方にしか無い欄の名前を必ず出す。`--all-fields` を付けると、片方だけの欄があれば終了コード 1（`before` と `after` の比べで使う） |
| `diffcheck <前のコミット>` | git の差分・`moved-files.tsv` | 道の字と整形のほかの差分の一覧 |

終了コードは、0 が成功、1 が食い違いか残りあり、2 が前提の違反。2 のときは、作業ツリーに何も書かない。

**`plan` の決まり**

1. コメントと文字列を除いて `mod` の宣言・`#[path]`・`#[cfg]` を拾い、`lib.rs`（無ければ `main.rs`）からたどって木を作る。同じファイルを `#[cfg]` で 2 回宣言していても 1 本と数える。
2. 先頭のモジュールごとに直下のファイルを数える。直下が 100 本以上のクレートの、4 本以上のかたまりを選ぶ。`moved-files.tsv` に行があるクレートは、分けた後に 100 本を切っていても対象のままにする。
3. 移す先は `src/<モジュール名>/`。先頭のファイルは `mod.rs`、ほかはもとの名前。
4. 次のどれかに当たるかたまりは動かさず、理由を `target-table.md` に書く（要件 1.4）。
   - 移す先に、大文字と小文字を区別しない比べで同じ名前がある。
   - 1 つのファイルが、2 つ以上の先頭のモジュールから届く。
   - `bindings*.rs` を子に持ち、残すと本番の宣言に `#[path]` が要る。
   - フォルダの名前が Windows の予約名（`con`・`aux` など）になる。
   - 移すと、本番の宣言に新しい `#[path]` が要る。
5. どこからも届かない直下のファイルは、動かさず一覧にする。
6. `moved-files.tsv` がすでにあれば、移し終えた行を残し、新しく要る行だけを足す。
7. リポジトリの根からの新しい道の最も長い物と、作業ツリーの根を足した字数を出す。260 字以上なら終了コード 2。

**`apply` の決まり**

- 始める前に、この spec のフォルダの外に未コミットの変更が無いこと、そのクレートの行がどれも「前の道だけがある」（これから移す）か「後の道だけがある」（移し終えた）であることを確かめる。違えば終了コード 2。移すのは前者だけ。
- 書き直しを全部メモリーの中で作り、書き直した後の相対の道が全部実物（移した後の場所）に届くことを確かめてから、`git mv` と書き込みをする。改行の形は変えない。
- 書き直すのは次の字だけである。
  1. `#[path]`・`include_str!`・`include_bytes!`・`include!` の相対の道。前の場所で実物に解き、対応表を通し、後の場所からの相対の道にする。動かない検体への道も含む。
  2. `crate_source!`・`crate_path` の道の引数。
  3. ソースのコメントと文字列の中の `crates/<クレート>/src/…` と `<クレート>/src/…`。
  4. `guards.toml` の `labels` に並べたファイルの、名簿と見出しの文字列。文字列の全体が、決めた書き方の古い道と一致する物だけ。
  5. D5 の、`lib.rs` の `#[path]` の行の削除。
- `src/draw.rs` のようにクレートの名前が無い道、`frame_*.rs` のような形、`{a,b}.rs` のような形は書き直さず、`todo` に出す。人が文を読んで直す。
- 最後に木を作り直し、モジュールの道と `mod` の公開の字が前と同じことを確かめる。違えば終了コード 1。

**`snapshot` が記録する物**

- クレートごとの直下の本数と、4 本以上のかたまりの一覧。
- モジュールの道の一覧（公開の字を含む）。
- `guards.toml` の条件で集めた、見張りごとのファイルの集まり。見張りを直すコミットの前は `--guards old`、後は `--guards new` で採る。
- `--guard-reads`: 書き換える見張りが実際に読んだ道（下の「読んだ道の書き出し」）。`guards.toml` の条件で集めた集まりとも突き合わせ、違えば終了コード 1。
- `--deps`: `<target>/debug/deps/*.d` に出る `crates/` のファイルの、クレートごとの和。`include_str!` で読む物も入る。
- `--tests`: `cargo test … -- --list` の出力から取った、クレートごとのテストの名前。

**`diffcheck` の決まり**: 移したファイルを前の道と突き合わせ、移していないファイルも同じに見る。空白と、閉じ括弧の直前のコンマを除いて比べる。残った違いが「対応表の前の道 → 後の道に当たる字」か「D5 の行の削除」なら通す。ほかは全部並べる。`#[path]`・`pub use` の追加は、ここで必ず出る。見張りのコミットは範囲に入れない。

**スクリプトの誤りを見つける方法**: `plan` の木を `--deps` のファイルの一覧と比べ、どちらか片方にしか無いファイルを 1 本ずつ説明する。加えて、クレートごとの型検査が、届かない道をその場で赤にする。

### TargetTable

`target-table.md` に次を書く。

- 測ったコミット。
- クレートごとの、今の直下の本数・切るフォルダの数・動かす本数・分けた後の直下の本数・最も多いフォルダとその本数（もとからのファイルを含む）。
- 切るフォルダごとの本数。
- 動かさないかたまりと理由、どこからも届かないファイル。
- D5 に当たるかたまり。中のファイルの名前の頭がフォルダの名前と合わないことを添える。
- 3 本のかたまりの一覧。あと 1 本で基準に届く所を、後の spec が見る。
- タスクの見積もり: `14 ＋ 対象のクレートの数`。30 を超えたら、ファイルを動かす前に止めて諮る（要件 1.6）。今の値なら 21。

### GuardInventory

**洗い出し方**: `crates/` の全部の `.rs` で、次の 4 つの形を rg で探す。

| 形 | 探す字 | 扱い |
|---|---|---|
| 埋め込み | `include_str!`・`include_bytes!`・`include!`・`crate_source!`・`crate_path` | 移すファイルに届く物を一覧に入れる |
| 列挙 | `read_dir`・`walk_workspace_sources`・`rust_sources_under` と、それらを呼ぶ関数 | 呼び手をたどり、対象のクレートの `src/` を歩く物を入れる |
| 名簿・例外表・見出し | `.rs` を含む文字列 | `moved-files.tsv` の前の道の全体か末尾と一致する物を入れる |
| 絞り込み | `.rs` のファイル名への `starts_with`・`ends_with`・`contains`・`==` | 列挙の見張りの中の物を入れる |

**`guards.toml` の形**

| 項目 | 中身 |
|---|---|
| `[[guard]]` の `id`・`file`・`test` | 見張りの名前・ファイル・テストの名前 |
| `kind` | `embed`・`walk`・`roster` |
| `rewrite` | 列挙か絞り込みを書き換えるか |
| `roots`・`old`・`new` | 歩く根と、書き換える前と後の条件（下のフォルダへ入るか・入れる道の正規表現・除く道の正規表現） |
| `keep` | D3 で名前を並べて読み続けるファイル |
| `violation` | わざとの違反の入れ方。列挙か名簿の突き合わせを書き換える見張りだけに書く |
| `[[labels]]` の `file`・`style`・`crate` | 名簿と見出しの書き方。`style` は `src`（`draw.rs`）・`crate-src`（`areka-session/alert.rs`）・`manifest`（`src/zorder_cue.rs`） |

**今の値（例）**: 埋め込みは 25 ファイル・166 か所。書き換える見張りは次の 10。中身は `research.md` の 4 章と 14 章。

| 直し | 見張り |
|---|---|
| 下まで歩く・相対の道を鍵にする | `areka-emo-text` の `lib.rs`（純粋層の名簿）・`draw_format_metrics_tests.rs`・`draw_line_store_tests.rs` |
| 見分けの名前で `zorder_` を探す | `areka-placement` の `test_support.rs`（areka-runtime の片割れも使う） |
| テストの除き方に見分けの名前を使う | `areka-runtime` の `frame_attach_tests.rs`・`areka-session` の `sylphya_spelling_tests.rs`・本体の `tick_gate_config_producers_tests.rs`・`session_end_deadline_body_tests.rs`・`update/worker_tests.rs`・log-capture-kit の `sync_send_guard_test.rs` |

`readonly_` のような前方一致は、`readonly/` を切ることになったときだけ、フォルダも当たる形へ直す。

### GuardFixes

見張りごとに、当てはまる形を使う。

| 今の形 | 直した後の形 |
|---|---|
| `read_dir` で直下だけを読む | 下のフォルダまで歩き、`/` 区切りの `src/` からの相対の道を集める |
| `name == "draw.rs"` | 先頭のモジュールの道が `draw` |
| `name.starts_with("draw")` | 相対の道の最初の区切りまでの字（`.rs` は除く）が `draw` で始まる。直下の `draw*.rs` も `draw/` の下も当たる |
| `name.starts_with("zorder_")` | 見分けの名前が `zorder_` で始まる |
| `name.ends_with("_tests.rs")`・`_test_support.rs`・`_support.rs`、`name.contains("test_support")` | 見分けの名前で同じ判定をする。`keep` のファイルは除かない |
| `name.ends_with("_test.rs")` | 変えない（D3） |

守ること:

- 見張りが禁じる語・許す件数・名簿の件数の定数（`PURE_SOURCES` の 122 など）を変えない。
- テストの関数を足さず、名前も変えない。較正（既知の正例が挙がることの確かめ）は、今ある判定の中で道だけ直す。
- 直す前と後で、今の配置での `compare` の食い違いが 0 件であること。D2 で外れるファイルが出たら `keep` に書き、見張りの中にも同じ名前を並べる。0 本なら並びを作らない。
- **読んだ道の書き出し**: `rewrite = true` の見張りの全部で、列挙と絞り込みを通ったファイルごとに `GUARD-READ <id> <道>` を出す行を一時的に足し、`-- --nocapture` で走らせて集める。直す前（`before`）・直した後（`guards`）・移した後（`after`）の 3 回採り、`snapshot --guard-reads` に渡して比べる。`guards.toml` は条件の写しなので、テストのコードの間違いは、これでしか見つからない。行は採るたびに消し、`crates/` に残っていないことを差分で確かめる。コミットしない。
- 移した後の `compare` では、欠けたファイルも増えたファイルも食い違いとして直す（要件 4.3 は「同じ」を求める）。

### RefFixes

- **書き換え**: `refs --write` で、クレートの名前が付いた道を対応表のとおりに直す。残りの一覧は 1 件ずつ読む。クレートが文から決まる `src/draw.rs` のような道は直す。
- **残す物**: 過去の版や当時の様子を述べる文の道。`landing-report.md` に、ファイル・行・理由を書く。
- **範囲の外**: 決め 7 の過去の記録。`refs` の除外の表に並べる。
- **終わりの条件**: `refs` の一覧が、残す物と 1 対 1 で合う。行番号の付いた道（`frame.rs:41`）は、道だけを直し、番号には触らない。
- リポジトリの直下の `README.md` は要件 5.1 の範囲の外だが、`refs` は一覧にだけ出す。今は対象の道が 1 つも無い。
- `doc/ukadoc-coverage/` を直したら、`ukadoc-survey` のテストを回す。

### StructureRule

`Unit Tests` の節の後、`### Component Naming Conventions` の前に、次の文をそのまま足す。「当てはまるクレート」の並びだけは、`target-table.md` の対象に合わせて書き直す。

```markdown
#### `src/` のフォルダの切り方

- **かたまり**: `lib.rs`（無ければ `main.rs`）が宣言するモジュール 1 つと、そこから `mod` でたどって届くファイルのうち、`src/` の直下にある物。本番もテストも支えも数える。接頭辞では数えない（`balloon_limit` と `balloon_lock` は別のかたまり）。`lib.rs` が直に宣言するテストも、1 つのかたまりとして数える。
- **切る基準**: かたまりが 4 本以上になったら、全部を `src/<モジュール名>/` へ移す。ファイルを足して 4 本以上にした spec が、その spec の中で切る。
- **形**: 先頭のモジュールは `<モジュール名>/mod.rs`。ほかのファイルの名前は変えない。道を保つための `pub use` も、本番の宣言の `#[path]` も足さない。この基準で切るのは `src/` の直下だけで、フォルダの中の本数には当てない。中のファイルが大きくなったときは「モジュール分割パターン」で分けてよい。
- **直下に残す物**: `lib.rs`・`main.rs`・`bindings*.rs`・3 本以下のかたまり。
- **当てはまるクレート**: areka-runtime・areka-emo-text・areka-placement・areka-session・areka-seriko・areka-emo-compose・areka-emo-present と、直下のファイルが 100 本以上になったクレート。
- テストの名前（`<stem>_<モジュール名>.rs`）と 1 ファイル 1,000 行の目安は、フォルダの中でもそのまま使う。
- **ソースの字面を読むテスト**は、下のフォルダまで歩き、`src/` からの相対の道で見分ける。ファイル名だけで集めると、`mod.rs` が 1 件に重なる。テストを `_tests`・`_test_support` の末尾で除くときは、`mod.rs` なら親のフォルダの名前を見る。`_test` の末尾では親を見ない（wintf の `hit_test/` は本番）。
- 古い道から今の道を引くときは、`.kiro/specs/crate-tangle-src-folders/moved-files.tsv` を見る。
```

最後の行の道は、`/kiro-complete` の参照の直しで `completed/` の下へ変わる。

合わせて直す所（着手するときに、`refs` の一覧と、先頭のモジュールの名前の検索で作り直す）:

| 今の文 | 直し方 |
|---|---|
| 「モジュール分割パターン」 | 上の節を指す 1 文を足す |
| 「ファサード形式も可」の、`foo.rs` を残す説明と代表例 | 代表例を `follow/mod.rs`・`frame/mod.rs` にし、「上の節が当てはまるクレートでは、ファサードも `foo/mod.rs` に置く」を足す |
| `Unit Tests` の節の実在例（`viewbox.rs` など） | 分けた後の道に直す |
| areka-placement・areka-runtime・areka-session・areka-emo-text などの節の、ファイルの一覧と置き場の説明 | 分けた後の形に直す。`src/*.rs` を突き合わせる検査の説明も「`src/` の下の全部」に直す |

### LandingReport

`landing-report.md` は最初のタスクで作り、測った値・確かめの結果・残した理由を、分かった時にその場で書き足す。最後に次を揃え、PR の本文にも要点を載せる。

1. `crate-survey` の要約（前の値との差つき）と、クレートごとの `src_root` の合計・本番・テストの前・後・差。
2. `snapshot` の直下の数と `src_root.total` の突き合わせ。2 つの数が違えば、訳が分かるまでファイルを動かさない。
3. 100 本以上残ったクレートと理由（要件 6.3）。基準は変えない。
4. 下の「確かめ」の結果と、わざとの違反で赤になった見張りの一覧。
5. 残した古い道と理由。

#### `crate-survey` の使い方

リポジトリの根で次を回す。

| 時 | 命令 |
|---|---|
| 着手したとき（ファイルを変える前） | `cargo run -p crate-survey -- measure --out target/crate-survey/before.json` |
| 見張りを直し終えたとき | `cargo run -p crate-survey -- measure --baseline target/crate-survey/before.json --out target/crate-survey/guards.json` |
| クレートを 1 つ移すごと | `cargo run -p crate-survey -- measure --baseline target/crate-survey/guards.json` |
| 移し終えた後（報告に載せる差） | `cargo run -p crate-survey -- measure --baseline target/crate-survey/before.json` |
| 許す値の表を直した後 | `cargo run -p crate-survey -- gate` |

結果は `target/crate-survey/survey.json` の `diff` で見る。差の鍵はモジュールの道と名前で、ファイルの道を含まない。この spec はモジュールの道を変えないので、次のとおりになる。

| 欄 | あるべき形 | 違ったとき |
|---|---|---|
| `moved` | 0 件 | モジュールの道が変わっている（要件 3.1 に反する）。移す前へ戻す |
| `added`・`removed` | 0 件 | 再公開・`use`・口・依存・テストの木のどれかが増減した。移す前へ戻す。例外は、切ったフォルダの名前が `<クレート名>_tests` の形で、道具がテストの木と数えた場合。訳を報告に書く |
| `changed` | 区分 `crate` の、対象のクレートの `src/` の直下の数（合計・本番・テスト）だけ。`src/` の直下の合計の減りを足すと、`moved-files.tsv` のうち移し終えたクレートの行数と同じ | 区分 `test_tree` の行数は、折り返しで増えた分と、見張りの直しで増減した分（`before.json` との比べのときだけ）を認め、報告に書く。ほかは移す前へ戻す |
| `totals` | `src_root_files_prod`・`src_root_files_test` が減り、`test_tree_lines` が折り返しと見張りの直しの分だけ動きうる。ほかの差は 0 | 同じ |

`unlinked_files` は差に出ないので、2 つの細部のファイルを直に比べ、同じであることを見る。`prefix_groups` は数え方が違うので、比べに使わない。

**許す値の表の行**: 対象のクレートごとに 1 行。`max` は移し終えた後の `src_root.total`（下は今の値の例）。`class` は付けない（付けると表の誤りになる）。

```toml
[[limit]]
metric = "src_root_files"
crate = "areka-runtime"
max = 88
reason = "4 本以上のかたまりをフォルダに分けた後の本数（crate-tangle-src-folders）。3 本以下のかたまりが増えて超えるときは、structure.md の「src/ のフォルダの切り方」を確かめて上げる"
```

- 表は 0 行で着地するので、行が無ければ足す（要件 6.4）。
- 同じ `metric` と `crate` の行がすでにあれば、足さずに `max` を下げ、`reason` を書き直す（重なりは表の誤りになる）。
- `gate` は終了コード 0 で、足した行に `OVER` も `LOWER` も出ない。
- 折り返しか見張りの直しのせいで `crate-tangle-tests-home` の `test_tree_lines` の行が `OVER` になったら、増えた行数の全部がその 2 つだと示せたときだけ、その分だけ上げ、`reason` に書き足す。示せなければ上げない。
- 門は `tools/test-all.ps1` に入らない。手で回す。

実物の道具の命令や欄がこの節と違っていたら、`doc/crate-survey.md` に合わせる。直下の数を出さない場合は、`snapshot` の数を並べ、「この spec のスクリプトで数えた」と報告に書く。

## コミットと確かめ

| 順 | コミット | そのコミットの前に通すもの |
|---|---|---|
| 1 | 道具・表・一覧（`.kiro/specs/crate-tangle-src-folders/` だけ） | `plan` が 0・見積もりが 30 以下・`src_root.total` と直下の数が一致 |
| 2 | 見張りの直し（分けてよい） | 各コミットの前に ⓐ と直したクレートのテスト。最初の移動の前に `compare before guards` が 0 件（読んだ道を含む） |
| 3〜 | クレートごとの移動（1 クレート 1 コミット） | `apply` → `cargo fmt --all` → `todo` の直し → ⓐ・`diffcheck`（1 つ前のコミットから）・今の `snapshot` と `guards` の `compare`・`crate-survey` の差・ⓑ |
| 次 | 道具と文書の道 | `refs` の残りが報告と一致・`ukadoc-survey` と log-capture-kit のテスト |
| 最後 | `structure.md`・`limits.toml`・`landing-report.md` | 下の「移し終えた後の 1 回」が全部済んでいる・`gate` が 0・`crate-survey` のテスト |

表の行は段を表す。1 コミットに限るのは、クレートごとの移動だけである。

- **ⓐ**: `cargo check --workspace --all-targets` と `cargo fmt --all -- --check`。これで、どのコミットでもビルドできることを示す（要件 6.5）。
- **ⓑ**: 移したクレート・ソースを書き直したほかのクレート・log-capture-kit のテスト。

**着手したときに 1 回**（`before` の記録）:

1. `cargo check --workspace --all-targets --target-dir target\src-folders\before`。別のフォルダにするのは、古い `.d` が混ざらないようにするため。
2. 対象のクレートと、一覧の見張りがあるクレートで `cargo test -p … -- --list`。
3. `crate-survey` の `measure --out target/crate-survey/before.json`。
4. `snapshot before --guards old --guard-reads … --deps … --tests …`。見張りを直したら `snapshot guards --guards new --guard-reads …` を採る。

**移し終えた後の 1 回**:

1. 同じ採り方で `snapshot after --guards new --guard-reads …` を採り（`--target-dir target\src-folders\after`）、`compare before after --all-fields` が 0 件。`plan` を回し直し、4 本以上のかたまりが、理由を書いた物のほかに残っていないこと。
2. **わざとの違反**: `rewrite = true` のうち、列挙の仕方か名簿の突き合わせを書き換えた見張り（今の値なら 4 つ。`guards.toml` に `violation` がある物）に、移した先のフォルダの中で違反を 1 つずつ入れ、まとめて 1 回、`--no-fail-fast` でテストを回す（付けないと、最初の赤で残りが走らない）。入れる語はコンパイルが通る形にし、見張りが読み飛ばすコメントの中には置かない。見張りが全部赤になることを見る。名簿と突き合わせる見張りには、名簿に無い空のファイルを `draw/` などに置く。`zorder_` の名簿では、名簿に無い `zorder_probe/mod.rs` を置く（`zorder_x.rs` は直す前の形でも捕まるので、確かめにならない）。絞り込みだけを直した見張りは、もともと下のフォルダまで歩くので、違反では誤りが見えない。こちらは読んだ道の比べで示す。禁じる語を探す見張りには、移した本番のファイルに語を 1 つ足す。
3. 違反を全部戻し、`crates/` に、直した見張りのほかの変更が無いことを確かめる。違反はコミットしない。
4. 違反を戻した状態で、`guards.toml` の見張りの全部（書き換えていない物も。wintf の `format_tests.rs` など）のテストを 1 回回し、緑を確かめる。
5. 途中で見張りを直したら、1 の `after` を採り直して比べ、ⓐ をもう一度通す。
6. `crate-survey` の `measure --baseline target/crate-survey/before.json` を回し、差の表のとおりか確かめ、数を報告に書く。

**全体テスト**は、ここでは回さない（D8）。`/kiro-validate-impl` も、`workflow.md` のとおり触ったクレートのテストと型検査だけを回す。

## 止める条件と戻し方

| 起きたこと | すること |
|---|---|
| 先に着地するはずの 3 本のどれかが `completed/` に無い、または `crate-survey` が走らない | 始めない。開発者に報告する |
| 見積もりが 30 タスクを超える | ファイルを動かす前に止め、クレートの組で spec を分ける案を諮る |
| 見張りの直しで、今の配置の集まりが変わる | 移動へ進まない。`keep` か条件を直す。それでも揃わなければ報告する |
| 移したクレートで型検査・`diffcheck`・`compare` が合わない | 続けて直さず、`git restore --source=HEAD --staged --worktree -- crates` で移す前へ戻し、スクリプトか一覧を直して `apply` からやり直す |
| テストが赤になり、訳が道の字でも見張りの読み方でもない | 止めて報告する。テストの中身や許す件数を変えて緑にしない |
| わざとの違反で赤にならない見張りがある | その見張りは移した先を読めていない。直し、同じ違反で赤になるまで着地しない |
| 折り返しで 1,000 行を超えたファイルがある | 分割は範囲の外なので、ファイルと行数を報告して諮る |
| 分けても 100 本以上残る | 残った数と理由を報告する。基準は変えない |
| 途中で `main` が進んだ | 取り込んで `plan` を回す。`moved-files.tsv` に差が出たクレートだけ、足りないファイルを移すコミットを足す。見張りの一覧も作り直す。`before` の記録は、取り込んだ `main` を `git worktree add --detach` で `target/` の下へ出し（測るためだけの一時の写しで、ブランチは作らない）、`--root` と `--guards-file` を付けて採り直し、終わったら消す |

着地の前なら、コミットごとに `git revert` で戻せる。着地の後は、squash の 1 コミットを revert する。上に別の変更が載った後は、revert せずに前へ直す。

## Windows でしか測れない値

タスクの先頭（着手したときの 1 回と、最初の移動のコミット）で測る。

| 値 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 7 クレートと本体のテストの赤と緑（`research.md` の 4.3 はコードを読んだ見込み） | 見張りと道の字を直せば全部緑 | `guards.toml` に見張りを足し、GuardFixes の形を当てる |
| `.d` に `include_str!` の道が出る形（`\` 区切り・絶対の道） | 区切りを直せば Linux と同じに読める | `snapshot --deps` の道の揃え方 |
| 作業ツリーの根を足した道の長さ | 260 字未満（新しい道は最長 91 字） | `plan` が止まる。短い根のワークツリーで行う |
| `crate-survey` の実物の命令・欄の名前・Windows での動き | `crate-tangle-survey` の設計のとおり | 「`crate-survey` の使い方」の節の命令と欄 |
| 上流の 2 本が着地した後のかたまりと見張り | 決まりはそのまま使え、一覧だけが変わる | `plan` と洗い出しをやり直す。決まりで扱えない形が出たら止めて報告する |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces・手順 |
|---|---|---|---|
| 1.1 | 着手の時の `main` で表を作る | MoverScript, TargetTable | `plan` |
| 1.2 | 100 本以上を全部対象にする | MoverScript | `plan` の 2 |
| 1.3 | 今の値を表の代わりにしない | TargetTable | 「実装の時期」・`plan` |
| 1.4 | 分けられないかたまりは理由を書く | MoverScript, TargetTable | `plan` の 4 |
| 1.5 | クレートごとの数を示す | TargetTable | `target-table.md` |
| 1.6 | 30 タスクを超えたら諮る | TargetTable | 止める条件 |
| 2.1 | 4 本以上はフォルダへ | MoverScript | `plan` の 2・3、D5 |
| 2.2 | 3 本以下は残す | MoverScript | `plan` の 2 |
| 2.3 | `mod` の宣言で決める | MoverScript | `plan` の 1 |
| 2.4 | 先頭は `mod.rs`、ほかは同じ名前 | MoverScript | `plan` の 3、D5 |
| 2.5 | 今あるフォルダへ移す | MoverScript | `plan` の 3 |
| 2.6 | 上書きしない | MoverScript | `plan` の 4・`apply` の前提 |
| 2.7 | `lib.rs`・`main.rs`・`bindings*.rs` は残す | MoverScript | `plan` の 4 |
| 2.8 | 直に宣言するテストも数える | MoverScript | `plan` の 1・2 |
| 2.9 | 4 本以上を直下に残さない | MoverScript | 移し終えた後の 1 |
| 3.1 | 道と公開の範囲を保つ | MoverScript | `apply` の最後・`compare` |
| 3.2 | 使う側の `use` を変えない | MoverScript | `diffcheck` |
| 3.3 | `pub use` を足さない | MoverScript | `diffcheck` |
| 3.4 | 本番に `#[path]` を足さない | MoverScript | `plan` の 4・`diffcheck` |
| 3.5 | 記録の出所の名前を保つ | MoverScript | モジュールの道の `compare` |
| 3.6 | 差分は道の字と折り返しだけ | MoverScript | `apply` の書き直しの範囲 |
| 3.7 | 差分が無いことを示す | MoverScript | `diffcheck` |
| 4.1 | 場所か名前に頼るテストの一覧 | GuardInventory | 洗い出し方・`guards.toml` |
| 4.2 | 1 本も欠かさず読む | GuardFixes | 読んだ道の `compare`・わざとの違反 |
| 4.3 | 集まりが同じと示す | GuardFixes | 読んだ道と見張りごとの `compare`・`.d` の比べ |
| 4.4 | 直下だけの列挙を直す | GuardFixes | D1 |
| 4.5 | `mod.rs` を見分ける | GuardFixes | D2・D3 |
| 4.6 | 禁じる物と件数を緩めない | GuardFixes | 守ること |
| 4.7 | テストの名前が同じ | LandingReport | `snapshot --tests`・`compare` |
| 5.1 | 古い道を直す | RefFixes | `apply` の 3・4、`refs --write` |
| 5.2 | 過去の記録は直さない | RefFixes | `refs` の除外の表 |
| 5.3 | 残りが無いと示す | RefFixes | `refs` |
| 5.4 | 当時を述べる文は残す | RefFixes | 残す物・報告 |
| 5.5 | `structure.md` の名前だけの参照 | StructureRule | 合わせて直す所 |
| 5.6 | 文書の中身を変えない | RefFixes | 道の字だけを直す |
| 6.1 | 道具で前後を比べる | LandingReport | `crate-survey` の使い方 |
| 6.2 | 直下を 100 本未満に | LandingReport | `target-table.md`・`src_root.total` |
| 6.3 | 残ったら報告する | LandingReport | 止める条件 |
| 6.4 | 許す値の行を足すか下げる | LandingReport | 許す値の表の行 |
| 6.5 | クレートごとのコミット・毎回ビルド | MoverScript | コミットと確かめ ⓐ |
| 6.6 | 全体テストの後に完了を報告 | LandingReport | D8・`/kiro-complete` |
| 7.1 | 基準を書く | StructureRule | 足す文 |
| 7.2 | 当てはまるクレート | StructureRule | 足す文 |
| 7.3 | 4 本にした spec が切る | StructureRule | 足す文 |
| 7.4 | 名前と 1,000 行の決まり | StructureRule | 足す文 |
| 7.5 | 字面を読むテストの書き方 | StructureRule | 足す文 |
| 7.6 | 既存の節を合わせる | StructureRule | 合わせて直す所 |

## Testing Strategy

新しいテストは足さない（要件 4.7）。確かめは「コミットと確かめ」の表のとおりで、何が何を示すかは次のとおり。

| 手段 | 示すこと | 示せないこと |
|---|---|---|
| 型検査 | `mod`・`#[path]`・`include_str!` が全部届く | 走るときの列挙 |
| `.d` の比べ | コンパイルのときに読むファイルが、クレートごとに同じ | テストごとの内訳 |
| 見張りごとの集まりの比べ | 欠けと増えの両方 | `guards.toml` に写した条件の間違い（次の行が補う） |
| 読んだ道の書き出しの比べ | 書き換えた見張りのコードが、前後で本当に同じファイルを読む | 書き換えていない見張り（道の字を直すだけなので、`.d` と集まりの比べで足りる） |
| わざとの違反 | 列挙か名簿を書き換えた見張りが、移した先の違反で赤になる | 絞り込みだけを直した見張り（読んだ道の比べが示す） |
| `crate-survey` の差 | モジュールの道・再公開・`use`・依存が動いていない（この spec のスクリプトとは別の読み手で確かめる） | 道具が数えない物（式の中の道など） |
| テストの名前の比べ | 増減も改名も無い | 中身が同じこと（`diffcheck` が示す） |
| `/kiro-complete` の全体テスト | Windows での全部のテスト・整形・配布の段 | — |

## 設計の話し合いで決めたこと

2026-12-23 に 5 件とも推奨案で確定した。検証の報告は `design-validation.md`。

1. 見張りが同じファイルを読むことは、読んだ道の書き出しを 3 回比べて示す。わざとの違反は、列挙か名簿の突き合わせを書き換えた見張りに入れる。
2. `structure.md` の基準は `src/` の直下だけに当て、フォルダの中を後で分けることは妨げない。
3. D3 のとおり、`placement_tests/mod.rs` などのテストの宣言だけのファイルも読み続ける。フォルダが無くなれば、並びも要らなくなる。
4. 許す値の表に対象のクレートの行が無ければ足す。
5. D5 で移したファイルは改名せず、名前の頭が合わないことを `target-table.md` に書く。
