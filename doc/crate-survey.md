# クレートの構成の調べ `crate-survey`

`crate-survey`（`crates/crate-survey/`）は、ワークスペースのクレートの構成（依存・型の入口・上向きの口・テストの置き場・`src/` の直下）を数える開発の道具である。前に測った値との差を出し、許す値の表（`crates/crate-survey/limits.toml`）の上限を超えていないかを確かめる。

ソースは字面で読む。コンパイルもネットワークも使わず、`cargo metadata --no-deps --offline` のほかに子のプロセスを起こさない。書くのは細部のファイルだけである。areka の実行時コードからは参照せず、配布物にも crates.io にも出さない。

## 回し方

どのコマンドもワークスペースの中のフォルダで打つ。

```
cargo run -p crate-survey -- --help
cargo run -p crate-survey -- measure
cargo run -p crate-survey -- measure --out target/crate-survey/before.json
cargo run -p crate-survey -- measure --baseline target/crate-survey/before.json
cargo run -p crate-survey -- gate
```

| 副手続き | すること | 引数と、省いたときの値 |
|---|---|---|
| `measure` | 測って、細部のファイル（JSON）を書き、要約を出す | `--out <path>`：細部のファイルの出力先。省くと `<ワークスペースの根>/target/crate-survey/survey.json`<br>`--baseline <path>`：比べる相手の、前の細部のファイル。省くと差を出さない |
| `gate` | 測り直して、許す値の表と比べる。ファイルは書かない | `--limits <path>`：許す値の表。省くと `<ワークスペースの根>/crates/crate-survey/limits.toml` |
| `--help` | 使い方を出す | なし |

- 引数のパスは相対で書くと今のフォルダから読む。`CARGO_TARGET_DIR` を設定していても、出力先の省略時の値は変わらない。
- 同じ引数を 2 回書く・値を省く・知らない引数を書く・副手続きを省くと、使い方の誤りになる。`--out=path` の形、`-h`、`measure --help` は受け付けない。`--` で始まる語は引数の値とみなさない。
- 端末に出る文は英語の ASCII だけである。
- `gate` は全体テスト（`tools/test-all.ps1`）の段に入っていない。手で回す。

| 終了コード | 意味 |
|---|---|
| 0 | 成功（`--help` を含む） |
| 1 | 上限を超えた行がある（`gate`） |
| 2 | 使い方の誤り |
| 3 | 計測か表の誤り。ソースが読めない・`mod` の指すファイルが無い・通常の依存が輪になっている・前の値のファイルが使えない・表が誤っている・細部のファイルを書けない、など |

終了コードが 3 のときは、標準出力に数を出さず、細部のファイルも書き換えない。ただし、`measure` が標準出力に書けずに失敗したときは、細部のファイルは書き終わっている。

## 要約と細部のファイル

`measure` の要約は 19 行で、15 個の数と、差の件数（`diff entries:`）と、細部のファイルの場所（`detail:`）を出す。`--baseline` を渡すと、今の値（`now`）の右に前の値（`before`）と差（`diff`）の欄が増える。

細部のファイルは次の欄を持つ。一覧は決まった順に並び、パスはワークスペースの根からの `/` 区切りで書く。同じソースを 2 回測ると、同じバイトになる。

| 欄 | 中身 |
|---|---|
| `format_version` | ファイルの形の版（今は 1） |
| `totals` | 要約の 15 個の数 |
| `crates` | クレートごとの段・依存・重複・通常でない依存・feature の連鎖・再公開の数・口の数・`src/` の直下の数と接頭辞 |
| `dependencies` | 依存する側と相手の組ごとの、種類・重複かどうか・相手の名前を書いているファイルの数・有効にする feature |
| `reexports` | 再公開 1 件ずつの、場所・名前・引いた道（`route`）・持ち主 |
| `items` | 再公開されている項目ごとの、引く道と、道ごとのファイルの数 |
| `undecided` | 決められない `use` の場所と理由 |
| `hook_bundles` | 口の束ごとの、場所と口の名前 |
| `test_trees` | 持ち主でないクレートにあるテストの木と、その中のファイルが名指すクレート |
| `unlinked_files` | どのモジュールの木にも入らないファイル |
| `diff` | 前の値との差（`--baseline` を渡したときだけ） |

