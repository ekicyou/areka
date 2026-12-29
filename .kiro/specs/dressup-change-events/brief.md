# Brief: dressup-change-events

> 2026-10-31 起票（`script-small-tags` の要件の討議の議題 3。開発者が推奨案「この spec では送らず、送る spec を起票する」を一括承認した）。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `OnDressupChanged`（2257 行目）・`OnNotifyDressupInfo`（4418 行目）はどちらも absent・持ち主なし。正典は ukadoc MCP で 2026-10-31 に引き直した。版の置き場は次の棚卸で決める。

## Problem

- **ゴーストの作者**: 着せ替えが変わったことを SHIORI で知れない。辞書に `OnDressupChanged`・`OnNotifyDressupInfo` の返事を書いても、areka では一度も呼ばれない（「何も喋らない」という形でだけ現れる・記録も出ない）。
- **違いが見えない**: `\![bind,…]` は実行の後にこの 2 つを知らせ、`\![bind-noevent,…]` は知らせない、が正典の違い。areka はどちらからも送らないので、2 つの指令の違いが外から見えない（`script-small-tags` が 2 つの名前を受け手まで区別して運ぶところまで作る）。

## Current State

- **正典（ukadoc・要旨）**:
  - `OnDressupChanged`（https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDressupChanged ）: 着せ替えが切り替えられたときに起きる。何回も知らせるときは最後の 1 回が [GET]、ほかは [NOTIFY]。変わった分が多い（今のところ 100 要素）ときは送らない（その受け取りは `OnNotifyDressupInfo`）。Reference0＝キャラクターの ID・Reference1＝パーツの名前・Reference2＝着たら 1、脱いだら 0・Reference3＝カテゴリの名前・Reference4＝台本からなら `script`、メニューからなら `user`（2.5.90〜）。
  - `OnNotifyDressupInfo`（https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnNotifyDressupInfo ）: 着せ替えの情報を知らせる。起動のときだけ [NOTIFY]、メニューからの切り替えなど利用者の操作なら [GET]。Reference* は 1 つの着せ替えの定義ごとに、バイト値 1 で区切った［キャラクターの ID・カテゴリの名前・パーツの名前・オプション・着ている 1／脱いでいる 0・サムネイルの道］。`OnDressupChanged` の後に起きる。
  - `\![bind,カテゴリ名,パーツ名,数値]`: 「スクリプト実行後、SHIORIイベントOnDressupChangedが通知され、その後にSHIORIイベントOnNotifyDressupInfoが通知される。」`\![bind-noevent,…]`（SSP 2.8.23）: 「\![bind]と同様に着せ替えパーツを操作するが、イベントを発生させない。」
- **areka**:
  - 着せ替えの受け手は seriko（`crates/areka-seriko/src/actor.rs`・`BIND_COMMAND`）。状態は `crates/areka-seriko/src/state.rs` の `apply_bind`・`apply_bind_exclusive`。
  - イベントを組み立てる所（`kanade` の `schedule/events.rs`）にこの 2 つの構築関数が無く、送ってよいイベントの表（`ALLOWED_EVENT_IDS`）にも名前が無い。
  - ゴーストの読み直しの持ち越し `crates/areka/src/emo2_boot/shell_carry.rs` は、今の着せ替えの状態を `\![bind,…]` と同じ合図で流し直す（369 行目あたりで `BIND_COMMAND` を使う）。送るようにすると、読み直しのたびにイベントが出てしまう。
  - 着せ替えのメニューはまだ無い（`popup-menu-shell-look` が `sakura.menu,auto` を持つ）。

## Desired Outcome

- `\![bind,…]` で着せ替えが変わった後に、`OnDressupChanged`（変わったパーツごと・最後が [GET]）と `OnNotifyDressupInfo` が正典の順と Reference で送られる。
- `\![bind-noevent,…]` からは 1 つも送らない。
- 起動のときに `OnNotifyDressupInfo` が [NOTIFY] で 1 度送られる。
- ゴーストやシェルの読み直しの持ち越しで着せ替えを流し直すときは送らない（「イベントを起こさない」側に寄せる）。
- 着せ替えのメニューができたら、メニューからの切り替えでも送る（Reference4 は `user`）。メニューがまだ無いなら、その受け口だけを用意して申し送る。
- 網羅台帳の 2 行が実物と合う。

