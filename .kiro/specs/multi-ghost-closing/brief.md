# Brief: multi-ghost-closing

> 起票: 2026-12-03（棚卸㊼で `multi-ghost-runtime` から分けた）。複数ゴーストの同時起動の 2 本の直列の 2 本目＝① `multi-ghost-runtime`（席と区別）→ ② この spec（止まり方と記憶）。開発者の言葉・ukadoc の正典・起票のときの調べは `.kiro/specs/completed/multi-ghost-runtime/brief.md` を参照する。区分 A。版は v0.2.0。

## Problem
① `multi-ghost-runtime` で 2 体以上のゴーストが同じプロセスで動けるようになっても、止まり方はどれもアプリの終了へ流れる。1 体の「終了」でほかのゴーストまで消え、kanade は `OnCloseAll` を送らず、起動中の印と「最後に使ったもの」の記憶は 1 体ぶんの文字列 1 つしか持たない。SSP の利用者がゴーストを並べて使うときの、1 体だけを閉じる・全員を閉じる・次の起動で並びを戻す、ができない。

## Current State
2026-12-03 の調べ（main `75c968c7`・コードは読んだだけ）。着手のときは ① の着地を取り込んでから調べ直すこと。

- **止まる流れ**: `quit_app`（`crates/areka-session/src/app_exit.rs` 331）が全部の `GhostWindowMarker` の窓を消して `AppExit::request_exit()`。呼ぶ本番のファイルは `areka-session` の `app_exit.rs`・`ghost_quit.rs` 123・`ghost_switch.rs` 970・`session_end.rs` 192・`smoke_exit.rs` 66・`write_failure.rs` 247・`lib.rs`、`areka-placement` の `spawn.rs`、本体の `main.rs`。Esc は `areka-input` の `hooks` から `areka-session` の `hooks.rs` 118 を通って同じ操作に入る。
- **終わりの握手**: `run_ghost_quit_phase`（`ghost_quit.rs`）は止まりの知らせの受け口 `KanadeNoticeRx`（1 本）の FIFO の順と、ゴーストが 1 体であることに頼る。
- **kanade**: `crates/areka-kanade/src/schedule/close.rs` 543 は `OnCloseAll` を送らない（無言の終了では追加のイベントを出さない、と書いてある）。`CloseReason`（`msg.rs` 610 の 36 行）は `User`／`System` だけで「このゴーストだけ」「すべて」の区別が無い。`KanadeMsg::CloseRequest` は `actor.rs` 873 の 159 行で `Input` に移り、`schedule/mod.rs` 687 の 334 行で各段へ渡る。`OnClose` の知らせの組み立ては `schedule/events.rs` 941（上限の近く）。
- **記憶と起動中の印**: `PersistKey::LastGhost`／`LastRunning` は App の範囲の文字列 1 つ（`crates/areka-sylphya/src/persist/mod.rs` 324）。書く所は `boot_resolve.rs` 774（387・472・481・519・561 行）と `ghost_switch.rs` の 620 行。終わった後の印の始末は `session_mark.rs` 123。書けなかったときの知らせの名前は `alert.rs` 541。
- **ukadoc**: `OnCloseAll` は「すべて終了」・唯一起動中のゴーストの「終了」・OS のシャットダウンで起き、204 なら続けて `OnClose`。Reference0＝`user`／`system`。`OnOtherGhostClosed` は `ghost-call` の持ち物。

## Desired Outcome
1. 1 体の「終了」はそのゴーストだけを止め（`OnClose`）、ほかは動き続ける。
2. 最後の 1 体の「終了」・「すべて終了」・OS のシャットダウンは、ukadoc どおり `OnCloseAll` → 各ゴーストの `OnClose` → 全員の終わりの握手を待ってアプリを終える。
3. 2 体がほぼ同時に「終了」したとき、どちらが最後の 1 体かが一つに決まり、`OnCloseAll` が 0 回にも 2 回にもならない。
4. OS のシャットダウンの持ち時間の中で N 体を止める（間に合わない分の扱いが決まっていて、ログに残る）。
5. 1 体の切り替え（`\![change,ghost]`・メニュー）は、そのゴーストの席だけを入れ替える。
6. 起動中の印と「最後に使ったもの」の記憶が、動いていたゴーストの並びを持つ。次の起動で並びを戻し、きれいに終わらなかったときの `OnBoot` の Reference6＝`halt`・Reference7 を、落ちたゴーストごとに正しく出す。
7. 1 体しか動かさない今の使い方は、今と同じに動く（終了の握手 → `ghost_quit` の経路の決定論テストを 1 本も落とさない）。