クレートそのものの再公開（`pub use other_crate;` の形）は、項目の手前に道が無いので、`reexports` の `route` が空になる。

## 数の定義

### 本番とテスト

- クレートの直下の `tests/`・`examples/`・`benches/` の下のファイルと、そこからしか届かないファイルと、`#[cfg(test)]` などのテストの条件を通らないと届かないファイルは、テストに数える。ほかは本番に数える。
- テストの条件かどうかは `test` と `feature = "test-support"` を偽、ほかの条件を「不明」と置いて計算する。結果が偽になる部分がテストである（例：`all(test, windows)` はテスト、`not(test)`・`windows`・`any(test, windows)` は本番）。
- 本番のファイルの中でも、テストの条件が付いた部分はテストに数える。
- どのモジュールの木にも入らないファイルは本番として `unlinked_files` に出し、中の `use` と口は数えない。
- `#[path]` で 2 つの木が共有するファイルは 1 回だけ数える。

### 要約の 15 個の数

| 数 | 定義 |
|---|---|
| `crates` | ワークスペースのクレートの数。入れ子の別のワークスペースは入らない |
| `dep_levels` | 段の数。段は、そのクレートから通常の内部依存をたどれる最も長い回数（依存が無ければ 0）で、`dep_levels` は最大の段に 1 を足した値 |
| `internal_deps` | 通常の内部依存の数（全クレートの和）。開発用・ビルド用・任意の依存は入らない。ターゲットの条件が付いた依存は入る |
| `redundant_deps` | 通常の内部依存のうち、別の直接の依存を通しても届く相手の数 |
| `reexports_prod` | 本番の再公開の数。再公開は、`pub use` のうち先頭がワークスペースの中の別のクレートを指すもの。波かっこは項目ごとに 1 件、`*` は 1 件。公開でないモジュールの中のものも数える |
| `reexports_test` | テストの再公開の数 |
| `reexported_items` | 再公開されている項目の数。次の 3 つを合わせ、同じ項目は 1 つにする。① 再公開が名指す項目、② 再公開の `*` が出す項目、③ 別のパッケージの `use` が持ち主でないクレートの道から引く項目（持ち主がワークスペースのクレートのもの） |
| `non_owner_route_items` | `reexported_items` のうち、持ち主でないクレートから始まる道で 1 つ以上のファイルが引いている項目の数（本番とテストのどちらでも） |
| `undecided_uses` | 別のクレートを引く `use` のうち、`*` のものと、字面の走査では先を決められないものの数（本番とテストの和） |
| `hook_bundles` | 口の束の数。束は、口を 1 つ以上持つ本番の `Resource` の構造体（`derive` か `impl Resource for`） |
| `hooks` | 口の数。口は、束のテストでないフィールドのうち、型が関数ポインタかクロージャの箱（`Box<dyn Fn…>` など）のもの。`Option`・`Vec`・`Arc` などの包みと、型の別名（ほかのクレートの別名を含む）を通しても数える。関数を運ぶ列の端（`mpsc::Receiver` など）は数えない |
| `test_trees` | 持ち主でないクレートにあるテストの木の数。木は、`src/` の下の `<名>_tests` というフォルダで、`<名>`（`_` は `-` に直す）か `areka-<名>` が別のクレートの名前のもの（両方在れば `<名>` を採り、それが置き場のクレート自身なら数えない）。入れ子の木のファイルは内側だけで数える |
| `test_tree_lines` | 上の木の中の `.rs` の行数（コメントと空行を含む） |
| `src_root_files_prod` | 各クレートの `src/` の直下の `.rs` のうち、本番のファイルの数（`lib.rs`・`main.rs` を含む） |
| `src_root_files_test` | 同じく、テストのファイルの数 |

### 項目と道

- 項目は「持ち主 + 定義しているモジュールの道 + 名前」で見分ける。名前が同じでも持ち主が違えば別の項目である。持ち主はパッケージの名前で書く。
- 道は `use` の先頭のクレートから項目の名前の手前まで（例：`areka_sakura::contract`）で、ソースの中のクレート名で書く。`as` で付けた名前は使わず、元の名前の項目に数える。
- 同じパッケージの `tests/` や `examples/` が自分のライブラリを引く `use` は数えない。

