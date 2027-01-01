# Design Document: click-wait-tag

行番号と行数は、2026-12-23 のブランチ `claude/kiro-start-click-wait-tag`（`origin/main` を取り込んだ後）でソースを読んで確かめた値である。Linux の環境で書いたので、ビルド・テスト・Windows の実機・SSP は 1 つも動かしていない。調べた経過は `research.md` にある。 2026-12-30 に、場所・行数・固定の数と再生の側の形を、その日の `main`（`parallel-visual-script`・`balloon-break-position`・`script-impact-tiers`・`text-typesetting`・`shell-tooltip` の着地の後）のコードに合わせて直した。

## Overview

**Purpose**: 台本に `\x`・`\x[noclear]` を書いた所で再生を止め、バルーンを 1 回クリックすると続きが出るようにする。`\![play,next,…]` では、クリックか時間切れで続きのイベントを SHIORI へ送り、返った台本をバルーンを閉じずに再生する。

**Users**: 台本を書くゴーストの作者、台詞を自分の速さで読む利用者、1 行ずつ進む演劇を作るノベルのゴーストの作者が使う。

**Impact**: 今の areka は `\x` を捨てて続きを出し、`\![play,next,…]` を知らない命令として捨てる。本 spec の後は、台本の時刻の表に区切りを置いて止まり、待っている間だけ `clickwait` の絵を出す。`\x`・`\x[noclear]`・続きの命令の無い台本の動きは変わらない。

### Goals

- 1 本のトークの中で止めて続ける。`Status`・待ちの列・時間切れ・中断・`\e` で解ける指定が、待ちをまたいで切れない（2.3、8.1〜8.3）。
- 待った後の字と口の動きが、書かれた間隔のまま出る（2.5、2.6、11.6）。
- 終了・切り替え・読み直しが、待ちのために止まらない（8.4、8.5）。

### Non-Goals

- 要件の Out of scope に在る物（`talk-fast-forward`・`sakura-time-directives`・`talk-flow-tags`・`parallel-visual-script` が持つ働き）。
- クリック待ちの時間切れの設定と、キーで待ちを解くこと。

## Boundary Commitments

### This Spec Owns

- 命令 `Instruction::ClickWait` と、続きの命令の読み（`areka_sakura::click_wait`）。
- 台本の中の待ちの印の合図（運搬名 `\x`）と、台詞の途中の全消去の合図 `CueCommand::ClearPage`。
- 待ちの番号 `TalkWaitRef` と、待ちを解く伝言 `WaitResolve` の道（UI・kanade → dispatcher → 再生の置き場 `Playback`）。
- kanade の待ちの帳簿・打ち切り（`schedule/talk_wait.rs`）と、続きのイベントの判断（`schedule/play_next.rs`）。
- 消した後の空のバルーンを残すか閉じるかの規則（`areka-emo-text/src/empty_page.rs`）。
- UI の待ちの控え `TalkWaitDesk` と、普通のバルーンの「離した」の受け手。
- 表示の指令の列に並べる仕切り `Fence`（待ちの印より前の指令を UI が当て終えたことを知る合図）。
- 交代モードの予約が在るときに、待ちを譲らせる伝言 `KanadeMsg::YieldWait`。
- `clickwaitmarker.*` の読み・絵の選び・印の面・既定のバルーンの `clickwait.png`。

### Out of Boundary

- 利用者の中断の受理の規則（続きの 1 本を今のトークとみなす 1 点だけを足す）。
- 交代モードの番の決め方（`Board::turn_due`）と、待ち行列の台本の順。
- 選択肢とアンカーの確定、矢印の働き、バルーンの時間切れの長さの決め方。
- `\![raise]` の名前の検査・`SenderType`・`SecurityLevel` の決め方。同じ関数を呼ぶだけにする。
- キャラクターの窓のクリックの段の列（`mouse_events.rs` は変えない）。
- 網羅台帳の `owner`・`owner_count` の登記（実装を始めるときに行う）。

### Allowed Dependencies

- 依存の向きは今のままにする: `dola` → `areka-talk` → `areka-sakura`・`areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-input`・`areka-session` → `areka`。絵の側は `areka-parsers` → `areka-emo-present` → `areka-emo-text` → `areka-runtime`。
- `areka-kanade` は `areka-sakura` を使わない。待ちの型は `areka-talk` に置く。
- `areka-emo-text` は kanade・ghost を使わない。待ちは合図だけで知る。
- `dola` は運搬名 `\x` の意味を知らない。
- `areka-emo-present` は本番の依存に `dola` を持たないので、仕切りは意味の無い 2 つの数として運ぶ。
- 外のクレートは足さない。`crates/areka-kanade/src/schedule/events.rs`（1,000 行ちょうど）には 1 行も足さない。

### Revalidation Triggers

