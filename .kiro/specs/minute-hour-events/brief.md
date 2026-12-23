# Brief: minute-hour-events

> 2026-12-22 `/kiro-discovery` で起票。ukadoc の網羅台帳のうち、持ち主のいない項目を数え直して選んだ 4 本の 1 本目。開発者が 4 本の起票を承認した。

## Problem

- **ゴーストの作者**: 辞書に `OnMinuteChange` や `OnHourTimeSignal` の返事を書いても、areka では一度も呼ばれない。1 分ごとの独り言や時報が、記録も残らずに動かない。
- 里々と YAYA の標準テンプレートの辞書は、どちらも `OnMinuteChange` を書いている（`doc/ukadoc-coverage/briefing.md` 5-1 の語彙の囲み）。テンプレートから作ったゴーストに広く影響する。

## Current State

起票のときの実測（main `779b57e8e`）:

- `crates/` を `OnMinuteChange`・`OnHourTimeSignal` で grep して 0 件。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の 2 行は `absent`・持ち主なし・優先度 A7。
- 毎秒の `OnSecondChange` は送っている。送る所は `crates/areka-kanade/src/schedule/steady.rs` の `on_tick`、組み立ては `schedule/events.rs` の `on_second_change`。話していなければ GET（Reference3＝1）、話していれば NOTIFY（Reference3＝0）で、`OnMinuteChange` の正典の決まりと同じ形をしている。
- `on_second_change` は Reference0〜3 だけを載せ、Reference4（操作されずに放置されている秒数）を載せていない。
- `on_tick` が受け取るのは起動からの時刻（`dola::TimePoint`）で、壁時計の時刻ではない。毎正時を知る入力がまだ無い。
- `schedule/events.rs` はちょうど 1,000 行、`steady.rs` は 932 行。`events.rs` には 1 行も足せない。
- 送ってよいイベントの表は `events.rs` の `ALLOWED_EVENT_IDS`（ukadoc の固定名だけ・各行に ukadoc の URL）。

正典（ukadoc を 2026-12-22 に引いた・要旨）:

- `OnMinuteChange`（https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMinuteChange ）: 1 分ごとに発生する。トークを再生できないときは Reference3 を 0 にして NOTIFY で送り、返った台本は無視する。
- `OnHourTimeSignal`（https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnHourTimeSignal ）: 毎正時に発生する。トークを再生できないときは、できるようになるまで待つ。Reference3 は常に 1。
- どちらも Reference0〜2 と 4 は `OnSecondChange` と同じ並び（連続起動時間・見切れ・重なり・放置の秒数）。

## Desired Outcome

- 1 分ごとに `OnMinuteChange` が届く。GET と NOTIFY の分けは `OnSecondChange` と同じ決まりに従う。
- 毎正時に `OnHourTimeSignal` が GET で届く。話している間に正時を迎えたら、話し終わってから 1 回だけ届く。
- 返った台本が、ふつうの返事と同じに再生される。
- `OnSecondChange` を含む 3 つのイベントに Reference4 が載る。

## Approach

- `OnSecondChange` を送る所に、分と正時の境目の判定を足す。タイマーは増やさない。
- 壁時計の時刻と放置の秒数は、kanade の外から値として渡す。テストが偽の時刻を渡せるようにし、kanade は時計を直接読まない。
- 時間のイベント 3 つの組み立てを、`schedule/` の新しいファイルへ移す。`events.rs` の行数が減り、許可の表へ 2 行を足せる。

採らなかった分け方: `os-state-events` と 1 本にまとめる。境目の判定は kanade の中で閉じ、OS の知らせを受ける窓の手続きは要らない。分けると、影響の大きいこちらを先に着地させられる。

## Scope

- **In**: `OnMinuteChange`・`OnHourTimeSignal` の送出・正時の待ち・3 つのイベントの Reference4・許可の表の 2 行・`events.rs` からの切り出し・網羅台帳の 2 行と `doc/COMPAT_ARCHITECTURE.md` §8 の行・決定論のテスト。
- **Out**: Reference1・2（見切れ・重なり）の実際の値（`overlap-offscreen-events`）。`OnAITalk`（利用者が喋らせる操作のイベント）。プラグイン向けの `OnSecondChange`。時刻を台詞に埋める `%month`・`%hour` など。

