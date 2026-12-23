# Design Document: sakura-time-critical

行番号は 2026-12-23 のブランチ `claude/kiro-start-sakura-time-critical` で、ソースを読んで確かめた値である。Linux の環境で書いたので、ビルドとテストは 1 つも実行していない。調べた経過は `research.md` にある。

## Overview

**Purpose**: 台本に `\t` を書いた作者が、「ここから台本の終わりまでは、なでなでやクリックの返事で話を割り込ませない」と指定できるようにする。

**Users**: メニューや大事な台詞を最後まで見せたいゴーストの作者と、その台詞を読む利用者が使う。

**Impact**: 今の areka は `\t` を知らないタグとして捨てる。本 spec の後は、`\t` の区間の間、マウスのイベントを SHIORI へ送らず、`Status` に `timecritical` を載せ、ほかのゴーストのイベントを理由 `timecritical` で断る。`\t` の無い台本の動きは変わらない。

### Goals

- `\t` から、台本の終わりかスクリプトブレークまでを、ゴーストごと・トークごとの区間として扱う。
- 台本の先頭の `\t` では、再生の開始から区間の始まりまでに隙間を作らない（1.3）。順番を待つ間は区間にしない（1.4）。
- 終わった区間が、後の台本にも同じ台本にも戻らない（2.7・2.10・7.4）。

### Non-Goals

- `\t` の無い台本の調停、`OnSecondChange`、`\![enter,nouserbreakmode]`、パッシブモード。
- Owned でない SSTP の受け口と 409 の返事。
- パラレルの再生そのもの（`parallel-visual-script`）。
- areka がまだ送らないイベントを送れるようにすること。

## Boundary Commitments

### This Spec Owns

- `\t` の読み取り（運搬名 `TIME_CRITICAL_TAG_CARRIER`）と、担当の表の行。
- トークの再生がどこまで進んだかを dispatcher と台本のスレッドが書き、kanade が読む置き場 `TalkProgressCell`。
- kanade の区間の判定（`schedule/time_critical.rs`）。マウスの抑止・`Status`・ほかのゴーストへの断りは、すべてこの判定を読む。
- 受け手の結果 `OtherGhostOutcome::TimeCritical` と、送り手の失敗の理由 `FailureReason::TimeCritical`。

### Out of Boundary

- 選択肢・中断・アンカー・post・MCP の台本を受け付けるかの判断。どれも区間を見ない（4.1〜4.3）。
- 開始の門の順番の決め方（`areka-session` の `ghost_swap`）。
- 失敗のイベントの Reference の並び（完了 `other-ghost-talk`）。
- MCP の `wait_user_response` の記録。区間の間のマウスの操作も、今までどおり利用者の反応として残す。この記録は、終了の保留の間も kanade が送るかどうかを見ずに残している（`crates/areka-input/src/lib.rs:348-358`）。

### Allowed Dependencies

- 依存の向きは今のままとする: `areka-parsers`・`areka-talk` → `areka-sakura`・`areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。
- `areka-kanade` は台本の読み手（`areka-parsers`・`areka-sakura`）に依存しない。読む関数は `KanadeConfig` で受け取る（先例 `read_append`・`crates/areka-kanade/src/msg.rs:700`）。
- `areka-parsers` は意味を持たない。`\t` は運搬名へ写すだけにする。
- 新しい外部のクレートは足さない。`Cargo.toml` は変えない。
- `crates/areka-kanade/src/schedule/events.rs`（1,000 行ちょうど）には 1 行も足さない。

### Revalidation Triggers

- `BootCueSink::begin_talk` を呼ぶ時点か、`dispatcher` が古いトークを閉じてから次を始める順が変わるとき。
- `StartTalk` を主のトーク以外にも使うとき（先頭の `\t` の控えは最後の `StartTalk` を見る）。
- 台本の中に、主の流れに属さない範囲ができるとき（`parallel-visual-script`。下の「パラレルとの重なり」）。
- マウスのイベントが `Input::Mouse` を通らずに kanade へ入る道ができるとき。

## Architecture

### Existing Architecture Analysis

| 今の作り | 場所 | この設計での使い方 |
|---|---|---|
| `\v` を運搬名の `GenericCommand` に写し、`compile` がそのまま 0 秒の合図にする | `areka-parsers/src/sakura/decode.rs:281-284`・`areka-sakura/src/compile.rs:299-307` | 同じ形で `\t` を写す |
| dispatcher は、古いトークを閉じて join してから門に問い、通した開始だけを `play` へ渡す。`play` は受け口を複製して `begin_talk` を呼び、その後にトークのスレッドを起こす | `areka-ghost/src/dispatcher.rs:347-358`・`:436-467` | `begin_talk` を再生の開始の時点とする |
| 最初の合図は、開始の次の刻み（既定 50ms ごと）で出る | `areka-sakura/src/drive.rs:336-377`・`areka-ghost/src/ticker.rs:66-75` | 合図だけでは 1.3 を満たせないので、先頭の `\t` は kanade も読む |
| kanade の殻は、メッセージを 1 件処理する前に、ほかのスレッドが書いた「通信中の数」を運行表の写しへ写す | `areka-kanade/src/actor.rs:143-144`・`:411-418` | `TalkProgressCell` も同じ所で写す |
| マウスのイベントは `Input::Mouse` から `steady::on_mouse` への 1 本道を通る | `areka-kanade/src/schedule/mod.rs:292-304`・`steady.rs:79-97` | 抑止の判定をここに 1 か所置く |
| ほかのゴーストのイベントは `other_ghost::on_event` を通り、`from` が `None` なら areka の知らせ（`OnOtherGhostTalk`） | `schedule/other_ghost.rs:22-35`・`areka-session/src/other_ghost_talk.rs:48-55` | 断りの判定をここに 1 か所置く |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[Script text] --> Parser[parsers decode]
    Parser --> Compile[sakura compile]
    Compile --> Talk[talk thread]
    Dispatcher[ghost dispatcher] --> Sink[TimeCriticalCueSink]
    Talk --> Sink
    Sink --> Cell[TalkProgressCell]
    Cell --> Shell[kanade shell]
    Head[starts time critical reader] --> Judge
    Shell --> Judge[kanade time critical judge]
    Judge --> Mouse[mouse withholding]
    Judge --> Status[Status header]
    Judge --> Refuse[other ghost refusal]
    Refuse --> Session[session failure reason]
```

**選んだ形**: 再生の進み具合を共有の置き場に書き、kanade がメッセージごとに読む。加えて、kanade は再生を頼む時点で最終の台本の先頭だけを読む。

**この形にした理由**: 比べた 4 つの形のうち、要件を文のとおりに満たすのはこれだけだった。

