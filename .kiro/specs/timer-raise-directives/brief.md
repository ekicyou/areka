# Brief: timer-raise-directives

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 2 本目。開発者が 6 本の起票を承認した。

## Problem

- **ゴーストの作者**: 「5 秒後にこのイベントを起こす」という台本を書いても、areka では何も起きない。時間をおいて続きを始める仕掛けが動かない。
- クローディアは起動の 5 秒後に Claude Code の様子を確かめるために使う（`\![timerraise,5000,1,OnClaudeCodeBootCheck]`）。

## Current State

起票のときの実測（main `bd05caa76`）:

- `crates/` の実装を `timerraise` で検索して 0 件。網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の 4 行（`timerraise`・`timernotify`＝優先度 A14、`timerraiseother`・`timernotifyother`＝D4）は `absent`・担当なし。
- 手元の SSP の 31 体のうち、`claudia`・`hagure_unyuu_has_appeared`・`hello-novel`・`my-ghost` の 4 体のファイルに `timerraise` の名前がある。
- 今の扱い: 台本の層は汎用の命令として最後まで運び、受け口がどれも担当外の `debug!` を残して捨てる。
- 土台になるもの:
  - 時間なしの 4 つは実装済み。`\![raise]`・`\![notify]` の受け口は `crates/areka-ghost/src/script_raise_sink.rs`、`\![raiseother]`・`\![notifyother]` の受け口は `crates/areka-runtime/src/other_ghost_cue.rs`。
  - 受け口の名前の表は `crates/areka-runtime/src/consumer_ledger.rs`。
  - 時刻は `crates/areka-ghost/src/ticker.rs` の合図が kanade へ届ける。

正典（ukadoc を 2026-12-22 に引いた・要旨。https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-timerraise-r0-r1-r2 ほか）:

- `\![timerraise,時間,繰り返すか否か,イベント名,r0,r1,…]`: 指定したミリ秒の後にイベントを起こす。0 なら指定した時間ごとに繰り返し、1 以上なら 1 回だけ起こす。
- 数え始めは、台本のその場所が実行された瞬間。
- イベント名が違えば並べて予約できる。同じ名前で予約し直すと上書きになる。
- 同じ名前で時間を 0 にすると取り消せる。
- 予約はネットワーク更新の後も引き継がれる。
- `\![timernotify,…]`: 違いは、返った値が反映されないことだけ。
- `\![timerraiseother,…]`・`\![timernotifyother,…]`: 宛先にゴースト名を取る。`__SYSTEM_ALL_GHOST__` とバイト値 1 区切りの複数指定を受ける。SSP 2.9.35 からは UUID も受け、宛先は知らせるたびに決め直す。

## Desired Outcome

- 4 つのタグの予約が、指定した時間の後に、時間なしの `raise`・`notify`・`raiseother`・`notifyother` と同じ道でイベントを起こす。
- 上書き・取り消し・繰り返しが正典どおりに動く。
- ゴーストの終了と切り替えで、そのゴーストの予約がすべて消える。
- 読めない時間や空のイベント名は `warn!` の記録を残し、予約しない。

## Approach

提案（未決）:

- 予約の表（イベント名 → 次の時刻・間隔・引数・送り方）を 1 つの部品にまとめ、時刻が来たら既にある 4 つの受け口の先へ同じ値を渡す。イベントを送る新しい道は作らない。
- 時刻の部品は値を受け取る純粋な関数にし、テストが偽の時刻を渡せるようにする。
- 予約した台本の出どころ（内部か外部か）を予約と一緒に覚え、起こすときに渡す。

採らなかった分け方: 他のゴースト宛ての 2 つを別の spec にする。予約の表は同じで、違うのは渡す先だけなので、分けると同じ部品を 2 回直すことになる。

## Scope

- **In**: `timerraise`・`timernotify`・`timerraiseother`・`timernotifyother`・上書き・取り消し・繰り返し・終了と切り替えでの片付け・受け口の表の行・網羅台帳の 4 行・決定論のテスト。
- **Out**: `timerraiseplugin`・`timernotifyplugin`（areka にプラグインの仕組みが無い）。宛先を UUID で書く形（`ghost-uuid`）。`ValueNotify` ヘッダ。

