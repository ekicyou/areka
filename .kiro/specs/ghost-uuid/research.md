# ギャップ分析: ghost-uuid

> 2026-12-23・`/kiro-validate-gap`。対象は `requirements.md`（未承認）と `main` `23fc674` のコード。ブランチには spec の文書のコミットだけが載っている。
> **確かめ方**: コードは読んで確かめた。Linux で回したのは次の 4 つだけである。Windows での組み立てとテスト、SSP での測定はしていない。
> - `cargo check`（`areka-update` は通り、`areka-ghost` は `areka-shiori-client` で失敗した）
> - `cargo test -p areka-update --lib md5`（テスト用の `areka-nar` が組み立てられず、動かなかった）
> - `cargo test -p areka-sylphya --lib key`（90 件が通り、1 件が落ちた。落ちたのは `store::withhold_tests::deleting_a_pending_legacy_key_inside_hides_the_legacy_value`。原因は調べていない）
> - ukadoc の例の値の計算（Python。`R5dVNluBvKjtQqjP0dAuoA==` に一致した）

## 1. 要約

- **範囲**: UUID の計算を 1 か所に足し、名前を引く 4 つの関数（ゴースト・シェルとバルーン・`descript.txt` の `balloon`・起きているゴースト）に照合を 1 段ずつ足す。ほかに `--ghost` の引数の読み方、プロパティの値、括弧の中の大小を変える。引き方が 4 つの関数に集まっているので、呼び手はほとんど変えずに済む。
- **足りないもの**: UUID の計算、`metainfo`・`githubrepo`・`uuid_base` の読み取り、照合に使う UUID を候補と席に持たせる欄、「UUID で当たった」ことをログに出す手段、`currentghost.` 直下の値の出どころ、括弧の中の元の綴り。
- **MD5**: `md-5` 0.11.0 なら `Cargo.lock` に増えるのは 1 つだけだが、`tech.md` 216 行目は「`md-5` も足さない」と書いている。CNG を使う案は、依存を増やさない代わりに、束縛を増やすか `areka-ghost` から `areka-update` への依存を足すことになる。
- **要件で直す所**: SSP で測る時期が「文書だけのウェーブの約束」と食い違う。5.2 と 5.4 は、送り手と同じ UUID のゴーストが起きているときに両立しない。3.4 は `--dump-shell` を扱っていない。
- **規模とリスク**: M（14〜18 タスクの見積もりは妥当）。リスクは中。名前の引き方とプロパティの名前の読み方という、広く使われる所を変えるためである。

## 2. 今のコード

### 2.1 目録（`crates/areka-ghost/src/`）

