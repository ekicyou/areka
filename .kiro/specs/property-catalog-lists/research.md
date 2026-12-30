# ギャップ分析: property-catalog-lists

> 2026-12-23・コードは `2acfd5e`（ソースは main `4a5ba9dd` と同じ）。`cargo` は走らせておらず、SSP の新しい実測も無い。
> 要件は未承認のまま分析した。ここに書くのは事実と案で、決定ではない。
> パスは `crates/` を省いて書く。末尾の数字は行番号で、上の版のもの。

## 1. 要約

- 一覧（`list_ghosts`・`list_balloons`）、起きた順の席、読まれた時に答える口はそろっている。足りないのは、それらをつなぐ写しと読み手、descript の残りの値、数字だけの括弧の扱い、写しを新しくする合図である。
- **一覧は写しを持つ形にしないと、既存の約束に反する。** 読み手は「遅れもしない読み取りだけ」と決まっていて（`areka-sylphya/src/pull.rs:13`）、完了 `currentghost-property-tree` の `research.md` も「ファイルの読みは読み手の中でできない」と読んでいる。
- **起動の最初の台本（要件 5.4）が、いちばん大きな不足である。** 今は台本のスレッドが動き出した後で読み手を登録し、さらに後で席を据える。このままでは、最初の台本が値なしや自分の居ない一覧を読みうる。
- 値の無い枝の登記は値の経路と独立していて、費用の大半は語彙の見張りのテストと網羅台帳の付け替えである。
- 見積もりは 17〜22 タスクで、brief の 10〜14 を超える。値の側と登記の側に分ける案を 6 節に置く。

## 2. 今のコード

### 2.1 読み手の登録と、括弧の中の届き方

| 事実 | 場所 |
|---|---|
| 登録は「名前の形」ごと。形は括弧の中を全部 `(*)` に寄せた文字で、完全一致で引く。前方一致や葉のワイルドカードは無い | `areka-sylphya/src/pull.rs:26-68` |
| 読み手は元の `PropPath` を受け取るので、括弧の中の値を見られる。**問い手は受け取らない** | `pull.rs:17`・`reader.rs:184` |
| 登録の表は読み口ごと、読み口は実行系ごと。よって「今のもの」は登録するときに席を渡せば決まる | `reader.rs:24-52`・`areka-session/src/ghost_session_runtime.rs:55-57` |
| 根 `ghostlist` などは鍵の表の `Root` の行に当たり、住み場所は `Memory`。読みは先にそのゴースト自身の番人へ聞き、無ければ読み手へ来る | `keytable.rs:164`・`reader.rs:152-186` |
| 書き込みは `NotSettable` で断られ、警告が残る。要件 4.4 は今のままで満たす | `keytable.rs:164`・`actor.rs:439` |
| MCP・`\![get,property]`・`%property[]`・SHIORI の 4 つは同じ読み口を使う。1 回登録すれば全部に効く | `areka/src/mcp/get_property.rs:43-49`・`areka-ghost/src/prop_get_sink.rs:113-120`・`sylphya_wiring.rs:231-254`・`host_request_sink.rs:66-72` |

登録する形は、引き方と葉の組で約 88（`ghostlist` 37・`activeghostlist` 34・`balloonlist` 17）。繰り返しで登録できる。手本は `ghost_session_balloon_props.rs:43-146`。

### 2.2 数字だけの括弧（`key.rs`）

- `parse_seg` は、括弧の中が全部数字なら `u32` に変えて `ByIndex` にする（`areka-sylphya/src/key.rs:151-156`）。前のゼロは消え、`u32` に収まらなければ `BadIndex` で名前全体が読めない。読み手まで元の綴りは届かない。
- 英字は `to_ascii_lowercase` で小文字になる（同 146-147）。名前の照合には困らないが、UUID の base64 は壊れる。`ghost-uuid` は同じ行を直す予定で、「小文字化を止める」か「照合の側で原文を持つ」かを議題にしている。
- **括弧の釣り合わない名前は引けない。** 名前に `(` だけがあると区切りの `.` が見つからない（同 117-125）。例: `ghostlist(foo:().name`。要件 2.1 の例外になる。