| 形 | 1.3 と 7.1（待たないゴースト） | 1.4（順番を待つゴースト） | 判断 |
|---|---|---|---|
| ア. 合図をメッセージで送り、先頭の読みはマウスの抑止だけに使う（ギャップ分析の候補） | ✗ 再生の開始から次の刻みまで（既定で最大 50ms）、`Status` に `timecritical` が載らず、ほかのゴーストも断らない。要件は「再生の開始と同時に区間を始め」とするので満たさない | ✗ 表示中のゴーストも、話していないときの台本は順番を待つ（`areka-session/src/ghost_swap/board.rs:316-319`）。その間ずっとマウスのイベントが止まる | 採らない |
| イ. 先頭の読みだけで区間を始める | ○ | ✗ 待つ間も断り、`Status` にも載る | 採らない |
| ウ. 門で待つことを dispatcher がメッセージで知らせる | ○ | △ 知らせが受信箱に着くまでは区間とみなす | 採らない。種類の増えるメッセージが 2 つ要り、`actor.rs`（988 行）に腕が増える |
| エ. **共有の置き場＋先頭の読み** | ○ `begin_talk` で書くので、再生の開始の直後に読んでも区間になる | ○ 門が待たせた時点で「待っている」と書く | **採る**。`KanadeMsg` の種類は増えない |

共有の置き場には、途中の `\t` でも利点がある。メッセージでは、`\t` に達する前に受信箱へ入ったマウスのイベントが、`\t` の表示の後に処理されて送られることがある。置き場なら、処理する時点の進み具合で決まる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読み取り | `areka-parsers`・`areka-sakura` | `\t` の運搬と先頭の読み | 依存の追加なし |
| 運行 | `areka-kanade` | 区間の判定 | `std::sync::{Arc, Mutex}` だけを使う |
| 再生 | `areka-ghost` | 進み具合を書く受け口 | `BootCueSink` に既定つきの口を 1 つ足す |
| 台帳・ゴースト間 | `areka-runtime`・`areka-session` | 担当の行・失敗の理由 | — |

## File Structure Plan

### 新しいファイル

| ファイル | 責務 | 行数の見積もり |
|---|---|---|
| `crates/areka-sakura/src/time_critical.rs` | 先頭の `\t` の読み `starts_time_critical` と、`\t` だけの台本の判定 | 60 |
| `crates/areka-kanade/src/talk_progress.rs` | `TalkProgress`・`TalkProgressCell` | 50 |
| `crates/areka-kanade/src/schedule/time_critical.rs` | 区間の判定・先頭の控え・選択での終わり・マウスの抑止と記録 | 140 |
| `crates/areka-ghost/src/time_critical_sink.rs` | 進み具合を書く受け口 `TimeCriticalCueSink` | 80 |

テスト（親は `#[cfg(test)] #[path = "…"] mod …;` で宣言する）:

| ファイル | 中身 | 行数の見積もり |
|---|---|---|
| `crates/areka-parsers/src/sakura/decode_time_critical_tests.rs` | `\t` の写し | 50 |
| `crates/areka-sakura/src/time_critical_tests.rs` | 先頭の読みの表 | 100 |
| `crates/areka-sakura/src/compile_time_critical_tests.rs` | 合図の並び・時刻・`\t` だけの台本・strict | 120 |
| `crates/areka-kanade/src/talk_progress_tests.rs` | 置き場 | 30 |
| `crates/areka-kanade/src/schedule/time_critical_tests.rs` | 区間の始まりと終わり・`Status` | 350 |
| `crates/areka-kanade/src/schedule/time_critical_mouse_tests.rs` | マウスの抑止と記録（`mod.rs` でなく `time_critical.rs` から宣言する） | 250 |
| `crates/areka-kanade/tests/kanade/time_critical_test.rs` | 殻を通した抑止・`get_status`・断りの返事 | 250 |
| `crates/areka-ghost/src/time_critical_sink_tests.rs` | 受け口 | 100 |
| `crates/areka-ghost/tests/ghost/time_critical_e2e_test.rs` | 台本から SHIORI の要求までの通し | 250 |

### Modified Files

どれも 1,000 行以下に収まる。

| ファイル | 今の行数 → 見込み | 変更 |
|---|---|---|
| `crates/areka-parsers/src/sakura/model.rs` | 189 → 195 | `TIME_CRITICAL_TAG_CARRIER` |
| `crates/areka-parsers/src/sakura/decode.rs` | 494 → 503 | `decode_bare` に `"t"` の腕・テストの宣言 |
| `crates/areka-parsers/src/sakura/mod.rs` | 1 語の追加 | 運搬名の再公開 |
| `crates/areka-sakura/src/compile.rs` | 667 → 680 | `\t` だけの台本を空の表にする・テストの宣言 |
| `crates/areka-sakura/src/lib.rs` | 54 → 55 | `pub mod time_critical;` |
| `crates/areka-kanade/src/lib.rs` | 127 → 129 | `talk_progress` の宣言と再公開 |
| `crates/areka-kanade/src/msg.rs` | 740 → 746 | `KanadeConfig` の 2 欄 |
| `crates/areka-kanade/src/actor.rs` | 988 → 989 | 置き場を写す 1 行。`input_of` の呼び出しは同じ行の引数を増やすだけ |
| `crates/areka-kanade/src/actor_other_ghost.rs` | 69 → 80 | 断った理由の控えと答え |
| `crates/areka-kanade/src/other_ghost.rs` | 46 → 48 | `OtherGhostOutcome::TimeCritical` |
| `crates/areka-kanade/src/status.rs` | 387 → 392 | `ExecutionSnapshot::time_critical` と表の 1 行・説明文の直し |
| `crates/areka-kanade/src/schedule/types.rs` | 481 → 487 | `State::time_critical` と、スナップショットの欄 |
| `crates/areka-kanade/src/schedule/mod.rs` | 823 → 827 | モジュールの宣言と、出口の `note_start` の 1 行 |
| `crates/areka-kanade/src/schedule/steady.rs` | 935 → 941 | `on_mouse` の判定・`on_choice` の終わり・パッシブモードの `SEAM` の書き直し |
| `crates/areka-kanade/src/schedule/mouse_events.rs` | 253 → 275 | 種類から最初のイベントの名前を引く `first_event_id` |
| `crates/areka-kanade/src/schedule/other_ghost.rs` | 119 → 130 | 断りの判定 |
| `crates/areka-kanade/tests/kanade.rs`・`crates/areka-ghost/tests/ghost.rs` | 各 +2 | テストの宣言 |
| `crates/areka-ghost/src/sink.rs` | 288 → 293 | `BootCueSink::start_held`（既定は何もしない） |
| `crates/areka-ghost/src/dispatcher.rs` | 658 → 664 | 門が待たせたとき `start_held` を呼ぶ |
| `crates/areka-ghost/src/config.rs` | 413 → 425 | `starts_time_critical` をつなぐ・そのテスト |
| `crates/areka-ghost/src/runtime.rs` | 891 → 894 | 置き場を写し、受け口を登録する |
| `crates/areka-ghost/src/lib.rs` | 85 → 86 | `mod time_critical_sink;` |
| `crates/areka-ghost/src/dispatcher_hold_tests.rs` | 318 → 360 | `start_held` のテスト 2 つ |
| `crates/areka-runtime/src/scope_cue.rs` | +4 | `ScopeGate` が `start_held` も内側へ渡す |
| `crates/areka-runtime/src/consumer_ledger.rs` | 462 → 474 | 担当 `TimeCritical` と行 |
| `crates/areka-runtime/src/consumer_ledger_test_support.rs`・`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` | 各 +1〜3 | 見本の行と `match` の腕 |
| `crates/areka-session/src/other_ghost_failure.rs` | 56 → 59 | `FailureReason::TimeCritical` |
| `crates/areka-session/src/other_ghost_raise.rs` | 299 → 299 | 名前に本体側名を使う腕へ理由を足す |
| `crates/areka-runtime/src/script_restriction_tests.rs` | +1 | `CommandConsumer` を既定の腕なしで見る `match`（`:152-185`）に `TimeCritical` を足す。期待値は変えない |
| 既存のテスト | — | `status_derive_tests.rs`（欄を足す・新しいテスト 1 つ）、`status_query_tests.rs`、`check_script_judge_tests.rs`、`other_ghost_failure_tests.rs`、`other_ghost_raise_tests.rs` に足す |
| 文書 | — | 「記録の更新」の表 |