## Approach
- **推す形**（要件の段で覆してよい）:
  - 止まる流れを「このゴーストが止まった」と「アプリを終える」に分け、`quit_app` を呼ぶのは「最後の 1 体が止まった」「すべて終了」「OS の終了」「煙の確かめ」だけにする。
  - 「最後の 1 体」の判定は UI のスレッドの席の集まり（① の `GhostSlot`）で 1 か所だけ行う。終了の指示を受けた時点で席を「止まりかけ」にし、残りが 0 になる指示を `OnCloseAll` に替える。
  - kanade の `CloseReason` に「このゴーストだけ」「すべて」の区別を足し、`OnCloseAll` の組み立ては `events.rs`（941 行）の兄弟の新しいファイルに置く。
  - 全員の終わりの握手は、① で送り主の付いた知らせを席ごとに数えて待つ。
  - App の範囲の記憶（`LastGhost`・`LastRunning`）を書く所を UI のスレッド 1 つに集め、各ゴーストの sylphya は自分の範囲だけを書く。並びの形は設計の段。
  - play 層の決め（`doc/ideas/play-layer-folders-2026-11-28.md`）: 劇も「1 体」に数える。
- **採らない方向**: ゴーストごとにプロセスや World を分ける（① と同じ）。1 フレーム遅らせて順を付ける解。

