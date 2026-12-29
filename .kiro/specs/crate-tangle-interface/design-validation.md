# 設計の検証レポート: crate-tangle-interface

- 対象: `design.md`（コミット `b63fbfec9`）・`requirements.md`・`research.md` の 12〜14 章
- 確かめ方: 設計の主張を、ワークツリーの実コード（`crates/`）と照らした。`cargo` は走らせていない。口の数は、組み立て済みの `target/debug/crate-survey.exe measure` で測った。
- パスは `crates/` からの相対で書く。

## 判定

**GO（条件つき）**。設計の話し合いへ進めてよい。ただし、下の重大な指摘 3 件を設計に反映するまで、タスクの生成へ進まない。

理由: 依存の向き・型の引っ越し・送り手を落とす道の表は、実コードと合っている。作り直しが要る欠陥は無い。一方で、知らせを `frame_system` の後へまとめて遅らせる形は、同じフレームの中で今と違う状態を読む所を実際に作る。また、許す値の表の行は、今のコードでは門を通らない。どちらも設計の段で直せる。

## 概要

型を降ろす先に輪は無く、`quit_app`・`hold.rs`・`layer_root`・`record_last_*` は areka-runtime へ移しても組める。送り手を落とす道の表は、本番の取り出しの 4 か所を全部含んでいる。足りないのは、席のゴーストの持ち主の決め方、知らせを遅らせたときに同じフレームの中で読まれる状態の洗い出し、門の行の 3 つである。

## 重大な指摘（3 件）

### 🔴 1. 席のゴースト `SeatGhost` の持ち主が決まっておらず、読み口が黙って `None` を返す形になる

**問題**
- 設計は「`GhostSession` の同じ欄は消し、値を移す」と「席を据える前と、席から取り出した後は、`GhostSession` が値を持つ」の両方を書いている（design.md「SeatGhost」の Responsibilities）。欄を消すのか、据えていない間だけ持つのかが決まっていない。
- 据えていない間だけ持つ形にすると、`GhostSession` の読み口（`runtime()`・`kanade()`・`seriko_sink()`・`names()`・`ghost_name()`・`memory_publisher()`・`current_shell_dir()`・`dispatcher()`）は、席に居る間ずっと `None` を返す。戻りの型が今と同じ `Option` なので、直し忘れはコンパイルの誤りにならない。
  - 例: `rewrite_seat_names` は席のセッションから名前を読む（`areka-session/src/ghost_seats.rs:228-241`・`seat_names` は `:160-176`）。直し忘れると、descript の `name` の代わりにフォルダ名が席の名前になる。
  - 例: `install::names::current_runtime` は `GhostSeats` から実行系を読む（`areka/src/install/names.rs:69-74`）。直し忘れると、置換語を載せずに戻る。
  - これらの読み口を呼ぶ所は、areka-session と本体の本番で 69 か所、テストを含めて 216 か所ある（検索）。
- 「取り出す所は `take_session` の 1 つ」と書いているが、`GhostSeats::take` と `put` は今 `pub` である（`ghost_seats.rs:33-40`）。`pub` のままだと、`GhostSeats` だけから取り出して `SeatGhost` を席の表に残す道を作れる。残った `SeatGhost` は seriko の送り手を持つので、seriko のスレッドの終わりを待つ所が止まる（`ghost_session_handle.rs:245-268` の説明）。
- 実行系 `GhostRuntime` を areka-interface の型が持つ。`GhostRuntime` はアクターの取っ手を 10 本近く持つ型である（`areka-ghost/src/runtime.rs:139-167`）。要件 4.4 は「実行系の取っ手のように上の層でしか使わない値は上の層に残す」と書いている。設計は Open Questions 1 に挙げているが、仮の決めのままでは 4.4 の文と食い違う。

**影響**: 4.3（送り手の落ちる時点）と 5.1（動きを変えない）を、テストに当たらない所で破りうる。4.4 の読み方が決まらないと、`set_shell_dir` の口は 2.11 の報告になり、段 3 を始められない。

**提案**
- 持ち主を 1 つに決める。`GhostSession` は `SeatGhost` を 1 つの欄として持ち、`put_session` が席の表へ移し、`take_session` が戻す。4 つの値をばらばらに移さない。
- `GhostSession` から上の読み口を消す。席に居る間の読みは `seat_ghost(world, seat)` だけにする。こうすると、直し忘れは全部コンパイルの誤りになる。
- `GhostSeats::take`・`put` を `pub(crate)` より狭くし、`take_session`・`put_session` のほかから呼べない形にする。テストの支えも同じ関数を通す（設計の表の「テストの取り出し」）。
- 4.4 は、話し合いで次のどちらかに決める。(a) 要件 4.4 の例から「実行系の取っ手」を外し、`GhostRuntime` を降ろす。(b) `GhostRuntime` は降ろさず、2.11 の報告として扱う。設計の仮の決めは (a) なので、(a) を採るなら要件の文も直す。

