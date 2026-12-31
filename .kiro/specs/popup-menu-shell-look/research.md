# ギャップ分析: popup-menu-shell-look

> 2026-12-30 作成。対象は `main` の `51b6da6`。要件（`requirements.md`・未承認）と今のコードの差を調べ、進め方の案を並べる。決めは要件の討議と設計で行う。
> コードと文書を読んだだけで、ビルド・テスト・SSP の測りは行っていない（Linux）。SSP に頼る値は、すべて要件の S1〜S7 のまま「未確認」である。
> パスの `menu/`・`seriko/`・`runtime/`・`parsers/`・`kanade/` は、それぞれ `crates/areka/src/menu/`・`crates/areka-seriko/src/`・`crates/areka-runtime/src/`・`crates/areka-parsers/src/package/`・`crates/areka-kanade/src/` を指す。行番号は上の `main` の値である。
> `dressup-change-events` は未実装なので、`change_by_user`・`take_dress`・`DressItem` の新しい欄は、向こうの設計の文書だけが根拠である。

## 1. 要約

- **表示の側はほぼ揃っている**。入れ子のサブメニュー・サブメニューの中の区切り線・チェックは、WinUI でも Win32 でも今のコードで出せる。`areka-reactor` には触らずに済む（brief の主張のとおり）。足りないのは、登記の型（`MenuItem`・`ItemBody`）に区切り線が無いことだけである。
- **枠を丸ごと出さない口が無い**。供給関数は必ず `MenuItem` を返すので、`hidden`（要件 2.2）には型の変更が要る。brief の「見つけた穴」に載っていない。
- **着せ替えの一覧を UI が受け取る道は決まっていない**。`take_dress` は、`dressup-change-events` の設計が UI のスレッドから呼ぶことを禁じている。待たない道が 2 つ在る（4.1）。一覧と、作者が書いた並びの運び方の選び方しだいで、brief の「触るファイル」に無い `areka-runtime` にも触る（6 章の 1・2）。
- **要件の直しが要る所**: 連れとしてだけ着ている項目は、選んでも外れない（要件 4.3）。合成シェルでは、一覧から消えた項目を選んでも状態が変わる（要件 4.7）。シェルの `descript.txt` は起動 1 回で 3 度読まれるので、今の記録の置き方では「1 回だけ」（要件 5.4）にならない。
- 規模は **M〜L**（タスク 8〜11）、リスクは **Medium**。

## 2. 今のコード

### 2.1 メニューの組み立て

> 今の形: `main.rs` の `wire_body_after_runtime` は無い。枠の登記は `menu/mod.rs` の `wire_runtime_menu` に在り、メニューの受け手が知らせ `RuntimeWired` を受けて呼ぶ。`shell_frame::register` から呼べば、この関数に行を足さずに済む。

| 所 | 今 | この spec に効くこと |
|---|---|---|
| `menu/mod.rs:83-141` `Frame`・`Frame::ALL` | 枠は 17 種。判別値を登記の添字に使う | 1 種足す。`FRAME_CAPTIONS`（`menu/captions.rs:32-78`）の並びも同じ位置に足す |
| `menu/mod.rs:152` `Supplier` | `Fn(&World, &MenuContext) -> MenuItem`。`snapshot`（214-222 行）は、登記の在る枠を必ず 1 項目にする | **「今回は出さない」を返せない**。要件 2.2 に足りない |
| `menu/mod.rs:144-149` `MenuContext` | 席とスコープ番号を持つ | 要件 1.1 はこれで足りる。アイコンからはスコープ 0 で開く（`menu/tray_open.rs:31`）ので、要件 1.3 も足りる |
| `menu/mod.rs:158-184` `MenuItem`・`ItemBody` | 中身は `Action`・`Choice`・`Submenu(Vec<MenuItem>)` の 3 つ | **子に区切り線を置けない**。要件 3.5 に足りない。入れ子とチェック（`checked`）は表せる |
| `menu/plan.rs:18-36` `PlanEntry` | `Submenu` の `children` は `Vec<PlanEntry>` で、`Separator` を持てる | 計画の型は足りている。`convert`（144-184 行）が登記から写す所だけ直す |
| `menu/plan.rs:105-120` | 1 段目の区切り線は、まとまりの間だけに入る。先頭・末尾・連続は構造の上で生じない | 子の区切り線を 1 本にまとめる・端を省く決まりは無い。要件 3.5 のために足す |
| `menu/plan.rs:188-199` | 登記の名前は `&` を `&&` に写す | カテゴリ名・パーツ名に `&` が在っても、足す物は無い |
| `menu/layout.rs:34-56` `SECTIONS` | 「シェル」→「バルーン」→「位置を戻す」 | 「シェル」の下に 1 行足す（要件 1.2） |
| `menu/shell_frame.rs:76-126` `skin_frame` | 子が無ければ選べない見出しにする | 要件 1.4・5.1 の手本 |
| `menu/icons.rs`・`crates/areka/menu-icons/` | 枠ごとに図形を 1 つ持つ。原本の SVG と割り当ての表は `menu-icons/README.md` | 図形が 1 つ要る。開発者が選ぶ待ちが入る（要件 1.6） |