## Scope
- **In**: 1 体の終了／`OnCloseAll` と順の約束／ほぼ同時の「終了」の決め方／OS のシャットダウンの持ち時間の中で N 体を止めること／席ごとの切り替え／起動中の印と記憶の並びと、次の起動での復元／きれいに終わらなかったときの `OnBoot` の Reference6・7 のゴーストごとの出し分け／メニューの「終了」と「すべて終了」の出し分け／`dist/README.txt` と `doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 止まる流れとアプリの寿命（`app_exit.rs`・`session_end.rs`・`ghost_quit.rs`・`smoke_exit.rs`・`write_failure.rs`・`hooks.rs`）。
- kanade の閉じの段（`schedule/close.rs`・`msg.rs` の `CloseReason`・`events.rs` の兄弟）。
- 席ごとの切り替え（`ghost_switch.rs` を ① が割った後の切り替えの部分）。
- 記憶と起動中の印（`boot_resolve.rs`・`session_mark.rs`・sylphya の `persist/`）。
- メニューの終了の項目（本体の `menu/`）。

## Out of Boundary
- 席の集まり・識別子・窓・結線・知らせの送り主・`get_active_ghost_list`（① `multi-ghost-runtime`）。
- 呼ぶ働きと、呼ぶ・呼ばれる・周りへのイベント（`OnOtherGhostClosed` ほか・`ghost-call`）。
- 他のゴーストへ話しかける・聞く働き全般・消滅（`OnOtherGhostVanished`）。
- 設定画面とタスクトレイ（windows-reactor 待ち）。

## Upstream / Downstream
- **Upstream**: ① `multi-ghost-runtime`（席の集まりと識別子・送り主の付いた知らせ）。完了 `app-lifetime-separation`・完了 `ghost-shell-balloon-switch`・完了 `write-failure-notice`（`boot_resolve.rs` の終了の印）。
- **Downstream**: `ghost-call`・`play-package`・`resident-ghost-rotation`（この spec の止まり方の上に乗る）・`property-catalog-lists`。

## Existing Spec Touchpoints
- **Extends**: なし（① の続き）。
- **Adjacent**: `shiori4-host-requests`（kanade の `msg.rs`・`schedule/mod.rs`・`actor.rs`）・`instant-to-interrupt-ticks`（`session_end.rs`・`ghost_switch.rs`・本体の `main.rs`）・`ghost-call`（本体の `menu/mod.rs`）・`windows-rs-boundary-prep`（本体の `main.rs`）。

## Constraints
- 1 ファイル 1,000 行（kanade の `schedule/events.rs` 941・`actor.rs` 873 は足す分を兄弟のファイルへ）。
- 決定論テスト網羅・ログ無し失敗経路の禁止・終了経路は正規実装（メッセージボックスを出さない）。
- 1 フレーム遅らせる解を取らない（状態の持ち方を変えて解く）。
- 意味論は ukadoc から。ukadoc で読めない順（ほぼ同時の「終了」・OS のシャットダウンでの順）は、議題の前に SSP の MCP で測る。
- **優先度**: 区分 A（`multi-ghost-runtime` から引き継ぐ）・v0.2.0。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
- **触るファイル**: `crates/areka-session/src/{app_exit 331, session_end 192, ghost_quit 123, smoke_exit 66, write_failure 247, hooks 118, lib 92, boot_resolve 774, session_mark 123, alert 541（名前の表だけ）}.rs` と ① が `ghost_switch.rs` から割った切り替えの部分・`crates/areka-placement/src/spawn.rs`（`quit_app` を呼ぶ所）・kanade の `crates/areka-kanade/src/{msg 610, actor 873, schedule/mod 687, schedule/close 543, schedule/types 407}.rs` と `schedule/events.rs` 941 の兄弟の新しいファイル・sylphya の `crates/areka-sylphya/src/persist/mod.rs` 324・本体の `crates/areka/src/{main.rs, menu/mod.rs}`・`dist/README.txt`・`doc/COMPAT_ARCHITECTURE.md` §8。
- **ほかの spec とのファイルの重なり**（次のウェーブの組み立て用・コードを読んで確かめた）:
  - `instant-to-interrupt-ticks`: `session_end.rs`（`Instant::now`）・`ghost_switch.rs`（① が割った後でも切り替えの部分が当たる見込み）・本体の `main.rs`。`boot_resolve.rs` は重ならない（`Instant` を読まない）。`exit_wait.rs` はこの spec が触らない。
  - `shiori4-host-requests`: kanade の `msg.rs`（`CloseReason`）・`schedule/mod.rs`（閉じの入力の振り分け）・`actor.rs`（`KanadeMsg` から `Input` への移し）。`schedule/close.rs`・`events.rs` はあちらが触らない。`areka-ghost` の `runtime.rs` はこの spec が触らない。
  - `bottom-row-text-clip`: 0（Esc は `areka-input` の `hooks` の口を通るだけで、`areka-input` の `balloon.rs` はこの spec が触らない）。
  - `multi-ghost-runtime`: 直列（働きの待ち）。
  - `ghost-call`: 本体の `menu/mod.rs`（「終了」と「すべて終了」の項目）。あちらはこの spec を待つ。
  - `windows-rs-boundary-prep`: 本体の `main.rs`（あちらは 86 行の 1 行）。`windows-rs-migration`: 全部。
  - `shiori4-com-retire`・`background-result-tick-wake`・`element-clipping-option`・`seriko-trigger-lottery-gaps`・`balloon-webp-names`: 0。
- **規模**: 10〜14 タスク（止まる流れの分け 2・kanade の `OnCloseAll` と `CloseReason` 2・最後の 1 体の決めと全員の握手 2・OS のシャットダウンの持ち時間 1・席ごとの切り替え 1〜2・記憶と印の並び 2・`OnBoot` の Reference6・7 のゴーストごとの出し分け 1・メニューの出し分け 1・文書 0〜1）。
- **先に要るもの**: ① `multi-ghost-runtime`（未完了・働きの上で待つ）。
- **席**: 依存の席・emo-text の席は使わない。
- **優先度の区分**: A（`multi-ghost-runtime` から引き継ぐ・開発者「複数ゴーストの同時起動→アプリ設計として可能だが、まだ出来ていない」）。版は v0.2.0。
- **要件定義のモデル**: Fable＝順の約束を新しく設計する（`OnCloseAll` → 各ゴーストの `OnClose` → 全員の終わりの握手を待ってアプリを終える・ほぼ同時の 2 つの「終了」のどちらが最後かを決める・OS のシャットダウンの持ち時間の中で N 体を止める）。
- **議題の候補**: ⑴ ほぼ同時の「終了」の決め方（指示を受けた順か、握手が終わった順か）。⑵ OS のシャットダウンの持ち時間に間に合わないゴーストの扱い（印を残す・ログに残す）。⑶ メニューの「終了」と「すべて終了」の出し分け（1 体のときは「終了」だけで `OnCloseAll`）。⑷ 記憶の並びの形と、次の起動で並びを戻すか（前回の並びの復元）。⑸ 1 体の切り替えが失敗したとき、そのゴーストの席だけを既定へ戻すか。

## `multi-ghost-runtime` からの申し送り

- **起動の席が降りて検査用の入口の席だけが残ると、席を持たない注文と保留が宛先を失う**: 席を持たない注文（起動の引数・初めの書庫のインストール、席の無い更新の依頼）・席の無いインストールの保留のイベント・roots の App の範囲の書き込みは、`ghost_seats::app_scope_seat`（App の範囲を書く席＝由来 `GhostSeatOrigin::Startup` の席のうち最も先に起きた席）へ当てる。インストールと更新の机の `order_seat` もここへ倒れる。由来 `GhostSeatOrigin::TestEntry` の席は App の範囲を書かない（`GhostSeatOrigin::writes_app_scope`）ので、起動の席が無く `TestEntry` の席だけが残ると `app_scope_seat` は `None` を返す。そのときインストールの保留のイベントは席なし（`held.seat` が `None`）で作られ、`install/desk.rs` の `send_held` は送らず捨てもせず残したままにする（記録も出ない。席の付いた保留なら、席が降りた時点で `install_event_seat_gone` で捨てて記録する）。roots の App の範囲は席の書き手が無いので、UI のスレッドから App の範囲のファイルへ直に書く `None` の腕へ回る。終わりの道の `ghost_seats_shutdown::startup_seat` も `None` になる。
  - `multi-ghost-runtime` には 1 体だけを降ろす道が無い（降ろすのは全部の席の終わりだけ）ので、今はこの並びは起きない。この spec の「1 体の終了」で起動の席だけが止まると起きうる。
  - 決めること: 起動の席が止まった後の席を持たない注文と保留の宛先（残った席の 1 つへ当て直す・App の範囲を書く役を残った席へ移す・席の無い注文を断って記録する など）と、そのときの roots の App の範囲の書き手と `startup_seat` の読み手（名前と倒れた旗）の扱い。どの形でも保留を黙って残さず、宛先が無ければ記録を残す。