`ExecutionSnapshot` の全部の欄を書いている `status_derive_tests.rs:99-105` には `time_critical: false` を足し、同じファイルの 95 行目の説明「出どころの無い 5 状態」を 4 状態に直す。期待値は変えない（8.2）。

## System Flows

### 先頭の `\t` と、途中の `\t`

```mermaid
sequenceDiagram
    participant K as kanade
    participant D as dispatcher
    participant C as TalkProgressCell
    participant T as talk thread
    K->>K: 最終の台本の先頭を読む
    K->>D: StartTalk
    Note over K: Starting マウスだけ止める
    alt 門が通した
        D->>C: Begun
        Note over K: 先頭が区間なら Inside
        D->>T: spawn
    else 門が待たせた
        D->>C: Held
        Note over K: Outside
        D->>C: 放した後に Begun
    end
    T->>C: 区間のタグに達して TimeCritical
    Note over K: Inside
```

図の `Starting` は、kanade が再生を頼んでから dispatcher が答えを書くまでの間を指す。

### 区間の判定

今のトークの番号を `t` とする（`current_talk_id`）。上の行から順に見る。

| 条件 | 段 | マウス | `Status` | ほかのゴースト |
|---|---|---|---|---|
| 今のトークが無い | `Outside` | 送る | 載せない | 受ける |
| `t` の区間を選択で終えた、または `t` を利用者が中断した | `Outside` | 送る | 載せない | 受ける |
| 置き場が `TimeCritical(t)` | `Inside` | 送らない | 載せる | 断る |
| 置き場が `Begun(t)` で、`t` の先頭が `\t` | `Inside` | 送らない | 載せる | 断る |
| 置き場が `Held(t)` か、先頭が `\t` でない `Begun(t)` | `Outside` | 送る | 載せない | 受ける |
| 置き場に `t` がまだ無く、`t` の先頭が `\t` | `Starting` | 送らない | 載せない | 受ける |
| それ以外 | `Outside` | 送る | 載せない | 受ける |

- **番号で比べるので、前のトークの値は次のトークに効かない**（2.7・7.4）。台本の終わり・置き換え・終了・切り替えでは、今のトークの番号が替わるか無くなる。
- **`Starting` でマウスを止める理由**: 体のダブルクリックの返事を待つ間に溜まったマウスの移動は、再生を頼んだ直後に処理される。ここで `OnMouseMove` を送ると、返事がメニューを置き換え、1.3 の目的を果たせない。再生はまだ始まっていないので、`Status` には載せず、ほかのゴーストも断らない。
- 門が待たせると、答えが書かれた後の `Starting` は `Outside` になり、待つ間のマウスのイベントは今までどおり送られる（1.4）。
- **書く順は入れ替わらない**: `Held` と `Begun` は dispatcher のスレッドが書き、`TimeCritical` は `begin_talk` の後に起きたトークのスレッドが書く。次のトークの値を書く前に、dispatcher は古いトークを join している。

### 殻が写す時点

置き場は、メッセージ 1 件を処理する前に 1 回だけ写す。SHIORI との往復の途中では写し直さない。`OnMouseUp` の往復の間に `\t` に達しても、続きの `OnMouseClick` は送る。離した操作は区間の前に起きているので、3.1・3.2 に当たらない。

### パラレルとの重なり

`parallel-visual-script` の仮の設計は、パラレルの流れへ専用の受け口の並びを渡し、主の並びとは分ける（`provisional-design.md:178`）。区間に書けない運搬の合図は `warn!` で捨てる（同 `:140-142`）。

- **本 spec が先に着地するとき**: パラレルが無いので、要件 6 の実装は無い。後から着地する側は次の 3 つを行う。
  1. `TimeCriticalCueSink` をパラレルの受け口の並びに入れない。範囲の中の `\t` は、書けない物として捨てて記録する（6.1）。
  2. `starts_time_critical` に、`\![parallel,1]` から `\![parallel,0]` までを読み飛ばす腕を足す。
  3. 「主の流れが空か」の判定で、`\t` を中身に数えない。
- **`parallel-visual-script` が先に着地するとき**: 本 spec が上の 1〜3 を確かめ、足りない分を足す。
- どちらの順でも、パラレルの流れは主のトークの番号も置き場も変えないので、主の区間は続く（6.2）。

## Requirements Traceability

テストの番号は「Testing Strategy」の表の行を指す。