表示の 2 つの道は、次のとおり足りている。

| 要ること | WinUI | Win32 |
|---|---|---|
| 入れ子のサブメニュー | `areka-reactor/src/api.rs:142-147` の `SubmenuDescription::entries` は `Vec<MenuEntry>`。`reactor_thread/menu.rs:398-433` の `append_entries` が再帰で組む | `menu/win32.rs:110-151` の `build` が再帰で組む |
| サブメニューの中の区切り線 | 同じ `append_entries` の `MenuEntry::Separator`（428 行）が、どの段でも効く | `build` の 147 行が、どの段でも効く |
| チェック | `reactor_thread/menu_row.rs:29-60`。アイコンの無い行は `ToggleMenuFlyoutItem` になる | `MF_CHECKED`（126 行） |
| 行の高さと余白 | 同じファイルの `dress` が全部の行に当てる | OS に任せる |

計画から WinUI の記述への写し（`menu/describe.rs:21-52`）も再帰で、直す所は無い。サムネイルを出すのは `ItemBody::Choice` の行だけなので（`plan.rs:153-176`）、着せ替えの行は `Action` でよい。

登記は `crates/areka/src/main.rs:459-476` の `wire_body_after_runtime` が枠ごとに呼ぶ。**新しい枠を同じ書き方で登記すると `main.rs` に 1 行足すことになり、brief の「`main.rs` には触らない」と食い違う**。`ghost_frame::register` が `call_ghost_frame::register` を呼ぶ形（`menu/ghost_frame.rs:23-27`）に倣い、`shell_frame::register` から呼べば避けられる。

### 2.2 メニューを開く順と待ち方

1. 右ボタンを離すと、`menu/trigger.rs:319-347` の `ask` が、供給関数を全部その場で呼んで登記の写しを取り、項目名の照会を kanade へ送る。返事は待たない。
2. `poll_menu_query` が毎 tick 返事を覗く。上限は 1,000 ミリ秒（`menu/captions.rs:111`）で、過ぎたら既定の名前で出す。
3. 計画を作り、WinUI か Win32 で出す。閉じた後に `act` が動作を 1 回呼ぶ。

供給関数は `&World` だけを受け取り、tick の中で動く。ここで返事を待つと、画面が止まる。覗きながら待つ仕組み（`PendingQuery`・`ReplyReceiver::try_recv`）は手本として使える。

### 2.3 着せ替えの一覧と当て方（seriko）

> 今の形: `SessionHooks` は無い。席の seriko の送り手は `areka_interface::seat_ghost::seat_seriko` で引く。

| 所 | 今 | この spec に効くこと |
|---|---|---|
| `seriko/bind_list.rs:20-48` `dress_list` | 書かれた順・同じ名前は 1 件。合成シェルでは、今の借り口の分、自前の残りの順 | 自動の並び（要件 3.1・3.7）の材料になる。`ScopeStates` を引数に取り、それは seriko のスレッドだけが持つ |
| `seriko/bind_list.rs:12-17` `DressItem` | `category`・`part`・`policy`・`worn` | 選び方と印は決められる。`id`・`must_select`・`multiple` は向こうが足す |
| `seriko/bind.rs:374-393` `policy` | `multiple` が在れば `Multiple`、次に `mustselect`、どちらも無ければ `Default` | 要件 4.4（`mustselect+multiple` は外せる）と合う |
| `seriko/bind.rs:588-592` `apply_named_bind` | 着ている `mustselect` のパーツを脱がせる指令は断る | 要件 4.4 の「着たまま」は、着る操作を渡せば満たせる |
| `seriko/state_hover.rs:21-77` `WornBinds`、`seriko/actor_scope.rs:161-168` | 着ている組と、合成シェルの最後の面の写しを、`SerikoSink` 越しにほかのスレッドが待たずに読める。一度も着せ替えていなければ `None` | 一覧を UI で組む案（4.1 の案 A）の材料 |
| `runtime/frame/wiring.rs:158` | UI のスレッドが、今のシェルの `BindResolver`・`DefaultBinds` の写しを席ごとに持つ。公開の範囲は `areka-runtime` の中 | 同上。`areka` からは読めない |