## 数えないもの

次のものは数に入らない。

- `use` を使わず、式や型の中に直接書いた道（項目を引く道には数えない。`dependencies` の、相手の名前を書いているファイルの数には入る）。
- 口の束が上の層と下の層のどちらを呼ぶか（判定しない）。
- `Resource` の中の別の構造体が持つ関数。
- `Component` の構造体が持つ関数（例：wintf の `OnCloseRequest`）。
- `Resource` を付けずに `insert_non_send` で入れる構造体が持つ関数。
- 独自のトレイトの箱（`Box<dyn 自前のトレイト>`）と、型の引数で受けるクロージャ。
- マクロで作る構造体と、マクロが作る `use`。
- 関数の中に書いた構造体と `impl`、マクロの引数の中の項目。
- `include!` で取り込むソース。
- `pub extern crate` と、ワークスペースの外のクレートを直接引く `pub use`（例：`pub use bevy_ecs::…`）。
- `use` の `*` が引く道（`undecided` に出るだけで、`items` の道には入らない）。
- 項目の中のもの（列挙型の中身など）の再公開は、再公開には 1 件に数えるが、項目と道には数えない。

口の数が減っても、数えない形へ移しただけのことがある。口を減らした spec は移した先も報告に書く。

## 知っている限界

数が実際と違いうる形は次のとおりである。

- 名前の解決は `rustc` と同じではない。同じ名前をクレート・モジュール・値の 2 つ以上が持つ所、`*` で入った型と名指しで入れたモジュールが同じ名前の所、200 段を超える再公開、根でないモジュールの中の `extern crate x as y;` は、違う答えになりうる。`pub(super)` はクレートの全体から見えるものとして扱う。
- 式の中の `::名前::…`（先頭が `::`）は、同じ名前の自分のモジュールと区別しない。
- 型の引数の既定値にだけ関数が在る別名と、別名に書いた `impl Resource for` は、口に数えずに見落とす。
- 構造体の型の引数と同じ名前の別名が同じモジュールに在ると、口に数えてしまう。
- 同じ名前の構造体が `cfg` の違いで 2 つ在ると、束も 2 つになる。
- 同じ相手への依存を、同じ種類で 2 行に分けて別の名前に付け替えると、初めの名前だけを使う。

`cfg_attr` の中に `path` を書いたソースは扱えず、計測の失敗（終了コード 3）になる。

## 前の値との差

`measure --baseline <前の細部のファイル>` は、要約に前の値と差の欄を足し、細部のファイルの `diff` に次を書く。差があっても終了コードは変わらない。

- `totals`：要約の 15 個の数の、前の値・今の値・差。変わらない数も出す。
- `changed`：値の変わった欄。
- `added`・`removed`：片方だけに在るもの。
- `moved`：モジュールだけを移した再公開・項目・口の束。同じクレートの中で 1 対 1 に組めるものだけを出し、組めないものは `added` と `removed` に残る。

行番号が変わっただけでは差にならない。再公開・項目・口の束は、ファイルの場所でなくモジュールの道で比べるので、モジュールの名前が変わると `moved` などに出る。前の値のファイルは開発者が場所を指定する（リポジトリには入れない）。版の違うファイルは使えないので、道具の版が上がったら前の値を測り直す。

## 許す値の表と門

`gate` は `limits.toml` の行ごとに、今の値と上限（`max`）を比べる。表に行が無ければ何も比べずに成功する。道具は表を書き換えないので、行は人が足し、直し、消す。

### 行の足し方

`version = 1` の下に `[[limit]]` を足す。どの行にも `metric`・`max`（0 以上の整数）・`reason`（空にしない）を書く。次は書き方の例である。`max` には、自分で測った値をもとに決めた上限を書く。

```toml
version = 1

[[limit]]
metric = "non_owner_routes"
crate = "areka-talk"
item = "TalkId"
class = "all"
max = 0
reason = "持ち主から引く形に揃えた"

[[limit]]
metric = "hooks"
crate = "areka-placement"
bundle = "GhostSeatForgetters"
max = 1
reason = "口の束を広げない"

[[limit]]
metric = "dep_edge"
crate = "areka-talk"
to = "areka"
kind = "normal"
max = 0
reason = "下の層から本体を引かない"
```