| Requirement | Summary | Components | Interfaces | テスト |
|-------------|---------|------------|------------|-------|
| 1.1 | `\t` に達したら区間を始める | TimeCriticalTag・TimeCriticalCueSink・TimeCriticalJudge | `TalkProgress::TimeCritical` | P1・C1・G1・K1・E1 |
| 1.2 | 達するまでは送る | TimeCriticalJudge | 判定表の `Begun` の行 | K1・E1 |
| 1.3 | 先頭の `\t` は再生の開始と同時 | HeadReader・TalkProgressCell・TimeCriticalJudge | `starts_time_critical`・`Stage::Starting` | H1・K2・A1・E2 |
| 1.4 | 順番待ちの間は区間にしない | HeldNotice・TimeCriticalJudge | `BootCueSink::start_held`・`TalkProgress::Held` | D1・K3 |
| 1.5 | 2 つ目の `\t` は何も変えない | TimeCriticalCueSink | 同じ値の書き直し | G1・K1 |
| 1.6 | 文字・待ち・表情・話者を変えない | TimeCriticalTag・EmptyTalkRule | 0 秒の合図・`only_time_critical` | P1・C1・C2 |
| 1.7 | 出どころによらず働く | TimeCriticalCueSink | `begin_talk` の出どころを見ない | G1・K8 |
| 2.1 | 終わりで区間を終える | TimeCriticalJudge | 今のトークの番号 | K4 |
| 2.2 | 選択肢の待ちの間は続く | TimeCriticalJudge | 同上 | K4 |
| 2.3 | 選択の受理で終える | ChoiceEnd | `end_on_choice` | K5 |
| 2.4 | 中断で終える | TimeCriticalJudge | `State::user_break_talk` | K6 |
| 2.5 | 中断を断ったら続く | 変更なし（UI の側が kanade へ送らない・`areka-input/src/user_break.rs:139-140`） | — | K6 |
| 2.6 | 時間切れ | TimeCriticalJudge | 今のトークの番号 | K4 |
| 2.7 | 置き換えで終わる | TimeCriticalJudge | 同上 | K4 |
| 2.8 | `\![raise]` の返事で終わる | TimeCriticalJudge | 同上 | K4・E1 |
| 2.9 | 返事に台本が無ければ続く | 変更なし（`script_raise::on_empty_reply`） | — | K4 |
| 2.10 | 終了・切り替え・読み直しで終わり、持ち越さない | TimeCriticalJudge・TalkProgressCell | `State` と置き場はゴーストの起動ごとに新品 | K4・D2 |
| 3.1 | マウスのイベントを送らない | MouseWithhold | `withholds_mouse` | M1 |
| 3.2 | 離した後の続きも送らない | MouseWithhold | 1 段目を送らないので続きが無い | M2 |
| 3.3 | 区間の前に送ったイベントの返事は置き換える | 変更なし（返事の処理は区間を見ない） | — | M3 |
| 3.4 | 溜めない | MouseWithhold | 状態を変えずに捨てる | M4 |
| 3.5 | 出たイベントを後で送らない | MouseWithhold | 同上 | M4 |
| 3.6 | 区間の後は今の位置から送る | 変更なし（位置の記憶は入力の側 `hover_region.rs`） | — | M4 |
| 3.7 | SHIORI を通さない操作は変えない | 変更なし（kanade の中だけで止める） | — | M5 |
| 3.8 | 記録に残す | MouseWithhold | `mouse_time_critical` | M1 |
| 4.1 | アンカーは送る | 変更なし（`schedule/anchor.rs`） | — | K7 |
| 4.2 | post と MCP は割り込める | 変更なし（`schedule/sstp.rs` の `accepts` に足さない） | — | K8 |
| 4.3 | `nobreak` は後に再生 | 変更なし（`schedule/wait_queue.rs`） | — | K8 |
| 4.4 | 同じ名前の頼まれたイベントは送る | 変更なし（`Input::Mouse` を通らない） | — | K8 |
| 4.5 | ほかのイベントは変えない | OtherGhostRefusal | `from` が `None` なら断らない | K7・O1 |
| 5.1 | 送らず、台本を続ける | OtherGhostRefusal | `refuses_time_critical` | O1・A2 |
| 5.2 | 理由と名前 | OtherGhostRefusal・FailureReason | `OtherGhostOutcome::TimeCritical`・`"timecritical"` | O2・S1 |
| 5.3 | 区間の受け手だけを失敗にする | FailureReason | 宛先ごとの控え `PendingTag::slots` | S2 |
| 5.4 | 終了・切り替え待ちの理由を保つ | OtherGhostRefusal | `drop_reason` を先に見る | O1 |
| 5.5 | ゴーストごとに持つ | TalkProgressCell | 置き場は `KanadeConfig` ごと | A3 |
| 6.1 | パラレルの `\t` は読み捨てる | 「パラレルとの重なり」の 1・2 | — | 後に着地した側 |
| 6.2 | パラレルの始まりと終わりで変えない | TimeCriticalJudge | 主のトークの番号 | 後に着地した側 |
| 7.1 | 区間の間は載せる | StatusSource | `ExecutionSnapshot::time_critical` | T1・K1・E2 |
| 7.2 | 区間の外では載せない | StatusSource | 同上 | T1・K3・K4 |
| 7.3 | 選択と中断のイベントには載せない | ChoiceEnd・TimeCriticalJudge | スナップショットの前に終える | K5・K6 |
| 7.4 | 次の台本の最初の要求から載せない | TimeCriticalJudge | 番号の比較 | K9 |
| 7.5 | `get_status` も同じ | StatusSource | `status_query::answer` は `State::snapshot` を読む | T2・A1 |
| 8.1 | `\t` の無い台本は同じ | 全部 | 判定表の `Outside` | K10 |
| 8.2 | 既存のテストの期待値を変えない | 全部 | — | 既存のテスト |
| 8.3 | 決定論テスト | 全部 | 置き場と `State` をテストが直接書く | 表の全部 |
| 8.4 | 検査で報告しない | TimeCriticalTag・LedgerRow | `CANONICAL_ROWS` | L1・L2 |
| 8.5 | 台帳と差の表 | 「記録の更新」 | — | 文書の検査 |
| 8.6 | §8 に記録する | 「記録の更新」 | — | 文書の検査 |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| TimeCriticalTag | `decode.rs`・`model.rs` | `\t` を運搬名へ写す | 1.1, 1.6, 8.4 | — | Service |
| HeadReader | `areka-sakura/src/time_critical.rs` | 台本の先頭の `\t` を読む | 1.3 | `parse`・`timed_directive_of` (P0) | Service |
| EmptyTalkRule | `compile.rs` | `\t` だけの台本を空の表にする | 1.6 | `only_time_critical` (P0) | Service |
| TalkProgressCell | `talk_progress.rs` | 再生の進み具合の置き場 | 1.3, 1.4, 2.10, 5.5 | — | State |
| TimeCriticalCueSink | `time_critical_sink.rs` | 進み具合を書く | 1.1, 1.5, 1.7 | TalkProgressCell (P0) | Event |
| HeldNotice | `sink.rs`・`dispatcher.rs`・`scope_cue.rs` | 門が待たせたことを受け口へ伝える | 1.4 | `TalkHold::admit` (P0) | Event |
| TimeCriticalJudge | `schedule/time_critical.rs`・`types.rs`・`mod.rs`・`actor.rs` | 区間の判定 | 1.1〜1.4, 2.1〜2.10, 7.4 | TalkProgressCell・HeadReader (P0) | State |
| ChoiceEnd | `steady.rs` の `on_choice` | 選択の受理で終える | 2.3, 7.3 | TimeCriticalJudge (P0) | State |
| MouseWithhold | `schedule/time_critical.rs`・`steady.rs`・`mouse_events.rs` | マウスのイベントを止めて記録する | 3.1〜3.5, 3.8 | TimeCriticalJudge (P0) | Service |
| StatusSource | `status.rs`・`types.rs` | `Status` と `get_status` に載せる | 7.1〜7.3, 7.5 | TimeCriticalJudge (P0) | State |
| OtherGhostRefusal | `schedule/other_ghost.rs`・`actor_other_ghost.rs`・`other_ghost.rs` | 断って理由を返す | 4.5, 5.1, 5.2, 5.4 | TimeCriticalJudge (P0) | Service |
| FailureReason | `other_ghost_failure.rs`・`other_ghost_raise.rs` | 理由と名前を失敗のイベントに載せる | 5.2, 5.3 | OtherGhostOutcome (P0) | Service |
| LedgerRow | `consumer_ledger.rs` | `\t` の担当を宣言する | 8.4 | 運搬名 (P0) | State |