`SerikoSink` は、`&World` から `SessionHooks::seriko_sink`（`runtime/session_hooks.rs:25`）で引ける。

### 2.4 シェルの `descript.txt` の読み

- 着せ替えの行は `parsers/resolve_bind.rs:86-228` の `read_bindgroups` が読む。`split_scope`（232-242 行）が `sakura.`・`kero.`・`char*.`（2 以上）を分けるので、`menu`・`menuitem*`・`menuitemex*` の腕をここに足せる。読む所はまだ無い（`crates/` を `menuitem` で引いて 0 件）。
- 表はキーの字の順に回る（115 行）。`menuitem10` が `menuitem2` より先に来るので、番号の順（要件 3.3）には並べ直しが要る。
- `menuitemex0` は `menuitem` でも始まる。接頭辞を見る順を決める。
- 番号の欄は `decimal_u32`（326-332 行）が読み、`menuitem00` のように 0 で始まる番号は読まない。`menuitem*` にも同じ決まりを当てるかは、要件に書かれていない（要件 3.6 は ID の側だけを言う）。
- 要件 3.6 の「`bindgroup*.name` に無い ID」は、全部の行を読んだ後でなければ判定できない。
- **`resolve_with_shell` は、起動で少なくとも 3 か所から呼ばれる**: `crates/areka-placement/src/source.rs:143`・`crates/areka-ghost/src/runtime.rs:679`・`runtime/assets.rs:398`。ゴーストの読み直しでは `crates/areka-session/src/reload.rs:722` も呼ぶ。どれも `read_bindgroup_defaults`（`parsers/resolve_shell.rs:206`）を通り、今の着せ替えの行の `warn!` は呼ばれた回数だけ出る。同じ書き方で記録すると、要件 5.4 の「1 回だけ」を満たさない。
- `read_bindgroup_defaults_quiet`（67-74 行）は、記録を出さず、崩れた行を値で返す。1 か所だけで記録する形の手本になる。

### 2.5 項目名のリソース

- `dressuprootbutton.caption` は `ALLOWED_RESOURCE_IDS`（`kanade/schedule/resources.rs:43-111`・29 名）に無い。表に無い名前は kanade が断る。
- 足す所は、表の 1 行と説明の件数、同じファイルのテストの並び（204-238 行）である。返事の扱い・期限切れ・既定の名前は、今の `menu/captions.rs` がそのまま受け持つ。
- 語彙の表（`crates/areka-sylphya/src/vocab/shiori_resource.rs:131`）には既に在る。

### 2.6 数を固定しているテスト

枠を 1 つ足すと、次の期待値が変わる。どれも手で書いた値である。

- `menu/layout_tests.rs:186-199`（枠 17・1 段目 14 行・区切り線 4 本）と、全部の枠の写し `full_snapshot`
- `menu/captions_tests.rs:110-113`（表 17 行）
- `menu/icons_tests.rs:135-157`（図形 21 個）と、枠の登記の並び（76-86 行）
- `kanade/schedule/resources.rs:204-238`（名前 29 個）

`Supplier` の型を変えるときは、`snapshot` を直に呼ぶ `session_tests/shell_balloon_switch_session_tests.rs:134` など 5 ファイルのテストも確かめる。`ScopeBinds` に欄を足すときは、全部の欄で組むテスト（`parsers/resolve_bind_tests.rs:7`・`seriko/bind_tests.rs:459`・`crates/areka/src/runtime_tests/shell_carry_tests.rs:56` ほか）を直す。向こうの `addid` も同じ所を触る。

## 3. 要件と資産の対応

印は、**在**＝今のまま足りる、**足**＝足す物がある、**測**＝SSP の測り待ち、**要**＝要件の側に決めか直しが要る。