## Boundary Candidates

- 境目の判定（壁時計の時刻 → 分が変わったか・正時を迎えたか）。
- 正時の待ち（話し終わるまで覚えておく 1 つの印）。
- 値を取る口（壁時計の時刻・放置の秒数）。

## Out of Boundary

- `OnSecondChange` を送る間隔と、話している間は NOTIFY にする決まりは変えない。
- 選択肢の時間切れ・終了の握手を先に扱う `on_tick` の順は変えない。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `overlap-offscreen-events`（3 つのイベントの Reference1・2 に実際の値を入れる）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `key-press-event`・`dressup-change-events`・`overlap-offscreen-events`・`os-state-events` は、どれも `ALLOWED_EVENT_IDS` に行を足す。同じウェーブに置かない。`events.rs` を先に減らすこの spec が最初だと、後の 4 本が楽になる。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。4 本の中では最初に取る。
- 規模の見立て: S〜M（6〜10 タスク）。要件定義は Opus。
- 意味は ukadoc から輸入する。
- Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. 同じ秒に `OnSecondChange`・`OnMinuteChange`・`OnHourTimeSignal` が重なるときの順と、先のイベントが台本を返したときの後のイベントの扱い。
2. 「1 分ごと」を、壁時計の分が変わったときにするか、起動から 60 秒ごとにするか。
3. スリープや時計の変更で正時を飛び越したときに、時報を送るか捨てるか。
4. 交代モードで隠れているゴーストに送るか。

## 2026-12-24 棚卸61の再測定（main 00a33be94）

- **前提の変化（`parallel-visual-script` の着地）**: イベントの返事に、パラレルの台本（`\![parallel]` で始まる物）が加わった。kanade の `on_reply` は、これを今のトークと並べて再生し、トーク中の状態にはしない。
  - 設計の「返事ごとの動き」の表に、この返事の行が無い。時報や 1 分ごとのイベントにパラレルの台本が返った後も、次のイベントは GET・Reference3＝1 のままになる。表に行を足し、テストを 1 本足す。
- **行数**: `schedule/events.rs` は 1,000 のままなので、許す名前の表を `events_allowed.rs` へ先に移す。`actor.rs` 978・`schedule/steady.rs` 954・`areka-ghost` の `runtime.rs` 903。
- **規模**: 13 タスク。**先に要るもの**: 無い。`Cargo.lock`・`dist/README.txt` には触れない。
- **同じウェーブに置かない相手**: `key-press-event`・`tasktray-balloon`（`events.rs`・`events_allowed.rs`）・`shell-tooltip`（`actor.rs`・`msg.rs`）・`master-folder-resolve`・`ghost-material-metadata`（`boot_config.rs`）・`backlog-canon-store`・`composite-shell`（`ghost_session.rs`）。
- **優先度の区分**: C。

## 申し送り（`surface-restore-event` より・2026-12-24）

- 話せるかどうかの値は、1 つの関数から読む。`surface-restore-event` が足すパッシブモードとインダクションモードでは、話していなくても話せない。後に実装する側がつなぐ。
- 設計の「話しているかは `State::snapshot().talk_active` で見る」（`begin` の手順 3）と合わない。`surface-restore-event` が先に着地していれば、実装を始めるときの /kiro-validate-design で、同 spec の `talk_playable` を読む形に直す。
- 出どころ: `surface-restore-event/design.md`「ほかの spec との順」の表「相手の設計へ書き足す文」。

## 申し送り（`overlap-offscreen-events` より・2026-12-24）

- `OnMinuteChange` と `OnHourTimeSignal` の Reference1・2 にも、`overlap-offscreen-events` のタスク 5.2 が用意する値の読み口をつなぐ。向こうが先に着地していたら、この spec がつなぐ。3 つのイベントを 1 つの関数から作れば、そのまま入る。
- 出どころ: `overlap-offscreen-events/tasks.md`「この spec の外へ渡すこと」。