### 台本の読み取り

#### TimeCriticalTag

```rust
/// 裸の `\t`（タイムクリティカルセクションの始まり）を載せる汎用コマンドの運搬名。
pub const TIME_CRITICAL_TAG_CARRIER: &str = "\\t";
```

- `decode_bare` に `"t"` の腕を足し、`GenericCommand { name: TIME_CRITICAL_TAG_CARRIER, raw_args: [] }` を返す。腕には、網羅の台帳の実装済みの行が求める根拠の注釈 `// ukadoc: …#_5ct:1` を付ける（書き方は `doc/ukadoc-coverage/README.md` 3 章）。字句の表（`lexer.rs:99-102`）は変えない。`\t[注]` の `[注]` は今までどおり文字になる。
- `compile` の `GenericCommand` の腕は変えない。長さ 0 の合図になり、時刻の列は変わらない。担当の無い受け口は、`\v` と同じく読み飛ばす。
- 今まで `\t` で出ていた `raw_ignored` の `warn!` は出なくなる。

#### HeadReader

```rust
/// 再生の起点と同じ時刻に `\t` へ達する台本か（記録を出さない）。
pub fn starts_time_critical(script: &str) -> bool;

/// 合図が `\t` だけか（空の列は偽）。
pub(crate) fn only_time_critical(cues: &[Cue]) -> bool;
```

`script` に `\t` の綴りが無ければ、読まずに偽を返す。在れば `areka_parsers::sakura::parse` の列を先頭から見る。

| 命令 | 扱い |
|---|---|
| `\t` | 真を返す |
| `Text`・`SystemVar` | 偽を返す。展開すると空になる `%` の変数も文字とみなす |
| 長さが 0 より長い `Wait` | 偽を返す |
| 待つ形の時間つきの指令（`script_wait` が 0 より長いか `holds_for_release` が真） | 偽を返す |
| `End`・`Quit`・列の終わり | 偽を返す |
| ほか（`\s`・`\0`・`\n`・`\q`・`\C`・`\_w[0]`・`\![raise]` など） | 次を見る。どれも時間を使わないので、`\t` は起点と同じ時刻に来る |

同じ台本を `compile` した表で `\t` の合図の時刻が 0 になることと、この関数の答えが一致することを、H1 で突き合わせる。例外は 3 つある。`\t` だけの台本は、真を答えるが表が空なので合図が無い（トークがすぐに終わるので害は無い）。残りの 2 つは次のとおり。展開すると空になる `%` の変数と、知らせの処理まで止まる長さ 0 の `\![move]` では、合図の時刻が 0 でも偽を答える。

#### EmptyTalkRule

- `scan` は命令の走査を終え、選択待ちの区切りを足す前に `only_time_critical(&cues)` を見る。真なら合図を全部外し、strict の位置の控え（`cue_spans`）も空にする。
- その結果、`\t\e` は今と同じく空の表になり、前の台詞を消さない（1.6）。空の表のトークは `drive.rs:297-303` がすぐに終える。
- `\t` のほかに合図が 1 つでもある台本は、今までも `ClearAll` を置いていたので変わらない。`\C\t\e` は `\C` の合図があるので追記のままになる。

### 再生の側

#### TalkProgressCell

```rust
/// 最後に扱った開始の、再生の進み具合。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkProgress {
    /// 開始の門が待たせている。
    Held(TalkId),
    /// 再生を始めた。
    Begun(TalkId),
    /// 再生が `\t` に達した。
    TimeCritical(TalkId),
}

/// 進み具合の置き場（dispatcher と台本のスレッドが書き、kanade の殻が読む）。
#[derive(Debug, Clone, Default)]
pub struct TalkProgressCell(Arc<Mutex<Option<TalkProgress>>>);

impl TalkProgressCell {
    pub fn set(&self, progress: TalkProgress);
    pub fn get(&self) -> Option<TalkProgress>;
}
```

- 値の置き換えと写しだけの間、錠を持つ。毒された錠は中身を取り出して続ける。
- `KanadeConfig::talk_progress: TalkProgressCell`（既定は新品）として渡す。ゴーストの起動ごとに設定が作られるので、置き場もゴーストごとになる（5.5・2.10）。

#### TimeCriticalCueSink と HeldNotice

```rust
pub struct TimeCriticalCueSink { progress: TalkProgressCell, talk: Option<TalkId> }
impl TimeCriticalCueSink { pub fn new(progress: TalkProgressCell) -> Self; }

pub trait BootCueSink: CueSink + Send {
    // 既存の口は変えない。
    /// 開始の門がこのトークの開始を待たせた（登録された原本へ 1 回・既定は何もしない）。
    fn start_held(&mut self, _talk_id: TalkId) {}
}
```

| 呼ばれる口 | 書く値 |
|---|---|
| `start_held(t)` | `Held(t)` |
| `begin_talk(t, …)` | `Begun(t)` と、自分の番号 |
| `\t` の合図の `emit` | `TimeCritical(t)`（`debug!` で `time_critical_reached`） |

- `Clone` は持たず、`clone_box` は番号の無い新品を返す（先例 `ScriptRaiseCueSink`）。番号を受ける前に `\t` が来たら `warn!` を残して何も書かない。
- `dispatcher::on_start` は、`TalkHold::admit` が `None` を返したとき、登録された受け口の全部へ `start_held` を呼ぶ（先例 `choice_wait_dropped`・`dispatcher.rs:393-399`）。放した開始は `play` を通るので、`begin_talk` が `Begun` を書く。
- 登録は `runtime.rs:804` の `ScriptRaiseCueSink` の隣に置く。出どころでは分けない（1.7）。`script_restriction.rs` の表にも足さない。