| 要件 | 印 | 足りない物・根拠 |
|---|---|---|
| 1.1・1.3 | 在 | `MenuContext::scope`、アイコンからはスコープ 0 |
| 1.2 | 足 | `SECTIONS` に 1 行 |
| 1.4 | 足・測 | `skin_frame` と同じ形。S7 |
| 1.5 | 足・要 | kanade の表に 1 行（6 章の 3） |
| 1.6 | 足 | 図形 1 つと開発者の選択 |
| 1.7・1.8 | 在 | 2.1 の表 |
| 2.1〜2.5 | 足 | parsers の読みと、UI まで運ぶ道（4.2） |
| 2.2 | 足 | 枠を出さない口（4.3） |
| 2.6・3.6・5.4 | 足・要 | 記録を 1 か所で 1 回だけ出す作り（4.2・5 章の 3） |
| 3.1・3.2 | 足・測 | 一覧をカテゴリで束ねる計算（純粋な関数）。S2・S3 |
| 3.3・3.4 | 足・測 | 番号の順の並べ直しと、見出しのまとめ。S4・S5 |
| 3.5 | 足 | 子の区切り線と、端・連続の始末（4.3） |
| 3.7 | 足 | 一覧は名前で 1 件。手書きの並びだけ重なりを落とす |
| 3.8 | 足 | 自前の番号から名前を引く。`BindResolver::name_of`（`seriko/bind.rs:420`）が使える |
| 4.1 | 足・要 | 一覧を受け取る道（4.1）。連れの印は 5 章の 1 |
| 4.2・4.4 | 足 | `change_by_user` に `Some(true)` を渡す。S6 |
| 4.3 | 足・要 | `Some(false)` を渡す。連れだけは外れない（5 章の 1） |
| 4.5 | 在 | seriko の受信箱へ入れるだけで、台本を止めない（向こうの設計） |
| 4.6 | 測・要 | S1。5 章の 4 |
| 4.7 | 要 | 合成シェルで食い違う（5 章の 2） |
| 5.1・5.2 | 足 | 受け取る道の選び方で中身が変わる（4.1） |
| 5.3 | 足 | 選んだときの `info!` を枠の動作に足す。`change_by_user` の返り値は、送れたかだけを表す |
| 7.1〜7.3 | 足 | 供給関数と計画は OS の表示なしで試せる（`menu/*_frame_tests.rs` の形） |
| 7.5 | 足・要 | 9 行と 1 行は在る。`menu.*` の 21 行の担当は 6 章の 9 |
| 7.6・7.7 | 足 | `doc/settings-map.md:393` に「予定の項目」の行が在る。マニュアルは表のほかに、メニューの写しの絵（`book/src/usage-menu.md:19`）も古くなる |

## 4. 進め方の案

### 4.1 着せ替えの一覧をどう受け取るか

| 案 | 中身 | 良い点 | 気になる点 |
|---|---|---|---|
| **A 写しから組む** | `areka-runtime` に、UI が持つ `BindResolver`・`DefaultBinds` と `SerikoSink` の写しから、その場で一覧を返す関数を足す。計算は `areka-seriko` の純粋な関数に置く | 待たないので、要件 5.2 の上限が要らない。`trigger.rs` を変えない。`dressup-state-save` の `dress_altered` も同じ読み方をする | `dress_list` は `ScopeStates` を取るので、写しから組む入口が別に要る。連れの計算（`addid`）も写しに当てる。受信箱にまだ残っている着せ替えは印に出ない。シェルの差し替えの最中は、UI の定義と seriko の写しが食い違う間が在りうる |
| **B 頼んで覗く** | `ask` で seriko にも一覧を頼み、`PendingQuery` が 2 つの返事を毎 tick 覗く。返事がそろうか期限が来たら、着せ替えの行を組む | 一覧は seriko の 1 か所で組む。先に入った着せ替えが全部入る。要件 5.1・5.2 の文のまま作れる | 着せ替えの枠だけ、行を後から組む作りになる（見出しの照会は先に出す）。`trigger.rs`（746 行）が変わる。`take_dress` とは別に、待たない口を seriko に足す |
| **C `take_dress` で待つ** | 供給関数の中で返事を待つ | 口を足さない | `dressup-change-events` の設計「UI のスレッドと seriko のスレッドから呼ばない」（Allowed Dependencies）に反する。待つ間は画面が止まる。向こうの決めを変えないかぎり採れない |

どちらの案でも、頼む中身は「知らせていない変化」を消さない物に限る。`take_dress` の `Changes`・`FreshList` を使うと、`OnDressupChanged` が届かなくなる。

### 4.2 表示の指定と手書きの並びをどう運ぶか