**対応する要件**: 4.1・4.3・4.4・2.11・5.1

**根拠（設計）**: 「SeatGhost」の節、「送り手の落ちる道」の表、Open Questions 1

### 🔴 2. 知らせを `frame_system` の後へ遅らせると、同じフレームの中で今と違う状態を読む所ができる

**確かめた事実**
- 段の順は `Input` → `Update` → … → `UISetup` → 描画である（`wintf/src/ecs/world/mod.rs:635-659`）。`frame_system` は `Update` に在る（`areka-runtime/src/lib.rs:797-801`）。`drain_notices` を `frame_system` の後に置けば、描画と窓の作成（`UISetup`）より前になる。3.4 の「描画より前」は成り立つ。
- 知らせを送る系は、`Input` の取り出しの系、`Update` の `ghost_quit_system`（`areka-session/src/ghost_quit.rs:115-119`）、`frame_system` だけである。`drain_notices` より後で送る系は見つからなかった。窓を作る閉包も `Input` の `drain_task_pool_commands` の中で走る（`wintf/src/ecs/world/mod.rs:197-199`・`areka-session/src/ghost_session.rs:367-384`）。

**問題**: 「描画より前」は守れるが、送った時点から `drain_notices` までの間に走る系は、受け手の処理がまだ済んでいない状態を読む。今は同期で済んでいる。次の 4 つは実コードで確かめた。

1. **隠す印の同期が `frame_system` より後になる。** 今は窓を作る閉包の中で `sync_seat` を呼ぶ（`ghost_session.rs:302-304`）。スコープの窓を足した直後にも、装着の前に呼ぶ（`areka-runtime/src/frame/scope_add.rs:433-434`）。設計は両方を `tell` だけにする（design.md「notice」の「窓を作る閉包は…`tell` だけを呼ぶ」）。すると、交代モードで隠れている席の新しい窓は、そのフレームの `frame_system` の間、隠す印 `WindowHidden` を持たない。「話すときに手前に出る」の相は `WindowHidden` で窓を選んでいる（`areka-runtime/src/frame/raise_on_talk.rs:168-169`）。隠れている席の窓を手前へ出す対象に数えうる。
2. **置換語の載せ直しが遅れる。** `after_runtime_wired` の中の `install::names::reseed` は、sylphya へ `lastghostname`・`lastobjectname` を投函する（`areka/src/main.rs:459-476`・`areka/src/install/names.rs:54-94`）。sylphya は届いた順に処理する。今は起動と同じ同期の処理の中で投函する（`areka-session/src/ghost_session_runtime.rs:42-43`）。設計では `RuntimeWired` を受けた本体が投函するので、切替で起こしたときは、終わる相の残り・交代の進行役・全部の席の `frame_system` が済むまで遅れる。起動の台本が置換語を先に読む見込みが増える。これは SHIORI と利用者から見える値である。
3. **取り出しを忘れた道は、次の刻みで処理される。** 設計はこれを安全弁として書いている（design.md「notice_drain」の末尾）。プロジェクトは 1 フレーム遅らせる解を取らない。忘れた道を見つける仕組みが無いと、遅れが黙って残る。
4. **`on_taskbar_close` は刻みの中からも呼ばれる。** 設計は「段が走っている最中に呼ばれることは無い（窓の手続きの関数は、World を借りられる時だけ呼ばれる）」と書く。実際は、通知領域のアイコンの系が `Input` の中から呼んでいる（`areka/src/reactor/icon_actions.rs:69`・登録は `areka/src/menu/mod.rs:396-399`）。この関数の末尾で `drain_notices` を呼ぶと、`Input` の中で取り出しの段が回る。今の呼び手では害は無いが、受け手の系の中から同じ関数が呼ばれると、同じ段を入れ子で回すことになる。

**影響**: 5.1・5.3（利用者と SHIORI から見た動き）と、3.3・3.5（同じフレームで終える・戻る前に終える）。要件 5.2 が許すのは「フレームの中の処理の順」であり、見える動きが変わることは許していない。