- `catalog.rs` の `identity()`（567 行目）が、`descript.txt` の全部の項目の表から `Identity` を組む。ゴースト（`ghost_at`）・シェル（`read_shell`）・バルーン（`balloon_at`）の 3 つの読み手は、どれもここを通る。エイリアス、最上位の `shell\`、ゴーストの中の `balloon\` も同じ 3 つの読み手を通る。**ここで計算すれば、ゴースト・シェル・バルーンの全部の一覧に届く。**
- `Identity` は 7 項目で、コメントに「7 項目以外は足さない」とある。元は完了 `areka-P0-baseware-root-layout` の要件 2.9 で、`homeurl` も「含めない」と名指ししている。欄を足すなら、この決めを変えることになる。
- 値の読み方（`parse_kv_lowercased`）は、項目名の大小を区別せず、前後の空白を落とし、空の値を捨てる。値の途中は変えない。要件 1.9 はこのままで満たせる。
- 目録は、台本の要求を処理するたびに UI のスレッドで読み直されている（`drain_change_requests_with` → `list_ghosts`）。`brief.md` の「UI のスレッドで突き合わせのたびにファイルを読まない」は、今も目録の全部を読んでいるので、「照合のために**追加で**読まない」と読むのが実態に合う。

### 2.2 名前を引く所

> 今の形: `SkinCandidate` は `areka-interface/src/skin.rs`。

| 引く関数 | 呼び手 | 足すときの注意 |
|---|---|---|
| `resolve_switch_target`（`areka-session/src/ghost_switch_entry.rs` 78 行目） | `request_ghost_switch_with`（202 行目）・`resolve_call_target`（`ghost_call.rs` 327 行目）・`point_ghost`（`boot_config.rs` 431 行目）・`named_folder`（`readme/opener.rs` 322 行目） | `GhostSpec::Name` の枝にだけ足す。`GhostSpec::Folder` はメニューと特別な名前が使うので変えない |
| `find_by_name_or_folder`（`areka-runtime/src/shell_balloon_resolve.rs` 237 行目） | `resolve_skin_target`（228 行目）・`named_folder`（327・329 行目）・`load_shell`（`crates/areka/src/offline_dump/mod.rs` 157 行目） | 「最上位でない候補」→「最上位の候補」の 2 周で引く。**UUID の照合を 1 周の中に足すと、最上位のシェルの名前との一致より UUID が先に当たり、要件 2.2 に反する。** 2 周が終わった後に、もう 2 周足す |
| `find_balloon_by_name`（`boot_resolve.rs` 165 行目） | `resolve_balloon` の `balloon` の段（300 行目） | `default.balloon.path` は `find_balloon` を使うので、要件 4.5 は何もしなくても満たせる |
| `by_name`（`other_ghost_target.rs`） | `resolve` | 席に UUID が無いので、先に席へ持たせる（2.3） |

- MCP の `ghost_name` はこの 4 つを通らない。範囲外のまま保てる。
- `SkinCandidate`（`dir`・`folder`・`name`・`hidden`・`shared`）には UUID の欄が無い。本番で組む所は `shell_balloon_resolve.rs` の 3 か所と `reload.rs` 692 行目の 1 か所で、ほかはテストである。
- どの引き当ても「何で当たったか」を返さない純粋な関数である。要件 2.6 のログを出すには、当たり方を戻り値に足すか、関数の中でログを出すことになる。

### 2.3 起きているゴースト（席）

- 席の名前は `GhostSeatNames`（`areka-placement/src/seat.rs`）で、`ghost_seats.rs` の `seat_names` が組み、席を据えるとき・起こし直すとき・読み直すとき（`rewrite_seat_names`）の 3 か所で書く。UUID も同じ 3 か所で書けば、要件 5.6 の「起こしたとき、読み直したとき」に合う。
- `seat_names` はログの所からも呼ばれる（`ghost_seats_shutdown.rs`・`ghost_session_handle.rs`）。この関数の中で `descript.txt` を読む形にはできない。
- 今の `by_name` は、最初に当たった席が受け付けられないとき、次の席へ進まずに `notfound` を返す。UUID で当たった席も同じ扱いにするのが自然である。

### 2.4 プロパティ

- `parse_seg`（`areka-sylphya/src/key.rs` 146・147 行目）が、名前と括弧の中を小文字にする。値の出どころ（`PullSource::read`）が受け取るのは小文字にした `PropPath` なので、元の綴りはここで失われる。
- 括弧の中を値として見ている本番のコードは `scope_selector`（`ghost_session_scope_rect.rs`）だけで、`PullShape::of` は `(*)` に置き換える。変えたときに直す所は少ない。
- 正準の文字（`to_canonical_string`）は、覚える値の鍵にも使われる。UUID の形だけ綴りを残すと、`foo(UUID).bar` のような自由な鍵で、大小だけが違う 2 つの鍵が別物になる。
- バルーンの名前の値は `BalloonNames`（`areka-runtime/src/balloon_props.rs`）が `String` で持ち、`descript.txt` に無い名前には**空の文字**を返す。要件 6.3 は値なしを求めるので、足す 4 つは `Option` で持つ。`craftman` は空の文字、`uuid_base` は値なしという違いが残る（ukadoc は `uuid_base` などに「取得に失敗する」と書いている）。
- `currentghost.` 直下の名前には値の出どころが無い。`ghost_session_balloon_props.rs` の `wire` が手本になる。読み口は実行系ごとに作り直されるので、切り替えの後は新しい値になる。`descript.txt` だけの読み直し（`reload_names`）では実行系が残るので、値を差し替える手段が要る。
- 書き込み（要件 6.7）は、`currentghost` が根の表 `DOTTED_ROOTS` にあるので、**今のままで `NotSettable` になる**。
- `GENERIC_PROP_NAMES`（17 個）に 4 つを足すと、根が何であっても末尾が `uuid` などの鍵が書けなくなる（`keytable.rs` の `KeyMatch::Leaf`）。ゴーストが自由な鍵 `foo.uuid` を覚えている場合に影響する。

### 2.5 起動オプション

- `is_option`（`crates/areka/src/cli/parse.rs` 178 行目）は、値の範囲を決める所 2 つ（319・329 行目）と、名前を読む所（294 行目）で使われる。`/` で始まる起動オプションは 1 字だけ（`read_name`）なので、24 文字の UUID とは重ならない。
- `--dump-shell` は 319 行目を通るので、`/` で始まる UUID は `--ghost` と同じ理由で受けられない。
- `--ghost` の絶対パスの判定は `Path::is_absolute` である。`//` で始まり途中に `/` がある UUID は、Windows で共有フォルダのパスと読まれうる（標準ライブラリの実際の答えは未確認）。`point_ghost` の先頭で UUID の形を見れば、確かめなくても要件 3.5 を満たせる。