| 案 | 中身 | 触るクレート | 気になる点 |
|---|---|---|---|
| **甲 `ScopeBinds` に欄を足す** | 読んだ値を `BindResolver` に載せ、一覧と一緒に渡す | parsers・seriko・runtime | 着せ替えの当て方に関わらない値を seriko が持つ。合成シェルの相手の表にも値が入るので、使わないことをテストで固定する |
| **乙 別の表で持つ** | parsers が `MountModel` に別の表を出し、`ShellAssets` と席の結線が運ぶ | parsers・runtime | seriko は変わらない。運ぶ欄が増え、シェルの差し替え（`runtime/frame/switch.rs:452-500`）で入れ替える行も要る |
| **丙 開くたびに読む** | `dressup_frame.rs` が、今のシェルのフォルダの `descript.txt` を記録なしの読みで読む（「シェル」枠の目録と同じ考え方） | parsers・areka | 運ぶ道が要らない。ファイルを書き換えると、読み直す前に並びだけが新しくなる。記録を「読み込むたびに 1 回」にする所が別に要る |

記録を 1 回にするには、甲・乙なら parsers が問題を値で返し、`runtime/assets.rs`（1 回の読み込みで 1 度通る）が記録する形が考えられる。

### 4.3 枠を出さない口と、子の区切り線

**枠を出さない口**（要件 2.2）:

- `Supplier` の返り値を `Option<MenuItem>` にする。意味がいちばん素直で、17 枠の供給関数とテストに機械的な直しが入る。
- `snapshot` か `plan` に、出さない印（たとえば `ItemBody` の 1 種）を通す。直す所は少ないが、「項目なのに出ない」値が型に残る。

**子の区切り線**（要件 3.5）:

- `ItemBody` に 1 種類足す。`dressup-state-save` の設計（仮定 P3）が「無かったとき」に書いた形と同じである。`MenuItem` の名前や選べるかの欄が、区切り線では意味を持たない。
- `Submenu` の子を「項目か区切り線」の型にする。無意味な欄は残らない。`Submenu` を組む所と読む所（`captions.rs` の `collect_caption_resources` を含む）を全部直す。

端と連続の始末を `plan.rs` の側に置けば、`dressup-state-save` が末尾に足す区切り線にも同じ決まりが効く。着せ替えの枠の側に置けば、ほかの枠に影響しない。

### 4.4 全体の組み方

| 選び方 | 中身 | 向き・不向き |
|---|---|---|
| 今の部品を広げる | 並びの計算を `shell_frame.rs` や `plan.rs` に足す | ファイルは増えない。着せ替えの決まり（自動・手書き・選び方）がほかの枠と混ざる |
| 新しい部品を作る | メニューの枠の外に、着せ替え専用の道を作る | 表示・記録・照会を作り直すことになる。利点が見当たらない |
| **両方を使う** | 並びと選び方は新しい `menu/dressup_frame.rs` に純粋な関数で置き、表示・照会・登記は今の部品を少し広げる | brief と `dressup-state-save` の仮定 P6（子を組む所は `dressup_frame.rs` の 1 か所）に合う |

## 5. 要件と食い違う所

1. **連れとしてだけ着ている項目は、選んでも外れない**（要件 4.1・4.3）。要件 4.1 は連れ（`bindgroup*.addid`）にも印を付け、4.3 は印の付いた項目を選ぶと「外す」と書く。`dressup-change-events` の要件 11.6 と M13 では、元を着ている間に連れへ `0` を送っても脱げない。向こうの設計も「連れとしてだけ着ている項目へ `1` を送ると、じかに着ている物になる」とする。このため、`mustselect` の無いカテゴリの連れを利用者が選んでも、姿は変わらず、知らせも届かない。要件 4.2 の「着ていた別のパーツを外す」も、別のパーツが連れなら外れない（向こうの A3）。
2. **合成シェルでは、一覧から消えた項目を選んでも状態が変わる**（要件 4.7）。サーフェスの切り替えで借り口が替わっても、名前がどれかの借り口に在れば `apply_named_bind` は全部の借り口へ当てる（`seriko/bind.rs:584-586`・`seriko/bind_lent.rs` の `find`・`apply_part`。記録は `bind_not_in_shown_surface`）。今の絵は変わらなくても、着ている組は変わり、その名前の在る面を出した時に効く。シェルを替えた場合も、新しいシェルに同じ名前が在れば当たる。「姿を変えず」を守るには、選んだ時にもう一度一覧と照らす手順が要る。
3. **記録は 1 回にならない**（要件 5.4）。2.4 のとおり、同じ `descript.txt` を 1 回の起動で 3 度読む。
4. **送る時機の仮の答えが、向こうと逆である**（要件 4.6・S1）。S1 の「台本が終わるまで待つ」は、根拠に `dressup-change-events` の要件 7.2 を挙げる。向こうの 7.2 は「メニューができるまでは要件 3 と同じ」とだけ決めている。M9 の仮の答えは「届く。すぐ届く」で、決めはこの spec に任されている。向こうの設計（出口の規則 `settle`）のまま使えば S1 の仮の答えになり、M9 の仮の答えに合わせると kanade を直すことになる。