## Boundary Candidates

- 予約の表と時刻の判定。
- 台本の引数の読み取り（4 つに共通）。
- 時刻が来たときに既にある受け口へ渡す所。

## Out of Boundary

- 時間なしの 4 つのタグの動きは変えない。

## Upstream / Downstream

- **Upstream**: なし（`sakura-raise-directive`・`other-ghost-talk` は完了）。
- **Downstream**: `ghost-uuid`（宛先に UUID を書ける形を後から足す）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `consumer_ledger.rs` に行を足す spec（`file-watch-directives`・`inputbox-user-input` ほか）とは同じウェーブに置かない。`ghost-uuid` の brief は `timerraiseother` と `timernotifyother` を名前の代わりに UUID を書ける所として挙げている。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: S〜M（7〜11 タスク）。要件定義は Opus。
- 意味は ukadoc から輸入する。時刻は areka の「時刻は正確に扱う」の原則に合わせる。
- Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. ukadoc の有効期間の文は、繰り返しが 0 のとき「イベント発生まで」、1 以上のとき「ゴースト終了まで」と書き、同じ頁の「0 で繰り返し」と逆に読める。推奨は「繰り返しは終了か取り消しまで、1 回だけの分は起こすまで」。SSP で測って確かめる。
2. 時刻が来たときに別のトークを再生していたら、割り込むか待つか。推奨は、時間なしの `\![raise]` と同じ扱い。
3. 短い間隔の繰り返し（たとえば 1 ミリ秒）に下限を置くか。
4. 「ネットワーク更新後も引き継ぐ」を areka の更新（ゴーストを降ろして起こし直す）でどう満たすか。
5. スリープの間に時刻が過ぎた予約を、復帰したときに起こすか。
6. 外部から来た台本の予約を受けるか。

## 2026-12-27 棚卸66の再測定（main 67bd7f922）

- 前提の変化: 要件・設計・タスクは `main` に在る（12-23）。影響の段の表（`crates/areka-runtime/src/impact_table.rs` と `doc/impact-tiers.md`）が入ったが、4 つのタグの行はもう在る（段は低）。受け手の表に行を足しても、段の表は直さなくてよい。
- パラレルの流れの中では、4 つのタグは読み捨てになる（`crates/areka-sakura/src/parallel.rs` の当てる命令の表に無い。時間なしの `raise` も同じ）。足す仕事は無い。
- 今の行数: `kanade/actor.rs` 978・`kanade/msg.rs` 742・`runtime/lib.rs` 812・`runtime/consumer_ledger.rs` 464・`session/runtime_boot.rs` 263・`session/ghost_session_runtime.rs` 257・`session/ghost_switch_boot.rs` 475。どれも足した後で 1,000 行に収まる。
- 数を固定するテストは設計のとおり: 受け口 13 → 14・起動の列 17 → 18・`AREKA_PRODUCERS` 64 → 66・席の消し方 13 → 14。
- 触るファイル: 設計の File Structure Plan のとおり。`crates/dola/src/cue/command.rs` は読むだけで、書かない。`events_allowed.rs` にも触らない。依存は足さない。
- 規模: 12 タスク。分割なし。先に要るもの: 無し。最初のタスクで SSP を測る。
- 同じウェーブに置かない相手: `click-wait-tag`（`msg.rs`・`actor.rs`・`script_raise.rs`・`script_raise_sink.rs`・`consumer_ledger.rs`・`runtime_boot.rs` ほか）・`mcp-shiori-query`（`msg.rs`・`actor.rs`・kanade の `lib.rs`・`areka-tools.md`）・`shiori-error-level-keep-value`（`msg.rs`）・`shell-tooltip`（`msg.rs`・`actor.rs`・`runtime/lib.rs`・`ghost_session_runtime.rs`・`areka-tools.md`）・`composite-shell`（`runtime/lib.rs`）・`balloon-break-position`（`schedule/script_raise_tests.rs`）。
- 優先度の区分: C。要件定義のモデル: 済み（実装から始める）。
- 古くなった記述: 設計の `doc/ssp-mcp/areka-tools.md:177` の例は、今は 213 行目に在る。