### 運行の側

#### TimeCriticalJudge

```rust
/// 区間の判定の材料（`State` の 1 欄）。
#[derive(Debug, Default)]
pub(crate) struct TimeCritical {
    /// 殻がメッセージごとに写す、再生の進み具合。
    pub progress: Option<TalkProgress>,
    /// 先頭が `\t` の、最後に始めたトーク。
    head: Option<TalkId>,
    /// 選択の受理で区間を終えたトーク。
    ended: Option<TalkId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage { Outside, Starting, Inside }

pub(crate) fn stage(state: &State) -> Stage;
pub(super) fn note_start(state: &mut State, actions: &[Action], config: &KanadeConfig);
pub(super) fn end_on_choice(state: &mut State);
pub(super) fn withholds_mouse(state: &State, input: &MouseInput) -> bool;
```

- `stage` は「区間の判定」の表のとおりに答える純粋な関数である。中断は `State::user_break_talk` を見るので、`user_break.rs` は変えない。この控えは受理の時点で立ち、トークの完了で消える（`user_break.rs:90`・`:105-110`）。
- `note_start` は `step_with` の `choice_carry::settle` の次の行で呼ぶ（`schedule/mod.rs:238`）。一括に `Action::StartTalk` があれば、`(config.starts_time_critical)(&start.script)` が真のときだけ `head` に番号を入れ、偽なら空にする。この時点の台本は翻訳の後の最終の台本である。翻訳を待つ間は `StartTalk` が預けられていて一括に無いので、何もしない（`translate.rs:229-244`）。
- `end_on_choice` は、`stage` が `Inside` のときだけ `ended` に今のトークの番号を入れる。区間に入っていないトークには印を付けない。引き継いだ選択肢を `\t` の前に選んだ場合も、その後の `\t` で 1.1 のとおり区間が始まる。
- **遅れて届く合図で戻らない**: `ended` と `user_break_talk` を置き場より先に見る。同じトークが何度 `TimeCritical` を書いても `Outside` のままになる。
- 殻は `sync_online` の次の行で `state.time_critical.progress = config.talk_progress.get();` を行う。`StatusQuery` も `ResourceQuery` もこの後で処理されるので、`get_status` は最新の値で答える。
- `KanadeConfig::starts_time_critical: fn(&str) -> bool`（既定は常に偽）を足し、`areka-ghost/src/config.rs` が `areka_sakura::time_critical::starts_time_critical` をつなぐ。

#### ChoiceEnd

`on_choice` の受理の後、`state.snapshot_with_choice(true)`（`steady.rs:338`）の前の行で `end_on_choice` を呼ぶ。`script:` の選択肢も、`OnChoiceSelectEx` も、この後で始まる。棄却の道では呼ばない。

#### MouseWithhold

- `steady::on_mouse` の、終了の保留と切り替えの保留の守りの次に置く。`withholds_mouse` が真なら、状態を変えずに空の一括を返す。
- 後から来るパッシブモードの抑えは、この判定の隣に並ぶ。抑える語が違うので（`OnMouseDragStart`・`OnMouseDragEnd` だけ）、共通の仕組みは作らない。`steady.rs:117-119` の `SEAM` は、置く場所をこの判定の隣と書き直す。パッシブモードは `surface-restore-event` が作る。話せるかどうかの値（`OnSecondChange` の GET・NOTIFY と Reference3）は 1 つの関数から読む形にし、後に実装する側がつなぐ。
- `mouse_events.rs` に `pub(super) fn first_event_id(kind: MouseEventKind) -> &'static str` を足す。ボタンの解放は `plan_click` の 1 段目、出入りは今の 5 語の対応を使う。`on_mouse_extended` の出入りの腕もこれを使う。

記録は `target: "kanade"`・`event = "mouse_time_critical"` で、欄は `id`（イベントの名前）・`scope`・`region`・`reason`（`time_critical` か `time_critical_starting`）とする。

| 種類 | 詳しさ | 理由 |
|---|---|---|
| `OnMouseMove` | `trace!` | 回数が多い。送ったときの記録も `trace!` である（`steady.rs:139-145`） |
| `OnMouseDoubleClick`・ボタンの解放（`OnMouseUp`・`OnMouseUpEx`） | `info!` | 1 回の操作に 1 件ほどで、「クリックが効かない」と調べるときに要る。解放を送ったときの記録も `info!` である（`mouse_events.rs:86`） |
| ホイール・出入りと止まりの 5 語・ドラッグの 2 語 | `debug!` | カーソルの動きにつれて出る。ホイールと出入りを送ったときの記録も `debug!` である（`mouse_events.rs:240`） |

#### StatusSource

- `ExecutionSnapshot` に `pub time_critical: bool` を足し、`INACTIVE` では偽にする。`derive` の `timecritical` の行を、この欄から載せる形に替える。並び順は `canonical_index` が決めるので変えない。
- `State::snapshot_with_choice` は `time_critical::stage(self) == Stage::Inside` を入れる。`snapshot_without_talk` は偽を入れる。
- `OnTranslate` の要求の `Status` は、預ける時点の `State::snapshot` から作る（`translate.rs:225`）。このとき今のトークは次の台本に替わり、置き場は前の番号のままなので、`timecritical` は載らない（7.4）。

#### OtherGhostRefusal

```rust
// schedule/other_ghost.rs
/// ほかのゴーストのイベントを区間のために断るか（areka の知らせ＝`from` なしは断らない）。
pub(crate) fn refuses_time_critical(state: &State, from: Option<&Arc<str>>) -> bool;

// actor_other_ghost.rs
pub(crate) fn input_of(event: OtherGhostEvent, state: &State) -> (Input, Option<OtherGhostReply>);

// other_ghost.rs
pub enum OtherGhostOutcome {
    // 既存の 4 つは変えない。
    /// 受け手が `\t` の区間の間だった。
    TimeCritical,
}
```

- `refuses_time_critical` は、`drop_reason(state)` が無く、`from` が在り、`stage` が `Inside` のとき真になる。終了か切り替えの保留があれば偽なので、理由は今の `NotAccepted`（`notfound`）のままになる（5.4）。
- `on_event` は `drop_reason` の次にこれを見て、`info!` で `other_ghost_event_not_accepted`（`reason = "time_critical"`）を残し、何も送らない。
- 殻は `step` の前に同じ関数で答えを控え、`OtherGhostReply` に持たせる（先例は `sstp::accepts`・`actor.rs:212`）。`answer` は、控えが真なら `TimeCritical` を返し、偽なら今までどおり最初の往復から決める。判定と控えは同じ `State` を見るので食い違わない。