### 2.6 crate の依存と組み立て

- 依存の向きは `areka` → `areka-session` → `areka-runtime` → `areka-ghost` → `areka-sylphya`・`areka-parsers`。`areka-update` を使うのは `areka` だけで、`areka-update` はワークスペースの crate に依存していない（テスト用を除く）。
- **`areka-ghost` は Linux で組み立てられない**（`areka-shiori-client` が Windows の API を使う。`cargo check` で確かめた）。CI も Windows だけである。`areka-update` は Linux で `check` は通るが、テストは `areka-nar` が組み立てられず動かない。
- したがって「Windows 以外で組み立てとテストができるか」は、置き場所が `areka-ghost` である限り MD5 の選び方に関わらない。

### 2.7 行の数

1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）は `crates/**/*.rs` を見る。

| ファイル | 今の行数 | 見込み |
|---|---|---|
| `areka-session/src/reload.rs` | 847 | 数行。余裕あり |
| `areka-session/src/boot_config.rs` | 811 | 数行。余裕あり |
| `areka-ghost/src/catalog_tests.rs` | 797 | 新しいテストは別のファイルに置く |
| `areka/src/cli/parse_tests.rs` | 717 | 新しいテストは別のファイルに置く |
| `areka/src/cli/parse.rs` | 709 | 余裕あり |
| `areka-session/src/boot_resolve.rs` | 729 | 余裕あり |
| `areka-ghost/src/catalog.rs` | 636 | 計算を新しいファイルに置けば数行 |
| `areka-session/src/ghost_call.rs` | 411 | 変えない見込み |
| `areka-session/src/ghost_switch_entry.rs` | 367 | 余裕あり |
| `areka-runtime/src/shell_balloon_resolve.rs` | 284 | 余裕あり |
| `areka-sylphya/src/key.rs` | 429 | 余裕あり |
| `areka-sylphya/src/vocab/dotted.rs` | 459 | 余裕あり |
| `areka-session/src/other_ghost_target.rs` | 95 | 余裕あり |

上限に触れるファイルは無い。

## 3. 要件と今のコードの対応

印: **不足**＝無いので作る、**制約**＝今の作りや決まりが選び方を縛る、**不明**＝測るか調べる、**済み**＝今のままで満たす。

