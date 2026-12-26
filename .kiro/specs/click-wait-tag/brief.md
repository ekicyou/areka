# Brief: click-wait-tag

> 起票: 2026-12-23 棚卸60で `talk-fast-forward` から切り出した（同 brief の棚卸56の「分割の案」の後半）。合わせて 32〜40 タスクで、上限の 30 を超えていたため。

## Problem

- **作者**: クリック待ち `\x`・`\x[noclear]` が使えない。`まつ。\xあと。` と書くと、待たずに続けて出る（2026-10-10 の実機）。
- **読み手**: クリックを待っているのか、話が終わったのかを見分ける印が無い（`clickwaitmarker.*` が無い）。
- **ノベルのゴーストの作者**: 1 本の終わりで止まり、押されるか時間が過ぎたら次の 1 本を取りに行く命令 `\![play,next,…]`（pasta の取り決め）が無い。

## Current State

- `\x` は字句としては読めるが、再生では素通しになる。網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の `\x` は `alias`、`\x[noclear]` は `vocabulary-only`、`assets.toml` の `clickwaitmarker.*` は `absent`。
- 止める土台は在る: dola の `BarrierKind::WaitForInput` と `resolve_click`（`crates/dola/src/cue/`）。本番の呼び手は 0。止まった後の時刻の付け替えは `reanchor` で済む。
- 印の絵の系列の土台（装飾の系列・旧名の段）は、完了 `balloon-scroll-arrows` が emo-present に作った。

## Desired Outcome

1. `\x` で台本が止まり、クリックで続く。続くときにスコープは `\0` へ戻り、`\f` の飾りは解ける（正典）。
2. `\x[noclear]` では、クリックの後もバルーンの中身・スコープ・`\f` の飾りが残る（正典）。
3. 待っている間は `clickwaitmarker.*` の印が出て、続くと消える。
4. `\__w[時間]` は、`\x` で続いた時から数え直す（正典「再生開始、または `\x` から指定ミリ秒数が経つまで待機」）。
5. `\![play,next,ミリ秒,イベント名,r0,…]` で止まって待ち、押されるかミリ秒が過ぎたらイベントを GET で送る。返事までバルーンの字を残し、続きが届いたら前の字を消して再生し、返事が無ければ話を終える（pasta の依頼 01）。

## Approach

- `\x` は台詞の時計を止める点として台本に置き、dola の `WaitForInput` に乗せる。新しい区切りの種類は作らない。
- 待っている間は `TalkDone` を出さない（トークは終わっていない）。
- `\![play,next]` は同じ待ちに、時間切れと「続きのイベント」を足した形にする。

## Scope

- **In**: `\x`・`\x[noclear]`・`clickwaitmarker.{x,y,filename}` と絵の系列 `clickwait*`・`\![play,next,…]`・待っている間のクリックの受け方・網羅台帳・決定論テスト。
- **Out**: 話の途中を先へ進める働き（クリックで進める・`\![play,fastforward]`・`\![play,fastmode]`・`\![play,again]`＝`talk-fast-forward`）・`\_q`・`\![quicksection]`・`balloonwait`（`sakura-time-directives`）・矢印と手動スクロール（済み）・オンラインの印と SSTP の印（`balloon-markers`）。

## Boundary Candidates

- 台本の側（字句 → 待ちの点）／待ちを解く入力の道／印の表示／続きの命令の、時間切れとイベント。

## Out of Boundary

- ダブルクリックでの中断の規則と `nouserbreakmode`。
- areka が自分でクリックを求める仕組み（自動の改ページなど）。待つのは台本に書いた `\x` と続きの命令だけ（2026-10-01 開発者の裁定）。

## Upstream / Downstream

- **Upstream**: なし（要件・設計・タスクは今すぐ始められる）。
- **Downstream**: `talk-fast-forward`（次の `\x` か台詞の終わりまで進める）・`talk-linked-voice`（声の長さで続きの時間を延ばす）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `talk-fast-forward`・`parallel-visual-script`・`sakura-time-directives`・`balloon-markers`。

## Constraints