### ゴースト間と台帳

#### FailureReason

- `FailureReason::TimeCritical` を足し、`wire` は `"timecritical"` を返す。`reason_of` は `OtherGhostOutcome::TimeCritical` をこれに写す。
- `other_ghost_raise.rs` の `settle` では、`Status(_)` と同じ腕に入れ、名前に `receiver_sakura`（受け手の本体側名）を使う（5.2）。
- 送り手への失敗のイベントの記録 `other_ghost_failure_sent` に理由が載るので、受け手ごとの記録は足さない。

#### LedgerRow

- `CommandConsumer::TimeCritical`（runtime の外の担当）を足し、行は `(TIME_CRITICAL_TAG_CARRIER, None, TimeCritical)` とする。
- `ScriptRaise` に相乗りさせない。担当の説明は受け口ごとに書く決まりで、`\t` は SHIORI へ何も送らない。
- 本体の `runtime_tests/consumer_ledger_agreement_tests.rs` では、`ScriptRaise` と同じ「runtime の受け口が拾わない」腕へ入れる。

## 記録の更新

実装の最後に行う。この文書だけのウェーブでは触らない。網羅の台帳の `owner` と `roadmap-draft.md` の `owner_count` の登記は、実装を始めるときに行う。

| 文書 | 直す所 |
|---|---|
| `doc/ukadoc-coverage/ledger/sakura-script.toml:5539-` | `\t` の行の状態と説明 |
| `doc/ukadoc-coverage/ledger/shiori.toml:16042` | `Status` の行の「残り 5 状態の宛先」から `timecritical` を外す |
| `doc/ssp-mcp/get-status-diff-areka.md:11` と「各旗の出る条件」の行 | `timecritical` を出さない旗から外し、出る条件を書く |
| `doc/ssp-mcp/kanade-tools-diff-areka.md:16` | `\t` の最中に届いた台本は割り込む、と書く |
| `doc/COMPAT_ARCHITECTURE.md` §8 | 次の決めを、SSP で測っていないことと一緒に書く |

§8 に書く決め: 止めるイベントの範囲と記録（3.1）、先頭の `\t` の扱いと「先頭」の範囲（1.3）、順番待ちの扱い（1.4）、溜めず送り直さないこと（3.4・3.5）、アンカーを通すこと（4.1）、`OnOtherGhostTalk` などを通すこと（4.5）、`\t` だけの台本が前の台詞を消さないこと、選択と中断のイベントに載せないこと（7.3）、パラレルの `\t`（6.1）、失敗の理由の優先順（5.4）。

## Error Handling

| 起きること | 扱い |
|---|---|
| 受け口が番号を受ける前に `\t` を受けた | `warn!`（`time_critical_no_talk`）を残し、区間を始めない。台本は続く |
| 置き場の錠が毒された | 中身を取り出して続ける |
| 答えの返信端を相手が落としていた | 今の `other_ghost_reply_dropped`（`debug!`）のまま |
| dispatcher が止まり、開始の答えが書かれない | 先頭が `\t` のトークは `Starting` のままになり、マウスのイベントは止まる。このときトーク自体も終わらないので、ゴーストの終了と同じ場面である。別の守りは足さない |
| 台本のスレッドが異常終了した | `TalkDone` が来ないので（`crates/areka-actor/src/spawn.rs:212-227`）、区間も終わらず、マウスのイベントは止まったままになる。話が終わらないのは `\t` に限らない今の問題なので、専用の守りは足さない。バルーンのダブルクリックか、post・MCP の台本で抜けられる。時間で区間を切る形は、長い台詞の途中で `\t` が切れるので採らない |

## Testing Strategy

どのテストも、実際の時間・スレッドの早さ・SSP に頼らない。`State` の `time_critical.progress` か `TalkProgressCell` をテストが直接書いて、進み具合を決める。

### 単体テスト

| 番号 | テストの名前 | 確かめること | 要件 |
|---|---|---|---|
| P1 | `bare_t_becomes_the_time_critical_carrier` | `\t` が運搬名になり、印が付かない。`\t[注]` の `[注]` は文字になる | 1.1, 1.6 |
| C1 | `time_critical_cue_takes_no_time_and_keeps_other_cues` | `\t` を抜いた台本と、ほかの合図の並び・時刻・話者が同じ | 1.1, 1.6 |
| C2 | `a_script_of_only_time_critical_compiles_to_an_empty_sheet` | `\t\e`・`\t\t`・`\t\-`・`\t\*\e` が空の表になり、strict でも同じ。`\C\t\e` は空にならない | 1.6 |
| H1 | `head_reader_agrees_with_the_compiled_start_time` | HeadReader の表の各行で、答えと「`\t` の合図の時刻が 0 か」が一致する。`%` の変数の行と、知らせを待つ長さ 0 の `\![move]` の行は、偽と答えることだけを見る。`\t` だけの台本の行は、真と答えて表が空になることを見る | 1.3 |
| G1 | `sink_writes_begun_then_time_critical_for_its_own_talk` | 書く値と順。2 つ目の `\t` で変わらない。出どころが違っても同じ。複製は番号を引き継がない | 1.1, 1.5, 1.7 |
| D1 | `held_start_is_told_to_the_sinks_and_begins_after_release` | 門が待たせると `start_held` だけが 1 回、放すと `begin_talk` が来る | 1.4 |
| D2 | `next_talk_begins_after_the_old_talk_thread_has_ended` | 前のトークの受け口が落ちた後に、次の `begin_talk` が来る | 2.10 |
| K1 | `mid_script_time_critical_starts_when_reached` | `Begun` では区間でなく、`TimeCritical` で区間になる。もう 1 回書いても同じ | 1.1, 1.2, 1.5, 7.1 |
| K2 | `head_time_critical_withholds_mouse_before_and_after_playback_begins` | 置き場が空なら `Starting`、`Begun` なら `Inside`。`Status` は `Begun` から載る | 1.3 |
| K3 | `held_head_time_critical_is_not_a_section` | `Held` ではマウスを送り、`Status` に載せず、ほかのゴーストも断らない | 1.4, 7.2 |
| K4 | `section_ends_with_each_way_the_talk_ends` | 完了・選択待ちの間・時間切れ・マウス以外の返事での置き換え・`\![raise]` の台本の返事と空の返事・終了・切り替えの表 | 2.1, 2.2, 2.6〜2.10 |
| K5 | `accepted_choice_ends_the_section_before_its_event` | `OnChoiceSelectEx`・`On` で始まる ID・`script:` の 3 通り。棄却では終わらない。遅れた `TimeCritical` で戻らない | 2.3, 7.3 |
| K6 | `user_break_ends_the_section_and_a_late_mark_does_not_restart_it` | 受理の直後と `OnBalloonBreak` の `Status`。UI が断った中断では kanade に何も届かず、区間が続く | 2.4, 2.5, 7.3 |
| K7 | `anchor_and_non_mouse_events_pass_through_the_section` | アンカーの 3 通りの返事・時刻・終了・`OnOtherGhostTalk` が区間の外と同じ一括を返す | 4.1, 4.5 |
| K8 | `owned_requests_interrupt_the_section` | post と MCP の台本・`nobreak`・マウスと同じ名前の頼まれたイベント | 1.7, 4.2〜4.4 |
| K9 | `next_talk_translate_request_has_no_time_critical` | 区間のトークを置き換える台本の `OnTranslate` の `Status` | 7.4 |
| K10 | `scripts_without_time_critical_never_leave_outside` | `head` が無く置き場が `Begun` か空のとき、どの種類のマウスの入力も今までと同じ一括になる | 8.1 |
| M1 | `every_mouse_event_is_withheld_with_a_record` | `MouseEventKind` の全部（出入りの 5 語・解放のボタンと 2 回目の組）で一括が空。記録の名前・理由・詳しさ | 3.1, 3.8 |
| M2 | `withheld_release_sends_no_later_click_step` | 解放の後、`mouse_click` の控えが空で、続きが出ない | 3.2 |
| M3 | `reply_to_an_event_sent_before_the_section_still_replaces` | GET の後に区間が始まった `State` へ返事を入れる | 3.3 |
| M4 | `events_in_the_section_are_not_kept_for_later` | 区間の間の出入りの後、終わった時点で一括が空。次の `Leave` は今までどおり送る | 3.4〜3.6 |
| T1 | `time_critical_renders_between_passive_and_nouserbreak` | 欄の真偽ごとの `Status` の値 | 7.1, 7.2 |
| T2 | `status_query_includes_time_critical` | `status_query::answer` の本文 | 7.5 |
| O1 | `other_ghost_events_are_refused_only_inside_the_section` | `Inside`・`Starting`・保留つき・`from` なしの表 | 4.5, 5.1, 5.4 |
| O2 | `refused_event_answers_time_critical_once` | 返信の値と回数 | 5.2 |
| S1 | `time_critical_failure_names_the_sakura_side` | Reference0 が `timecritical`、Reference1 が本体側名 | 5.2 |
| S2 | `only_the_receiver_in_the_section_fails` | 3 つの宛先のうち 1 つだけが失敗になる | 5.3 |
| L1 | `samples_cover_exactly_the_ledger_rows`（既存） | 見本と行の一致 | 8.4 |
| L2 | `time_critical_is_a_known_tag` | `check_script` の `\0話す\tメニュー\e` で診断が 0 件 | 8.4 |

