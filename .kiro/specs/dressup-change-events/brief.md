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

## 件 1: mustselect の脱衣の WARN の量（2026-11-01 `/kiro-discovery` で起票・区分 B）

- **出どころ**: v0.1.0 の版の門の最後の確かめ（`doc/v0.1.0-gate-real-run.md` の 4 節の 1）。ぱすたを 28 分回した記録 4,805 行のうち、`seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2）` の WARN が 1,454 行（WARN 全体の 1,456 行のほぼ全部）。ぱすたは台本のたびに、口・目などの全部の部品へ `\![bind,…,0]` を送るため。
- **正しさは今のまま**: 脱衣を無視すること自体は正典（`mustselect` は解除できない）どおり。直すのは記録の量だけ＝ Out of Boundary の「着せ替えの適用の決まり」は変えない。
- **直す場所**: `crates/areka-seriko/src/actor_bind.rs` の 59 行目の `tracing::warn!`。本体と同じファイル。
- **案（要件の段で決める）**: 同じ（キャラクター・カテゴリ・パーツ）の無視は、シェルを読んでから最初の 1 回だけ WARN にし、2 回目からは DEBUG に下げる。2026-08-11 の裁定（`bindoption-exclusivity` の D1＝実機の既定の水準で見える WARN で残す）の「見える」は、最初の 1 回で満たす。この裁定を一部改めるので、要件の討議で開発者に確かめる。
- **檻**: `actor_bind_loop_tests.rs` の 306〜317 行目（1 回の無視で WARN 1 行・決まった文言）はそのまま通る。足すのは「同じ組の 2 回目は WARN にならない」の 1 本。
- **規模**: +1〜2 タスク。
- **実測と、根本に近い案**（2026-12-20・areka v0.3.0 とぱすた）: 短い 1 回の走りで 550 行。ぱすたは表情を替えるたびに `\![bind,口,ノーマル,1]\![bind,口,びっくり,0]\![bind,口,笑顔,0]…` と、着せる 1 つと残り全部の `0` を送る。`crates/areka-seriko/src/bind.rs` の `apply_named_bind`（476 行目）は、その部品をいま着ているかを見ずに `MustSelectKept` を返すので、着ていない部品の `0` まで「無視した」と記録される。着ている部品の脱衣だけを `MustSelectKept` にし、着ていない部品の `0` は変化なしにすれば、この形の WARN はほぼ消え、本当に無視した指示の WARN は毎回残る。上の「2 回目から DEBUG」の案と比べて決める。`--dump-bind`（`crates/areka/src/offline_dump/bind_spec.rs`）も同じ関数を使う。