- クリック待ちの間に終了やゴーストの切り替えを選んだら、待ちを打ち切る（2026-11-20 開発者との決め）。
- シェルの中の箱と舞台の箱のクリックは、今のまま SHIORI へ送る。areka が自分で使うのは、選択肢とアンカーの行だけ（同）。**この決めと「`\x` の待ちをクリックで解く」を、箱の上でどう両立させるかは議題 1**。
- 待っている 1 本は、SHIORI が返した 1 本で置き換わる。残りの `\![raise]` と続きの命令は実行しない（依頼 01）。
- 続きの命令は 1 本の末尾で受け、選択肢の在る 1 本には置かない。ミリ秒が 0 以下か読めないときは、時間では進めない（依頼 01）。食い違えば pasta の `book/src/reference/baseware-contract.md` が正。
- `shiori4-host-requests` の待ちの列と `OnHostComplete` は `TalkDone` で動く。`\x` の待ちの間に `TalkDone` を出すと、先頭が早く出てしまう。
- seriko の口パクは、字の現れる時刻の式を写して持つ（`crates/areka-seriko/src/talk.rs`）。起点が動いた知らせ（`origin_set`）に乗れば追従する見込み＝テストで確かめる。
- 失敗の経路は必ずログに残す。テストは注入した模擬時刻で行う。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **触るファイル**: `crates/areka-parsers/src/{sakura/{decode, model}, balloon/{model, parse}}.rs`・`crates/areka-sakura/src/{compile, drive}.rs`・`crates/areka-ghost/src/dispatcher.rs`・kanade の `schedule/`（`events.rs` は 1,000 行ちょうど＝新しいファイルへ）・`crates/areka-input/src/balloon_pressed.rs`・`crates/areka-emo-present/src/balloon_marker.rs`・`crates/areka-emo-text/src/` の新しいファイルと `lib.rs` の一覧・`crates/areka-runtime/src/consumer_ledger.rs`・台帳 `sakura-script.toml`・`assets.toml`。
- **規模**: 14〜17 タスク。
- **先に要るもの**: 働きの上では無し。`talk-fast-forward`・`parallel-visual-script` とは `compile.rs`・`drive.rs`・`dispatcher.rs` が重なる＝同じ時に実装しない。
- **優先度の区分**: A（切り出した元と同じ・pasta の依頼 01）。**要件定義のモデル**: Opus（待ちは dola の区切りに乗る）。
- **議題**: ⑴ 箱（シェル内バルーン）の上のクリックで `\x` の待ちを解くか ⑵ ダブルクリックの 1 打目が待ちを解いてしまう順 ⑶ 印を文字の面の中で描くか、emo-present で重ねるか ⑷ パラレルの流れの中の `\x` をどう扱うか（`parallel-visual-script` の設計が main に入ったら合わせる）。

## 申し送り（parallel-visual-script より）

- **変わった事実**: パラレルの流れの設計と実装が入った。流れの中の `\x` は読み捨てて記録する（要件 4.1）。議題⑷はこれを前提にできる。
- **見直しが要る論点**: 主のトークの起点が置き直された後は、文字の層の先渡しが捨てられる（`note_cue` が `fire_time` まで比べるため）。その後に流れの `\s` で字の行き先が替わると、もう見えている字の折り返しが動くことがある。`\x` は起点の置き直しを増やすので、置き直しの後も先渡しを使い続ける形にするかを決める。直すと、印の無い台本の道と記録も変わる。
- **参照先**: `.kiro/specs/completed/parallel-visual-script/` の `design.md` の TextFlow・`tasks.md` の Implementation Notes の 6.2。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 後に着地する側が、`TextLayerState::apply_cue`（`state.rs`）に「入る」の印（`WaitMark::Enter`）を読む腕を足す。そこから `mark_user_wait` を呼び、その関数の `#[cfg(test)]` を外す。`WaitMarks` からは呼ばない。空回しに印が付かず、全文を使えなくなるためである。
- 空回しと届いた側で控えが一致するテストも足す。呼ばないと、縦書きの `digits` で `1\x[noclear]2` の `1` が、押されるまで見えない。
- この腕は、この spec の設計に無い。`text-combine-upright` が先に着地していれば、実装を始めるときの /kiro-validate-design で足す。
- 出どころ: `text-combine-upright/design.md`「次の棚卸へ渡すこと」と「着地の順と重なり」。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、`\x` の腕に `WaitBase::reset(offset)` を 1 行足し、待った後の `\__w[時間]` の数え始めが正しいことのテストを書く。続いた後に話し手をスコープ 0 へ戻す所も合わせる。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 申し送り（`crate-tangle-owners` より・2026-12-24）

- `areka-sakura` の `contract.rs` に再公開を足さない。待ちの型は、使う所が `areka_talk` から直接引く。
- 設計の「`SakuraMsg::ResolveWait` と再公開」と合わない。実装を始めるときの /kiro-validate-design で直す。
- 出どころ: `crate-tangle-owners/design.md`「再公開を足す 5 本」。`crate-tangle-owners` が先に着地していれば、設計の文は向こうが直している。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、`crates/areka-runtime/src/impact_table.rs` の `impact_of` の `match` に `ClickWait`（鍵 `x`）の腕を足す。読みの印 `ClickWaitArgument` の付いた読みも同じ段にする。腕が無いとコンパイルが止まる。
- `\![play,next,…]` の段を `doc/impact-tiers.md` の段の決まりで決め、段の表（`impact_table.rs` と同文書）に行を足し、`impact_table_tests.rs` の `each_tier_has_the_expected_number_of_rows` の行の数を直す。受け手の行 `(play, next)` を足すと、行が無いあいだ `every_command_with_a_consumer_has_a_row` が赤になる。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。