M5（3.7）は新しいテストを作らない。変更が kanade の中に閉じ、`areka-input`・`areka-seriko`・`areka-emo-text` のファイルを変えないことと、それらの既存のテストで確かめる。

### 結合テスト

| 番号 | 置き場 | 確かめること | 要件 |
|---|---|---|---|
| A1 | `tests/kanade/time_critical_test.rs` | 先頭が `\t` の返事を返す SHIORI の代役。ダブルクリックの往復の間に溜めたマウスの移動が、SHIORI に 1 件も届かない。`Begun` を書いた後の `StatusQuery` が `timecritical` を返す | 1.3, 7.5 |
| A2 | 同じ | 区間の間に届いたほかのゴーストのイベントで、SHIORI に要求が無く、返信が `TimeCritical` | 5.1 |
| A3 | 同じ | 2 つの kanade に別の置き場を渡し、片方の区間がもう片方のマウスを止めない | 5.5 |
| E1 | `tests/ghost/time_critical_e2e_test.rs` | `\0話す\w9\t続き\![raise,OnX]\e` を、刻みを手で送って再生する。`\t` の前のマウスは送られ、後は送られない。`OnX` の台本で置き換わった後は送られる | 1.1, 1.2, 2.8 |
| E2 | 同じ | 先頭が `\t` の台本で、刻みを 1 回も送らない間の `OnSecondChange` の `Status` に `timecritical` が載る | 1.3, 7.1 |

E1・E2 は `script_raise_e2e_test.rs` と同じ組み立て（`ShioriWiring::Custom`・`TickerMode::Disabled`）を使う。E2 では、`KanadeMsg::StatusQuery` の答えに `timecritical` が載るまで問い直してから、`OnSecondChange` を起こす。刻みを送らないので、1 度載った後は消えない。`begin_talk` を記録するテスト用の受け口で待つ形は使わない。その受け口は `TimeCriticalCueSink` より先に呼ばれるので（`runtime.rs:795-804`・`dispatcher.rs:436-451`）、`Begun` が書かれる前に先へ進むことがある。

### 実装のときに Windows で確かめること

`cargo test` での合格と、実機の確認（体のダブルクリックのメニューがマウスの動きで消えない）は、まだ行っていない。

| 仮の答え | 外れたら直す所 |
|---|---|
| 上の設計は、Windows で測る値に頼らない。刻みの周期が 50ms でなくても結果は変わらない | — |
| SSP でも、`\t` だけの台本は前の台詞を消さない（測っていない） | `compile.rs` の `only_time_critical` の 1 か所を外す |
| SSP でも、区間の間のアンカーは通る（測っていない） | `schedule/anchor.rs` の受理の先頭に判定を足す |

## Performance & Scalability

- kanade のメッセージ 1 件ごとに、争いのほぼ無い錠を 1 回取る。
- 台本の先頭の読みは、`\t` の綴りがある台本の開始ごとに 1 回だけ走る。

## 議論で確かめた決め

2026-12-23 の設計の議論で、開発者が次のとおり承認した。

1. **`Starting` の間の扱い**: 再生を頼んでから dispatcher が答えを書くまでの間も、マウスのイベントを止める。門が待たせる開始でも、答えが出るまでの短い間は止まる。要件 1.4 は「待っている間」の文なので、答えが出る前を含めない。止めない形にすると、溜まったマウスの移動がメニューを消す不具合（1.3）が残る。
2. **`%` の変数**: 展開すると空になる変数も文字とみなす。そのときは先頭の `\t` とみなされず、区間は最初の刻みから始まる。
3. **記録の詳しさ**: `OnMouseMove` は `trace!`、ダブルクリックとボタンの解放は `info!`、ほかは `debug!` にする。
4. **`\t` だけの台本**: 今と同じく前の台詞を消さない。
5. **MCP の `wait_user_response`**: 変えない。区間の間のマウスの操作も利用者の反応として記録に残る。
6. **台本のスレッドの異常終了**: 専用の守りを足さない（「Error Handling」の表）。