| 要件 | 使えるもの | 差 |
|---|---|---|
| 1.1・1.2 | 無し | **不足**: MD5 と base64（4.1・4.2）。**制約**: `tech.md` 216 行目 |
| 1.3〜1.8 | `identity()` が受け取る表 | **不足**: 元の文字列の選び方。**不明**: `githubrepo` の形・`uuid_base` だけの場合 |
| 1.9・1.10 | `parse_kv_lowercased` | **済み** |
| 2.1〜2.5 | 4 つの引く関数 | **不足**: 最後の 1 段。**制約**: シェルの 2 周（2.2） |
| 2.6 | 各呼び手のログ | **不足**: 当たり方を呼び手へ返す手段 |
| 3.1・3.2 | `resolve_switch_target` | **不足**: 照合。その後の働きは変えない |
| 3.3・3.5 | `point_ghost` | **不足**: 照合と、絶対パスの判定より前の確かめ |
| 3.4 | `parse.rs` | **不足**: 値として読む例外 |
| 4.1〜4.6 | `find_by_name_or_folder`・`find_balloon_by_name` | **不足**: `SkinCandidate` の欄と照合。4.5 は**済み** |
| 5.1〜5.5 | `resolve`・`by_name`・`displayed_seat` | **不足**: 照合。**不明**: 送り手自身の UUID |
| 5.6 | 席の名前を書く 3 か所 | **不足**: 席の UUID |
| 6.1・6.6 | `register_pull`・`reload_names` | **不足**: `currentghost.` 直下の値の出どころ |
| 6.2〜6.5 | `BalloonNames` | **不足**: 4 つの値。**制約**: 今の型は値なしを表せない |
| 6.7 | `keytable.rs` の根の決まり | **済み** |
| 7.1・7.2 | `parse_seg` | **不足**: 元の綴り。**制約**: 正準の文字は覚える値の鍵を兼ねる |
| 7.3・7.4 | 無し（一覧も SSTP もまだ無い） | 今は確かめられない。先に着地したときだけ効く |
| 8.1〜8.3 | `ledger/*.toml` | 正典の写しに `uuid` などの項目は 0 件。8.3 の道になる見込み |
| 8.4 | `compat-architecture.md` 552・577 行目 | 2 行とも在る |
| 8.5 | `dist/README.txt` 39〜42 行目 | 書き足す。`--help` はこのファイルを開くだけなので、別に直す所は無い |
| 8.6 | `THIRD-PARTY-NOTICES.md` | `base64` 0.23.1 は載っている。`md-5` なら 1 つ足す |
| 9.1〜9.5 | 各ファイルの隣のテスト | 純粋な関数なので決定論で書ける。動かすのは Windows |

## 4. 実装の選び方

### 4.1 MD5

| 案 | 良い点 | 悪い点 |
|---|---|---|
| **甲: `md-5` 0.11.0 を足す** | 安全なコードだけで済む。依存は `cfg-if` と `digest` 0.11 で、どちらも `Cargo.lock` に在る（増えるのは `md-5` の 1 つ）。`areka-ghost` に Windows の束縛を持ち込まない | `tech.md` 216 行目の「`md-5` も足さない」と食い違うので、文を直す（ネットワーク更新についての決めだが、理由は「外部クレートの追加 0」）。「依存を足す spec は 1 ウェーブに 1 本」の席を使う。MD5 の実装が 2 つになる |
| **乙: `areka-update` の `md5` を公開し、`areka-ghost` から使う** | 実装が 1 つで、依存も増えない。循環もしない | 目録を読む crate と、それに依存する `areka-runtime`・`areka-placement`・`areka-input` が、WinHTTP を含むネットワーク更新の crate に依存する。`areka-update` の「入口は `run` 1 つ」という決めを広げる。今の口は 16 進の文字を返すので、16 バイトを返す口が要る |
| **丙: `areka-ghost` に CNG の束縛を持つ** | 外部の依存が増えない。「束縛は crate ごとに非公開」の決めに合う | 指示書 `areka-ghost.txt`・`bindings.rs`・`windows-core` への依存・`unsafe` が増える。同じ呼び出しが 2 か所になる |
| **丁: MD5 だけの小さな crate を切り出し、両方が使う** | 実装が 1 つで、依存の向きも素直 | crate が 1 つ増え、`areka-update` も変える。30 行ほどのコードには大きい |

`MD5` を自前で書く案は、棚卸60で比べる対象から外れている。

**分析としての見立て**: 甲か丙。変更が小さいのは甲で、`tech.md` の決めをそのまま守るのは丙である。どちらを取るかは開発者の判断が要る（議題 1）。

### 4.2 base64

- **直の依存にする**: `base64` 0.23.1 は `rmcp` から入っていて、`Cargo.lock` にも `THIRD-PARTY-NOTICES.md` にも在る。増えるのは `Cargo.toml` の行と、`Cargo.lock` の `areka-ghost` の依存の行だけである。`brief.md` の「CNG なら `base64` の分だけになる」は、増えるパッケージの数では 0 になる。
- **自前で書く**: 16 バイトから 24 文字への変換だけなので 15 行ほどで書ける。MD5 を丙にするなら、依存の変更を `windows-core` だけにできる。