### 数の名前と鍵

| `metric` | 鍵 | 今の値 |
|---|---|---|
| `internal_deps` | `crate`（省くと全体） | 通常の内部依存の数 |
| `redundant_deps` | `crate`（省くと全体） | 重複した依存の数 |
| `dep_level` | `crate` | 依存の段 |
| `dep_edge` | `crate`・`to`・`kind` | その依存が在れば 1、無ければ 0 |
| `reexports` | `crate`（省くと全体）・`class` | 再公開の数 |
| `non_owner_routes` | `crate`（持ち主）・`item`・`class` | 持ち主でないクレートから始まる道の数 |
| `hooks` | `crate`（省くと全体）・`bundle`（`crate` が要る） | 口の数 |
| `test_tree_lines` | `crate`・`tree`（2 つとも書くか、2 つとも省く。省くと全体） | テストの木の行数 |
| `src_root_files` | `crate` | `src/` の直下の `.rs` の数（本番とテストの和） |

- `crate` と `to` にはパッケージの名前を書く。
- `class` は `prod`・`test`・`all` のどれかで、`reexports` と `non_owner_routes` では必ず書く。`all` は、`reexports` では本番とテストの和、`non_owner_routes` では違う道の数である。
- `kind` は `normal`・`dev`・`build`・`optional` のどれか。
- `item` と `bundle` には名前だけを書く。同じクレートに同じ名前のものが何個かあれば、値を足す。クレートそのものの再公開では、`item` にソースの中のクレート名（`-` でなく `_`）を書く。
- `tree` はクレートのフォルダからの相対パス（例：`src/runtime_tests`）で、`crate` はその木が置いてあるクレートである。
- 持ち主がワークスペースの外の項目は `crate` に書けない。`reexports` の行で見張る。
- `use` の `*` は `non_owner_routes` に出ない。`non_owner_routes` の行は `reexports` の行と組にする。

表が読めない・`version` が 1 でない・知らない欄や `metric` がある・要る鍵が無い・その数に使えない鍵がある・`reason` が空・`max` が 0 以上の整数でない・`class` か `kind` の値が上の一覧に無い・同じ数と鍵の行が 2 つある・ワークスペースに無いクレートを書いた、のどれかに当たると、終了コード 3 になる。

### 結果の読み方

上限と同じ行は、`ABSENT` に当たるときだけ出る。`LOWER` と `ABSENT` の両方に当たる行は両方に出る。次は出力の例である。

```
OVER   hooks crate=areka-placement bundle=GhostSeatForgetters max=1 now=2
LOWER  redundant_deps crate=areka max=16 now=12
ABSENT non_owner_routes crate=areka-talk item=TalkID class=all max=0 now=0
gate: 3 limits, 1 over, 1 can be lowered, 1 not in source
```

| 表示 | 意味 | すること | 終了コード |
|---|---|---|---|
| `OVER` | 今の値が上限を超えた | 増えた所を直す。上限を上げると決めたときは、`max` と `reason` を書き直す | 1 |
| `LOWER` | 今の値が上限より小さい | `max` を今の値に下げる | 変えない |
| `ABSENT` | 行が名指す `item`・`bundle`・`tree` が今のソースに無い | 綴りを確かめる。整理で消したのなら、行を残すか消すかを決める | 変えない |

見張りをやめるときは、その `[[limit]]` の行のまとまりを消す。`reason` は端末に出ないので、表で読む。

## 整理の spec が着地の前後にする手順

1. 着地の前の main で、前の値を測る。

   ```
   cargo run -p crate-survey -- measure --out target/crate-survey/before.json
   ```

2. 着地の後で差を出し、要約を報告に貼る。口を減らした spec は移した先も書く。

   ```
   cargo run -p crate-survey -- measure --baseline target/crate-survey/before.json
   ```

3. ほどいた所の行を `limits.toml` に足すか上限を下げ、`gate` が終了コード 0 で終わることを確かめる。

   ```
   cargo run -p crate-survey -- gate
   ```