### 2.3 起きているゴーストの表

- `GhostSeatIndex` は World の資源で（`areka-placement/src/seat.rs:50-76`）、読み手のスレッドからは直接読めない。読み手と `Arc` で分け合う写しが要る。先例は窓の印の表（`ghost_session_scope_rect.rs:92-113`）。
- MCP の並びは、起きた順の席のうち実行系を持つもの（`areka/src/mcp/resolve.rs:41-66`）。切り替えの途中の席は入らない。この関数は本体クレートの `pub(crate)` なので、`areka-session` からは使えない。同じ顔ぶれにするには、選び方を `areka-session` へ移して MCP もそれを使うのが確実である。
- **席の名前 `GhostSeatNames.name` は照合に使えない。** `name` が無いとフォルダ名に置き換わる（`areka-session/src/ghost_seats.rs:152-161`）ので、フォルダ名で引けてしまい要件 2.10 に反する。MCP と同じ `session.names()` を使う。

写しを新しくする点:

| 出来事 | 場所 |
|---|---|
| 起動・2 体目以降・呼び出し | `ghost_seats.rs:173`（`seat_session`） |
| 切り替えの成立 | `ghost_seats.rs:205`（`reseat_session`） |
| 切り替えの前の降ろし（セッションだけ外れる） | `ghost_switch_boot.rs:304`（`take_down`） |
| 終了 | `ghost_seats.rs:257`（`unseat`）・`:300`（`forget_session`）・`ghost_seats_shutdown.rs:79` |
| SHIORI だけの読み直し | `ghost_session_runtime.rs:78-214` |
| descript の読み直し | `ghost_seats.rs:228`（`rewrite_seat_names`） |

### 2.4 入っているものの一覧

> 今の形: `ConfigInputs`・`BalloonRoute` は `areka-interface/src/seat_current.rs`、`BootContext` は `boot_context.rs`。

- `list_ghosts`・`list_balloons`（`areka-ghost/src/catalog_roots.rs:186-193`）は、呼ぶたびに置き場を走査し、フォルダごとに descript・説明書・サムネイルを調べる。`sakura.name` などを別の関数で読むと、descript の読みがさらに増える。所要の記録は無い。SSP の測定機には 31 体が入っていた（完了 `idle-cpu-load` の設計）。
- 根の並びは `BootContext.roots`（`areka-session/src/boot_config.rs:174`）で、これも World の資源である。

一覧を新しくする点:

| 出来事 | 場所 | 備考 |
|---|---|---|
| 根の並びの変更 | `areka/src/roots/edit.rs:283-292`（`apply`） | `ctx.roots` をその場で書き換える |
| エイリアスの変更 | 起動時に決まる（`areka-session/src/roots/mod.rs:87`） | 実行中の書き込み（MCP の `set_property`）は次の起動から効く（`areka/src/mcp/set_property.rs:131`）ので、実行中の合図は要らない |
| インストール | `areka/src/install/desk.rs:496`（`record_installed`） | 背景のスレッドは、この処理の後で続きへ進む |
| 更新 | `areka/src/update/desk.rs:157`（`OrderDone`） | 名前や作者が変わりうる。更新の最後の台本より前に新しくなるかは **Research Needed** |
| 書ける置き場への写し | `areka-session/src/switch_copy.rs`・`boot_config.rs:328` | `path` の指すフォルダが変わりうる。要件 5.2 はこの出来事を挙げていない |
| 起動・切り替え | 2.3 の表 | 外からの変化を映す点（要件 5.3） |

### 2.5 項目の値