復号は要らない。UUID の形の判定は、字の種類と長さと末尾を見れば足りる。最後の字は 4 ビットが 0 になるので本物は `A`・`Q`・`g`・`w` だけだが、要件は 22 文字のどれでも形として認めている。その値はどの UUID とも一致しないので、結果は変わらない。

### 4.3 UUID をどこに持つか

| 案 | 良い点 | 悪い点 |
|---|---|---|
| **A: `Identity` に `uuid` を足す（計算済み）** | 3 つの一覧の全部に届く。照合は欄を比べるだけ。`property-catalog-lists` と `sstp-receive` もそのまま使える | 要件 2.9 の決めを変える。`Identity` を全部の欄で組むテスト（`catalog_tests.rs` に 10 か所・`catalog_all_shells_tests.rs` に 2 か所）が、計算済みの値を書くことになる。`ghost-material-metadata` と同じ型を変える |
| **B: `Identity` に元の値（`metainfo`・`githubrepo`・`homeurl`・`uuid_base`）を持ち、UUID は関数で求める** | 一覧の 4 つのプロパティも同じ欄から出せる。テストの期待値が読みやすい。計算は照合のときだけ | 欄が 4 つ増え、`Identity` がさらに太る |
| **C: 目録は変えず、名前で当たらなかったときに各フォルダの `descript.txt` を読み直す** | `Identity` を変えないので、ほかの spec と重ならない | 一致しない UUID の形の値が来るたびに、候補の数だけファイルを読む。純粋な引く関数にファイルの読み取りが入り、テストが書きにくくなる |

A と B の間として、`uuid` の計算結果と 3 つの元の値を 1 つの型（例: `UuidKeys`）にまとめ、`Identity` に 1 欄だけ足す形もある。`currentghost.` と `currentghost.balloon.` の値も同じ型で配れるので、読み取りが 1 か所になる。

`SkinCandidate` は、A・B のどちらでも UUID の欄を足す。

### 4.4 席の UUID

- `GhostSeatNames` に欄を足す: 書く 3 か所はそのまま使えるが、`areka-placement` の型なので、組む所（多くはテストと例）を広く直す。
- `areka-session` に別の Component を置く: 直す所は `ghost_seats.rs` の 3 か所と `other_ghost_target.rs` に収まる。書き忘れを防ぐために、名前と同じ関数から書く。

### 4.5 プロパティの括弧の中

| 案 | 良い点 | 悪い点 |
|---|---|---|
| **a: UUID の形のときだけ小文字にしない** | 変更が 1 行ほど | 名前が UUID の形のものは、使う側が大小を区別せずに比べないと要件 7.2 を破る。自由な鍵の大小も変わる |
| **b: `PathSeg` か `Selector::ByName` に元の綴りを足す** | 名前の比べ方と正準の文字は今のまま。要件 7.1・7.2 の両方を素直に満たす | 型が変わる。`PartialEq` に元の綴りを含めると、大小だけが違う名前が等しくなくなり、`key_case_fold_tests.rs` の期待が崩れるので、比べる対象から外す |
| **c: 値の出どころに、読まれた名前の元の文字を別に渡す** | `PropPath` は変えない | `PullSource::read` の形と読み口の道筋を変えるので、直す所が多い |

b の変種として、UUID の形のときだけ入る `uuid: Option<String>` の欄にすれば、ふつうの名前では今と同じ値になる。`ByName` を組む所は本番で `key.rs` と `pull.rs` だけなので、b の影響は小さい。

### 4.6 全体の進め方

- **案 A（今の関数を広げるだけ）**: 計算も `catalog.rs` に書く。ファイルは増えないが、`catalog.rs` を変える 2 本の spec と差分が重なりやすい。
- **案 B（新しい部品に分ける）**: 照合も専用の型に切り出し、4 つの引く関数を 1 つにまとめる。重複は減るが、名前の引き方は `ghost-call`・`shell-balloon` の持ち物で、この spec の範囲を越える。
- **案 C（混ぜる）**: 計算・形の判定・元の文字列の選び方を `areka-ghost/src/uuid.rs` に置き、`catalog.rs` は `identity()` から呼ぶ数行だけを変える。4 つの引く関数には照合を 1 段ずつ足す。

**分析としての見立て**: 案 C。`catalog.rs` の変更が数行で済み、ほかの spec との食い違いを直しやすい。