食い違わないことを確かめた物:

- `mustselect` は「いつも着る」（`dressup-state-save` の仮定 P4）と、要件 4.4 の「`multiple` も在れば外す」は、`DressItem::policy` で分ければ両立する。`policy` は両方書いたカテゴリを `Multiple` にする。向こうが足す `must_select` の欄で分けると、要件 4.4 に反する。
- `dressup-state-save` の仮定 P1（右クリックしたキャラクターの分）・P2（`hidden` で枠を出さない）・P3（子の区切り線）・P5（名前で並ぶ）・P6（組む所が 1 か所）は、要件か 4 章の案で満たせる。
- 向こうの「最初の姿に戻す」は枠の子に足される。要件 1.4・5.1 の選べない見出しの下では、その項目も開けない。着せ替えの項目が無いなら戻す物も無いので困らないが、手書きの行が全部使えないシェル（要件 3.6）では、台本が着せた分を戻せなくなる。

## 6. 設計・討議へ渡す決め事

**触るクレートが答えで変わる物**には、変わる先を書いた。

1. **一覧を受け取る道**: 4.1 の A か B。A は `areka-seriko`・`areka-runtime`、B は `areka-seriko`・`areka` の `trigger.rs` と、席の送り手を引く所に触る。要件 5.1・5.2 の「返事が来ない」は、A では「写しか定義が無い」に読み替わる。
2. **表示の指定と手書きの並びを運ぶ道**: 4.2 の甲・乙・丙。甲・乙は `areka-runtime` に触る。
3. **見出しの名前を `dressuprootbutton.caption` で変えられるようにするか**（Q2）: するなら `areka-kanade` に触る（表の 1 行とテスト）。しないなら kanade は変わらず、要件 1.5・7.5 を落とす。
4. **台本が流れている間に選んだときの送る時機**（Q1・S1）: 待つなら kanade は変わらない。すぐ送るなら `areka-kanade` の `schedule/dressup.rs`（向こうが作る）の引き取る条件を変える。返事の台本が、流れている台本を置き換えるかも決める。
5. **連れとしてだけ着ている項目の印と、選んだときの動き**（5 章の 1）: ⑴ 印を付け、選んでも変わらないと要件に書く、⑵ 印を付けて選べない行にする、⑶ じかに着ている物だけに印を付ける、が考えられる。⑵ と ⑶ には「じかに着ているか」を見分ける値が要り、`DressItem` に欄が増える（`areka-seriko`）。
6. **開いている間に状態が変わったときの当て方**（5 章の 2、要件 4.3・4.7）: 台本が、開いている間に印の付いた項目を脱がせた場合、`Some(false)` では何も起きず、`None`（今の反対）では着る。`dressup-state-save` の仮定 P4 は `Some(…)` を前提にする。あわせて、選んだ時に一覧と照らし直すか、要件 4.7 を「名前がもう無い」場合に狭めるかを決める。
7. **S6 が外れたとき**: SSP が `mustselect+multiple` で最後の 1 つを外させないなら、当て方（`seriko/bind.rs` の `policy`）の決め直しになる。要件の Out of scope「着せ替えの当て方」にぶつかる。
8. **枠を出さない口と区切り線の型、端の始末の置き場**（4.3）。
9. **網羅台帳の `menu.*` の 21 行の担当**: `doc/ukadoc-coverage/ledger/assets.toml` の `owner = "popup-menu-shell-look"` は 22 行で、うち 21 行はこの spec が作らない `menu.*` の色・絵・位置である（残り 1 行は `sakura.menu`）。要件 7.5 はこの 21 行に触れていない。完了した spec の名前が担当に残るので、外すか、別の担当にするかを決める。着せ替えの 9 行のうち、`sakura.menu` のほかの 8 行と `dressuprootbutton.caption` の行は、`owner` が空である。
10. **同じ段に同じパーツ名が並ぶとき**（要件 3.3・3.7・S4）: 手書きの並びはパーツ名だけを出すので、「服」の「赤」と「リボン」の「赤」は同じ文字の行になる。要件 3.7 が 1 つにするのは、カテゴリ名も同じ物だけである。このままにするか、重なるときだけ「カテゴリ名 - パーツ名」にするか。
11. **`menuitem*` の番号の綴り**: `menuitem00` のような番号を、ほかの着せ替えのキーと同じに読まないとするか。読まないなら、要件 3.6 の飛ばす理由に足す。
12. **登記の場所**: `main.rs` に 1 行足すか、`shell_frame::register` から呼ぶか（2.1）。`crate-tangle-interface` の着地の後は、登記の並びがメニューの側へ移る（7 章）。