| 項目 | 今読めるもの | 不足 |
|---|---|---|
| `name`・`craftman`・`craftmanw` | `Identity`（`areka-ghost/src/catalog.rs:117-141`） | 無し |
| `sakuraname` | `sakura_name()`（同 405） | 呼ぶたびに読み直す |
| `keroname` | 起動したゴーストだけ（`areka-parsers/src/package/resolve_shell.rs:139`） | 目録に無い |
| `craftmanurl` | バルーンだけ（`catalog.rs:348-362`） | ゴーストの分 |
| `homeurl` | `homeurl()`（同 445） | 呼ぶたびに読み直す |
| `path` | 絶対パス＋末尾の `\` の先例（`areka-runtime/src/assets.rs:656-671`） | その関数は非公開 |
| `thumbnail` | 最上位の `thumbnail.png` の有無（`catalog.rs:577`） | パスを組む所 |
| `icon` | `tray_icon_keys()`（同 394）と、ファイルに解く `resolve`（`areka/src/reactor/icon_image.rs:20`） | `resolve` は本体クレートの `pub(crate)` |
| `username` | 自分のゴーストの番人の中だけ | 2.6 |

- `Identity` には「7 項目以外は足さない」と書いてある（`catalog.rs:115`）。`ghost-material-metadata` はこの決まりを改めて `craftmanurl` などを足す予定で、仮の設計には「どちらが先でも、後の側が合わせる」とある。
- アイコンは `ghost/master`、最上位の順に探し、ゴーストのフォルダの外を指すものは断る。中身の `areka_sakura::talk_path::resolve` は公開されている。`areka-session` の本番の依存に `areka-sakura` は無いが、`areka-ghost` は使っているので、`areka-ghost` へ移せば `Cargo.toml` を触らずに済む。
- `%keroname` は `kero.name` が無いと `sakura.name` を返す（`sylphya_wiring.rs:67-74`）。要件 3.4 の「空の文字列」とは答えが違う。登記の対象にするとよい。

### 2.6 ほかのゴーストの `username`

起動のときに 1 回だけ SHIORI に聞き、そのゴーストの番人へ書く（`areka-ghost/src/sylphya_wiring.rs:165-183`・`runtime.rs:752`）。ほかのゴーストが読むには相手の番人に聞くしかなく、読み手の約束（ほかのアクターへ問い合わせない）に反する。受け口で共有の表にも書く口が要る。受け口は areka-ghost が作るので、表を起動の選択肢で渡す配線も増える。

### 2.7 起動の最初の台本との順

1. `areka_ghost` の起動が、kanade と台本のスレッドを起こして `KanadeMsg::Boot` を送る（`areka-ghost/src/runtime.rs:783-830`）。
2. 戻った後で `rewire_runtime_consumers` が読み手を登録する（`ghost_session.rs:695-708`）。
3. さらに後で席を据える（`ghost_seat_extra.rs:113`・`ghost_switch_boot.rs:431`・`areka/src/main.rs:577`）。

3 つは 1 回の UI の処理の中で続くが、台本の側に待つ門は無い。完了 `currentghost-property-tree` の `research.md` 14 節も、装着が台本に間に合う保証は無いと確かめている。同 spec はバルーンの値を先に表へ入れたが、**読み手の登録が後なのは今も同じ**である。SHIORI が読み込みの途中で聞く場面（`host_request_sink.rs`）は、台本よりさらに早い。

起動の途中は UI のスレッドが塞がっていて MCP は答えない。よって、起こす前に自分を写しへ載せても、`get_active_ghost_list` との食い違いは外から見えない。起動に失敗したときは写しから外す。

### 2.8 値なしを固定しているテストと、登記の費用

一覧の 3 つの根が**値なしであることを固定しているテストは無い**。`crates/` の中で `ghostlist`・`activeghostlist` が出てくるのは、名前の解釈と語彙の 3 ファイル（`key.rs`・`key_case_fold_tests.rs`・`vocab/dotted.rs`）だけである。

変更で赤くなりうるもの:

| テスト | 条件 |
|---|---|
| `areka-placement/src/zorder_property_deferral_tests.rs:74-111` | `vocab/` に公開の定数を足すと赤。走査する 6 本か除外の 3 本のどちらかへ登録する。別のクレートなので見落としやすい |
| `vocab/dotted_set_ledger_tests.rs`（`exactly_19_anchored_ukadoc_notes_and_no_page_url_line`） | `dotted.rs` に正典の URL の行を足すと赤（19 行ちょうど）。新しい表は別のファイルに置けば当たらない |
| `dotted.rs:304-360` | 根 10・汎用 17 の顔ぶれ。変えなければ当たらない |
| `key.rs:355`（`scope(99999999999999)` は `BadIndex`） | 直しを 3 つの根に限れば、そのまま通る |

網羅台帳:

- 持ち主が本 spec の行は 120 で、全部 `vocabulary-only`（数え直して一致）。要件の内訳 11＋10＋21＋4＋4＋25＋残り 45 も合う。
- 持ち主や状態を変えると、`doc/ukadoc-coverage/roadmap-draft.md` の `owner_count`（688-692 行・120）も直さないと `ukadoc-survey` のテストが赤になる（`tests/consistency/spec_checks.rs` の腕 c・f）。
- 付け替え先の **`sound-canon-tags` と `system-property-values` は、`roadmap-draft.md` に行が無い。** 行を足し、束も決める。`property-ipc-transport` と `currentghost-property-others` には行がある。
- `implemented` にするには、ソースの定義の所に正典の URL の行が要る。`name` など複数の根にまたがる行を `implemented` と `degraded` のどちらにするかは決めが要る。
- 最後に `report` と `report-summary` を走らせて報告を作り直す。

## 3. 要件と資産の対応

| 要件 | 使えるもの | 不足 | 種別 |
|---|---|---|---|
| 1 数・番号・今のもの | 目録・席の順・読み手の口 | 写し・読み手・席の選び方の共有 | Missing |
| 2 名前・本体側名・パス | `same_folder`（`ghost_seats.rs:142`）・MCP の `resolve` | 種類ごとに優先する照合・数字だけの名前 | Missing／Constraint（`key.rs`） |
| 3 項目の値 | 2.5 の表 | descript の 1 回読み・アイコンの移動・`username` の共有 | Missing |
| 4 どの道でも同じ | 4 つの道が同じ読み口 | 登録だけ | ほぼ在る |
| 5.1・5.2 新しさ | 2.3・2.4 の点 | 新しくする合図 | Missing |
| 5.4 最初の台本 | 無し | 起こす前の登録と、自分を先に載せること | Missing |
| 5.5・5.6 待たない・1 時点 | `Arc` の写しの先例 | 写しの形 | Constraint |
| 5.7 読めない項目 | `unreadable_is_none`（`catalog.rs:545`） | 無し | 在る |
| 6 登記 | 根・サウンドの 18 葉・`.ext` のイベント名 | 49 の名前と待っている機能の表 | Missing |
| 7 台帳と文書 | `ukadoc-survey` | `roadmap-draft.md` の行 | Missing |
| 8 テスト | `get_property_tests.rs`（852 行）・2 体の足場 | 新しいテストのファイル | Missing |

## 4. 進め方の案

### 4.1 一覧の値の持ち方

| 案 | 良い点 | 悪い点 |
|---|---|---|
| A 読むたびに走査する | 外の変化がすぐ映る。合図が要らない | 読み手の約束に反する。1 つの台本で 31 体を順に読むと走査が 31 回以上になる。MCP の読みは UI のスレッドを塞ぐ。続けて読む間に番号がずれうる |
| B 出来事ごとに写しを作り直す | 読みはメモリーだけ。1 回の読みが 1 つの時点になる | 合図の漏れが古い値になる。走査を UI で行うか背景で行うかの決めが要る |
| C B に加え、メニューを開いて走査した結果も写しへ入れる | 合図の漏れを補える | メニューとの結び付きが増える |

正典は 2.9.35 の項目の説明で「ゴースト・バルーンの一覧を読み込んだ時点で取得できる(遅延読みではない)」と書いており、SSP も読み込んだ一覧を持つと読める。B を勧める。

### 4.2 数字だけの括弧

| 案 | 良い点 | 悪い点 |
|---|---|---|
| A `parse_seg` で、先頭の区切りが 3 つの根のときだけ `ByName` にする | 小さい。ほかの名前に影響しない | 名前の解釈が根の名前を知る |
| B 区切りに元の綴りの欄を足し、読み手が使う | `ghost-uuid` の大小の保持にも使える | 等しさの比べと正準の文字の決めが要る。`BadIndex` の扱いも直す |
| C 番号を元の綴りつきの型にする | 前のゼロも残る | 番号を使う既存の読み手に広がる |

A は要件を最小で満たす。B は `ghost-uuid` の二度手間を減らす。どちらの設計が先に `main` へ入るかで選び方が変わる。

### 4.3 descript の残りの値

| 案 | 良い点 | 悪い点 |
|---|---|---|
| A `Identity` を広げる | descript の読みが 1 回で済む | 7 項目の決まりを改める。`ghost-material-metadata`・`ghost-uuid` と同じ型を触る。`Identity` を組むテストに広がる |
| B 一覧用の別の型を、写しを作るときに読む | ほかの spec と重ならない | descript を 2 回読む。間に書き換わると食い違いうる |
| C 走査の中で同じ表から `GhostEntry`・`BalloonEntry` の新しい欄を埋める | 読みは 1 回。`Identity` はそのまま | 項目の型を組む所へ広がる |

### 4.4 起動の最初の台本

| 案 | 良い点 | 悪い点 |
|---|---|---|
| A 起動の選択肢に「読み口ができた時に呼ぶ関数」を足し、`Boot` を送る前に登録する | 5.4 を確実に満たす。SHIORI の読み込み中の読みにも効く | `runtime.rs`（891 行）と起動の入口を触る |
| B 席を据えるまで台本を門で待たせる | 台本だけなら確実 | 起動が遅れる。SHIORI からの読みには効かない |
| C 今の順のまま | 触る所が少ない | 5.4 を保証できない。要件を緩める必要がある |

A を勧める。どの案でも、自分のゴーストを先に写しへ載せ、失敗したら外す処理が要る。席の番号は起こした後に振られるので、起こす途中の項目は並びの末尾（切り替えなら元の席の位置）に置く。

### 4.5 全体の組み立て

- **拡張だけ**: 既存の読み手のファイルに足す。ファイルは増えないが、`ghost_session.rs`（763 行）に別の責務が増える。
- **新しい部品**: 写しと照合を純粋な型として `areka-session` の新しいファイルに置き、登録だけを既存の所から呼ぶ。World 無しでテストできる。
- **組み合わせ（推奨）**: 写し・照合・読み手・登記の表は新しいファイル、目録の値とアイコンは `areka-ghost`、合図は既存の出来事の所へ 1 行ずつ足す。

## 5. 仮の前提 Q1〜Q10 の照らし合わせ

| # | コードと記録から分かること |
|---|---|
| Q1 | `ghostlist` は SSP の実測と一致（`doc/ssp-mcp/survey.md` 7.1・7.3 節の 5）。`activeghostlist`・`balloonlist` の記録は無い。測るとよい |
| Q2 | 食い違う記録は無い。SSP の `ghost_name` は本体側名に当たり、相方の名前とフォルダ名だけには当たらない（同 7.4 節）ので、照合の範囲を支える。ただし別の口の実測である。`ghost_name` は名前の前後の空白を削るが、要件 2.3 は削らない（一覧の括弧では未測定）。優先の順の実測は無い。areka の MCP は種類を分けず起きた順の先頭を選ぶ（`resolve.rs:237-240`）。`\![change,ghost]` は `name` の大小を区別し、次にフォルダ名を見る（`ghost_switch_entry.rs:88-91`） |
| Q3 | 正典「バルーンはゴーストごとでなく、一つのベースウェアの元に統括的に管理され、全ゴーストで共有される。」（[全体の構成](https://ukatech.shillest.net/ukadoc-spec/manual_directory.html)）が仮の前提を支える。入れる案も作れる: `balloons_for`（`catalog_roots.rs:261`）はゴーストのフォルダを受け取るので、写しを席ごとに持てばよい。写しの数と走査が起きているゴーストの数だけ増え、番号と件数がゴーストごとに変わる |
| Q4 | SSP の並びの記録は無い。実測の `ghostlist.index(0).name` は `Emily/Phase4.5` だが、フォルダ名順か名前順かは分からない |
| Q5 | `homeurl` は実測と一致。ほかは未測定。着地済みのバルーンの値も空の文字列（`assets.rs:663-670`） |
| Q6 | **理由の文が片方しか挙げていない。** 正典の「ゴースト」のページは `ghost/master/thumbnail.png`、「全体の構成」と「ネットワーク更新」のページは最上位の `thumbnail.png` を載せる。後者は「(myghost)\thumbnail.png: メニューツリーでゴーストの選択時に表示されるサムネイル。」と説明もあり、areka の目録はこちらに合う（完了 `baseware-root-layout` の要件も引用）。形式は png か jpg で、png を pnr に変えた形もあるが、areka は `thumbnail.png` だけを見る |
| Q7 | 値は在るが、ほかのゴーストへ渡す道が無い（2.6）。答えるなら 1〜2 タスク増える |
| Q8 | SSP が答える記録がある（完了 `idle-cpu-load` の設計・SSTP で確認）。食い違いは無い |
| Q9 | 写しを持つ案（4.1 の B）と合う |
| Q10 | 付け替えはできる。`roadmap-draft.md` に 2 本の行を足すことが条件（2.8）。`doc/ukadoc-coverage/briefing-property.md` は、メニューの 4 行の持ち主を本 spec のままでよいと書いているので、付け替えるならそこも直す |

## 6. 規模と分け方

| まとまり | タスクの見積もり |
|---|---:|
| 数字だけの括弧 | 1〜2 |
| 目録の値・サムネイル・アイコンの移動 | 2〜3 |
| 写しと照合（純粋な部分） | 2 |
| 読み手と登録・起こす前の登録 | 3 |
| 起きているゴーストの写しと合図・MCP との共有 | 2 |
| 一覧の写しと合図（根・インストール・更新・写し） | 2〜3 |
| `username` の共有 | 1〜2 |
| 登記の表と見張りのテスト | 1〜2 |
| 台帳・`compat-architecture.md` | 2 |
| 2 体・切り替え・最初の台本の通しのテスト | 1 |
| **計** | **17〜22** |

- **工数 L（1〜2 週間）**: 触るクレートが 5 つ以上あり、起動の順にも手が入る。
- **リスク 中**: 使う型は先例どおりだが、起動の順と、合図の漏れによる古い値が残る。

分け方の案:

1. **分けない**: 台帳を 1 回で直せる。1 本としては大きい。
2. **値（要件 1〜5・8）と登記（要件 6・7.3）に分ける**: 登記の側は 3〜5 タスクで、値の側を待たない。値の側は 14〜18 に収まる。`roadmap-draft.md` は 2 回直す。
3. **分けずに `username` を値なしの登記に留める（Q7 の別案）**: 1〜2 タスク減る。

最初に 3 を検討し、それでも大きければ 2 を取るのがよい。

取る順: ロードマップの「プロパティの動く値」の列は、`currentghost-property-others`・`system-property-values` の後に本 spec を置く。`key.rs` は `ghost-uuid`、`catalog.rs` は `ghost-uuid`・`ghost-material-metadata`・`master-folder-resolve` と重なるので、同時に実装しない。ロードマップの「分け合う所」に本 spec の項目は無い。

## 7. 要件の直しの候補

1. **Q6 の理由**: 正典のサムネイルの場所は 2 か所ある（5 節）。
2. **3.13 と 5.2**: `currentghost.balloon` の名前は、バルーンを読み込んだ時の値である。バルーンを更新して一覧だけ新しくなると、読み込み直すまで 2 つは食い違う。「読み込んだ後に descript が変わっていなければ」の条件が要る。
3. **5.4**: 今の起動の順では満たせない。残すなら起動の順の変更（4.4 の A）を範囲に入れる。確かめるテストを要件 8 が挙げていない。SHIORI の読み込み中の読みを含むかも書かれていない。
4. **2.1**: 括弧の釣り合わない名前は引けない（2.2）。例外として書くか、`key.rs` の区切り方まで直すかの決めが要る。
5. **7.3**: `roadmap-draft.md` の行と件数の更新を挙げていない。挙げないとテストが赤になる。
6. **5.2**: 書ける置き場への写しで `path` が変わる場面が抜けている（2.4）。
7. **4.2**: 4.1 が挙げる 4 つの道のうち、SHIORI の「値なし」の形だけ書かれていない。

## 8. 設計の段へ渡すもの

### 決めること

1. 一覧の写しを作り直す合図と、走査を行うスレッド（4.1）
2. 数字だけの括弧の直し方と、`ghost-uuid` との分担（4.2）
3. descript の値を持つ型（4.3）
4. 起こす前の登録と、自分を先に載せる方法（4.4）
5. 起きているゴーストの選び方を MCP と 1 つにするか
6. `username` を答えるか、値なしに留めるか（Q7）
7. ゴーストの中のバルーンを入れるか（Q3）
8. 照合の優先の順と範囲（Q2）
9. サムネイルの場所と形式、アイコンの解き方の置き場所（Q6）
10. 登記の表の形・置き場所と、「待っている機能」の書き方
11. 複数の根にまたがる台帳の行の状態
12. spec を分けるか（6 節）

### Research Needed

- SSP: `activeghostlist(0)`・`balloonlist(0)`、`ghostlist` の並びの順、同じ名前が複数あるときの選び方、descript に無い `sakuraname`・`keroname`・`name`、`thumbnail`・`icon` の値の形、括弧の中の前後の空白。
- 目録の走査の所要（ゴーストが 30 体ほどのとき）。
- 更新の完了の台本と、`OrderDone` の前後。
- 起動のどの時点で SHIORI からの読みが来るか。

---

# 設計の段の記録（2026-12-23・`261ec32`）

> 8 節の「決めること」の答えは `design.md` に在る。ここには、確かめた事実、比べて取らなかった案、危ない所だけを書く。
> 調べ方は、今あるしくみへの足しなので軽い調べ（`design-discovery-light.md`）。`cargo` と SSP の実測は無い。
> 使ったスキル: `kiro-spec-design`（型と見直しの門）・`japanese-writing`（文の書き方）。

## 9. ギャップ分析から直した点

| 項目 | ギャップ分析 | コードを読んで分かったこと |
|---|---|---|
| 登録する形の数（2.1 節） | 約 88（37・34・17） | `username` を登記に留めると 82（34・31・17）。`balloonlist` の `current` は正典に無い |
| 更新の完了の台本と `OrderDone` の前後（8 節） | Research Needed | `update/worker.rs` の `spawn` は、`run_order` が全部の知らせを送り終えた後で `OrderDone` を頼む。`KanadePorts::raise` は kanade の返事を待つので、窓口で一覧を新しくすると知らせの台本に間に合わない。書いた背景のスレッドが、知らせの前に走査する |
| SHIORI の読みが来る時点（8 節） | Research Needed | `GhostHostSink` は `boot_wired` の中で読み口より後に作られ、SHIORI のスレッドもその後に起きる。読み口の直後に登録すれば、いつ聞かれても間に合う。測りは要らない |
| 根の並びの変更（2.4 節） | `apply` で合図 | 変更の記録は、落ちた NAS で UI を止めないように `roots-log` で走査している（`queue_change_log` の説明文）。一覧の走査も同じスレッドに載せる |
| バルーンの読み直し | 挙げていない | `finish_balloon` は、読み直しのとき `reload_skin_applied` で戻り、`set_current_balloon` を呼ばない。3.12 を守るには両方で 1 フォルダを読み直す |
| 一覧の組み立て（4.3 節） | 案 A〜C | `catalog_roots` の `union` は型を選ばない。一覧用の型を渡せば、descript の読みは 1 回で、`GhostEntry` も `Identity` も触らない（案 D） |
| 台帳の持ち主 | 完了の後は生きた spec へ | `[[spec]]` の行は `completed/` の名前でもよい（`spec_checks.rs` の腕 b）。`[[owner_completed]]` は、行が全部 `implemented` か `degraded` のときだけ使える（腕 e） |

## 10. 比べた案

### 一覧を新しくする所

| 案 | 取らなかった理由・取った理由 |
|---|---|
| 全部を UI のスレッドで、窓口の頼みを受けて行う | 更新の知らせの台本に間に合わない。根の並びの変更で NAS に止められる |
| 専用の走査のスレッドを 1 本起こし、全部を頼む | 起動は終わりを待つ必要があり、UI が待つ点は同じ。スレッドと終了の手順が増える |
| **出来事が起きたスレッドで行う（採用）** | 写しは `Arc` なのでどこからでも書ける。知らせの前に終えられる |

### 起こす途中のゴーストの載せ方

| 案 | 取らなかった理由・取った理由 |
|---|---|
| 席を先に据えてから実行系を起こす | 席の結線・名簿・窓の順が全部変わる |
| 台本の門で、席を据えるまで待たせる | SHIORI の読みに効かない。起動が遅れる |
| **途中の項目を写しに足し、次の `settle` で World から組み直す（採用）** | 失敗のときに外す処理が要らない。席の番号が無くても、フォルダで自分を指せる |

### 読み口を渡す口

| 案 | 取らなかった理由・取った理由 |
|---|---|
| `GhostBootOptions` に欄を足す | 組み立てる所が約 40 か所ある |
| `boot_with_gate` に 8 つ目の引数を足す | clippy の引数の数の決まりに当たる |
| `BootShell` に入れる | シェルの置き場の型で、意味が合わない |
| **`gate` と合わせて `BootHooks` にする（採用）** | 呼ぶ所は本番 2・委譲 1・テスト 3 だけ |

### 待っている名前の表の形

| 案 | 取らなかった理由・取った理由 |
|---|---|
| 読み手として登録し、常に値なしを返す | 値の元ができた側の登録と取り合う。働きは登録しないのと同じ |
| `dotted.rs` に足す | URL の行の数を数えるテストと、459 行のファイルに重なる |
| **`vocab/pending.rs` に名前と待っている機能の表を置く（採用）** | 読みの道に触れない。名前の数をテストで固定できる |

## 11. まとめ直し（synthesis）

- **まとめた点**: 3 つの一覧は、同じ項目の型・同じ照合・同じ読み手で扱える。違いは、項目の顔ぶれと `current` の有無だけで、表に書ける。
- **今ある物を使った点**: 隠れと並びは `union`、descript の読みは `read_descript`、アイコンは `icon_image::resolve`、`path` の形は `balloon_names` の中の式、MCP の顔ぶれは `active` の選び方。新しく書くのは、写し・照合・登録だけになる。
- **削った点**: 走査の専用のスレッド、席ごとの写し、読み手ごとの型、失敗を外す専用の処理、登記の表を引く本番の道。

## 12. 危ない所

- **新しくする点の漏れ**: ゴーストのフォルダへ書く経路が増えたときに `rescan` を忘れると、次の起動か切り替えまで古い値になる。`design.md` の Revalidation Triggers に書いた。
- **起動の走査の所要**: 未測定。`design.md` の「測ること」の 1。
- **`worker_tests.rs`（974 行）**: 欄の 2 行を足すと 976 行。ここにはテストを足さない。
- **`[briefs].count` と `owner_count`**: ほかの spec が先に台帳を触ると、`design.md` の件数は変わる。実装を始めるときに数え直す。

## 13. 見直しの門の結果

- 要件の番号 68 個が全部、対応の表に在る（機械の確かめ）。境界の 4 つの節とファイルの計画に空欄は無い。
- 1 回目の見直しで 4 つを直した: 8 節へ登記する点の数（12 → 11）、写しの項目を `Arc` で分け合う形、測ることの 1 を今の関数で先に見積もる手順、バルーンで読まない値の書き方。2 回目で直す所は無かった。
- 要件の抜けと矛盾は見つからなかった。解釈を選んだ点は `design.md` の Open Questions に在る。

### 参照

- [activeghostlist](https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#activeghostlist)・[property.get](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#property.get)・[property.set](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#property.set)（2026-12-23 に ukadoc の MCP で引いた）