## 5. ほかの spec との重なり

| spec | 重なる所 | 設計で決めておくこと |
|---|---|---|
| `ghost-material-metadata` | `Identity` と `identity()`。あちらは `craftmanurl`・`license`・`support_url` を足す案。`doc/ideas/novel-redesign-2026-11-20/06-material.md` は、素材 ID の元に `uuid` を使うかを問いに残している | 先に設計が `main` に入った方の決めに従う。`Identity` の欄を 1 つにまとめると、食い違いは 1〜2 行で済む。`uuid` の計算を公開の関数にしておけば、あちらが使うと決めても作り直しにならない |
| `master-folder-resolve` | `catalog.rs` の `master_descript`・`is_ghost_dir`・`master_descript_keys` | UUID の計算はパスを組まずに、読み終えた表だけを受け取る。そうすれば中身は重ならない |
| `currentghost-property-others` | `currentghost.` 直下の名前・台帳の行 | この spec が作る出どころに、あちらが残りの名前を足せる形にする |
| `property-catalog-lists` | `key.rs`・一覧の根・`vocab/dotted.rs` | 元の綴りの渡し方（4.5）を使ってもらう |
| `double-boot-guard` | `cli/parse.rs` | 値の読み方の例外を、引き渡しの側でも同じ関数で見る |
| `shell-companion-balloon` | `boot_resolve.rs` の `balloon` の段。ukadoc では、シェルの `descript.txt` にも `balloon` が在り、ゴースト側より優先される | シェル側の `balloon` で UUID を受けるかは、ukadoc の UUID の項には書かれていない。`find_balloon_by_name` を使ってもらえば自然に受ける |

## 6. 要件で見つけた問題

1. **「設計で先に SSP で測ること」・1.4・1.5・1.8・2.4・5.4**: 「設計を書く前に SSP で測る」は、`roadmap.md` の「文書だけのウェーブの約束」⑶ と食い違う。このセッションは Linux で動いていて、SSP を測れない。約束に合わせるなら、「仮の答えと外れたら直す所を設計に書き、測ることを最初のタスクに置く」と直す。4 点とも、外れても直すのは選び方の数行で、骨組みは変わらない。
2. **5.2 と 5.4**: 送り手と同じ UUID のゴーストが別に起きているとき、5.1・5.2 は「ほかのゴーストへ送る」、5.4 は「送らない」になる。どちらを先に見るかを書く必要がある。5.2 の「2 体以上」に送り手を含むかも書かれていない。
3. **3.4 と 4.6**: 4.6 は `--dump-shell` で UUID を受けると書くが、3.4 の `/` で始まる値の例外は `--ghost` だけである。`--dump-shell /MKek7qU23UcjV3XmKpPGQ==` は今のままでは受けられない。
4. **1.5**: 「読めなかった値をログに残す」を目録を読むときに行うと、メニューを開く・切り替える・入れるたびに、同じ警告が候補の数だけ出る。出す時点（照合のとき・ゴーストやバルーンを起こしたときなど）か、段（`debug!`）を決める必要がある。
5. **8.1**: 直す行が足りない。`currentghost.` と `currentghost.balloon.` の汎用の名前の 2 行（`property.toml`）は、4 つの名前が値を返すようになると備考が実際と合わなくなる。`doc/ukadoc-coverage/briefing-sakura-script.md` の 1024・1068 行目にも「UUID の宛先は未対応」が残る。
6. **8.6 と対象の文書**: 外部のライブラリを足す場合に直す文書として、`tech.md` 216 行目（「`md-5` も足さない」）が挙がっていない。`md-5` を選ぶなら要件か設計に入れる。
7. **7.1・7.3・7.4**: 一覧の根と SSTP の宛先が無い間は、画面や辞書からは確かめられない。7.1 は「名前の読み取りの結果に元の綴りが残る」ことを単体のテストで確かめる要件になる。9.3 の「プロパティの括弧の中」も同じである。
8. **6.3**: 要件としては正しいが、今の `currentghost.balloon.craftman` などは、書かれていないと空の文字を返す。同じ枝で答え方が 2 通りになることを、互換の記録（8.4）に書いた方がよい。
9. **5.6**: 「読み直したとき」が、どの読み直しを指すかがあいまいである。`\![reload,…]` には、ゴースト全体・SHIORI だけ・シェル・バルーン・`descript.txt` がある。`descript.txt` を読み直すものだけと書けば、今の `reload_names` に合う。6.6 も同じである。