## Approach

- seriko の着せ替えの受け手が、着せ替えの結果（変わったパーツの列と、どこから来たか＝台本／`bind-noevent`／持ち越し／メニュー）を返し、送る側（kanade のイベントの組み立て）がそれを見て送るかを決める。分け方は要件の段で決める。
- 100 要素で送らない決まり・[GET] と [NOTIFY] の使い分け・起動のときの 1 度を要件で決める。正典で読めない点（台本の 1 本の中の複数の `\![bind]` の束ね方・トーク中に送る時機）は、議題の前に SSP の MCP で測る。

## Scope

- **In**: 2 つのイベントの組み立てと送出・`bind` と `bind-noevent` と持ち越しの分け・起動のときの `OnNotifyDressupInfo`・決定論のテスト・網羅台帳の 2 行。
- **Out**: 着せ替えのメニューそのもの（`popup-menu-shell-look`）・`\![bind,…]` の形の読み（`script-small-tags`）。

## Boundary Candidates

- 着せ替えの受け手（seriko）が返す「着せ替えの結果」
- イベントの組み立てと送出（kanade）
- ゴーストの読み直しの持ち越し（`shell_carry.rs`）の「送らない」目印

## Out of Boundary

- 着せ替えの適用の決まり（`mustselect` などのカテゴリの決まり・名前の解決）
- メニューの見た目と組み立て

## Upstream / Downstream

- **Upstream**: `script-small-tags`（`bind-noevent` の受け手・2 つの名前の区別・カテゴリ単位の形とトグル形）。
- **Downstream**: `popup-menu-shell-look`（メニューからの着せ替えで Reference4 `user`）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `script-small-tags`（seriko の `actor.rs` の着せ替えの受け手）・`popup-menu-shell-look`（着せ替えのメニュー）・kanade のイベントを足す spec（`schedule/events.rs`）。

## Constraints

- 送る道に失敗があれば記録を残す（黙って落とさない）。
- seriko の `actor.rs` は 1,000 行の上限が近い（908 行・`script-small-tags` の着地でさらに増える）＝足す物は兄弟のファイルへ。
- 正典で読めない点は、議題の前に SSP の MCP で測る。

## 件 1: mustselect の脱衣の WARN の量

- `balloon-append-tags` の件 3 が持つ（v0.4.0）。この spec では扱わない。

## 申し送り（`seriko-interval-combinations` より・2026-12-12 の完了時の棚卸）

- 着せ替えの命令（`actor_bind.rs` の `on_bind`）は、当てる前の絵を控え（`before_dressing`）、全部のパーツを当てた後に `note_dressed` を呼ぶ形になった。1 つの命令の途中で外れてまた入った番号は、付け外しが無かったものとして扱う（`looper_bind.rs`）。知らせを出すときに、途中の外れと入りを数えるか、命令の前後だけを比べるかが論点になる。
- 参照先: `completed/seriko-interval-combinations/design.md` の「読む所」「再生の表」「着せ替えの時刻」の節。

> **2026-12-14 申し送り**: `OnNotifyDressupInfo` は、SHIORI がスコープの今の着せ替えを知る唯一の正典の道（着せ替えの状態を読むプロパティは無い）。同じ立ち位置で人を入れ替える SHIORI（pasta など）が、初期状態・`multiple` と `mustselect`・利用者がメニューで替えた分を知るのに使える。`composite-shell` は着せ替えを名前で覚える形に改めるので、どちらが先に着地しても、着せ替えの結果を返す所を突き合わせる。

## 申し送り（`seriko-animation-options` より・2026-12-20 の実装の検証）