**提案**
- 同じクレートの中と、下の層への呼び出しは、知らせにしない。窓を作る閉包は areka-session の中に在る。areka-input の差し込みと `sync_seat` は今のまま直接呼び、本体へ伝える分だけを `tell` にする。
- スコープの窓を足したときの隠す印は、areka-runtime が盤を直接読んで付ける形を検討する。盤は areka-interface へ降りるので、`is_hidden` と門の有無を読める（2.2 の形）。マウスの知らせを閉じる所は席の単位なので、今と同じく areka-session の同期で足りる。
- 置換語の載せ直しは、知らせから外す。たとえば「起こすたびに載せ直す語の表」を状態として降ろし、areka-session が結線の中で投函する（2.2 の形）。
- `drain_notices` を `Update` の先頭（`ghost_quit_system` の前）にも置く。`Input` で送った知らせを、今と同じく `frame_system` より前に処理できる。
- `drain_notices` に、回している最中の呼び出しを何もせずに戻す守りを入れる。
- 刻みの頭で、取り出されずに残った知らせが在れば `error!` を残す。取り出しを忘れた道を、テストと実機の記録で見つけられる。
- 知らせごとに「送ってから取り出すまでの間に、受け手が書く状態を読む系」を表にし、設計に載せる。

**対応する要件**: 3.3・3.4・3.5・3.6・5.1・5.2・5.3

**根拠（設計）**: System Flows「フレームの中の知らせ」、「notice」の送る層と時点の表、「notice_drain」

### 🔴 3. 許す値の表の行が今のコードでは門を通らず、門は設計の新しい形を数えない

**問題**
- 設計は `hooks` の上限 0 の行を、areka-session を含む 5 クレートに足す（design.md「許す値の表に足す行」）。実測では、areka-session に対象でない口の束が 2 つ在る。
  - `ScopeMonitorReadSeam`（`areka-session/src/ghost_session_scope_monitor.rs:28`・口 1）
  - `ScopeRectReadSeam`（`areka-session/src/ghost_session_scope_rect.rs:100`・口 1）
  - どちらもテスト用の差し替え口で、本体のテストが据える（`areka/src/mcp/get_property_tests.rs:254,433`・`areka/src/session_tests/ghost_session_scope_rect_boot_tests.rs:37,169`）。要件の Boundary は「areka-session の中で閉じる口」を対象の外に置いている。
  - このままだと、着地の時の `crate-survey gate` は areka-session の行で上限を超える（7.6 を満たせない）。要件 7.4 と Boundary が食い違っていて、設計はどちらを採るかを決めていない。
- 門が数えるのは、`Resource` の構造体が持つ関数ポインタと `Box<dyn Fn…>` だけである（`doc/crate-survey.md:85`）。設計の `ScriptCueSinks` は自前のトレイトの箱 `Box<dyn ScriptCueSinkSource>` の列で、areka-session が起こすたびに `sinks_for` を呼ぶ。門はこれを数えない。
  - 要件 2.9 は、台本の指令の受け口の列を除いている。一方、要件 6.1 は「上の層の関数を、トレイトの箱でも呼ばない」と書く。受け口を作る元（工場）のトレイトがどちらに当たるかを、設計は示していない。

**影響**: 7.4・7.6 を満たせない。2.9 と 6.1 の見張りが、設計の足した形に届かない。

**提案**
- 2 つの差し替え口の扱いを決める。次のどちらかを設計に書く。(a) 機能 `test-support` の下へ移し、門の数え方でテストに数えさせる。(b) areka-session の行を束ごとの行にし、消す束だけを 0 で見張る。(a) なら 7.4 の文のまま通る。
- `ScriptCueSinkSource` は、2.9 の除く条件に当たるものとして要件に書き足すか、関数を持たない形に替える。替える形の例: 本体が起動の鍵つきの受信端だけを登録し、areka-session の受け口が自分宛でない指令の名前と引数をそのチャンネルへ送る。
- 門が数えない形（トレイトの箱・`NonSend` の構造体）は、`structure.md` の決まりに書くだけでなく、レビューの確かめの項目に入れる。

**対応する要件**: 2.5・2.9・6.1・7.4・7.5・7.6

**根拠（設計）**: 「許す値の表に足す行」、「cue_sinks」、Requirements Traceability の 2.8・2.9・7.4

## その他の指摘