「UUID の 64 個に 1 個」「7 行の台帳」「13 行の申し送り」「互換の記録の 2 行」は、コードと文書で確かめて合っていた。実現できない要件は見つからなかった。

## 7. 要件の話し合いと設計で決めること

`requirements.md` の「要件討議で決めること」1〜9 に加えて、次を決める。

1. **MD5 の出どころ**: `md-5` を足す（`tech.md` の決めを直す）か、CNG を使う（束縛を足すか、`areka-update` に依存するか）。
2. **base64**: `base64` を直の依存にするか、自前で書くか。
3. **UUID の持ち場所**: `Identity` に計算済みの値を持つか、元の値を持って関数で求めるか、1 つの型にまとめて 1 欄だけ足すか。要件 2.9 の「7 項目以外は足さない」を変える承認も要る。
4. **括弧の中の元の綴り**: 小文字化をやめるか、元の綴りを別の欄に残すか。自由な鍵の大小を今のまま保つか。
5. **送り手自身の UUID**: 送り手と同じ UUID のゴーストが起きているときに、送るか送らないか（6 章の 2）。
6. **`--dump-shell` の `/` で始まる UUID**: 受けるか、`--dump-shell=…` を使うよう説明に書くか。
7. **`githubrepo` が読めないときのログ**: 出す時点と段。
8. **UUID で当たったときのログ**: 引く関数が当たり方を返して呼び手が出すか、引く関数の中で出すか。
9. **`GENERIC_PROP_NAMES` に 4 つを足すか**: 足すと、根が何であっても末尾が `uuid` などの鍵は書けなくなる。足さなくても要件 6.7 は満たせる。
10. **席の UUID の置き場所**: `GhostSeatNames` の欄にするか、`areka-session` の別の Component にするか。
11. **SSP で測る 4 点を、いつ測るか**（6 章の 1）。

## 8. 規模とリスク

- **規模**: M。計算は小さく、照合も 1 段ずつだが、crate 5 つ（`areka-ghost`・`areka-runtime`・`areka-session`・`areka-sylphya`・`areka`）と文書・台帳にまたがる。
- **リスク**: 中。名前の引き方とプロパティの名前の読み方は、どのゴーストも使う。名前で当たるものが変わらないことを、今のテストを残したまま確かめる。

## 9. 設計へ持ち越す調べもの

1. SSP（2.9.35 以降）で測る 4 点（`requirements.md` の「設計で先に SSP で測ること」）。測り方の案: 同じ UUID のゴーストを 2 体入れ、先頭のものが起きている場合の `\![call,ghost,UUID]` も一緒に測る（areka では、先頭が起きていれば断る）。
2. Windows での `Path::new("//ab/cd…==").is_absolute()` の答え（先に UUID の形を見るなら不要）。
3. `cargo about` と `cargo deny` の結果（`md-5` を足す場合）。`md-5` 0.11.0 のライセンスは MIT OR Apache-2.0 で、`deny.toml` の許す範囲に入る。道具は回していない。
4. SHIORI だけの読み直し（`start_shiori`）で、席の名前が書き直されるか。
5. `ghost-material-metadata` と `master-folder-resolve` の設計が、先に `main` に入っていないか。設計を書く直前に確かめる。

## 10. 設計のときの調べと決定（2026-12-23・`/kiro-design`）

- **調べの種類**: 今の仕組みを広げる spec なので、light discovery（つなぐ所・依存・リスク）で調べた。
- **確かめ方**: 設計で挙げた関数・呼び手・テストのファイルは、`main` `23fc674` のソースで読んで確かめた。ukadoc の MCP で `uuid`・`githubrepo`・`metainfo`・`OnRaiseOtherFailure` を読んだ。ukadoc の例の値は Python で計算し直して一致した。Windows での組み立て・テスト・SSP での測定はしていない。
- **使ったスキル**: `kiro-spec-design` の規則一式（設計の原則・light discovery・まとめ直し・関門）と、`japanese-writing`（言い回し）。