## 7. 隣の spec と順

> 今の形: `crate-tangle-interface` は着地済みで、この章に書いた「移る」「無くなる」は済んでいる。

- **`dressup-change-events`**（先に着地・未実装）: `DressItem`・`dress_list`・`SerikoSink` の口・`runtime/dress_source.rs` を作る。案 A・B とも、この上に足す。
- **`crate-tangle-interface`**（設計とタスクは承認済み・走っている）: 設計を見るかぎり、`menu/` のファイルは別のクレートへ移らない。変わるのは次の所である。
  - 枠の登記: 今の `main.rs` の `wire_body_after_runtime` から、知らせ `RuntimeWired` のメニューの受け手へ移る（設計 952 行の「枠の登記 11 本」）。
  - `SessionHooks::seriko_sink`: 無くなり、席のゴースト `SeatGhost` を直接読む形になる（同 109 行）。
  - `menu/mod.rs` の系の登録: `InputSlot` の組へ移る（同 236 行）。
  - この文書の行番号と、`change_by_user` の中の引き方は、着地の後に測り直す。
- **`dressup-state-save`**（後に着地）: `dressup_frame.rs` の子の末尾に足す。

## 8. 調べが要ること（設計の段へ）

- 正典の `menuitemex*` は「「メニュー名」で示した階層以下に表示」と書く。メニュー名の中に区切りの字を書いて 2 段以上を指せるのかは、正典に書かれていない。S5 と一緒に SSP で測る候補である。要件 3.4 は 1 段だけを前提にしている。
- メニュー名にカンマを含められるか。値を最初のカンマで切るか、最後のカンマで切るかが変わる。
- 案 A で、シェルの差し替えの間に UI の定義と seriko の写しが食い違う長さと、その間にメニューを開いたときの見え方。
- 項目の数が多いシェルで、WinUI のサブメニューが画面の高さを越えたときの見え方（スクロールの有無）。実機で見る。
- 検体のシェルには `menu`・`menuitem*` を書いた物が無い（リポジトリの `descript.txt` を引いて 0 件）。テストには作り物の `descript.txt` が要る。

## 9. 規模とリスク

- **規模: M〜L**（タスク 8〜11）。brief の見積もり 7〜10 に、枠を出さない口と、並びや一覧を UI まで運ぶ道の分が増える。
- **リスク: Medium**。表示の部品は揃っていて新しい技術は無い。先に要る spec が未実装で口の形が変わりうることと、SSP の測り 7 件が残っていることが理由である。S1 と S6 が外れると、kanade か seriko の決まりまで直しが広がる。

## 10. 設計で決めたこと（2026-12-30）

設計は `design.md`。ここには、比べた結果と理由だけを残す。調べ方は、今の作りに足す場合の軽い調べである。使ったのは `japanese-writing`（文章）と、正典の引き直し（ukadoc の `menu`・`menuitem*`・`menuitemex*`。要件の引用と同じ文だった）。外のライブラリは足さないので、ウェブの調べはしていない。

### 6 章の 12 件への答え