1. **本体の受け手が 1 つで、要件 3.10 の「本体の各機能が登録の関数を 1 つ持つ」と合わない。** 設計は `drain_body_notices` 1 本が全部の機能へ配る（design.md「受け手の系と登録」）。機能を足すたびに `body_notices.rs` を直すことになる。順を守る必要が在るのは `SeatSteady` の「インストール → 更新」だけなので、機能ごとの受け手にして、その 2 つだけを系の順で決める形を検討する。1 本のままにするなら、3.10 の文を直す。
2. **型ごと降ろす 4 つの型は、下の層が読まない値を多く持つ（要件 4.4）。** Open Questions に在るのは `ReloadInFlight` と `BootContext` だけである。
   - `SwitchInFlight`: 下の層は有無しか読まない。型は背景のスレッドの受信端を持つ（`areka-session/src/ghost_switch.rs:131-141`・`switch_copy.rs:24-32`）。
   - `SeatClosing`: 下の層が読むのは `seat_leaving` の真偽だけ（`seat_closing.rs:190-192`）。型は背景で降ろし中の席の表まで持つ（`:67-74`）。
   - `BootContext`: areka-runtime が読むのは根の並びだけ（`areka-session/src/shell_memory.rs:14-18`・型は `boot_config.rs:173-186`）。
   - `ReloadInFlight`: SHIORI の返事の受信端を持つ（`reload.rs:102-125`）。
   - 4.1（写しを持たない）との兼ね合いなので、型ごと降ろす決めでよいかを話し合いで確かめる。
3. **入力の門 `hold.rs` の置き場が表と合わない。** 置き換えの表は `menu_open` を「状態を降ろす（2.2）」に入れるが、移す先は areka-runtime である。中身はスレッドごとの値と wintf の呼び出しなので（`areka-input/src/hold.rs:7-13`）、areka-interface には置けない。形は「処理を下へ移す（2.6）」に直す。本体と areka-input が areka-runtime の `hold` を直接引く形になることも書く。
4. **登録の時点が動くと、順を決めていない系の走る順が変わる。** `register_systems` は本体の登録を、入力の系の間と後ろの 2 か所で呼んでいる（`areka-session/src/ghost_session.rs:66-84`）。消すテスト `menu_poll_and_after_input_sit_in_the_registration_order` は、この位置を固定している（`body_systems_tests.rs:211-236`）。`poll_reset_raise` は順を 1 つも指定していない（`areka/src/menu/mod.rs:387-389`）。設計は「変わりうる（5.2）」とだけ書く。今の位置が動きに効くかを段 0 で確かめ、効くものは `.after`・`.before` で決める。
5. **起こすのを待たせる条件が今と違う（Open Questions 6）。** 今の `run_between` は、どの席の切替から呼ばれても、頼んだ席の予約の切替先で判定する（`areka/src/install/overwrite.rs:155-176`）。設計は、切り替える席の切替先と印の席で判定する。頼んだ席と別の席が先に「降ろした」に着いたとき、今は別の席を待たせて「降ろした」を返す。設計は待たせない。設計の形のほうが正しいが、動きが変わるので、5.1 の例外として開発者の承認を取る。
6. **ツールチップの印を書く所が 1 つ足りない。** 設計は「土台を汲む系の末尾」と「土台を止めた所」の 2 つで書く。土台の状態が変わるのは、帳簿が出来事を受けた時だけである（`areka-reactor/src/ledger.rs:43-68`）。Open Questions 5 の心配（汲む系の外で変わる）は当たらない。ただし、土台を据えた時にも書かないと、最初の汲み出しまで印が無い。番は汲む系より先に走るので（`areka/src/reactor/tooltip.rs:63`）、最初の刻みの理由の語が `starting` でなく `unavailable` になる。据える所を 3 つ目に足す。
7. **OS のセッションの終了で、本体の受け手は降ろした後の状態を読む。** 今は `run_ghost_quit_phase` の中で `on_steady`・`on_switch_end` が同期に走る（`areka-session/src/session_end.rs:120`）。設計では、全部の席を降ろして背景の仕事を待った後に取り出す（同 `:176` の位置）。終了の門が先に依頼を捨てるので害は小さい見込みだが、本体のテストで「降ろした後に届いた `SeatSteady` で何も頼まない」を確かめる。
8. **消える記録が 5.4 の例外に入っていない。** `settings_open_skipped` は何もしない束の中だけで出る（`areka-session/src/body_systems.rs:43-51`）。本番では出ないが、消える記録として実装の記録に残す。
9. **`tell` は `&World` を受けるのに、送り口の列を書き換える。** 「送った数」を数え、落ちた送り口を列から外すには、資源の中に書き換えできる包みが要る。設計に型を書く。
10. **型の名前 `Notice` は、今ある 2 つの型と同じである。** `areka_reactor::Notice`（`areka-reactor/src/api.rs:269`）は本体が使っていて（`areka/src/reactor/icon_actions.rs:8`）、本体は両方を引くことになる。flele にも在る（`flele/src/types.rs:216`）。プロジェクトは、1 語の検索で一揃いを引ける名前を求めている。別の名前にするかを決める。