### 10.1 新しく分かったこと

1. **束縛**: `tool-bindings` は `src/main.rs` の一覧 `INSTRUCTIONS` に載せた指示書だけを作る。指示書のファイルを置くだけでは足りない。公開の口の見張り（`tools/bindings_api_guard.py`）は、指示書の `--out` から対象の crate を選ぶので、直さなくてよい。
2. **`unsafe` の見張り**: `areka-ghost` のソースには `unsafe` も束縛も無く、それを見張るテストも無い。`areka-update` には `unsafe` を書いてよいファイルを見張るテストがあるが、自分の crate しか見ない。
3. **席を据える道**: 起動（`seat_session`）も起こし直し（`reseat_session`）も `put_session` を通る。席に付ける物はここに 1 回書けば足りる。4.4 の「書く 3 か所」は、共有の取っ手を使うと、席に付ける 1 か所と読み直しの 2 か所になる。
4. **`\![reload,shiori]`**（9 章の 4 の答え）: `rebuild_runtime_in_place` は `rewrite_seat_names` を呼ばない。実行系は `descript.txt` を読み直すが、席の名前は書き直されない。UUID は読み直しに含める形で設計した。
5. **受け付けられない席の失敗の名前**: 失敗のイベントの Reference1 には `Target::Unacceptable` の `written` が入る。UUID で当たったときに書かれた値を入れると、名前で指したときと違う Reference になる（要件 2.7）。ukadoc は Reference1 を「ゴースト名または\0名」としているので、ゴースト名を入れる。
6. **`PathSeg` を組む所**: `key.rs` と `key_paren_dot_tests.rs` だけで、欄を足す影響は `areka-sylphya` の中に収まる。
7. **ほかの spec**: 5 章の相手には、どれも `design.md` がまだ無い。`ghost-material-metadata` には仮の設計（`provisional-design.md`）があり、`Identity` に `craftmanurl`・`license`・`support_url` を足す案なので、`uuid_keys` の 1 欄とは重ならない。

### 10.2 まとめ直し（synthesis）

- **まとめた物**: 4 つの引く関数の「形を見る・大小まで比べる・先頭を選ぶ」は同じなので、`find_by_uuid` の 1 つにした。`currentghost.` とバルーンと一覧の 4 つの値も同じなので、型 `UuidKeys` の 1 つにした。引く関数そのものは 1 つにまとめない（名前の引き方はほかの spec の持ち物）。
- **在る物を使うか、作るか**: MD5 は OS の CNG を使う（開発者の決定）。base64 は、片道の 16 バイト → 24 文字だけなので自前で書く。`base64` クレートと `CryptBinaryToStringW` は、直の依存か束縛が増えるので採らない。
- **省いた物**: UUID 専用の crate、当たり方を返す新しい戻り値の型、席の名前の型への欄の追加、`Selector` の作り直し、復号。

### 10.3 決定（7 章の残り）

| 7 章 | 決定 | 設計 |
|---|---|---|
| 1 | `areka-ghost` に非公開の束縛を持つ（4.1 の丙） | D1・D3 |
| 2 | 自前で書く | D2 |
| 3 | 1 つの型 `UuidKeys` にまとめ、`Identity` に 1 欄だけ足す | D4 |
| 4 | 別の欄 `PathSeg::uuid` に、UUID の形のときだけ残す | D7・D10 |
| 5 | 送らない（要件 5.4） | OtherGhostTarget |
| 6 | 受ける（要件 3.4） | CliParse |
| 7 | 読んだときに `warn!`。同じ（フォルダ・値）では 1 回 | D5 |
| 8 | 引く関数の中で記録し、戻り値は変えない | D6 |
| 9 | 足さない | D8 |
| 10 | `areka-session` の共有の取っ手 `RunningUuid` | D9 |
| 11 | 実装の最初のタスク | 「SSP で測る 4 点」 |

### 10.4 関門の結果

- 要件の番号 56 個が、すべて対応の表に在る（スクリプトで照合した）。
- 1 回目の見直しで、テストを足す今のファイル 2 つを変えるファイルの節に書き足し、言い回しを 1 か所直した。要件の不足や矛盾は見つからなかった。
- 残した問いは 1 つ（`\![reload,shiori]` の扱い・設計の Open Questions）。