- 待ちの印の合図の引数か、`印 → 区切り → 印` の並びが変わるとき（`talk-fast-forward`・`talk-flow-tags`・`parallel-visual-script`）。
- `ClearPage` の意味が変わるとき（`range-choice-tag`・`backlog-canon-store`）。
- `TalkMeta::follows_up` を立てる条件が変わるとき（`talk-linked-voice`・`talk-fast-forward`）。
- kanade が SHIORI との往復の間に次の伝言を読むようになるとき。返事待ちの扱い（7.7・8.4）は同期の往復を前提にする。
- seriko の指令が `SurfaceOutput` の 1 本の列を通らなくなるとき。仕切りの順が崩れる。
- 交代モードの予約の持ち方（`Board::handover`）が変わるとき。
- 印の面の並びが変わるとき（`balloon-markers`・`dump_balloon`）。
- SSP の測り（11.1）が「[測って決める値](#測って決める値)」の仮の答えと違ったとき。

## Architecture

### Existing Architecture Analysis

| 今の作り | 場所 | この設計での使い方 |
|---|---|---|
| 区切り `WaitForInput` と `resolve_click` が在り、本番の呼び手は無い。`resolve_click` は時刻を受けず、起点を動かさない | `dola/src/cue/runtime.rs:334` | 時刻を受ける形に替え、`release`（`:382`）と同じ計算で起点を置き直す |
| 知らせつきの `\![move]` は、区切り `WaitForRelease` で止まり、SHIORI へ知らせた後に取っ手で解かれる | `areka-kanade/src/actor_move_complete.rs`・`areka-sakura/src/playback.rs` の `release`・`drive.rs:695` の `release_wait` | 続きの命令の返事待ちに同じ形を使う |
| 再生は dispatcher のスレッドが持つ `Playback` が行う。主のトークとパラレルの流れを時刻の順に 1 件ずつ進め、その刻みまでに来た合図を配り終えるか、区切りに着くまで、次の伝言は読まれない | `areka-sakura/src/playback.rs` の `advance`・`pick`・`step_main` | 区切りの直前の印を受けた者が解く伝言を送っても、着くのは必ず区切りの後になる |
| 文字の受け口は寿命の受け口より**先**に合図を受ける | `areka-session/src/runtime_boot.rs` の `runtime_sinks` | 空のバルーンを残す規則は文字の層に置く。寿命の知らせに頼ると、UI が 2 つの間で回ったフレームで窓が隠れる |
| 普通のバルーンは「押した」だけを受ける | `areka-input/src/balloon.rs:406` | 「離した」の受け手を足す |
| `\b`・`\s` は seriko の受信箱を通ってから表示の指令になる。文字の合図は UI へ直に届くので、待ちの印が指令を追い越しうる | `areka-seriko/src/actor.rs:616`・`areka-runtime/src/adapter.rs` | seriko にも印を読ませ、指令の列の後ろへ仕切りを 1 件並べる（先例は `DisplayCommand::StageAck`・`output.rs:65`） |
| 交代モードで起きている相手への切り替えと「呼ぶ」は、kanade を通らずに予約だけを置く。番は表示中のトークが終わるまで来ない | `areka-session/src/ghost_swap/handover.rs` の `to_running`・`areka-interface/src/swap_board/board.rs` の `turn_due` | 進行役が、再生中のトークの番号を添えて譲りの伝言を送る |
| 表示の終わりは、区切りの前の古い時刻のまま残りうる | `areka-runtime/src/balloon_visibility_wait.rs:92` | 待ったトークでは、止まった時刻を起点にする（選択肢つきのトークと同じ） |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[Script text] --> Compile[sakura compile]
    Compile --> Talk[talk thread driver]
    Talk -->|mark cue| KSink[TalkWaitNoticeSink]
    Talk -->|mark cue| Text[text layer]
    Talk -->|mark cue| Desk[UI TalkWaitDesk]
    KSink --> Kanade[kanade talk wait ledger]
    Desk --> Input[balloon release]
    Desk --> Judge[visible judge]
    Input -->|WaitLine| Dispatcher[dispatcher]
    Judge -->|WaitLine| Dispatcher
    Talk -->|mark cue| Seriko[seriko]
    Seriko -->|fence after display commands| Judge
    Director[ghost swap director] -->|YieldWait| Kanade
    Kanade -->|TalkCommand| Dispatcher
    Dispatcher --> Talk
    Talk -->|play next cue| NSink[PlayNextCueSink]
    NSink --> Kanade
    Kanade -->|ReleaseHandle| Dispatcher
    Text --> Mark[wait mark surface]
    Text --> Visibility[balloon visibility]
```

**選んだ形**: 1 本の時刻の表に区切りを置く。待ちの始まりと終わりは、区切りの前後の印の合図で全部の受け口へ配る。待ちを解く決めは、主のトークの駆動（`TalkDriver`）1 か所だけが持つ。この文書の「トークのスレッド」「talk thread」は、主のトークを進める `Playback`（dispatcher のスレッドの上）を指す。

**この形にした理由**: 印を合図にすると、スコープ・発火時刻・配る順が今の道のまま手に入り、`CueSink` にも完了の口（`From<ChoiceWaiting>` を書く 22 行）にも手を入れずに済む。クリック・箱のクリック・時間切れ・「見えるバルーンが無い」は別々のスレッドから来るが、決める所が 1 つなので 2 度解けない。

### 設計の決定

| # | 問い | 決定 | 理由 |
|---|---|---|---|
| 1 | `\x` の後の消去の合図 | dola に `CueCommand::ClearPage`（台詞の途中の全スコープの消去）を足す | `ClearAll` は字の出方・`\b[名前]` の箱・警告の控えまで戻す（2.3 に反する）。「印の次の `ClearAll` を読み替える」形は、2 つの合図の組を 4 つの受け手が覚える。足し忘れをコンパイルが止めるのは 4 か所だけなので、黙って通る所は「PageClear」に並べる。`range-choice-tag` も同じ型に 2 つ足す設計で、公開の型を変える前例が在る |
| 2 | kanade が待ちを知る道 | 印の合図を受ける受け口 `TalkWaitNoticeSink` が伝言を送る。受け口の列の**先頭**に置く | 先頭なので、UI が待ちを知るより先に kanade の受信箱へ入る。箱のクリックが待ちの知らせを追い越さない |
| 3 | 待ちの打ち切り | kanade の毎 `step` の出口に 1 か所置く。待ちの帳簿か、まだ始まっていない続きの 1 本が在り、終了・切り替え・切れ目待ち・交代モードの譲りのどれかが在れば取り消す | 入力ごとに見るので、終了が先でも待ちが先でも同じ所で決まる。`steady.rs`・`change.rs`・`talk_gap.rs` は変えない |
| 4 | 終了などの手順が自分で出した台詞（別れの台詞・切り替えの台詞・`OnShellChanging` の台詞）の中の待ち | 打ち切らない。別れと切り替えの台詞は、今の期限（既定 30 秒）で終わる | 要件 8.4 は「待ちの間に操作を始めた」とき、8.5 は 8.4 の操作を対象にする。手順の台詞は「いつもの手順」の中身である（討議の決め 1）。手順の台詞に書かれた続きの命令は、待ちが解けてもイベントを送らずに終わる |
| 5 | 空のバルーンを残す所 | 文字の層の `EmptyPages`。可視性の判断は「残すか」を読むだけ | 字の数と同じ借用で読むので、フレームの切れ目で結果が変わらない |
| 6 | 待った後の時間切れの起点 | 待ちに 1 度でも入ったトークは、止まった時刻を起点にする | 7.5・11.6 を文のとおりに満たす。長さ 0 の合図を足す形は、待ちの途中で打ち切られたトークを直せない |
| 7 | 続きの命令の時間切れの持ち場 | 組み立ての結果 `CompiledTalk::waits` に持たせ、主のトークの「次に進む時刻」に入れて `Playback` が刻みで見る | dola の `BarrierKind` を変えない。`WaitForInput` の説明「時間切れは持たない」がそのまま正しい |
| 8 | 古いクリックの守り | 待ちに、トークの番号とトークの中の通し番号を付ける。押した時の番号と離した時の番号が同じときだけ解く | 時刻を比べずに済む。`\x` の直前に押したクリックは、着いた後に離しても待ちを解かない |
| 9 | ダブルクリック | 2 打目の「押した」は今の中断の規則へ流す。中断として受理されたか、選択の確定の続きとして捨てられた 2 打目は「使った押下」とし、離しても解かない。`nouserbreakmode` の区間で中断を断られた 2 打目は、ふつうの 1 回のクリックに数える | 3.8・3.9 のとおり。中断にならない区間の素早い連打は、押した分だけ進む（2026-12-23 の設計の討議・議題 3）。箱の 2 打目は今のまま `OnMouseDoubleClick` の側へ流し、待ちを解かない |
| 10 | 見えるバルーンが無い `\x`（Q6） | UI が決める。印より前の表示の指令を当て終えた後で見える物を調べ、無ければ区切りの時刻で解く | 台本の側では `あ\b[-1]\x` を見分けられない。順は「[見えるバルーンが無いとき](#見えるバルーンが無いとき)」に固定する |
| 11 | 返事待ちの間の中断（Q11） | 続きの 1 本 `to` と元のトーク `from` を控え、`from` のバルーンで起きた中断は `to` を止める | 利用者が見ていたのは `from` である。UI の側も、中断の後に始まった続きを出さない |
| 12 | 印を描く面（Q3） | 今の `MarkerSurface` をもう 1 枚使い、当たりを持たせない。文字の提示の後の別の段で描く | 矢印と同じ面に描くと、絵の透けた所に印が当たりを作る（`marker_surface.rs:229` は面の α で当てる）。別の面なら `present_frame` の門にも触れない |
| 13 | 値が空の 200（8.6） | 待ちの帳簿が在る間だけ、`step` の入口で 204 に読み替える | 置き換えの決まりの腕を 1 つも変えずに、出どころを問わず効く |
| 14 | 箱のクリック（3.5） | 箱の上の「離した」だけ、待ちの番号を添えた別の伝言で送る。段の列が台本なしで終わったら、出口で解く | `MouseInput` に欄を足すと、組み立てる 60 か所あまりが動く。`\t` の区間で送らなかったときも、同じ出口で解ける |
| 15 | `\x` だけの台本 | 特別に扱わない。中身のある台本として前の台詞を消し、見えるバルーンが無いので続ける | 決まりを増やさない（討議の決め 2） |
| 16 | 動かせないバルーン（`\![lock,balloonmove]`）を引いたとき | 引いたとみなし、解かない | `last_release_was_drag` は窓が動いたかでなく、閾値を越えたかを答える（`wintf/src/ecs/drag/state/mod.rs:132`）。キャラクターの窓と同じ |
| 17 | 右クリックのメニューが開いている間 | 今の門 `hold::is_held()`（`areka-runtime/src/hold.rs:37`）が閉じていれば控えを消し、解かない。「押した」では、`on_balloon_pointer_pressed` の頭の `hold::note_press` が門を見て、閉じていれば早く戻る。控えはその戻りより前に消し、`is_held` をもう一度見る分岐は足さない。「離した」では、メニューが飲んだ押下の離しは受け手まで届かない | キャラクターの窓が同じ門を使っている（`lib.rs:335`） |
| 18 | 表示の指令を当て終えたことの知り方 | seriko が指令の列へ仕切りを 1 件並べ、表示の層が当てた最後の仕切りを覚える | 列の中の順がそのまま答えになる。「印を見た」を共有の置き場に書く形は、1 フレームに取り出す指令の上限（1,024 件・`drain_resnap.rs`）を越えたときに、まだ列に残る指令を当て終えたと読み違える |
| 19 | 待ちの印のスコープの運び方 | 合図の `actor` はいつも `0` とし、待ちに入ったスコープは引数で運ぶ | `ScopeGate` が落とすのは上限を越える `actor` の合図だけなので、門を変えずに全部の受け口へ届く |
| 20 | 交代モードで待ち行列に並ぶ、ほかのゴーストの台本 | 待ちを打ち切らない。クリックで解けて話が終わるまで待たせる | 要件 8.4 の操作ではない。`\x` の待ちは「再生中」である。§8 に書く |

### Technology Stack

| Layer | Choice | Role | Notes |
|-------|--------|------|-------|
| 時刻の表 | `dola`（既存） | 区切りの解きと起点の置き直し | 公開の型に `ClearPage` を足し、`resolve_click` の引数と戻り値を替える |
| 受け渡しの型 | `areka-talk`（既存） | 待ちの番号と解く伝言 | `std` と `dola` だけ |
| 記録 | `tracing` | 待ちの始まり・終わり・断り | `logging.md` に従う |

## File Structure Plan

### 新しいファイル

| ファイル | 責務 | 見込み |
|---|---|---|
| `crates/areka-talk/src/wait.rs` | `TalkWaitRef`・`TalkWaitKind`・`WaitCause`・`WaitResolve`・`WaitLine`・`WaitHandle` | 120 |
| `crates/areka-sakura/src/click_wait.rs` | 印の合図の作りと読み `WaitMark`・続きの命令の読み・`WaitSpec`・検出点を決める関数 | 220 |
| `crates/areka-sakura/src/drive_wait.rs` | 主のトークの待ちの数え・解き・時間切れ・記録 | 160 |
| `crates/areka-ghost/src/talk_wait_sink.rs` | 印を kanade へ知らせる受け口 `TalkWaitNoticeSink` | 80 |
| `crates/areka-ghost/src/play_next_sink.rs` | 続きの命令を kanade へ頼む受け口 `PlayNextCueSink` | 130 |
| `crates/areka-kanade/src/schedule/talk_wait.rs` | 待ちの帳簿・打ち切り・箱のクリック・空の返事の読み替え | 200 |
| `crates/areka-kanade/src/schedule/play_next.rs` | 続きのイベントを送る判断・続きの 1 本の印と控え | 130 |
| `crates/areka-kanade/src/actor_play_next.rs` | 殻の続きのイベントの口（入力への写し・往復の後の解き） | 60 |
| `crates/areka-kanade/src/actor_replies.rs` | `actor.rs` から移す返信の 3 関数（中身は変えない）と、往復の後の仕事 `AfterTrip` | 80 |
| `crates/areka-emo-text/src/empty_page.rs` | 空のバルーンを残す規則 `EmptyPages`（純粋） | 120 |
| `crates/areka-emo-text/src/wait_mark.rs` | 待ちの印の状態と、出す場所の選び（純粋） | 110 |
| `crates/areka-emo-text/src/actor_wait_mark.rs` | 待ちの印を描く段 `present_wait_mark`・見えている場所の読み口・箱の当たり | 170 |
| `crates/areka-emo-text/src/actor_marker.rs` | `actor_present.rs` から移す `present_markers` と、矢印と待ちの印が共有する面の取り付け | 160 |
| `crates/areka-emo-present/src/balloon_marker_wait.rs` | `clickwait` の絵の名前の選びと読み | 110 |
| `crates/areka-runtime/src/talk_wait.rs` | UI の受け口 `TalkWaitCueSink`・控え `TalkWaitDesk`・見える物の判定の相 | 230 |
| `crates/areka-input/src/balloon_released.rs` | 普通のバルーンの押下の控えと「離した」の受け手 | 170 |

テストは、それぞれの兄弟の `*_tests.rs` に置く（名前は「[Testing Strategy](#testing-strategy)」）。emo-text の新しい 4 本は `lib.rs` の一覧に足し、数（今は 135）を直す。

### Modified Files

かっこの数は今の行数。どれも 1,000 行以下に収まる見込みである。余裕が少ないのは `compile.rs`・emo-text の `actor.rs`・areka-ghost の `runtime.rs`・`balloon_visibility_phase.rs` で、着手のときに数え直す。`compile.rs` が超えるなら、`backlog-marks-rollback` の設計と同じく、選択肢の待ち時間の読み手を `choice_timeout.rs` へ先に移す。

**`dola`・`areka-talk`・`areka-parsers`・`areka-sakura`**
- `dola/src/cue/command.rs`（385）・`sink.rs`（165）: `ClearPage` と、その名前（`kind`）・分類（`Balloon`）。種類を全部並べるテスト（`command_tests.rs`）も直す。
- `dola/src/cue/runtime.rs`（452）: `step` が `ClearPage` で選択肢を全部外す。`resolve_click(at)` と `barrier_time()`。`dola/tests/cue/` の `resolve_click` の呼び出しに時刻を渡す。
- `areka-talk/src/lib.rs`（222）・`meta.rs`: `wait` の公開、`TalkCommand::ResolveWait`、`TalkMeta::follows_up`。
- `areka-parsers/src/sakura/{model.rs（196）, decode.rs（508）}`: `Instruction::ClickWait` と 2 つの腕。
- `areka-parsers/src/balloon/{marker.rs（128）, model.rs（862）, parse.rs（264）, mod.rs}`: `ClickWaitKeys`。
- `areka-sakura/src/compile.rs`（922 → 約 980）: 腕 2 つ、終わりの理由の決め直し、選択肢の数え、`surface_follows`、`CompiledTalk::waits`。
- `areka-sakura/src/drive.rs`（820 → 約 845）: `waits` の受け渡しと `drive_wait` の呼び出し、続きの 1 本の印。`playback.rs`: 番号の合う待ちを解く口 `resolve_wait`。`contract.rs`（67）: `SakuraMsg::ResolveWait`（テストが 1 通ずつ渡す包みの口。本番の配送は `Playback` を直に呼ぶ）。待ちの型は、使う所が `areka_talk` から引く。`strict.rs`（296）: 検出点 5 つ（21 → 26）。
- `areka-sakura/src/parallel.rs`: 流れの中の `ClickWait` を読み捨てる側に入れる。`break_position.rs`: `ClickWait` は 0 字とし、待ちの命令の後は全部の話者の前の字の時刻を消す。

**`areka-ghost`・`areka-kanade`**
- `areka-ghost/src/dispatcher.rs`（730 → 約 770）: `ResolveWait` の中継と `WaitLine` の配り。`sink.rs`（211）: `bind_wait_line`（既定は何もしない）。`runtime.rs`（940 → 約 946）: 受け口 2 つの登録。`script_raise_sink.rs`: 信用度を決める式を関数に出し、`PlayNextCueSink` と共有する。
- `areka-kanade/src/msg.rs`（770）: `KanadeMsg::TalkWait`・`KanadeMsg::PlayNext`・`KanadeMsg::YieldWait` と中身の型。
- `areka-kanade/src/actor.rs`（968 → 約 931）: 返信の 3 関数を `actor_replies.rs` へ移し（−48）、腕を足す（+約 11）。先に移すのは、`sakura-time-critical`・`sound-canon-tags`・`timer-raise-directives` も同じファイルに足すためである。
- `areka-kanade/src/schedule/types.rs`（486）: `State` に 5 欄・`Input` 3 種・`Action::ResolveWait`。`mod.rs`（831 → 約 848）: 腕と、入口・出口の呼び出し。`user_break.rs`（125）: `names_current` に続きの控えを足す。`script_raise.rs`（66）: 組み立てを共有の関数に出す。

**絵と UI**
- `areka-emo-present/src/balloon_definitions.rs`（195）: `FaceDefinition::click_wait`。`balloon_marker.rs`: `BoxMarkerImages`。
- `areka-emo-text/src/state.rs`（806）・`actor.rs`（952）・`lookahead.rs`（448）: `ClearPage` の腕と、`WaitMarks`・`EmptyPages` への受け渡し。`actor_held.rs`（232）: トークの終わりの受け渡し。`actor_box.rs`（706）: 待ちの箱の登録を保つ・印の面の位置。`actor_scroll.rs`（217）・`scroll_marker.rs`（318）: 置き場と束の型。`actor_present.rs`（932 → 約 820）: 移した分だけ減る。`marker_surface.rs`（481）: 当たりを持たない印。
- `areka-seriko/src/{looper_trigger.rs（401）, talk.rs}`: `ClearPage` の腕。`actor.rs`（854 → 約 863）: 印「入る」で仕切りを出す。`output.rs`（222）: `DisplayCommand::Fence`。
- `areka-emo-present/src/command.rs`（216）・`presenter/hub.rs`（392）: `PresentCommand::Fence` と、当てた最後の仕切りの読み口。
- `areka-runtime/src/adapter.rs`（596）: 仕切りの写し。取り出しの相 `frame/drain_resnap.rs`（976）と、預かりの振り分け `frame/scope_add.rs` の `command_target` は変えない（仕切りは宛先の無い指令として、列の順のまま `apply` へ届く）。
- `areka-runtime/src/{talk_lifecycle.rs（389）, balloon_visibility.rs（580）, balloon_visibility_decision.rs（311）, balloon_visibility_wait.rs（320）}`: 待ったトークの起点・空のバルーン・続きの 1 本の中断。`balloon_visibility_phase.rs`（974）: 観測に 1 行。
- `areka-runtime/src/{shell_box_assets.rs, scope_cue.rs, consumer_ledger.rs（468）, frame.rs（623）}`・`frame/{balloon_face.rs, scope_add.rs, scale_text.rs（404）, wiring.rs（475）}`: 絵の受け渡し・`ScopeGate` の `bind_wait_line` の中継・`(play, next)` の行・描く段と判定の相の呼び出し。
- `areka-runtime/src/impact_table.rs`・`impact_table_tests.rs`: 影響の段。`ClickWait` は今在る `x` の行に当てる（読めない引数も同じ段）。`\![play,next,…]` の行を、`doc/impact-tiers.md` の「段の決まり」で決めた段に足し、段ごとの行の数の期待を直す。
- `areka-session/src/runtime_boot.rs`（275）: `TalkWaitCueSink` を文字の受け口の後へ足す（15 → 16）。本体が `ScriptCueSinks` へ登録する受け口は、この列の後ろに続き、変わらない。数と添字で見る `runtime_boot_tests.rs` と、列の字面で見る `areka/src/runtime_tests/zorder_wiring_tests.rs` も直す。パラレルの流れの受け口の列 `parallel_sinks` には足さない。
- 数や種類を固定するほかのテスト: `areka-runtime/src/script_restriction_tests.rs`（`CommandConsumer` の網羅の `match`）・`areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`（同じ網羅の `match`。見本は `areka-runtime/src/consumer_ledger_test_support.rs`）・`areka/src/runtime_tests/strict_judges_tests.rs`（`areka-tools.md` の表の行数）・`areka/src/tick_gate_config_producers_tests.rs`（`TickWaker` を呼ぶファイルの一覧。今は 66 行。`talk_wait.rs` を足す）。
- `areka-interface/src/swap_board/board.rs`（613）・`areka-session/src/ghost_swap/director.rs`（256）: 譲らせるトークの読み口 `yielding` と、替わり目での送り出し。
- `areka-input/src/{balloon.rs（461）, balloon_pressed.rs（193）, user_break.rs（460）, click.rs（197）, lib.rs（677）, seat_route.rs}`: 受け手の装着・押下の控え・箱のクリックの送り分け。
- `areka/src/mcp/{check_script_judge.rs, dump_balloon.rs（249）}`: 検出点と、待ちの印の層。

**既定のバルーンと文書**
- `crates/areka-emo-atlas/examples/gen_default_balloon/{build.rs, draw.rs, texts.rs}` と `vendors/sample_ghost/areka-balloon.nar`（23 → 24 ファイル）、その数と中身のテスト。
- 「[記録の更新](#記録の更新)」の表の文書。

## System Flows

### 組み立てた合図の並び

同じ時刻に、書いた順で並べる。`印` は運搬名 `\x` の合図、`‖` は区切りである。

| 台本 | 並び |
|---|---|
| `\x` | 印（入る・消す） → ‖ `WaitForInput` → 印（出る・消す） → `ClearPage`。組み立ての今のスコープは 0 に戻る |
| `\x[noclear]` | 印（入る・残す） → ‖ `WaitForInput` → 印（出る・残す）。今のスコープはそのまま |
| `\![play,next,…]` | 印（入る・続き） → ‖ `WaitForInput` → 印（出る・続き） → `play` の運搬 → ‖ `WaitForRelease` → 印（返事なし）。後ろの命令は読まない |
| 続きの 1 本の頭 | 印（続きの頭） → `ClearAll`。`\C` で始まるときは `\C` → 印（続きの頭） |

待ちに入った時のスコープは「入る」の印の引数で運ぶ（5.1）。印と `ClearPage` の `actor` は、`ClearAll` と同じくいつも `0` とする。上限を越えるスコープ（`\p[99999]\x` など）でも、`ScopeGate` に落とされずに全部の受け口へ届く。区切りの直前の印は区切りと同じ `tick` で配られるので、印を見た者が送る伝言は、必ず区切りに着いた後で処理される。

### `\x` とクリック

```mermaid
sequenceDiagram
    participant T as talk thread
    participant K as kanade
    participant X as text layer
    participant U as UI desk
    participant D as dispatcher
    T->>K: Entered
    T->>X: mark enter
    T->>U: Entered with handle
    Note over T: barrier
    X->>X: show wait mark
    U->>U: judge visible once
    U->>D: ResolveWait click
    D->>T: ResolveWait
    T->>T: check number and move origin
    T->>K: Left
    T->>X: origin notice then mark leave then ClearPage
    T->>X: following text
```

解く時刻は、「離した」を受けた時の UI の時計の読みとする。起点は「区切りの台本の時刻 ＝ 解いた時刻」になるよう動き、後ろの合図の発火時刻はすべてその分だけ後ろへ動く。文字の層と seriko は、同じ発火時刻と同じ関数 `chunk_reveal_offsets` を使うので、口の動きも一緒に動く。

### 見えるバルーンが無いとき

要件 1.6 は「着いた時に、画面に見えているバルーンも箱も無い」ことを条件にする。見えるかは UI だけが知るので、UI の相 `run_talk_wait_phase` が決める。

`あ\b[-1]\x` の `\b` は、seriko のスレッドを通ってから表示の指令として UI へ届く。文字の合図は UI へ直に届くので、印だけを見て決めると、隠す指令が届く前に「見えている」と決めてしまう。そこで、印「入る」を受けた seriko が、それまでに出した指令の後ろへ**仕切り** `Fence` を 1 件並べる。UI が仕切りを当てたら、印より前の `\b`・`\s` は必ず当て終えている。

```mermaid
sequenceDiagram
    participant T as talk thread
    participant S as seriko
    participant X as text layer
    participant P as presenter
    participant J as judge phase
    T->>S: balloon hide cue
    T->>S: mark enter
    T->>X: mark enter
    S->>P: HideBalloon
    S->>P: Fence
    Note over J: before fence postpone
    P->>J: last fence equals this wait
    J->>J: judge once
```

順は次のとおりに固定する。

1. 相は文字の相（`run_text_phase`・`frame.rs:342`）の後に置く。同じフレームの、取り出しの相（`:274`）が当てた指令、可視性の相（`:288`）が出した表示、箱の同期（`:340` の `run_text_scale_phase` の中）が済んだ後になる。
2. 仕切り・文字の層の待ち・控え（`TalkWaitDesk`）の待ちの 3 つは、通し番号と発火時刻の組で照らす。3 つがそろうと「準備ができた」とする。
3. 準備ができ、見えるバルーンか箱が 1 つでも在れば、判定を終えて待ちを続ける。以後は、隠れても判定し直さない。
4. 準備ができ、1 つも無く、字を持つスコープの窓がまだ作成中（`TextLayerRuntime` の `expected`）なら、次のフレームへ延ばす。この印は、窓を作り終えるか、作れずに忘れると必ず消える。
5. 準備ができ、1 つも無く、作成中の窓も無ければ、`warn!`（`talk_wait_no_balloon`）を残し、解く時刻に**区切りの発火時刻**を渡して解く。起点は動かないので、後ろの字は待たなかったときの時刻のまま出る。止まるのは、判定のフレームまでである。
6. 準備ができていない間は判定を終えない。見える物が在れば、クリックはこの間も受け付ける。見える物が 1 つも無いまま、区切りの発火時刻から 1 秒（フレームの時刻で数える）が過ぎたら、`warn!` の理由を `not_ready` にして 5 と同じに解く。

**仕切りが来ないとき**: seriko が止まっている・受信箱が閉じているときは、仕切りは来ない。見えるバルーンが在れば、クリックで解ける。無ければ 6 の 1 秒で必ず進む。仕切りが後から来れば、2 からの決まりで決まる。だから、押す所の無い待ちが残り続ける場面は無い。延ばす間は、仕切りの到着（`PresentBridge` が刻みを起こす）と、1 秒の期限の予約（`arm_wake_at`）が次のフレームを起こす。

`\b[0]\x` と、箱の在る絵へ替えた直後の `\x` も、同じ仕切りで「出す指令」を当てた後に判定される。続きの命令は判定しない（6.8）。

判定は `judge_visible` という純粋な関数に置き、時刻も引数で渡すので、テストは窓を作らずに全部の行を回せる。クリックと判定が同じフレームに重なっても、先に控えから取っ手を取り出した方だけが解く。

### 続きの命令

```mermaid
sequenceDiagram
    participant T as talk thread N
    participant S as PlayNextCueSink
    participant K as kanade
    participant H as SHIORI
    participant D as dispatcher
    Note over T: WaitForInput
    T->>T: click or timeout on tick
    T->>S: play next cue
    Note over T: WaitForRelease
    S->>K: PlayNext with release handle
    alt send
        K->>H: GET event
        alt script
            H-->>K: script
            K->>D: StartTalk N+1 with follows up
            D->>T: close N
        else no script
            H-->>K: 204 or empty 200
            K->>D: release N
            D->>T: end N as Ended
        end
    else refused
        K->>D: release N
        D->>T: end N as Ended
    end
```

- 返事待ちの間、トーク N は終わっていない。だから `talking`・字・時間切れ・待ちの列・再送しないこと（7.1、7.2、8.2、8.3）は、新しい状態を足さずに成り立つ。
- 送るのを断る条件は、`\![raise]` と同じ 3 つ（相と終了・切り替えの控え、今のトークの番号、名前と Reference の検査）に、「この N の中断を受け入れた後」「切れ目の見張りがまだ決まっていない」「交代モードの譲りが N を指している」を足した 6 つとする。見張りの条件は、N が印の台詞のときも効く。
- 往復の後、kanade の今のトークがまだ N なら取っ手で解く。N でなければ、続きが始まったか終了系列へ入ったので、取っ手を捨てる。SHIORI の呼び出しの失敗は、今の `\![raise]` と同じに終了系列へ進む（7.6）。
- 時間切れの時刻「区切りの発火時刻 ＋ ミリ秒」は、待っている主のトークの「次に進む時刻」になる。`Playback` は、それをパラレルの流れの合図と時刻の順に並べ、刻み（50 ミリ秒ごと）が届いたときに、その時刻で解く。先にクリックで解けていれば、待ちの番号が進んでいるので効かない（3.12、6.3）。

### 待ちの間の終了・切り替え

打ち切る理由は、kanade の中の 1 つの関数 `stop_reason` が次の順で答える。どれも相が `Steady` のときだけ見る。

| 理由の語 | 条件 | 当たる操作 |
|---|---|---|
| `close_pending` | `pending_close` が在る | 終了 |
| `change_pending` | `pending_change` が在る | 相手が起きていないゴーストの切り替え（交代モードでないとき） |
| `talk_gap` | 切れ目の見張り（`talk_gap`）が決まっておらず、印のイベントの応答待ちでない | シェルとバルーンの切り替え・読み直し・イベントつきのゴーストの呼び出し |
| `display_switch` | 交代モードの譲りの控えが、今のトークか、続きの 1 本の元のトークを指す | 交代モードでの切り替えと「呼ぶ」 |

出口の規則 `talk_wait::settle` は、毎 `step` の終わり（`talk_gap::observe` の後）に次の順で見る。

| 順 | 条件 | する事 |
|---|---|---|
| 1 | 帳簿のトークが今のトークでない、または利用者の中断を受け入れた後 | 帳簿を捨て、理由（`replaced`・`user_break`・`closing`・`ended`）を記録する |
| 2 | 帳簿が在り、`stop_reason` が答えた。ただし、理由が `talk_gap` で、このトークが印の台詞のときは除く | 帳簿を捨て、`Action::CancelChoice` を 1 つ返す |
| 3 | 今のトークが続きの 1 本（`follow.to`）で、まだ始まりの知らせ `FollowBegan` が無く、`stop_reason` が答えた | `follow` を「止めた」にし、`Action::CancelChoice` を 1 つ返す。`follow_up_stopped` を記録する |
| 4 | 箱のクリックの控えが在り、段の列が終わっている | 帳簿の待ちと番号が同じなら `Action::ResolveWait` を返す。控えは消す |

- 2 と 3 の後は、dispatcher が台本を閉じ、`TalkDone{Interrupted}` が届いて、今の「トークの終わりで控えを消化する」道へ進む。交代モードでは、dispatcher が門へトークの終わりを伝え、進行役が番を確定する。終了の予約（`\-`）は、利用者の中断のときだけ効くので、ここでは効かない。
- 控えが先で待ちが後のときは、待ちの知らせを受けた `step` の出口で 2 に当たる。
- 印のイベント（`OnShellChanging`）が 204 で返ったときは、その応答の `step` で見張りが「台詞なし」に進み、同じ出口で 2 に当たる。出口を `observe` の後に置くのはこのためである。

**返事待ちの間に始めた操作**（8.4・Q15）: kanade は往復が済むまで次の伝言を読まないので、返事待ちの間に選ばれた終了は、続きの 1 本を頼んだ後に読まれる。そのままでは続きを最後まで喋ってから終わる。そこで、続きの 1 本の頭の印を受けた `TalkWaitNoticeSink` が `FollowBegan` を kanade へ送る。印は続きの開始を頼んだ後に再生のスレッドから出るので、往復の間に受信箱へ入った操作は、必ず `FollowBegan` より先に読まれ、3 で続きを止める。`FollowBegan` の後に始めた操作は、もう始まった話の途中の操作なので、今の決まり（話の終わりか次の待ちで進む）に従う。合図の無い続きでは `FollowBegan` が来ないが、そのトークはすぐ終わる。

操作が続きの頼みより先に読まれたときは、頼みを断って区切りを解くので、N がそこで終わる。どちらの順でも、続きの台詞を喋らずに操作へ進む。

**交代モード**: 起きている相手への切り替えと「呼ぶ」は、`Board` に予約を置くだけで、kanade の控えも見張りも立てない。進行役 `advance` は、毎回の頭で `Board::yielding()`（交代モードが入で、起動の済んだ相手への予約が在り、表示中のゴーストが再生中なら、その鍵とトークの番号）を読む。前に送った値と違えば、その席の kanade へ `YieldWait { talk: Some(番号) }` を 1 回送る。予約が外れたときは、前に送った席へ `YieldWait { talk: None }` を送る。

- kanade は最後の値を `State` に控える。予約が先で待ちが後でも、待ちの知らせの `step` で 2 に当たる。
- 控えはトークの番号を持つので、終わったトークへの譲りが、次の台詞の待ちに効くことは無い。
- 予約の間に別の台本へ替わっても、その台本が待ちに入れば、印の合図が UI の刻みを起こす。進行役は新しい番号を見て送り直す。
- 相手が起動の途中の間は送らない。番が来ないのは起動のためで、待ちのためではない。起動が済むと予約の相手が「起動済み」に替わり、次の回で送る。
- 切れ目の見張り `AwaitTalkGap` は使わない。返信端は 1 つしか持てず（`actor.rs:447`）、進んでいるシェルの切り替えの返信を捨てることがある。

### 返事待ちの間の中断（7.7）

| 中断が kanade に読まれた時 | 結果 |
|---|---|
| 続きの頼みより前 | N を止める。頼みは「中断を受け入れた後」で断る |
| 続きの頼みの後（続きの N+1 が今のトーク） | 押されたバルーンの番号は N。控え `follow = {from: N, to: N+1}` により今のトークを指すとみなし、N+1 を止める |

UI は、中断を受けた時点でバルーンを隠し、出し直さない掛け金 `break_latch` を掛ける。続きの 1 本の始まりでは、この掛け金を外さない。kanade が必ず N+1 を止めるので、表示と運行は食い違わない。ただし、箱の字は N+1 の頭の `ClearAll` で隠す印が下りる。`\C` で始まる続きの字は、始まりの知らせより先に見えると、追記の判定（`balloon_visibility.rs` の `is_broken_append`）で掛け金を通り抜けうる。そこで、掛け金の掛かったまま N+1 が終わったら、普通のバルーンの窓と箱の両方をもう 1 度隠す。

中断でなく別の 1 本で替わったときは、続きの頼みは番号の違いで断られるか、始まっていた続きが今の置き換えの決まりで替わる。

### 空のバルーンを残す規則（2.7・7.3）

文字の層が `EmptyPages` に、次の事をスコープごとに覚える。

| 起きた事 | 覚えの変化 |
|---|---|
| `ClearPage`、または「続きの頭」の印の後の `ClearAll` | 普通のバルーンに字が在ったスコープを「残す」に入れる。「消した後の字」を偽にする |
| 印の無い `ClearAll`（ふつうの台詞の頭） | 「残す」を空にする |
| 字・選択肢・印の字・画像が足された | 足された普通のバルーンのスコープを外す。「消した後の字」を真にする（箱に足された字でも真） |
| 次の待ちに入った（印「入る」） | 「消した後の字」が真なら、「残す」を空にする。偽なら変えない |
| トークが終わった | 「返事待ちに入り、返事なしの印がまだ」なら「残す」を変えない（続きが来る）。それ以外は空にする。「続きの頭」の印の控えは、どちらでも消す |

可視性の判断は、字が 0 になった縁でも「残す」の間は隠さず、「残す」から外れて字が 0 のままなら、その時に `Clear` の契機で隠す。`\x` の後に字の出たバルーンを台本の `\c` が空にしたときは、「残す」に居ないので今までどおり隠れる。返事待ちのまま別の台詞に替わったときは、その頭の `ClearAll` で空になる。続きが来ずに残ったときは、バルーンの時間切れで閉じる。

## Requirements Traceability

テストの番号は「Testing Strategy」の表の行を指す。

| Requirement | Summary | Components | Interfaces | テスト |
|---|---|---|---|---|
| 1.1 | 着いたら止まる | WaitCompile・WaitDrive | 区切り `WaitForInput` | C1・V1 |
| 1.2 | 前の字と待ちを出し終えてから | WaitCompile | 区切りの時刻＝それまでの長さ | C1 |
| 1.3 | 見た目を変えない | WaitCompile | 「入る」の印は状態を変えない | X1 |
| 1.4 | 時間で解けない | WaitDrive | `WaitSpec::timeout` が `None` | V3 |
| 1.5 | 1 回で 1 つ | WaitDrive | `TalkWaitRef::ordinal` | V2 |
| 1.6 | 見える物が無ければ続ける | VisibleJudge・DisplayFence | `judge_visible`・`Fence` | J1〜J5 |
| 1.7 | 始まった演出を止めない | WaitCompile | 区切りは台本の時刻の表だけを止める | E1 |
| 1.8 | 読めない引数 | ClickWaitParse | `ClickWait{unreadable}` | P1・C5 |
| 1.9 | 無ければ待たない | WaitCompile | `waits` が空 | C6 |
| 2.1 | 全消去・`\0`・装飾を戻す | WaitCompile・PageClear | `ClearPage` | C1・X2・X6・E2 |
| 2.2 | `noclear` は何も変えない | WaitCompile | `ClearPage` を出さない | C2・E2 |
| 2.3 | `\e` までの指定と箱を保つ | PageClear | `reset_routes`・`reset_reveal` を呼ばない | X2・E3 |
| 2.4 | 消した選択肢を待ちから外す | PageClear | `CuePlayer::step` | D2 |
| 2.5 | 間隔を保つ | WaitDrive | `resolve_click(at)` | D1・V1 |
| 2.6 | 口の動き | WaitDrive・PageClear | `origin_set`・`chunk_reveal_offsets` | S1・E4 |
| 2.7 | 空のバルーンを残す・閉じる | EmptyPages・VisibilityHold | `keeps` | X3・B1・J1 |
| 2.8 | `\__w` の数え始め | 後に着地した側 | 「出る」の印の発火時刻 | 「ほかの spec との合わせ方」 |
| 3.1 | 離したら 1 回解く | BalloonRelease | `judge_balloon_release`・`hold::is_held` | I1・I2 |
| 3.2 | 引いたら解かない | BalloonRelease | `last_release_was_drag` | I1 |
| 3.3 | 選択肢・アンカーでは解かない | BalloonRelease | 押下の控えの `selected` | I1・I3 |
| 3.4 | 箱は今のまま送る | BoxClick | `TalkWaitMsg::BoxClick` | K6・I4 |
| 3.5 | 台本が無ければ解く | BoxClick・WaitLedger | `settle` の 4 | K6・K7 |
| 3.6 | 続き待ちは解かない | BoxClick | 種類を見て番号を添えない | I4・K6 |
| 3.7 | 絵のクリックでは解かない | BoxClick | 箱の外では番号を添えない | I4 |
| 3.8 | ダブルクリック | BalloonRelease | 控えの `consumed` | I1・I5 |
| 3.9 | `nouserbreakmode` でも解く | BalloonRelease | 中断の旗を見ない | I5 |
| 3.10 | 右・中では解かない | BalloonRelease | 左だけを見る | I1 |
| 3.11 | 矢印の上も同じ・ホイールは読み返し | BalloonRelease | 変更なし（`finished_talking`・`balloon_wheel.rs`） | I3 |
| 3.12 | 同時でも 1 回 | WaitDrive・TalkWaitDesk | 番号の照合・使い切りの取っ手 | V2・V4 |
| 4.1 | 鍵の読み | ClickWaitKeys | `read_click_wait_keys` | M1 |
| 4.2 | 足りない軸は `arrow1` | MarkPlacement | `ResolvedMarkerPlacement::resolve` | M2 |
| 4.3 | 絵の名前の順 | WaitImages | `select_wait_name` | M3 |
| 4.4 | 書いた名前が先頭 | WaitImages | `explicit_missing` | M3・M4 |
| 4.5 | 拡張子・フォルダ・1 枚目 | WaitImages | 矢印と同じ読み | M4 |
| 4.6 | 絵が無くても待つ | WaitImages | `None` と記録 | M4・G2 |
| 5.1 | その時のスコープに出す | WaitMarks・WaitMarkStage | `choose_place` | X4・G1 |
| 5.2 | 最後に字を出したスコープ | WaitMarks | 同上 | X4 |
| 5.3 | 終わったら消す | WaitMarks | 「出る」の印・トークの終わり | X5・G1 |
| 5.4 | 返事待ちでは出さない | WaitMarks | 「出る・続き」の印で消える | X5 |
| 5.5 | 位置・拡大率・手前 | WaitMarkStage | 印の面 | M2・G1 |
| 5.6 | 縦書きも左上が原点 | MarkPlacement | 書字方向を見ない | M2 |
| 5.7 | 面・拡大率が替わったら出し直す | WaitMarkStage | 毎フレームの比べ | G1 |
| 5.8 | 字に数えず、当たらない | WaitMarkStage | `PlacedMarker::kind` が `None` | X5・G1 |
| 5.9 | `dump_balloon` に写る | DumpWaitLayer | 層の列 | G3 |
| 6.1 | 続き待ちに入る | WaitCompile | 並びの表の 3 行目 | C3 |
| 6.2 | クリックで 1 回送る | PlayNextSink・PlayNextAsk | `KanadeMsg::PlayNext` | N1・K8・E5 |
| 6.3 | 時間で送る | WaitDrive | `WaitSpec::timeout` | V3・E5 |
| 6.4 | 0 以下・読めない値 | PlayNextRead | `read_play_next` | C4・C5 |
| 6.5 | `\![raise]` と同じ載せ方 | PlayNextSink・PlayNextAsk | `script_raise` の共有の関数 | N1・K8 |
| 6.6 | 選択肢の在る 1 本 | WaitCompile | `PlayNextWithChoice` | C4・C5 |
| 6.7 | 後ろを実行しない | WaitCompile | `PlayNextNotLast`・終わりの理由 | C3・C5 |
| 6.8 | 字が無くても待つ | VisibleJudge | 続きは判定しない | J1・E5 |
| 6.9 | 送れない名前 | PlayNextRead | `PlayNextBadEvent` | C4・C5 |
| 7.1 | 返事待ちは話している | PlayNextAsk | N が終わっていない | K8・E5 |
| 7.2 | 送り直さない | TalkWaitDesk | 控えが空 | V4・E5 |
| 7.3 | 続きを再生する | FollowUp・EmptyPages | `TalkMeta::follows_up` | K9・X3・B1・E5 |
| 7.4 | 返事が無ければ終わる | PlayNextAsk | `finish` の解き | K8・E5 |
| 7.5 | 時間切れは終わりから | WaitedTimeout | `talk_waited` | B2 |
| 7.6 | 断ったら終える | PlayNextAsk・PlayNextSink | 断りの 6 条件 | K8・N1 |
| 7.7 | 返事待ちの中断 | FollowUp・VisibilityHold | `State::follow` | K9・B3・E6 |
| 8.1 | `talking` を保つ | 変更なし（相から決まる） | `talk_active_of`・`status_query.rs:34` | K1 |
| 8.2 | 時間切れを数えない | 変更なし（終わりの知らせが来ない）・WaitedTimeout | — | B2・E1 |
| 8.3 | 次の台本を始めない | 変更なし（`post_settle.rs:64`） | — | K1 |
| 8.4 | 打ち切る | WaitLedger・FollowUp・DisplayYield | `stop_reason`・`settle` の 2・3 | K2・K3・K4・K10・Y1・Y2 |
| 8.5 | 遅らせない | WaitLedger・FollowUp・DisplayYield | 同上 | K2・K3・K10・Y2 |
| 8.6 | 置き換えと空の 200 | WaitLedger | `read_as_no_content` | K5・K7 |
| 8.7 | 中断 | WaitLedger | `settle` の 1 | K5・E6 |
| 9.1 | `\t` を続け、送らない | 後に着地した側 | 下の「合わせ方」 | 後に着地した側 |
| 9.2 | 続き待ち・返事待ちも続ける | 同上 | 同上 | 同上 |
| 9.3 | 解けても続ける | 同上 | 同上 | 同上 |
| 9.4 | 区間でも解ける | BalloonRelease・BoxClick | kanade を通らない・`settle` の 4 | K6・後に着地した側 |
| 9.5 | パラレルは読み捨て | 後に着地した側 | 同上 | 同上 |
| 9.6 | パラレルで解けない | 同上 | 同上 | 同上 |
| 10.1 | 知らないタグにしない | ClickWaitParse・LedgerRow | `(play, next)` の行 | T1 |
| 10.2 | 同じ所に診断 | WaitPoints | `click_wait` の判定を共有 | C5・T1 |
| 10.3 | 始まりと終わりの記録 | WaitDrive・WaitLedger | `talk_wait_began`・`talk_wait_ended` | V5・K2・K5 |
| 10.4 | 断りの記録 | 全部 | 「Monitoring」の表 | V4・I1・K8 |
| 10.5 | 既定のバルーンの絵 | DefaultBalloonMark | `clickwait.png` | A1 |
| 10.6 | 網羅台帳 | 「記録の更新」 | — | 文書の検査 |
| 10.7 | §8 の記録 | 「記録の更新」 | — | 文書の検査 |
| 11.1 | SSP で測る | 「測って決める値」 | 実装の 1 番目の作業 | 測りの記録 |
| 11.2 | 違えば諮る | 同上 | 同上 | 同上 |
| 11.3 | 模擬の時刻のテスト | 全部 | 時刻は引数で渡す | 表の C・D・V・N・K・E |
| 11.4 | 鍵・絵・印のテスト | ClickWaitKeys・WaitImages・WaitMarks | — | M1〜M4・X4・X5 |
| 11.5 | 正典の記述例 | WaitCompile・PageClear | — | E2 |
| 11.6 | 長く待った後 | WaitDrive・WaitedTimeout | — | S1・E4・B2 |
| 11.7 | 実機 | 「実機で確かめること」 | — | 実機の記録 |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ClickWaitParse | `decode.rs`・`model.rs` | `\x` を命令にする | 1.8, 10.1 | — | Service |
| PlayNextRead・WaitPoints | `click_wait.rs`・`strict.rs` | 続きの命令の読みと検出点 | 6.4, 6.9, 10.2 | — | Service |
| WaitCompile | `compile.rs`・`click_wait.rs` | 合図の並びを組む | 1.1〜1.3, 1.5, 1.7, 1.9, 2.1, 2.2, 6.1, 6.6, 6.7 | PlayNextRead (P0) | Service |
| PageClear | `dola` の `command.rs`・`runtime.rs`・`sink.rs`／emo-text の `state.rs`・`actor.rs`・`lookahead.rs`／seriko の `looper_trigger.rs`・`talk.rs` | 台詞の途中の全消去 | 2.1, 2.3, 2.4, 2.6 | — | Event |
| WaitDrive | `dola` の `runtime.rs`・`drive_wait.rs`・`drive.rs`・`playback.rs`・`contract.rs`・`dispatcher.rs` | 待ちを数え、1 回だけ解く | 1.1, 1.4, 1.5, 2.5, 3.12, 6.3, 10.3 | WaitTypes (P0) | State |
| WaitTypes | `areka-talk/src/wait.rs` | 待ちの番号と伝言 | 3.12 | — | State |
| WaitNotice | `talk_wait_sink.rs`・`runtime.rs` | kanade へ知らせる | 8.4 | WaitTypes (P0) | Event |
| WaitLedger | `schedule/talk_wait.rs`・`types.rs`・`mod.rs`・`actor.rs` | 帳簿・打ち切り・空の返事 | 3.5, 8.4〜8.7, 10.3 | WaitNotice (P0) | State |
| PlayNextSink | `play_next_sink.rs` | 続きのイベントを頼む | 6.2, 6.5, 7.6 | `ReleaseLine` (P0) | Event |
| PlayNextAsk | `schedule/play_next.rs`・`actor_play_next.rs`・`actor_replies.rs` | 送る判断と往復の後始末 | 6.2, 6.5, 7.1, 7.4, 7.6 | `script_raise` (P0) | Service |
| FollowUp | `schedule/play_next.rs`・`meta.rs`・`user_break.rs`・`drive.rs` | 続きの 1 本の印・中断・打ち切り | 7.3, 7.7, 8.4, 8.5 | PlayNextAsk (P0) | State |
| EmptyPages | `empty_page.rs` | 空のバルーンを残す規則 | 2.7, 7.3 | PageClear (P0) | State |
| VisibilityHold・WaitedTimeout | `balloon_visibility*.rs`・`talk_lifecycle.rs` | 隠さない・起点・中断の掛け金 | 2.7, 7.5, 7.7 | EmptyPages (P0) | State |
| TalkWaitDesk・VisibleJudge | `areka-runtime/src/talk_wait.rs`・`frame.rs`・`runtime_boot.rs`・`scope_cue.rs` | UI の控えと見える物の判定 | 1.6, 3.12, 6.8, 7.2 | WaitTypes (P0) | State |
| DisplayFence | `areka-seriko/src/{actor.rs, output.rs}`・`adapter.rs`・`areka-emo-present` の `command.rs`・`presenter/hub.rs` | 印より前の表示の指令を当て終えたことを知らせる | 1.6 | WaitCompile (P0) | Event |
| DisplayYield | `areka-interface/src/swap_board/board.rs`・`areka-session/src/ghost_swap/director.rs`・`schedule/talk_wait.rs` | 交代モードの予約で待ちを譲らせる | 8.4, 8.5 | WaitLedger (P0) | Event |
| BalloonRelease | `balloon_released.rs`・`balloon_pressed.rs`・`user_break.rs`・`balloon.rs`・`seat_route.rs` | 普通のバルーンのクリック | 3.1〜3.3, 3.8〜3.11 | TalkWaitDesk (P0) | Service |
| BoxClick | `click.rs`・`lib.rs`（areka-input） | 箱のクリック | 3.4〜3.7 | TalkWaitDesk・WaitLedger (P0) | Service |
| ClickWaitKeys | `balloon/marker.rs`・`model.rs`・`parse.rs` | 鍵の読み | 4.1 | — | Service |
| WaitImages | `balloon_marker_wait.rs`・`balloon_marker.rs`・`balloon_definitions.rs`・`shell_box_assets.rs`・`frame/{balloon_face,scope_add}.rs` | 絵の選びと受け渡し | 4.3〜4.6 | ClickWaitKeys (P0) | Service |
| MarkPlacement | `scroll_marker.rs` | 置き場 | 4.2, 5.6 | ClickWaitKeys (P0) | Service |
| WaitMarks | `wait_mark.rs`・`actor_held.rs` | 印の状態と場所の選び | 5.1〜5.4 | — | State |
| WaitMarkStage | `actor_wait_mark.rs`・`actor_marker.rs`・`marker_surface.rs`・`actor_box.rs`・`actor_scroll.rs`・`frame/scale_text.rs` | 印を描く | 5.1, 5.5, 5.7, 5.8 | WaitMarks・MarkPlacement (P0) | Service |
| DumpWaitLayer | `dump_balloon.rs` | 印を写す | 5.9 | WaitMarkStage (P0) | Service |
| LedgerRow | `consumer_ledger.rs` | `(play, next)` の担当 | 10.1 | — | State |
| DefaultBalloonMark | `gen_default_balloon/`・`areka-balloon.nar` | 既定の絵 | 10.5 | — | — |

### 受け渡しの型（`areka-talk`）

#### WaitTypes

```rust
/// トークの中の待ち 1 つ。`ordinal` は台本に書かれた順（0 から）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TalkWaitRef { pub talk_id: TalkId, pub ordinal: u32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkWaitKind { /** `\x` */ Page, /** `\x[noclear]` */ Keep, /** 続きの命令 */ Next }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitCause { Click, BoxClick, NoBalloon, Timeout }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitResolve { pub wait: TalkWaitRef, pub at: TimePoint, pub cause: WaitCause }

/// 解く伝言を dispatcher の受け箱へ直に入れる送り口（形は `ReleaseLine` と同じ）。
#[derive(Clone)]
pub struct WaitLine(/* Arc<dyn Fn(WaitResolve) -> bool + Send + Sync> */);

/// 待ち 1 つを解く使い切りの取っ手。
pub struct WaitHandle { /* wait, line */ }
impl WaitHandle {
    pub fn wait(&self) -> TalkWaitRef;
    pub fn resolve(self, at: TimePoint, cause: WaitCause) -> Result<(), SendError<()>>;
}

pub enum TalkCommand { /* 既存の 3 つ */ ResolveWait(WaitResolve) }

pub struct TalkMeta { /* 既存の欄 */
    /// 続きの命令の返事で始まった 1 本か。
    pub follows_up: bool,
}
```

### 台本の読みと組み立て

#### ClickWaitParse

```rust
Instruction::ClickWait { noclear: bool }
ReadNote::ClickWaitArgument   // `noclear` でない引数
```

- 裸の `\x` と `\x[]` は `noclear: false`、`\x[noclear]` は `true`。ほかの引数は `false` にして印を付ける。照らし方は前後の空白を落とした完全一致（大小を区別する）とする。
- 2 つ目以降の引数は読まない。網羅の台帳が求める根拠の注釈 `// ukadoc: …#_5cx:1`・`…#_5cx_5bnoclear_5d:1` を腕に付ける。

#### PlayNextRead・WaitPoints（`click_wait.rs`）

```rust
pub const WAIT_MARK_CARRIER: &str = "\\x";

/// 待ちの印の合図の中身。作りと読みはここだけに置く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitMark {
    Enter { ordinal: u32, kind: TalkWaitKind, scope: u32 },
    Leave { ordinal: u32, kind: TalkWaitKind },
    /// 続きの返事が無かった。
    Unanswered { ordinal: u32 },
    /// 続きの 1 本の頭。
    FollowUp,
}
impl WaitMark {
    pub fn to_command(self) -> CueCommand;
    pub fn read(command: &CueCommand) -> Option<WaitMark>;
}

/// 待ち 1 つの決まり（`CompiledTalk::waits` の要素・添字が `ordinal`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitSpec { pub kind: TalkWaitKind, pub scope: u32, pub timeout: Option<TimeSpan> }

/// `play` の引数が続きの命令ならその読み（記録は出さない）。
pub fn read_play_next(name: &str, raw_args: &[String]) -> Option<PlayNext<'_>>;
pub struct PlayNext<'a> {
    pub timeout: Option<TimeSpan>,
    pub timeout_unreadable: bool,
    /// 送れない名前（省略・空白だけ・CR／LF／NUL を含む）なら `None`。
    pub event: Option<&'a str>,
}

/// 台本の全体から、続きの命令 1 つをどう扱うかを決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayNextVerdict { Stop { trailing: Option<usize> }, IgnoreForChoice, EndTalk }
pub fn judge_play_next<'a>(
    index: usize,
    next: &PlayNext<'_>,
    instructions: impl Iterator<Item = &'a Instruction> + Clone,
    choice_alive: bool,
) -> PlayNextVerdict;
```

- ミリ秒は前後の空白を落として `i64` で読む。正ならその長さ、0 以下と省略は `None`、整数でなければ `None` と印。桁あふれは `choicetimeout` と同じく上限へ張り付ける。
- 扱いは、選択肢の在る 1 本 → 送れない名前 → 止まる、の順に決める。
- **選択肢の在る 1 本**（6.6）は、「この位置で残っている選択肢が在る（`choice_alive`）か、後ろの `\e`・`\-` より前に選択肢が書いてある」とする。`\c` はそのスコープの、`\x` は全部の選択肢を数えから外す。引き継いだ選択肢は、`\x` を通るまで在るとみなす。消えた選択肢を数えると、待つ物が無いのに続きへも進めない 1 本ができる。
- **後ろに書かれた物**（6.7）は、続きの命令の次の命令が `\e` か末尾でなければ在るとし、最初の 1 つの位置に診断を 1 件だけ付ける。`\-` も後ろの物に数える。
- 検出点は次の 5 つ。`compile`（strict の控え）と `check_script` は、上の同じ関数の答えから点を作る。

| 点 | 種類 | 文面 | 出る条件 | 要件 |
|---|---|---|---|---|
| `ClickWaitArgument` | `unreadable_argument` | 今の `MSG_DEFAULTED` | `\x[…]` の引数が `noclear` でない | 1.8 |
| `PlayNextTimeUnreadable` | `unreadable_argument` | 同上 | ミリ秒が整数でない | 6.4 |
| `PlayNextWithChoice` | `ignored` | `the script has a choice; playback ignores this command` | 選択肢の在る 1 本 | 6.6 |
| `PlayNextNotLast` | `ignored` | `this comes after a command that ends the script; playback drops it and everything after it` | 後ろに字かタグが在る | 6.7 |
| `PlayNextBadEvent` | `unreadable_argument` | `the event name is missing or cannot be sent; playback ends the script here` | イベント名が無いか送れない | 6.9 |

文面の決まりは今と同じ（英文 1 文・`:` を含まない）。今の `MSG_IGNORED` は「まだ対応していない」の意味なので使わない。`PlayNextNotLast` は後ろの最初の 1 つに付くので、文面の `this` はその物を指す。

`check_script` は引き継いだ選択肢を知らないので、引き継ぎだけが理由の `PlayNextWithChoice` は出ない。`doc/ssp-mcp/areka-tools.md` の「診ない物」に書く。

#### WaitCompile

- `scan` に `waits: Vec<WaitSpec>` と、残っている選択肢の数え（スコープの集まりと引き継ぎの印）を足す。`has_choice`（末尾の区切りを置くか）の決め方は変えない。残っていない選択肢の区切りは、dola が止まらずに通す（`runtime.rs:255`）。
- 印と区切りは同じ時刻に続けて置き、どれも長さ 0 にする。`barriers` を 1 つずつ数え、strict の位置の数えを今の決まりのまま保つ。
- `Stop` なら、組み立ての並びを置いて走査を終え、終わりの理由を `Ended` に決め直す。`EndTalk` も走査を終えて `Ended` にする。`IgnoreForChoice` は合図を作らずに次へ進む。前もって求めた理由（`compile.rs:250`）は、この 2 つのときだけ上書きする。
- `surface_follows` は、`ClickWait` と `Stop` になる続きの命令を「時間を使う命令」として `false` を返す。
- 警告は `click_wait_argument`・`play_next_time_unreadable`・`play_next_with_choice`・`play_next_not_last`・`play_next_bad_event` の名前で `warn!` に残す。

### 再生の側

#### PageClear

`CueCommand::ClearPage` は「台詞の途中の全スコープの内容の消去。スコープごとの字の装飾も既定に戻す」とする。`ClearAll` と同じくスコープ 0 で作る。今のスコープで作ると、上限を越えるスコープでは `ScopeGate` が落とし、字が消えない。受け手ごとの動きは次のとおり。

| 受け手 | `ClearAll` と同じ | `ClearAll` と違う |
|---|---|---|
| dola `step` | 選択肢を全部外す | — |
| 文字の状態 `state.rs` | 全部の場所の内容を消し、消去の回数を進める | `reset_look` だけを呼ぶ（警告の控えを残す）。`reset_routes`・`reset_reveal` を呼ばない |
| 文字の実行 `actor.rs` | 描画の消去・ホバー・当たり行・手動の送りを捨てる | 箱を隠す印と追記の控えを変えない。`EmptyPages::page_cleared` を呼ぶ |
| 先読み `lookahead.rs` | 区間の番号を全部進める | — |
| seriko | まだ現れていない字を全部の場所で捨てる（`cut_unrevealed`） | 行き先を戻さない |

足し忘れをコンパイルが止めるのは、`dola/src/cue/command.rs`（`kind`）・`dola/src/cue/sink.rs`・emo-text の `state.rs` と `actor.rs` の最初の `match` の 4 か所だけである。次の所は `_` の腕か `matches!` なので、黙って通る。タスクではこの一覧を 1 つずつ直し、右のテストで守る。

| 黙って通る所 | 守るテスト |
|---|---|
| `dola/src/cue/runtime.rs:241-249`（`step` の選択肢の外し） | D2 |
| `areka-emo-text/src/lookahead.rs:83-89`（区間の番号）・`:208`（前の区間を捨てる）・`:303-307`（空回しの控え） | X6 |
| `areka-emo-text/src/actor.rs:555`（面を持たない場所の片付け） | X2 |
| `areka-seriko/src/looper_trigger.rs:313-318` | S1 |

`lookahead.rs` の「先渡しの列の次の合図と同じか」は、発火時刻を除いて（台本の時刻・スコープ・命令・長さで）比べる形に直す。起点が動くと発火時刻が変わり、今の比べでは、待った後の拡大率の変化で空回しをやり直せない。

#### WaitDrive

```rust
// dola
impl CuePlayer {
    /// 入力待ちの区切りを時刻 `at` に解く。`at` が区切りより後なら起点を置き直し、知らせを返す。
    pub fn resolve_click(&mut self, at: TimePoint) -> Option<OriginNotice>;
    /// 今止まっている区切りの発火時刻（待っていなければ `None`）。
    pub fn barrier_time(&self) -> Option<TimePoint>;
}

// drive_wait.rs
pub(crate) struct WaitTracker { /* waits・次の番号・始まりを記録したか */ }
impl WaitTracker {
    /// 待っている続きの命令の時間切れの時刻（`TalkDriver::next_due` が答えに使う）。
    pub fn due(&self, player: &CuePlayer) -> Option<TimePoint>;
    /// 区切りに着いた後始末（`TalkDriver::settle`）で呼ぶ。待ちに入っていれば始まりを 1 回記録する。
    pub fn note_barrier(&mut self, talk: TalkId, player: &CuePlayer);
    /// `TalkDriver::step` の頭で呼ぶ。時間切れの時刻が `now` 以前なら、その時刻で解く。解いたら真。
    pub fn expire(&mut self, talk: TalkId, player: &mut CuePlayer, now: TimePoint) -> bool;
    /// 伝言の番号が今の待ちと同じなら解く。違えば `debug!` を残して偽。
    pub fn resolve(&mut self, talk: TalkId, player: &mut CuePlayer, ask: WaitResolve) -> bool;
}

// playback.rs（形は `release` と同じ）
impl<D> Playback<D> {
    /// 主のトークの待ちを、番号が合えば解き、続きを配る。主のトークが無ければ記録して捨てる。
    pub fn resolve_wait(&mut self, ask: WaitResolve);
}
```

- 待ちの状態は dola の `WaitingForInput` だけを見る。番号は、解くたびに 1 つ進む。
- 伝言で解いたら、最後の刻みの時刻を `max(最後の刻み, at)` に進めてから `advance` を呼ぶ。次の刻みを待たずに、主のトークと流れの合図を時刻の順に配る。
- 時間切れで解けたら、`step` は「区切りを越えた」（`StepOutcome::Passed`）を返す。同じ `advance` の中で、後ろの合図が続けて配られる。
- 主のトークが待つ間も、`pick` は流れだけを選んで進める。流れの始まりと終わりは待ちの番号に触れない（9.6）。
- `Close` を受けたときの動きは変えない。待っている間も、受け口は落ちてトークの終わりを知らせる。
- dispatcher は `ResolveWait` を、今のトークと番号が同じときだけ中継する。違えば `resolve_wait_stale` を `debug!` に残す。`WaitLine` は `bind_release_line` と同じ所で受け口へ配る。`ScopeGate` に足すのは、その口を内側へ渡す腕だけで、合図を通す決まりは変えない。
- 続きの 1 本（`meta.follows_up`）では、組み立ての後に `WaitMark::FollowUp` を先頭（追記の台本では 2 番目）へ差し込み、strict の位置の控えと、中断位置の控え（`ReachMark::items` と項目の総数）も 1 つずらす。空の台本には差し込まない。

### 運行の側

#### WaitNotice・WaitLedger

```rust
// msg.rs
pub enum TalkWaitMsg {
    Entered { wait: TalkWaitRef, kind: TalkWaitKind, scope: u32 },
    Left { wait: TalkWaitRef },
    /// 続きの 1 本の再生が始まった（頭の印を受けた）。
    FollowBegan { talk_id: TalkId },
    /// 待ちの間に箱の上で離した左クリック（ふつうの解放の知らせ＋待ちの番号）。
    BoxClick { input: MouseInput, wait: TalkWaitRef },
}

/// 交代モードの予約が、表示中のゴーストのこのトークの終わりを待っている（`None` は予約が外れた）。
KanadeMsg::YieldWait { talk: Option<TalkId> }

// schedule/talk_wait.rs
pub(crate) struct WaitLedger { wait: TalkWaitRef, kind: TalkWaitKind, scope: u32 }
/// 今のトークの待ちの間の、値が空の台本の応答を 204 に読み替える（`step` の入口）。
pub(super) fn read_as_no_content(state: &State, input: Input) -> Input;
/// 待ちの知らせ・箱のクリック（後者は控えを置いてから `steady::on_mouse` と同じ道へ流す）。
pub(super) fn on_talk_wait(state: State, msg: TalkWaitMsg, …) -> (State, Vec<Action>);
/// 待ちと続きを止める操作が在れば、その理由の語（「待ちの間の終了・切り替え」の 1 つ目の表）。
pub(super) fn stop_reason(state: &State) -> Option<&'static str>;
/// 出口の規則（同じ節の 2 つ目の表）。
pub(super) fn settle(state: &mut State, actions: &mut Vec<Action>);
```

- `State` に足す欄は `talk_wait: Option<WaitLedger>`・`wait_click: Option<TalkWaitRef>`・`follow: Option<Follow>`・`yield_to: Option<TalkId>`・続きの応答を待つ印 `next_asked`。どれもゴーストごとに新品である。
- `Entered` は、今のトークと番号が違えば `debug!`（`talk_wait_stale`）で捨てる。相は問わない。`Left` は番号が同じときだけ帳簿を消す。
- `TalkWaitNoticeSink` を受け口の列の先頭に置くので、`Entered` は UI の `BoxClick` より必ず先に届く。
- `Action::ResolveWait(TalkWaitRef)` の時刻は、殻が送る時の `dola::now()` とする。SHIORI の往復にかかった時間を待ちに含め、後ろの字がまとめて出ないようにするためである。先例は `actor_move_complete.rs:43`。
- 段の列の終わりは `State::mouse_click` が空になることで分かる。段の途中（`OnMouseUp` の後）では空にならず、`\t` の区間などで 1 段目を送らなければ、初めから空のままである。段の途中に台本が返ると今のトークが替わり、`settle` の 1 が帳簿を捨てる。
- MCP の `wait_user_response` の記録は、箱のクリックでも今と同じ関数を通して残す。

#### PlayNextSink・PlayNextAsk・FollowUp

```rust
// msg.rs
pub struct PlayNextAsk {
    pub id: String, pub references: Vec<String>, pub level: SecurityLevel,
    pub talk_id: TalkId, pub release: ReleaseHandle,
}
// schedule/play_next.rs
pub(crate) struct Follow { from: TalkId, to: TalkId, stage: FollowStage }
pub(crate) enum FollowStage { Asked, Began, Stopped }
pub(super) fn on_play_next(state: State, ask: PlayNextInput) -> (State, Vec<Action>);
/// 続きのイベントの応答が始めたトークに `follows_up` を立て、`follow` を置く（翻訳へ預ける前）。
pub(super) fn stamp(state: &mut State, input_was_reply: bool, actions: &mut [Action]);
/// 往復の後も、このトークが今のトークか（真なら区切りを解く）。
pub(crate) fn still_waiting(state: &State, talk: TalkId) -> bool;
```

- `PlayNextCueSink` は `play` の運搬の第 1 引数が `next` の物だけを拾う。イベント名は 3 つ目、Reference0 は 4 つ目からで、空の引数も潰さない。送る前の検査は `ScriptRaiseCueSink` と同じ `validate_notify` を通す。検査に落ちた・番号が無い・kanade が止まっているときは、記録して、その場で取っ手を使って解く。
- kanade へ送る要求は `EventId::ScriptRaise` で組む。応答の出どころの名札も今の `SCRIPT_RAISE_ORIGIN` を使うので、置き換えの決まり・空の返事・`SenderType`・`SecurityLevel` が `\![raise]` と同じになる。
- 送った時に「続きの応答を待つ」印を `State` に置き、次の応答の `step` で必ず取り出す。応答が台本なら、始まるトークに `follows_up` を立てる。翻訳へ預ける前の一括に印を付けるので、翻訳を挟んでも残る。
- `user_break.rs` の `names_current` は、「押された番号が `follow.from` で、今のトークが `follow.to`」も今のトークとみなす。`follow` は、今のトークが `to` でなくなったら消す。
- `Follow` は `Asked` で置く。`FollowBegan` の番号が `to` と同じなら `Began` にする。`settle` の 3 は `Asked` のときだけ働き、`Stopped` にするので 2 度は止めない。中断の読み替え（`names_current`）は、どの段でも効く。
- 断ったときの記録は `play_next_refused`（`reason` = `not_steady`・`close_pending`・`change_pending`・`talk_gap`・`display_switch`・`replaced`・`user_break`・`invalid`）。

### 文字の層と可視性

#### EmptyPages・VisibilityHold・WaitedTimeout

```rust
// empty_page.rs（純粋）
#[derive(Debug, Default)]
pub struct EmptyPages { /* kept: BTreeSet<ActorKey>, text_since, following, asking */ }
impl EmptyPages {
    pub fn page_cleared(&mut self, had_text: impl Iterator<Item = ActorKey>);
    pub fn head_cleared(&mut self, had_text: impl Iterator<Item = ActorKey>);
    pub fn text_added(&mut self, place: &PlaceKey);
    pub fn note_mark(&mut self, mark: WaitMark);
    pub fn talk_ended(&mut self);
    pub fn keeps(&self, actor: &ActorKey) -> bool;
}
```

- 持ち主は `TextLayerRuntime` にする。`TextLayerState` に入れると、先読みの空回しがまだ来ていない消去を数える。
- 字が足された印は、今の `note_added_glyphs`（`actor_append.rs`）と同じ所で受ける。後の spec が足す画像も、同じ所を通れば数に入る。
- `ScopeObservation` に `keep_empty: bool`、`ScopeVisibility` に `kept: bool` を足す。`decide_content` は「字が 0 に下りた、かつ残さない」か「前は残し、今は残さず、字が 0」のときに隠す。見えていないバルーンは、どちらでも変わらない。
- `TalkLifecycleSignal::WaitEntered { at }` を足す。寿命の受け口が印「入る」を見て送り、判断の側は `talk_waited` を立てる。`effective_display_end` は、選択肢つきか待ったトークなら、止まった時刻を起点にする。
- `TalkLifecycleSignal::FollowsUp { at }` を、続きの 1 本の最初の合図で `TalkStarted`・`TalkAppended` の**前**に送る。判断の側は、次の始まりで掛け金 `break_latch` と `break_covers_boxes` を外さないかの決めにだけ使う。掛け金の掛かったまま続きが終わったら、普通のバルーンの窓と箱を隠す発行をもう 1 度出す。

#### WaitMarks・WaitMarkStage・MarkPlacement

```rust
// wait_mark.rs（純粋）
#[derive(Debug, Clone, PartialEq)]
pub struct ShownWait { pub ordinal: u32, pub at: TimePoint, pub kind: TalkWaitKind, pub scope: ActorKey }
#[derive(Debug, Default)]
pub struct WaitMarks { /* waiting: Option<ShownWait>, last_text: Option<ActorKey> */ }
impl WaitMarks {
    pub fn note_cue(&mut self, cue: &TalkCue);
    pub fn talk_ended(&mut self);
    pub fn waiting(&self) -> Option<&ShownWait>;
    /// 印を出す場所。`shown` はスコープの、今見えている場所（箱か普通のバルーン）。
    pub fn choose_place(&self, shown: impl Fn(&ActorKey) -> Option<PlaceKey>) -> Option<PlaceKey>;
}

// actor_wait_mark.rs
pub fn present_wait_mark(runtime: &mut TextLayerRuntime, world: &mut World) -> Result<(), TextLayerError>;
impl TextLayerRuntime {
    pub fn waiting_mark(&self) -> Option<&ShownWait>;
    /// 待ちの間、点（シェルの窓の物理 px）が、出ている箱の四角に入るか（字が空の箱も含む）。
    pub fn wait_box_at(&self, actor: &ActorKey, client_px: (f32, f32)) -> bool;
    /// 登録が在り、隠す印の無い箱の数（字の消えた後に登録を保っている箱も数える）。
    pub fn shown_box_count(&self) -> usize;
    pub fn wait_mark_surface(&self, actor: &ActorKey) -> Option<&MarkerSurface>;
}

// scroll_marker.rs
impl ResolvedMarkerPlacement {   // 欄 `wait: (i64, i64)` を足す
    pub fn resolve(arrows: &ArrowKeys, wait: &MarkerPoint, extent: (u32, u32)) -> Self;
}
```

- **場所の選び**: 待ちに入った時のスコープ、無ければ最後に字を出したスコープ（追記の前の台詞も含む）の順に見る。スコープの中では、今の行き先が箱で、その箱が出ていれば箱、そうでなければ見えている普通のバルーンにする。どちらも無ければ `None` で、`debug!` を 1 回残す。`balloon-markers` の「箱との出し分け」（同 spec の決定 9）と同じ規則である。
- **見えている**: 普通のバルーンは差し込み口の `Visual::is_visible` が真で、文字の面が在ること。箱は登録が在ること。`\b[0]` で開いただけで字を 1 度も出していないバルーンは文字の面が無いので、印の場所に選ばれない。待ちは働く。
- **空の箱**: 待ちに入った箱の字が消えた後（`…\x\x`）も、`sync_box_bindings` が登録を外さないようにする。外さない条件は「字が在る、または `ClearPage` の後でまだ字の足されていない箱」とし、次の待ちの後か台詞の終わりで外す。今の `shown_boxes` は字の見えている箱だけを持つ（`actor_box.rs:295-337`）ので、見える物の数え（`shown_box_count`）には使わない。箱での `…\x\x` は、2 つ目の `\x` でも箱を「見える物」と数えて待つ。
- **置き場**: 書かれた軸はその値、無い軸は `arrow1` を実際に置く位置の同じ軸の値。`arrow1` が片方の軸しか書かれていないときは、両方の軸とも既定の置き場の値になる。書字方向は見ない。
- **描く**: `PlacedMarker::kind` を `Option<MarkerKind>` にし、待ちの印は `None` とする。`MarkerSurface::draw` は `Some` が 1 つも無ければ当たりを `HitTest::none()` にし、`hit` は `None` を飛ばす。面の寸・位置・上限・装置の失敗の扱いは、矢印と同じ関数を通す。
- **並び**: 窓の子は手前から 矢印・待ちの印・文字とする。矢印の面は待ちの印が在ればその手前へ挿す。`box_child_index` は待ちの印の面も数える。
- **段**: `run_text_phase` が `present_frame` の直後に呼ぶ。出す物・置き場・拡大率・絵が前と同じなら何もしない。面・拡大率・バルーンが替わると、絵と置き場か文字の面が替わるので、同じ段が出し直す。

### 絵と鍵

#### ClickWaitKeys・WaitImages

```rust
// areka-parsers
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClickWaitKeys { pub point: MarkerPoint, pub filename: Option<String>, pub issues: Vec<KeyIssue> }
impl BalloonModel { pub fn click_wait_keys(&self) -> &ClickWaitKeys; }

// areka-emo-present
/// 名前ごとに「番号なし → `0` 番」を見て、最初に在った実ファイル名を返す（純粋）。
pub(crate) fn select_wait_name<S: AsRef<str>>(names: &[S], chain: &MarkerChain) -> Option<MarkerName>;
pub fn resolve_wait_image(/* resolve_marker_pair と同じ引数（族は CLICKWAIT_FAMILY に固定） */)
    -> Option<Arc<MarkerImage>>;
pub struct FaceDefinition { /* 既存 */ pub click_wait: Option<Arc<MarkerImage>> }
/// 箱 1 つの印の絵。
pub struct BoxMarkerImages { pub arrows: MarkerPair, pub click_wait: Option<Arc<MarkerImage>> }
```

- 名前の連鎖は今の `marker_chain(&CLICKWAIT_FAMILY, …)` が作る。その並びが要件 4.3 の順と一致することを M3 で固定する。
- フォルダの順は、先頭のフォルダで連鎖を全部辿ってから次へ進む（矢印と同じ）。箱の絵が無ければ、スコープの普通のバルーンの絵を使う（矢印と同じ）。
- 記録は読み込みの時に、スコープ（箱は箱の名前）につき 1 回だけ出す。1 枚も無いは `info!`（`click_wait_image_missing`）、書いた名前の絵が無い・読めないは `warn!`、座標が読めないは今の `issues` の道の `warn!`。

### UI の側

#### TalkWaitDesk・VisibleJudge

```rust
pub enum TalkWaitSignal { Entered(ActiveWait), Left(TalkWaitRef), TalkEnded(TalkId) }
pub struct ActiveWait { pub handle: WaitHandle, pub kind: TalkWaitKind, pub at: TimePoint }

/// 仕切り 1 つの札（待ちの通し番号と、印の発火時刻の刻みの数）。
// areka-seriko: DisplayCommand::Fence { ordinal: u32, at: TimePoint }
// areka-emo-present: PresentCommand::Fence { key: FenceKey }
pub struct FenceKey(pub u32, pub i64);
impl EmoPresenter { pub fn last_fence(&self) -> Option<FenceKey>; }

/// 席ごとの待ちの控え（`RuntimeWiring` の欄）。
pub struct TalkWaitDesk { /* rx・current: Option<ActiveWait>・judged: bool */ }
impl TalkWaitDesk {
    pub fn drain(&mut self);
    pub fn current(&self) -> Option<(TalkWaitRef, TalkWaitKind)>;
    /// 番号が同じなら取っ手を取り出す（控えは空になる）。
    pub fn take(&mut self, wait: TalkWaitRef) -> Option<WaitHandle>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibleVerdict { Keep, Postpone, Skip }
/// 見える物が無いまま準備を待つ長さの上限。
pub const READY_LIMIT: TimeSpan = TimeSpan::from_millis(1_000);
pub struct VisibleFacts {
    /// 文字の層がこの待ちの印を当て、表示の層がこの待ちの仕切りを当てた。
    pub ready: bool,
    /// 見えている普通のバルーンと箱の数。
    pub shown: usize,
    pub window_pending: bool,
    /// 区切りの発火時刻からの経過（フレームの時刻）。
    pub waited: TimeSpan,
}
pub fn judge_visible(kind: TalkWaitKind, facts: VisibleFacts) -> VisibleVerdict;
```

- `TalkWaitCueSink` は、`begin_talk` で番号を、`bind_wait_line` で送り口を受け、印「入る」で取っ手つきの知らせを送る。送った後に `TickWaker` を起こす。複製は番号を引き継がない。
- seriko は、印「入る」の合図を受けたら `send_talk` で `Fence` を 1 件出す。合図は受信箱の順に捌き、指令はその場で列へ入れるので、仕切りは印より前の `\b`・`\s` の指令の必ず後ろに並ぶ。`PresentBridge` は宛先を付けずに写す。表示の層は `apply` で最後の札を覚えるだけにし、絵も可視性も触らない。
- 作成待ちのスコープ宛ての指令は `scope_add` が預かるので、仕切りの方が先に当たることがある。その窓は作成中なので、判定の 4 が延ばす。
- 取り出し（`drain`）は、入力の段と判定の相の頭で呼ぶ。クリックが受け付けられるのは、UI が待ちを知った後に押したときだけになる。

#### BalloonRelease・BoxClick

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaitPress { pub wait: TalkWaitRef, pub consumed: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReleaseReject { MenuHeld, NotLeft, NoPress, Consumed, Drag, Outside, WaitChanged }
pub(crate) fn judge_balloon_release(
    held: bool, press: Option<WaitPress>, left: LeftDrag, inside: bool, current: Option<TalkWaitRef>,
) -> Result<TalkWaitRef, ReleaseReject>;
```

- 控えは左押下の終わりに書く。`consumed` は、その押下を選択肢・アンカーの確定か、中断の規則が使ったかである。中断の規則の答え `PressVerdict` のうち、`Break` と `ConsumedBySelection` を「使った」、`NotDoubleClick`・`Disabled`・`BalloonHidden` を「使っていない」とする。`user_break.rs` に答えを返す `pub(crate)` の関数を出し、公開の `on_left_press`（受理したかの真偽）はそれを包む形で残す。待ちの無い時と、メニューの門が閉じている時の押下では、控えを消す。
- 離した時の判定は、上の列挙の順に見る。解くと決めたら `TalkWaitDesk::take` で取っ手を取り、`WaitCause::Click` で解く。席に 1 つの控えなので、どのスコープのバルーンでも同じになる。
- 受け手は `Bubble` だけを見て、常に `false` を返す（伝播と窓の移動を妨げない）。選択肢とアンカーの行の上では、行の外で離しても解かない（押した時に決まる）。
- キャラクターの窓では、`PressNote` に待ちの番号を足す。左の解放が `Click` と決まり、2 打目でなく、離した点が `wait_box_at` に当たり、待ちが `Page` か `Keep` で、押した時と同じ番号のときだけ、`TalkWaitMsg::BoxClick` で送る。それ以外は今の `KanadeMsg::Mouse` のまま送る。

#### DisplayYield

```rust
// board.rs（純粋）
impl Board {
    /// 予約の相手へ替えるために、終わりを待っている再生中のトーク。
    pub fn yielding(&self) -> Option<(GateKey, TalkId)>;
}
```

- 交代モードが入・予約の相手が起動済み・表示中の鍵が再生中・止まりかけでない、の全部が真のときだけ答える。待ち行列の台本だけのときは答えない（設計の決定 20）。
- 進行役は、前に送った「席と番号」を系の `Local` に持つ。値が替わった回だけ送る。送れなければ `warn!`（`yield_wait_undelivered`）を残し、次に替わるまで送り直さない（kanade が止まっているので、席は降りる途中である）。
- メニューやドラッグで番が塞がれている間も送る。待ちを打ち切った後、塞がりが解けた時に表示が替わる。

#### DumpWaitLayer・LedgerRow・DefaultBalloonMark

- `dump_balloon` は、文字・待ちの印・矢印の順に重ねる。節の無い面は今の矢印と同じく飛ばす。
- 担当の表に `CommandConsumer::PlayNext` と行 `("play", Some("next"), PlayNext)` を足す。`play` のほかの第 1 引数は、担当なしのまま残す。
- 既定のバルーンには、12×10 px の下向きの三角の `clickwait.png` 1 枚を足す。descript.txt に `clickwaitmarker.x,285`・`clickwaitmarker.y,-16`、相方側の面の設定に `clickwaitmarker.y,-13` を書く。字の範囲の下端は本体側が下から 20 px、相方側が 14 px なので、印はその下の帯に入る。矢印（x は 303 から）とも重ならない。色は枠の線の色にそろえる。

## 測って決める値

実装の 1 番目の作業で、Windows の PC で開発者の許しを得て SSP を測る。違えば開発者に諮る（11.2）。どの答えが外れても、区切りと印の合図の骨組みは変わらない。

| 測る点（要件 11.1） | 仮の答え | 外れたら直す所 |
|---|---|---|
| ⑴ `\x` の後に字が消えるスコープ | 全部のスコープ | `compile.rs` の `ClearPage` を置く 1 か所。待ちに入ったスコープだけなら `Clear` に替え、装飾の戻しは全スコープの戻し（`reset_decoration(None)`）を印「出る・消す」で呼ぶ。`EmptyPages::page_cleared` に渡すスコープも減らす |
| ⑵ ダブルクリックの 1 打目 | 1 打目の「離した」で解け、2 打目は中断 | `judge_balloon_release` の `Consumed` と、押下の控え |
| ⑶ 字の無い台本の `\x` | 待たずに続ける | `judge_visible` の `Skip` の行。`\x` だけの台本が前の台詞を消さないなら、`compile.rs` の先頭の全消去の条件も直す |
| ⑷ 印のスコープと、絵が無いとき | 待ちに入ったスコープ・出さない | `WaitMarks::choose_place`。SSP が内蔵の絵を出すなら、`resolve_wait_image` の `None` の所に既定の絵を足すかを諮る |
| ⑸ `clickwait.png` と `clickwait0.png`・動く絵 | 番号なしが先・動かない | `select_wait_name` の 2 つの順。動くなら要件 4.5 を諮り、コマ送りは `balloon-markers` の `Reel` に乗せる |
| ⑹ 引いて離したとき | 解かない | `judge_balloon_release` の `Drag` の行 |

SSP でなく areka の Windows の実行で確かめる物は次のとおりである。

| 確かめる事 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 動く PNG・WebP の `clickwait` の読み | 今の矢印の読みが 1 枚目を返す | `balloon_marker_wait.rs` の読み |
| 当たりの無い印の面が、下の絵への押下を妨げない | 妨げない（`HitTest::none()`） | `marker_surface.rs` |
| 印の面を足した窓の並びと画面の重なり | 手前から矢印・待ちの印・文字 | `actor_marker.rs` の位置の決め |

## Error Handling

| 起きること | 扱い |
|---|---|
| UI が止まっている・待ちの知らせを送れない | `warn!`（`talk_wait_notice_failed`）。台本は止まったままになるが、UI が無いのでゴーストの終了と同じ場面である。終了は kanade が打ち切る |
| kanade へ待ちを知らせられない | `warn!`。クリックでは解ける。kanade が止まっているので、終了の途中である |
| 解く伝言が古い | `debug!`（`resolve_wait_stale`・`talk_wait_mismatch`）を残して捨てる |
| seriko が止まり、仕切りが来ない | 見えるバルーンが在ればクリックを待つ。無ければ 1 秒で解く（「見えるバルーンが無いとき」の 6） |
| 譲りの伝言を送れない | `warn!`。その席の kanade は止まっている |
| 続きの頼みを送れない・断られた | 記録し、区切りを必ず解く。取っ手を使わずに落とす道は「今のトークが替わった」ときだけにする |
| 印の面を作れない | 矢印と同じ記録を残し、待ちは続ける |
| 再生の中で panic した | 今と同じ（dispatcher が再生していた物を終わらせ、`Playback` を作り直す）。専用の守りは足さない |

### Monitoring

| 記録 | 詳しさ | 欄 | 出す所 |
|---|---|---|---|
| `talk_wait_began` | `info!` | 番号・種類・スコープ・時間切れ | `drive_wait.rs` |
| `talk_wait_ended` | `info!` | 番号・種類・スコープ・`cause`（`click`・`box_click`・`no_balloon`・`timeout`）・待った長さ | 同上 |
| `talk_wait_cut` | `info!` | 番号・種類・スコープ・`reason`（`close_pending`・`change_pending`・`talk_gap`・`display_switch`・`replaced`・`user_break`・`closing`・`ended`） | `schedule/talk_wait.rs` |
| `talk_wait_no_balloon` | `warn!` | 番号・スコープ・`reason`（`nothing_visible`・`not_ready`） | `areka-runtime/src/talk_wait.rs` |
| `balloon_click_not_wait` | `debug!` | `reason`（`ReleaseReject` の語）。待ちの無い時は出さない | `balloon_released.rs` |
| `play_next_sent`／`play_next_refused`／`play_next_unanswered` | `debug!`／`warn!`（`replaced`・`user_break` は `info!`）／`info!` | イベント名・番号・理由 | `schedule/play_next.rs`・`actor_play_next.rs` |
| `follow_up_stopped` | `info!` | 元と続きの番号・`reason`（`user_break` か `stop_reason` の語） | `user_break.rs`・`schedule/talk_wait.rs` |
| `yield_wait_sent`／`yield_wait_undelivered` | `debug!`／`warn!` | 席・ゴースト・トークの番号 | `ghost_swap/director.rs` |

どれもメッセージボックスを出さない（10.4）。

## Testing Strategy

どのテストも、時刻を引数で渡し、実機の時計・画面・SHIORI・スレッドの早さに頼らない。再生のスレッドは起こさず、今の `talk_handler`（`drive.rs:151`）に伝言を 1 通ずつ渡すか、`Playback` を直に呼ぶ。

### 単体テスト

| 番号 | テストの名前 | 確かめること | 要件 |
|---|---|---|---|
| P1 | `click_wait_reads_bare_noclear_and_bad_argument` | 4 つの書き方と印 | 1.8 |
| C1 | `page_wait_compiles_to_mark_barrier_mark_clear` | 並び・時刻・スコープ・`\w9` の後の区切りの時刻・続きのスコープが 0 | 1.1, 1.2, 2.1 |
| C2 | `noclear_keeps_scope_and_adds_no_clear` | `\1あ\x[noclear]い` の後の字のスコープが 1 | 2.2 |
| C3 | `play_next_cuts_the_rest_and_the_quit` | 並び・後ろの字と `\![raise]` と `\-` が消える・終わりが `Ended` | 6.1, 6.7 |
| C4 | `play_next_verdict_table` | ミリ秒の表・選択肢が前／後／`\c` の後／`\x` の後／引き継ぎ・名前の表 | 6.4, 6.6, 6.9 |
| C5 | `strict_and_check_script_agree_on_wait_points` | 5 つの点の位置・種類・順 | 1.8, 6.4, 6.6, 6.7, 6.9, 10.2 |
| C6 | `scripts_without_waits_compile_as_before` | 既存の見本の台本で合図の列が変わらない | 1.9 |
| D1 | `resolve_click_reanchors_at_the_given_time` | 早い・同じ・遅い時刻。後ろの合図の発火時刻 | 2.5 |
| D2 | `clear_page_drops_all_pending_choices` | 残らなければ選択の区切りで止まらない | 2.4 |
| V1 | `nothing_after_the_barrier_is_delivered_until_resolved` | 10 分の刻みを送っても配られない | 1.1, 1.4, 2.5 |
| V2 | `one_resolve_advances_exactly_one_wait` | `\x\x` で古い番号・同じ番号の 2 通目を捨てる | 1.5, 3.12 |
| V3 | `timeout_resolves_at_the_exact_time_only_for_next` | 刻みがずれても解く時刻は「着いた時＋ミリ秒」。`\x` は解けない | 1.4, 6.3 |
| V4 | `click_and_timeout_together_resolve_once` | 両方の順 | 3.12, 7.2, 10.4 |
| V5 | `wait_begin_and_end_are_recorded` | 欄と回数 | 10.3 |
| N1 | `play_next_sink_asks_or_releases` | Reference の並び・空の引数・信用度・検査に落ちたときの解き | 6.2, 6.5, 7.6 |
| K1 | `waiting_talk_is_talking_and_blocks_the_queue` | `Status`・`get_status`・待ちの列・`choosing` が立たない | 8.1, 8.3 |
| K2 | `close_and_change_cut_the_wait_in_either_order` | 終了・切り替えが先／後の 4 通りで `CancelChoice` がちょうど 1 つ。返事待ちの間に届いた終了・切り替えが続きの 1 本を止め、`FollowBegan` の後に届いた物は止めない | 8.4, 8.5, 10.3 |
| K3 | `talk_gap_and_display_yield_cut_the_wait` | 印なし・印が 204・待ちが先／後。交代モードの譲りが先／後・古い番号・外れた予約。どちらも返事待ちの行を持つ | 8.4, 8.5 |
| K4 | `lines_of_the_procedure_keep_their_wait` | 別れの台詞・切り替えの台詞・印の台詞では打ち切らない。別れと切り替えの台詞は期限で終わる | 8.4 |
| K5 | `replacement_break_and_empty_200_during_a_wait` | 置き換え・中断・空の 200 の表と記録 | 8.6, 8.7, 10.3 |
| K6 | `box_click_resolves_after_the_chain_without_script` | 204・空の 200・失敗・台本・`\t` で送らない場合・続き待ち・番号違い | 3.4〜3.6, 9.4 |
| K7 | `empty_200_outside_a_wait_is_unchanged` | 待ちの無い時は今の動き | 3.5, 8.6 |
| K8 | `play_next_ask_table` | 送る・6 つの断り（見張りと譲りを含む）・204・失敗。解きの回数 | 6.2, 6.5, 7.1, 7.4, 7.6, 10.4 |
| K9 | `break_on_the_previous_balloon_stops_the_follow_up` | 頼みの前・後・翻訳つき・別の 1 本 | 7.3, 7.7 |
| K10 | `operation_before_follow_began_stops_it_once` | 終了・切り替え・見張り・譲りの 4 つで、止めるのがちょうど 1 回。中断と重なっても 1 回 | 8.4, 8.5 |
| X1 | `enter_mark_changes_nothing_on_screen` | 状態の写しが同じ | 1.3 |
| X2 | `clear_page_keeps_reveal_and_box` | 字・装飾は戻り、`\![text,reveal]` と箱は残る。`ClearAll` との対比 | 2.1, 2.3 |
| X3 | `empty_page_rules_table` | 「空のバルーンを残す規則」の表の全行 | 2.7, 7.3 |
| X4 | `mark_place_table` | 待ちのスコープ・最後に字を出したスコープ・箱・どれも無い | 5.1, 5.2, 11.4 |
| X5 | `mark_is_gone_after_leave_and_talk_end` | 印の状態と、字の数に入らないこと | 5.3, 5.4, 5.8, 11.4 |
| X6 | `page_clear_moves_the_lookahead_section` | `あ\xい` で、消去の後の配置が後ろの区間の全文どおりになる。起点が動いた後も空回しをやり直せる | 2.1 |
| M1 | `click_wait_keys_follow_the_two_layers` | 3 つの鍵・3 形の座標・読めない値 | 4.1, 11.4 |
| M2 | `missing_axis_uses_the_real_arrow1_position` | `arrow1` が両方・片方・無しの表。縦書きでも同じ | 4.2, 5.5, 5.6, 11.4 |
| M3 | `wait_image_name_table` | 本体・相方・三人目以降の連鎖の全段、`clickwait.png` と `clickwaits0.png` が並ぶ場合、大小・拡張子 | 4.3, 4.4, 11.4 |
| M4 | `wait_image_missing_or_unreadable_is_recorded_once` | 記録の回数・箱のフォルダの順 | 4.4〜4.6, 11.4 |
| J1 | `judge_visible_table` | 全部の組。仕切りがまだ・文字の印がまだ・見える物の有無・1 秒の前後・作成中の窓・空の箱だけが在る `…\x\x` | 1.6, 2.7, 6.8 |
| J2 | `skip_releases_at_the_barrier_time` | 後ろの字の時刻が、`\x` の無い台本と同じ | 1.6 |
| J3 | `fence_follows_every_earlier_display_command` | seriko の出す列で、`\b[-1]`・`\b[0]`・`\s` の指令が仕切りより前に並ぶ。表示の層が最後の札を覚え、可視性は変わらない | 1.6 |
| J4 | `over_cap_scope_wait_reaches_every_sink` | `\p[99999]\x` の印と `ClearPage` が `ScopeGate` を通り、解けた後に字が消える | 1.6 |
| I1 | `balloon_release_table` | `ReleaseReject` の全部の行と順・押した時の番号・メニューの門が閉じている行 | 3.1〜3.3, 3.8, 3.10, 10.4 |
| B1 | `kept_empty_balloon_is_hidden_only_when_released` | `\x\w9い`・`\x\x`・`\x\e`・`\xい\c`・続きの 1 本・続きの後の別の台詞 | 2.7, 7.3 |
| B2 | `waited_talk_counts_the_timeout_from_its_end` | 10 分待ってから終わり、30 秒後に閉じる | 7.5, 8.2, 11.6 |
| B3 | `break_latch_survives_into_the_follow_up` | 掛け金・`\C` の続きの字が始まりの知らせより先に見えた場合・窓と箱の 2 度目の隠し | 7.7 |
| Y1 | `board_names_the_talk_to_yield` | 予約なし・起動の途中・起動済み・待ち行列だけ・再生していない・モードの外の表 | 8.4 |
| S1 | `mouth_follows_the_text_after_a_long_wait` | 文字の層と seriko のそれぞれで、長く待った後の時刻が `chunk_reveal_offsets` の値と同じになる（2 つの crate は互いに依存しないので別々に見る。並べた照合は E4） | 2.6, 11.6 |
| T1 | `check_script` の表の行と `samples_cover_exactly_the_ledger_rows` | 正しい 4 つの台本で診断 0 件・5 つの点の行 | 10.1, 10.2 |
| A1 | 既定のバルーンの中身のテストと `stored_archive_matches_the_tool_output` | 24 ファイル・印の矩形と字の範囲が交わらない | 10.5 |

### 結合テスト

| 番号 | 確かめること | 要件 |
|---|---|---|
| E1 | 前に始めた非同期の `\![move]` とアニメーションが、待ちの間も終わりまで進む。10 分待っても `OnBalloonTimeout` が出ない | 1.7, 8.2 |
| E2 | `\1ここで相方が\f[bold,1]トークする。\xクリック後、…` は `\0`・太字なし、`\x[noclear]` の例は `\1`・太字のまま | 2.1, 2.2, 11.5 |
| E3 | `\![enter,nouserbreakmode]`・`\![set,balloontimeout,…]` を書いた台本で、`\x` の後も効いている | 2.3 |
| E4 | dispatcher から文字の層と seriko まで通し、長く待った後の字と口の時刻が一致する | 2.6, 11.6 |
| E5 | `script_raise_e2e_test.rs` と同じ組み立てで、続きの命令のクリックと時間切れ・204・字の無い 1 本・連打 | 6.2, 6.3, 6.8, 7.1〜7.4 |
| J5 | `あ\b[-1]\x`・`\b[0]\x` で、表示の指令を文字の印より前に当てる順と後に当てる順の 2 通り。どちらも、前者は待たず、後者は待つ。仕切りを送らない代役では、見える物が無ければ 1 秒で進む | 1.6 |
| Y2 | `ghost_swap` の足場で、待っている間に切り替えと「呼ぶ」を予約すると譲りが 1 回送られ、トークの終わりで表示が替わる。予約が先の順も見る。待ち行列だけでは送られない | 8.4, 8.5 |
| E6 | 待ちの間の中断で続きのイベントが 0 件。返事が先に始まった場合も続きが止まる | 7.7, 8.7 |
| I2〜I5 | 窓の代役へ押下と解放を送る。I2 はどのスコープのバルーンでも 1 回だけ解けること、I3 は選択肢・アンカーの行と矢印の上、I4 は箱の内外と続き待ち、I5 は `nouserbreakmode` とダブルクリック（ふつうの区間では 2 打目が中断になって待ちを解かず、禁じた区間では待ち 2 つが 2 打で 2 つ進む。選択の確定の続きの 2 打目は解かない） | 3.1, 3.3, 3.4, 3.6〜3.9, 3.11 |

### GPU と画素のテスト

| 番号 | 確かめること | 要件 |
|---|---|---|
| G1 | 印が字と絵より手前に、字の範囲の外でも出る。面・拡大率の変化で出し直す。解けた次のフレームで消える。印の点の当たりが、印の無いときと同じ | 5.1, 5.3, 5.5, 5.7, 5.8 |
| G2 | 絵の無いバルーンで待ちだけが働く | 4.6 |
| G3 | `dump_balloon` の絵に印が同じ位置で写る | 5.9 |

### 実機で確かめること（要件 11.7）

普通のバルーンと箱のそれぞれで、`\x` で止まる・印が出る・クリックで続くことと、`\![play,next,…]` がクリックと時間の両方で次の 1 本へ進むことを見て、この spec のフォルダに結果を残す。待っている間に「終了」とシェルの切り替えを選び、すぐ進むことも見る。交代モードで、起きている相手への切り替えと「呼ぶ」も選ぶ。

## Performance & Scalability

- 待ちの無いフレームで足す仕事は、控えの取り出し 1 回と、印の状態の比べ 1 回だけである。
- 印の面は、待ちに入って初めて作る。大きさは矢印の面と同じバルーン 1 枚分で、場所ごとに高々 1 枚増える。

## 記録の更新

この文書だけのウェーブでは触らない。`doc/ssp-mcp/areka-tools.md` の表は、テストが `include_str!` で読んで列挙と突き合わせるので、検出点を足すコードと同じタスクで直す。ほかは実装の最後に行う。

| 文書 | 直す所 |
|---|---|
| `doc/ukadoc-coverage/ledger/sakura-script.toml:5585-5603` | `\x`・`\x[noclear]` の状態・持ち主・注記 |
| `doc/ukadoc-coverage/ledger/assets.toml:816-848` と `:713` の注記 | `clickwaitmarker.*` の 3 行。「印を出すのは talk-fast-forward」の語 |
| `doc/compat-architecture.md` §8（197 行目） | `\x` の行を実装後の姿にし、Q1〜Q19 と「設計の決定」4・9・15・20 を、測った SSP の版と答えを添えて書く |
| `doc/ssp-mcp/areka-tools.md`（検出点と同時） | 検出点の表（21 → 26 行）・⑶ の表（22 → 27 行）・種類と文面の表（16 → 19 行）。知らないタグの見本の `\x` を `\y` に替える |
| 同（最後） | 引き継いだ選択肢を診ないこと |
| `doc/impact-tiers.md`（担当の行と同時） | `\![play,next,…]` の行。担当の行だけを足すと、段の行が無いことを知らせるテストが赤になる |
| `vendors/sample_ghost/README.md`・既定のバルーンの `readme.txt` | 絵の数と印の説明 |

## ほかの spec との合わせ方

先に設計が `main` に入った物の形に従う。コードはどれもまだ無いので、着手のときに、先に着地した物を確かめ直す。

### 絵と印

| 相手 | この spec が先に着地するとき | 相手が先に着地したとき |
|---|---|---|
| `balloon-markers`（設計済み） | `BoxMarkerImages` を同じ名前で作り、欄 `arrows`・`click_wait` を持たせる。相手は `status` を足す。`FaceDefinition` も同じ | 相手の `BoxMarkerImages` と `FaceDefinition` に `click_wait` を足す。面は作らず、`StatusKind` に `ClickWait` を最も手前の種類として足し、`StatusPlan` に項目 1 つを渡す。`actor_marker.rs` と `PlacedMarker::kind` の変更は要らなくなる。`WaitMarks`・`MarkPlacement`・`WaitImages` はそのまま使う |
| 同（並び） | 手前から 矢印・待ちの印・文字。相手の 3 枚は待ちの印と文字の間へ入る | 手前から 矢印・待ちの印・SSTP・進み具合・オンライン・文字。`dump_balloon` は `LayerKind::Status(ClickWait)` を矢印の直前に重ねる |
| 同（既定のバルーン） | 書庫を作り直し、24 ファイルになる | 相手の直した説明書の上に足す。書庫は、後に着地した側がもう 1 度作り直す |
| `balloon-canon-residue`（設計済み。この spec より先に書かれた） | `FaceDefinition` に欄を足すだけにし、面の定義を引く口 `for_face` は変えない。相手は後から、設定ファイルの無い面にも descript.txt だけの定義を作る。そのとき `click_wait` も同じ所で埋める | 待ちの印の鍵と絵は、出ている面の定義から引く。設定ファイルの無い面では descript.txt の `clickwaitmarker.*` を使い、面 0 の設定ファイルの値は使わない。同じ名前の絵は 1 回だけ読む |
| 同（側が変わったとき） | — | 待ちの間に左右の面が替わると、`select_balloon_face` が新しい面の絵と置き場を入れる。印の段はその後のフレームの終わりに走るので、同じフレームで出し直す（5.7） |
| 同（同じファイル） | `balloon_definitions.rs`・`balloon/mod.rs`・`frame/{balloon_face,scope_add,scale_text,wiring}.rs`・`frame.rs` が重なる。腕も欄も別で、型の衝突は無い。同じウェーブに置かない | 同左。`frame.rs` の相は、相手の「材料を配る相」（文字の拡大率の相の前）→ 文字の相 → 判定の相の順になる |
| `balloon-canon-residue`（表示の指令） | 相手は、取り出しの相で前の側の面の `ShowSurface` を捨てる。仕切りは `ShowSurface` でないので捨てられず、捨てた分の後ろに並んだまま当たる | 同左。`areka-seriko/src/actor.rs`（相手は `\b` の腕）は別の腕 |
| `seriko-missing-surface-default`（設計済み） | `areka-seriko/src/actor.rs` を両方が触る。相手は面の腕、この spec は運搬名の腕 | 同左 |
| `text-typesetting`（着地済み） | — | `balloon/{model,parse,mod}.rs` の欄は重ならない。行の割り当ては `actor_arrange.rs` に移り、先読みに禁則の計画が在る。`ClearPage` の後の配置は、その形で確かめる |
| `shell-tooltip`（着地済み） | — | 型は重ならない。`actor.rs`・`areka-input/src/lib.rs`・`frame/wiring.rs` は別の行。上の行数は、相手の着地の後の値である |
| `tasktray-balloon`（設計済み） | 受け口の列の末尾へ足すのは相手、文字の受け口の後へ足すのがこの spec。相手の受け口は `ScriptCueSinks` への登録なので、起動の列の数を固定する 2 つのテストを直すのはこの spec だけである。担当の表と `script_restriction_tests.rs` の網羅の `match` も同じ | 同左。相手は `events.rs` から許可の表を出すが、この spec は `events.rs` を使わない |
| `balloon-element-order`（設計済み） | 相手は `actor_box.rs`（`box_child_index`・`sync_boxes`）と `marker_surface.rs` で、箱の面と矢印の面を窓の子の並びの中で動かす。待ちの印の面も同じ所で一緒に動かす | `box_child_index` は相手の「すぐ奥の層」基準の式に、待ちの印の面の数えを足す。箱の置き場が変わったら、矢印と同じ口で待ちの印の面も動かす |
| 同（箱のクリック） | 相手は、箱の上の点を決める所を `box_receiving_point` に替える。`wait_box_at` で箱と決める前にも同じ判定を通す | 箱より手前の絵が当たる点は箱のクリックにしない（3.7）。`box_receiving_point` を通した後で `wait_box_at` を見る |

### 台本と再生

| 相手 | 合わせ方 |
|---|---|
| `key-press-event`（着地済み） | 相手は `ghost_swap/mod.rs` に読み口 `is_booting` を足した。この spec は `areka-interface/src/swap_board/board.rs`・`director.rs` を触る。`Board::is_booting` は両方が読むだけで変えない |
| `range-choice-tag`（設計済み） | `CueCommand` の種類が両方で増えるので、後の側が網羅の `match` を足す。同 spec の要件 7.1〜7.3 の `\c` の決まりを `ClearPage` にも当てる。空の範囲の判定 `judge_range_choices` は、`\x`（消す）を「消した後は数えない」に足す。範囲の途中の `\x` は範囲をそこで終わらせる。`choice_alive` は `ChoiceBegin` も選択肢に数える |
| `sakura-time-critical`（設計済み） | 待ちの間は合図が届かないだけなので、区間は続く（9.1〜9.3）。`Input::Mouse` の抑止は `steady::on_mouse` に在り、箱のクリックも同じ関数へ流すので送られず、`settle` の 4 が解く（9.4）。普通のバルーンのクリックは kanade を通らない。後の側が K6 の `\t` の行を有効にする。`starts_time_critical` は、`\x` と続きの命令で偽を返す腕を足す |
| `backlog-canon-store`（設計済み） | 貯める側は `ClearPage` を `\c` と同じ改行の区切りにする。`ClearPage` は `\x` だけが出し、`\x[noclear]` は出さないので、`A\xB` は 2 行、`A\x[noclear]B` は `AB` になる。区切りを貯める実装は相手が持つ（2026-12-30 の決め）。待ちの印の合図は「`\__v` だけの台本」の数えで中身に数える。`\x` の在る台本は空にならない |
| `balloon-inline-image`（設計済み） | 画像の字が足される所で `EmptyPages::text_added` を通す。`Armed` の `is_ready` の待ちは最初の刻みより前なので、`WaitTracker` とは重ならない。`surface_follows` の一覧は両方の命令を持つ。画像だけの台詞も「字を出したスコープ」に数える |
| `check-script-arg-checks`（設計済み） | 相手が `Tracer::command` を `command_points` に替えても、この spec の 5 つの点は `click_wait.rs` の別の関数から出るので動かない。`DetectionPoint::ALL` の数は後の側が足し合わせる |
| `balloon-break-position`（着地済み） | `\x` と続きの命令は、区切りより前に印の合図を作るので、相手の式 `before + 1` のままで、待ちの間の中断位置に命令の綴りが入る（相手の「`items` を `before` にする」は、区切りだけを作る場合の形なので使わない）。前の字の時刻は、待ちの命令で全部の話者の分を消す。続きの 1 本は、頭へ差し込む印の分だけ全部の `items` に 1 を足す。`glyphs_of` では `ClickWait` を 0 字とする。トークの完了は `TalkDone::new` で組み立てる。どれもこの spec が入れる |
| `timer-raise-directives`（設計済み） | `script_raise.rs`・`script_raise_sink.rs`・`msg.rs`・`actor.rs`・`consumer_ledger.rs`・`runtime_boot.rs` を両方が触る。続きの頼みは `KanadeMsg::PlayNext` のままにし、`RaiseSource` に種類を足さない。相手は `actor.rs` に 5 行足すので、返信の関数を先に移す順を守る。受け口の数・担当の網羅の `match`・`TickWaker` を呼ぶファイルの一覧の数は、後の側が足し合わせる |
| `network-update-canon-order`（設計済み） | 相手は、更新のイベントの台詞が終わるまで待つためと、自動更新を始める前に、印なしの `KanadeMsg::AwaitTalkGap` を送る。ネットワーク更新は要件 8.4 の操作に入っていないので、この依頼で待ちを打ち切ってはいけない（`更新したで！\x` が読む前に切れる）。後の側が `AwaitTalkGap` に「待ちを打ち切るか」の欄を足し、今の 4 か所の送り手（シェルとバルーンの切り替えと、その送り直し・読み直し・呼び出し）は真、更新の 2 つは偽とする。`stop_reason` の `talk_gap` と続きの頼みの断りは、欄が真の見張りだけを見る。`ghost_swap/director.rs` は別の行 |
| `audit-app-leftovers`（着地済み） | 合わせる物は無い |
| `parallel-visual-script`（着地済み） | 流れの読み分け（`parallel.rs` の `read_in_flow`）で、`Instruction::ClickWait` を読み捨てる側に入れる。`\![play,next,…]` は当てる命令の表に無いので、今も読み捨てて記録する（9.5）。パラレルの受け口の並びに、`TalkWaitNoticeSink`・`TalkWaitCueSink`・`PlayNextCueSink` を入れない（9.6）。パラレルの中の選択肢と `\x` は、主の `waits`・`choice_alive` に数えない |
| `talk-flow-tags`（設計済み） | `\__w[時間]` の数え始めは、印「出る」の発火時刻にする。組み立てでは、区切りの台本の時刻が起点になる（2.8）。相手が先なら、`\x`・`\x[noclear]` の腕で `WaitBase::reset(offset)` を呼び、続いた後の話し手をスコープ 0 へ戻す所も合わせる |
| `text-combine-upright`（設計済み） | 後の側が、`TextLayerState::apply_cue` に「入る」の印を読む腕を足し、相手の `mark_user_wait` を呼ぶ（テスト専用の印を外す）。空回しに印が付かなくなるので、`WaitMarks` からは呼ばない。空回しと届いた側で控えが一致するテストも足す |
| `sakura-time-directives`（設計済み） | `\_q` の区間と字の間隔は `\x` をまたいで続く。`\x` の腕で相手の `Pace` に触れず、`ClearPage` で `reset_reveal` を呼ばない |
| `sound-canon-tags`（設計済み） | 区切りに番号が付く。相手が先なら、`resolve_click(at)` も区切りを越える 1 つの関数を通し、`PlayNextCueSink` は合図の持つ番号を取っ手に渡す。`WaitEntered` と相手の時間切れの直しは両方を残す |
| `link-context-copy`（実装済み） | 普通のバルーンの「離した」の受け手は 1 つの窓に 1 つで、相手の `on_balloon_release`（`crates/areka/src/menu/mod.rs`）が付いている。この spec の受け手は `pub` の関数にし、`on_balloon_release` の `swallowed(state)` と `take_link_release` の間から呼ぶ。`OnPointerReleased` を別に付けると、`attach_release_handlers` が後から上書きし、待ちが解けなくなる |
| `talk-fast-forward`（設計済み・この spec の後） | 「進める」は、`TalkWaitDesk::take` で取った取っ手を使えば、クリックと同じ結果になる |
| `talk-linked-voice`（起票だけ） | 続きの時間を延ばすときは、`WaitSpec::timeout` の数え始めを `WaitTracker::due` の 1 か所で動かす |

`compile.rs`・`drive.rs` を触る spec（`range-choice-tag`・`sakura-time-critical`・`backlog-canon-store`・`balloon-inline-image`・`check-script-arg-checks`・`talk-fast-forward`）とは、同じウェーブで実装しない。emo-text に新しいファイルを足すので、そのウェーブの 1 本だけの席を使う。

## 実装の順

タスクの分けと本数は `tasks.md` に在る。文字の層と可視性は、kanade の待ちの帳簿・続きの命令と並べて進められる。

## 討議の決め

2026-12-23 の設計の討議で、全部を推奨案で確定した（議題の承認を親セッションに任せる開発者の指示による）。未解決の問いは無い。

1. **手順の台詞の中の待ち**: 別れの台詞・切り替えの台詞・`OnShellChanging` の台詞に書かれた `\x` は打ち切らずに待つ。別れと切り替えの台詞は今の期限（30 秒）で終わる。`OnShellChanging` の台詞には期限が無く、クリックするまでシェルが替わらない。その間に終了を選べば打ち切る。`OnShellChanging` の台詞に書かれた続きの命令は、待ちが解けた後、イベントを送らずに終わる。
2. **`\x` だけの台本**: 中身のある台本として前の台詞を消す。
3. **`nouserbreakmode` の区間の連打**: 2 打目も 1 回のクリックに数える（設計の決定 9）。
4. **続きの命令をダブルクリックしたとき**: 1 打目で続きのイベントを送り、2 打目は中断として続きの 1 本を止める。止められたくない台本は `nouserbreakmode` を書ける。
5. **消えた選択肢の数え方**: `\c`・`\x` で消えた選択肢は、要件 6.6 の「選択肢の在る 1 本」に数えない。
6. **印の見た目と、出さない場合**: `\b[0]` で開いただけで字を 1 度も出していないバルーンには印を出さず、待ちだけ働かせる。既定のバルーンの絵は 12×10 px の下向きの三角を右下の矢印の左に置き、絵柄は開発者が実装のときに実機で見て決める。