## 良い点

- **依存の向きは、実コードで成り立つ。** 降ろす型が名指すのは、areka-placement・areka-ghost・areka-kanade・areka-actor・areka-sylphya・標準の型だけである（`ghost_switch.rs:94-141`・`reload.rs:102-131`・`boot_resolve.rs:40-91`・`ghost_swap/board.rs:3-7`・`areka-runtime/src/reload_args.rs:7-22`）。これらのクレートは背骨の 4 クレートに依存していない（各 `Cargo.toml`）。`quit_app` と窓を消す部品が使うのは areka-placement・areka-runtime・wintf だけで（`areka-session/src/app_exit.rs:112-147,216-296`）、areka-runtime へ移せる。
- **送り手を落とす道と、同期で残す順の調べが確かである。** 本番で席からセッションを取り出すのは 4 か所だけで（`ghost_seats.rs:260,303`・`ghost_seats_shutdown.rs:79`・`ghost_switch_boot.rs:330`）、設計の表は全部を含む。シェルの付け替えを `OnShellChanged` より前に同期で行う決めは、SHIORI から見た順を守る。忙しさを聞く順も今のコードと合っている（`reload.rs:339-342`・`shell_balloon_switch.rs:186-197`・`ghost_switch_entry.rs:148`・`ghost_swap/director.rs:138-139`）。

## 確かめた項目の結果

| 項目 | 結果 |
|---|---|
| a. 依存の輪と段 | 輪は無い。型の引っ越しと関数の移動は組める見込み |
| b. 席の状態と送り手 | 表は本番の道を全部含む。持ち主の決めと読み口の扱いが足りない（重大 1） |
| c. 知らせの時点 | 描画より前は成り立つ。`frame_system` より後になることで読む状態が変わる所が在る（重大 2） |
| d. 動きを変えない | 断る順・後始末の順・終了の予算は合う。置換語（重大 2）と、待たせる条件（その他 5）が変わる |
| e. 2.9 | 知らせの送り口の列は関数を持たない。受け口の元のトレイトの扱いが未定（重大 3） |
| f. テスト | 何もしない束の件数（37 ファイル 89 か所）は実測と合う。3.10 のテストは受け手の単位が要件と違う（その他 1） |
| g. 要件の網羅 | 7.4・7.6 は今の行では満たせない（重大 3）。3.10・4.4 は文と設計が食い違う |
| h. 量を理由にした決め | 見つからなかった。1 フレームの遅れは、取り出しを忘れた道・回し直しの上限・ツールチップの印の 3 か所に残る |

## 次の手順

1. 設計の話し合い（`/kiro-design-discussion crate-tangle-interface`）で、重大な指摘 3 件と Open Questions 1・6 を決める。
2. 決めを `design.md` に反映する。要件の文を直す決め（4.4・3.10・6.1 と 2.9・7.4）は `requirements.md` にも反映する。
3. 反映の後に `/kiro-spec-tasks crate-tangle-interface` へ進む。

## 確かめていないこと

- `cargo check` と `cargo test` は走らせていない。「組める」は、型が名指す型と `Cargo.toml` を読んだ判断である。
- 依存の段の数（9 から 10）は数え直していない。
- 未完了の spec 19 本の一覧と、当てはめの表は確かめていない。
- 何もしない束の使い方ごとの件数は、上書きの多い口の数だけを照らした。
- 送り口 `WakingSender` が送るたびに次の刻みを起こすことで、刻みの数を確かめるテストが変わるかは見ていない。
- 「話すときに手前に出る」の相が、OS の窓になる前の窓を実際に手前へ出すかは追っていない（重大 2 の 1）。
- 起動の台本が置換語を読む時点と、sylphya への投函の前後は、実機で測っていない（重大 2 の 2）。
- `OnDrag*`・`OnIconicThumbnail` など、設計の表に無い wintf の関数から知らせが送られるかは見ていない（Open Questions 9）。
- steering は `structure.md` の背骨の節だけを読んだ。