| 番号 | 決め | 理由 |
|---|---|---|
| 1 一覧を受け取る道 | A（写しから組む） | 待たない・`trigger.rs` を変えない・待っている知らせに触れない。気になる点の「連れの計算」は、上流が `DefaultBinds` に持たせる計算を呼べば済む |
| 2 指定を運ぶ道 | 甲（`ScopeBinds` に欄、`BindResolver` に載せる） | 運ぶ道と入れ替えがもう在る。丙は、開いた時のファイルと読み込んだ定義が食い違う |
| 3 見出しの名前 | リソースで変えられるようにする（要件の Q2） | kanade は表の 1 行と、その固定のテストだけ |
| 4 送る時機 | 台本の終わりまで待つ（要件の Q1） | 上流の `settle` のまま。S1 が違えば報告する |
| 5 連れだけの項目 | 印を付け、選んでも変わらない（要件の Q11） | `DressItem` に欄を足さない |
| 6 開いている間の変化 | 開いた時の印から `Some(…)` を渡す。照らし直しはしない（要件の Q12） | 無い名前は seriko の `NotFound` が断る |
| 7 S6 が外れたとき | 渡す値で済めば表を直す。当て方に及ぶなら報告して止まる | 当て方は要件の範囲の外 |
| 8 型と始末の置き場 | `register_optional`・`ItemBody::Separator`・始末は `plan.rs` | 下の「供給関数の型」 |
| 9 `menu.*` の 21 行 | 担当を空に戻す（要件の Q14） | — |
| 10 同じパーツ名 | そのまま並べる（要件の Q13） | — |
| 11 `menuitem00` | 読まずに記録する（要件の Q6） | 今の `decimal_u32` を使う |
| 12 登記の場所 | `shell_frame::register` から呼ぶ | `main.rs` にも、`crate-tangle-interface` の受け手にも行を足さない |

### 供給関数の型

4.3 の 2 案（返り値を `Option` にする・出さない印を値に足す）のほかに、`register` を残して `register_optional` を足す形を選んだ。返り値を変える案は 17 枠の供給関数とテストに直しが入り、`start-menu-entry`・`tasktray-minimize` とぶつかる。印を足す案は、出ない項目が型に残る。選んだ形の直しは `menu/mod.rs` の 1 ファイルで済む。

### この文書の直し

- 3 章の 3.8 は、番号から名前を引くのに `BindResolver::name_of` を使えると書いたが、使えない。名前表は（カテゴリ名、パーツ名）を鍵にし、同じ名前の番号が 2 つ在ると後の番号だけが残る（`seriko/bind.rs` の `ScopeNames::read`）。前の番号を書いた手書きの行が「名前が無い」になる。番号は parsers で、`bindgroup*.name` の写しから直す。
- 2.6 の期待値のほかに、`tests/reactor_real_run/menu_look.rs` の `FIRST_LEVEL`（14 行）と、登記の一覧を固定した 4 か所、`ItemBody` を全部の腕で分けるテスト 4 か所が変わる。
- 2.4 の「1 か所で 1 回だけ記録する」所は、`runtime/assets.rs` の `build_shell_assets_with_limits` にした。起動とシェルの切り替えのどちらも、1 回の読み込みで 1 度だけ通る。

### まとめて考えたこと・作らないこと

- **1 つにまとめた物**: 一覧の計算（seriko の状態から・写しから）は、借り口と着ている組を受け取る 1 つの関数にする。端と連続の区切り線の始末は、着せ替えの枠ではなく計画の側に 1 つ置く。
- **今ある物を使う**: 入れ子・チェック・行の寸法・項目名の照会・無い名前の断りは、今の部品のまま使う。
- **作らないもの**: 一覧を頼んで待つ合図、並びだけを表す中間の型、選んだ後の照らし直し、着せ替え専用の表示の道。

### 8 章の不明点の行き先

- メニュー名の段とカンマは、`design.md` の付 1・付 2 として、S1〜S7 と一緒に測る。
- シェルの差し替えの間の食い違いは、seriko が差し替えの依頼を処理するまでの間だけ起きる。長さは測っていない。印が一時違うことを受け入れる。
- 画面の高さを越えたときの見え方は、実機で見る。

### 設計の見直しの関門

- 1 回目: 要件の 44 項目が全部、対応の表に在ることを機械で確かめた。型の書き方 2 か所と、結線がいつ席の表に在るかの説明が足りなかったので直した。
- 2 回目: 残る指摘は無い。要件の抜けや食い違いも見つからなかった。

### リスク

- 上流が未実装で、口の形が変わりうる。実装の前に設計の検証をかけ直す。
- S1 と S6 の後半が外れると、直す所が kanade と seriko の当て方に移る。どちらも、直す前に開発者の返事を待つ。
- 図形の選択は人の待ちになる。枠を足さない作業を先に進めて待ちを吸収する。