- 面を離れる口 `on_surface_changed`（`crates/areka-seriko/src/looper_stage.rs`）に時刻 `at` の引数が足された。呼ぶときは直後の作り直しに渡す時刻をそのまま渡す。
- 着せ替えの animation（interval に `bind` を含む）の `exclusive` は読むときに捨てて `warn!` を残す。並びの無い `exclusive` の相手からも着せ替えの animation（`bind+random` を含む）は外れる（`crates/areka-seriko/src/table_options.rs` の `AnimationTable::excludes`）。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: 要件・設計・タスク（33）が `main` に在る。`parallel-visual-script` と `key-press-event` が着地したので、タスク 1.1 の止まる条件は外れ、`events_allowed.rs`（198）へ表を移す仕事も要らない。
- **設計で直す所（並走の終わり）**: 設計の `areka-ghost/src/parallel.rs` は無く、「kanade は流れの終わりを知らない」も古い。流れの終わりは `areka-ghost/src/dispatcher.rs` の `on_parallel_done` が `KanadeMsg::ParallelDone` で kanade へ送っている。新しい合図を足さず、これを受けた所で `due` を立てられないかを先に見る（受け口を落とした後に届くかは未確認）。
- **`composite-shell` から取り込む物（一覧）**: `bind_list.rs` は向こうが作るので、`DressItem` に欄を足す形になる。`dynamic_binds` は `dress`（`ScopeDress`）に変わる。
- **`composite-shell` から取り込む物（`addid`）**: `lent_tables` は残りの欄を `..binds` で写すので、`addid` の欄を足すと、貸す側の番号が読み替えられないままビルドが通る。`gate_of` で鍵に直し、`overlay_binds` にも足し、テストで確かめる。`.addid` の腕は `broken_row!` を使う。サムネイルには、`LenderFacts` に貸す側のフォルダが要る。
- **`composite-shell` から取り込む物（送る・送らない）**: `actor_bind.rs` の `redress` は、台本の着せ替えと持ち越しの戻し（`DressRestore`）の両方が通る。知らせは `on_bind` の側に置き、戻しでは送らない。持ち越しは、普通のシェルが `emit_binds`、合成シェルが `restore_dress` の 2 本になる。
- 今の行数（右は `composite-shell` の着地の後）: seriko の `actor.rs` 804→839・`state.rs` 919→955・`actor_bind.rs` 123→155、`shell_carry.rs` 441→519。kanade の `actor.rs` 964・`msg.rs` 759・`events.rs` 815・`mod.rs` 831。`state.rs` に足す分は子のファイルへ置く。
- 触るファイル: 設計のとおり。kanade は `msg.rs`・`actor.rs`・`schedule/{events, events_allowed, mod, types, post_settle, boot}.rs`（`steady.rs` は触らない）。`consumer_ledger.rs`・`main.rs`・`Cargo.lock`・emo-text には触らない。
- 同じウェーブに置かない相手: `click-wait-tag`・`shell-tooltip`・`minute-hour-events`・`timer-raise-directives`・`shiori-error-level-keep-value`（kanade）・`msix-notification-listener`（`events_allowed.rs`）・`actor-enter`・`popup-menu-shell-look`・`dressup-state-save`（seriko）。
- 先に要るもの: 無し。SSP を測る（打つ前に許しを得る）。「窓際のぱすたさん」に 2 つのイベントの受けは無い。
- 規模: 33 タスク（承認済みなので分けない）。優先度の区分: C（件 1 は B）。要件定義のモデル: 済み（実装から始める）。
- 古くなった記述: 本文の `crates/areka/src/emo2_boot/shell_carry.rs` は `crates/areka-runtime/src/shell_carry.rs`。本文の行数も古い。

## 申し送り（`actor-enter` より・2026-12-28 の着地）

- **変わった事実**: 登場と退場の命令が着地した。登場は `crates/areka-seriko/src/actor_cast.rs` の `on_cast` から `redress` を直に呼び、`on_bind` を通らない。`\![bind-noevent,…]` と同じく、2 つのイベントを送らない側に入る。
- **見直しが要る論点**: 知らせを `redress` に置くと、登場でも送ってしまう。`on_bind` の側に置く決めのままにする。登場と退場でイベントが 0 件であることを確かめるテストは、後から着地するこの spec が足す。
- **参照先**: `.kiro/specs/completed/actor-enter/` の `requirements.md` の Adjacent expectations と、`design.md` の Revalidation Triggers。
