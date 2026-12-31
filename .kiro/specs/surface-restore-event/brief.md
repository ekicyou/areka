# Brief: surface-restore-event

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 1 本目。開発者が 6 本の起票を承認した。

## Problem

- **利用者**: areka では、話し終えたゴーストが最後の表情のまま戻らない。怒った顔で話を終えると、次に話すまで怒った顔で立ち続ける。
- **ゴーストの作者**: 辞書に `OnSurfaceRestore` の返事（普段の表情に戻す台本）を書いても、一度も呼ばれない。記録も残らない。

## Current State

起票のときの実測（main `bd05caa76`）:

- `crates/` を `OnSurfaceRestore` で検索して 0 件。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の行は `absent`・担当なし・優先度 A6。
- 使われ方:
  - SSP の再生の記録（2026-12-22 15:25〜16:02）で、クローディアの `OnSurfaceRestore` は 15 回。返る台本は毎回 `\0\s[0]\1\s[10]\e`。
  - 手元の SSP に入っている 31 体のうち 8 体の辞書に `OnSurfaceRestore` がある（`claudia`・`Karen`・`Kunigunde2`・`Yada-Yada-Yada`・`dot_sakura`・`emily4`・`hagure_unyuu_has_appeared`・`ponyaduma`）。SHIORI の DLL や保存記録の中にだけ名前がある分は数えていない。
  - YAYA の標準テンプレートも書いている（`doc/ukadoc-coverage/briefing.md` 5-1）。
- 土台になるもの:
  - 時間切れでバルーンを隠した知らせは、kanade の `crates/areka-kanade/src/schedule/balloon_events.rs` の `on_timeout_notice` に届く。最後に再生したトークの控え `ShownTalk` もここにある。
  - 話し終えてからバルーンを消すまでの既定の待ち時間は 30 秒（`DEFAULT_BALLOON_TIMEOUT_SECS`）。台本の `\![set,balloontimeout,時間]` で変わる（`doc/compat-architecture.md` §8）。
  - 今出ているサーフェスの番号は表示の側（`crates/areka-emo-present/src/presenter/read.rs` の `current_surface_id`）が持つ。
- 送ってよいイベントの表は `schedule/events.rs` の `ALLOWED_EVENT_IDS`。このファイルはちょうど 1,000 行なので、1 行も足せない。

正典（ukadoc を 2026-12-22 に引いた・要旨。https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSurfaceRestore ）:

- トークの後、一定の時間がたつと一度だけ発生する。
- SSP では、喋りタイムアウトの秒数に 15 秒を足した時点（バルーンが閉じてから 15 秒後）に発生する。
- 喋りタイムアウトの設定が 0 のときだけ、このイベントが発生するまでバルーンを表示し続ける。
- Reference0＝本体側の今のサーフェス、Reference1＝相方側の今のサーフェス。
- パッシブモードの間は発生しない（同じ頁の PassiveMode の説明）。

## Desired Outcome

- 話し終えてバルーンが消え、15 秒たつと、`OnSurfaceRestore` が GET で 1 回だけ届く。返った台本がふつうの返事と同じに再生され、表情が戻る。
- 待っている間に次のトークが始まったら、前のトークの分は送られない。
- 表情を戻すだけの台本（文字を含まない台本）を再生した後に、`OnSurfaceRestore` が繰り返し届かない。

## Approach

提案（未決）:

- 「次に送る時刻」を kanade の状態に 1 つ持つ。トークが終わったとき・バルーンが消えたときに決め、次のトークが始まったら消す。判定は既にある毎秒の合図に乗せ、タイマーは増やさない。
- 判断は `balloon_events.rs` と同じ形の、`schedule/` の新しいファイルに置く。

採らなかった案: areka が自分で既定のサーフェスへ戻す。戻す先を決めるのはゴーストの台本であり、areka は「イベントを送り、返った台本を再生する」仕組みを変えない。

## Scope

- **In**: `OnSurfaceRestore` の送出と取り消し・Reference0 と 1・許可の表の 1 行・網羅台帳の 1 行と `doc/compat-architecture.md` §8 の行・決定論のテスト・クローディアでの実機の確かめ。
- **Out**: `OnSurfaceChange`（議題 4）。パッシブモード（areka に無い）。喋りタイムアウトの既定値の変更。

## Boundary Candidates

- いつ送るかの判断（トークの終わり・バルーンが消えた知らせ・次のトークの始まりから時刻を決める純粋な関数）。
- 今のサーフェスの番号を kanade へ渡す口。

## Out of Boundary

- バルーンを隠す時機は変えない。`OnBalloonTimeout`・`OnBalloonClose` の送り方も変えない。

## Upstream / Downstream

- **Upstream**: `minute-hour-events`（`events.rs` の行数を減らす。ファイルの順だけの前後で、働きの依存は無い）。
- **Downstream**: `tasktray-icon-animation`（毎秒アイコンを差し替える台本が `OnSurfaceRestore` を届かなくするという SSP への指摘〔BTS 0000418〕を扱う）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `minute-hour-events`・`os-state-events`・`desktop-change-events`・`now-playing-events`・`key-press-event`・`dressup-change-events`・`overlap-offscreen-events` は、どれも `ALLOWED_EVENT_IDS` に行を足す。同じウェーブに置かない。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。6 本の中では最初に取る。
- 規模の見立て: S（4〜7 タスク）。要件定義は Opus。
- 意味は ukadoc から輸入する。
- Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. 送る時刻の起点。バルーンを出さなかったトーク（表情だけの台本など）の後と、利用者がバルーンを閉じた後に、送るか・どこから数えるか。クローディアが繰り返し送られていないことは SSP の記録で見えているが、SSP がどう止めているかは測っていない。
2. 喋りタイムアウトが 0 のときに、このイベントが発生するまでバルーンを出し続ける動きを入れるか。今の areka の 0 の扱いを確かめてから決める。
3. 15 秒を待っている間に、利用者が選択肢の選択中・ドラッグ中・メニューを開いているとき、送るか待つか。
4. `OnSurfaceChange`（サーフェスが変わったときのイベント・台帳は担当なし）を一緒に入れるか。推奨は入れない（契機が別で、使う検体も見ていない）。
5. 交代モードで隠れているゴーストに送るか。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 設計とタスクは `crate-tangle-interface` の着地に合わせて直してある。`minute-hour-events` を待つ理由（`events.rs` の行数）は無くなった。どちらが先でもよい。
- 設計で直す所: 新しいテスト `ghost_swap/board_restricted_tests.rs` は `areka-session` の下に書いてあるが、`board.rs` は `crates/areka-interface/src/swap_board/` に在る。テストもそこへ置く。
- 今の行数: `kanade/actor.rs` 968・`events.rs` 815・`areka-emo-text/src/actor.rs` 952（設計は 888）・`frame/wiring.rs` 475・`balloon_visibility_phase.rs` 974。どれも足した後で 1,000 行に収まる。
- 今の版の spec と重なる所: `element-keyframe-motion` と `frame.rs`・`frame/wiring.rs`、`text-reveal-keyframe` と `areka-emo-text/src/actor.rs`。後から入る側が合わせる。
- 触るファイル: 設計のとおり。`crate-tangle-tests-home` が先に着地し、`crates/areka/src/{runtime_tests,session_tests}/` のテストは持ち主のクレートへ移る。新しい `frame_stage_facts_e2e_tests.rs` も移った先に置く。`Cargo.lock` には触らない。
- 規模: 37 タスク。先に要るもの: 無し。SSP の測りが 2 回ある。優先度の区分: C。要件定義のモデル: 済み（実装から始める）。