## 2026-12-08 棚卸52の再測定（main 899249f7）
- **前提の変化**: `sakura-raise-directive` は着地した。台本から送る道は新しい `schedule/script_raise.rs` に置き、`schedule/events.rs` には触っていない（986 行のまま）＝その重なりは消えた。2 つのイベントは今もどこにも無い（`ALLOWED_EVENT_IDS` 127 行目に名前なし・台帳 `shiori.toml` の 2254・4394 行目は absent・持ち主なし）。`idle-alloc-churn` が seriko の `actor.rs` を 948 行に減らし（`actor_shell_arm.rs` へ出した）、`state.rs` は 865 行に増えた。
- **触るファイル**: seriko の `actor_bind.rs`（113・件 1 の `warn!` は 62 行目）か兄弟の新しいファイル・`actor.rs`（948・`BIND_NOEVENT_COMMAND` 65 行目）の数行・`state.rs`（865）、kanade の `schedule/events.rs`（986＝上限の近く・足す前に兄弟へ出す）と `events_tests.rs`（758）、結果を UI から kanade へ渡す道（`crates/areka-session/src/runtime_boot.rs` 223・`crates/areka-runtime/src/frame/wiring.rs` 399）、持ち越しの `crates/areka-runtime/src/shell_carry.rs`（429・404 行目の `BIND_COMMAND` を `BIND_NOEVENT_COMMAND` に替える見込み）、台帳 `shiori.toml` の 2 行。`shell_carry.rs` は `seat_windows` の名前を持つだけで `windows` クレートは使わない。どれも `idle-talk-growth` の直しの候補（kanade の `shiori/real.rs`・`actor.rs`・`schedule/choice.rs`・`schedule/balloon_events.rs` ほか）と重ならない。依存の追加は無い。
- **規模**: 8〜13 のまま（上限に近い `events.rs` を先に分ける 1 を含む）。
- **先に要るもの**: 働きの上では無い（先頭）。ぶら下がる未完了は 0 本（`popup-menu-shell-look` は Reference4 `user` の口を使うだけ）。同じウェーブに置けない相手: kanade の `schedule/events.rs` を触る `key-press-event`・`mouse-hover-event`・`seriko-script-triggers`・`mcp-shiori-query`（`sstp_notify` に欄を足す形を取るとき）ほか。正典で読めない点（1 本の台本の中の何度もの `\![bind]` の束ね方・トーク中に送る時機）は議題の前に SSP の MCP で測る（打つ前に許し）。静かな机は要らない。
- **ぱすた**: 「窓際のぱすたさん」に 2 つのイベントの受けは無く、SSP の記録では答えはすべて `204 No Content`。
- **優先度の区分**: C のまま（台帳の 2 行が absent・起票は `script-small-tags` の議題 3 の推奨案の承認）。件 1 は B。**要件定義のモデル**: Opus のまま（送る口は既存の `KanadeMsg::RaiseEvent`、受け手は seriko の既存の着せ替えの道）。**分割の案**: なし。
- **見つけた穴・古くなった記述**: 本文 Current State の `crates/areka/src/emo2_boot/shell_carry.rs`（369 行目あたり）は古い（上のとおり）。本文 Constraints の「908 行」は古い（今 948）。本文 Problem の「`script-small-tags` が 2 つの名前を受け手まで区別して運ぶところまで作る」は済んだ。
- **v0.2.0 の間の割り込み**: 可（`windows` クレートを使うファイル・`Cargo.toml` に触れず、`idle-talk-growth` の候補とも重ならない）。

## 申し送り（`seriko-interval-combinations` より・2026-12-12 の完了時の棚卸）

- 着せ替えの命令（`actor_bind.rs` の `on_bind`）は、当てる前の絵を控え（`before_dressing`）、全部のパーツを当てた後に `note_dressed` を呼ぶ形になった。1 つの命令の途中で外れてまた入った番号は、付け外しが無かったものとして扱う（`looper_bind.rs`）。知らせを出すときに、途中の外れと入りを数えるか、命令の前後だけを比べるかが論点になる。
- 参照先: `completed/seriko-interval-combinations/design.md` の「読む所」「再生の表」「着せ替えの時刻」の節。

> **2026-12-14 申し送り**: `OnNotifyDressupInfo` は、SHIORI がスコープの今の着せ替えを知る唯一の正典の道（着せ替えの状態を読むプロパティは無い）。同じ立ち位置で人を入れ替える SHIORI（pasta など）が、初期状態・`multiple` と `mustselect`・利用者がメニューで替えた分を知るのに使える。`composite-shell` は着せ替えを名前で覚える形に改めるので、どちらが先に着地しても、着せ替えの結果を返す所を突き合わせる。

## 申し送り（`seriko-animation-options` より・2026-12-20 の実装の検証）

- 面を離れる口 `on_surface_changed`（`crates/areka-seriko/src/looper_stage.rs`）に時刻 `at` の引数が足された。呼ぶときは直後の作り直しに渡す時刻をそのまま渡す。
- 着せ替えの animation（interval に `bind` を含む）の `exclusive` は読むときに捨てて `warn!` を残す。並びの無い `exclusive` の相手からも着せ替えの animation（`bind+random` を含む）は外れる（`crates/areka-seriko/src/table_options.rs` の `AnimationTable::excludes`）。
