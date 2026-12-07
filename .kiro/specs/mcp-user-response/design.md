# 設計: mcp-user-response

## Overview

**Purpose**: 利用者がゴーストへ返した応答（ゴーストが答えとして受けた選択肢・アンカーと、areka がゴーストへ渡したマウスの操作）を、エージェントが MCP のツール 1 本 `wait_user_response` で、前に読んだ続きから受け取れるようにする。必要なら新しい応答が届くまで上限の内で待つ。

**Users**: Claude Code などの MCP の利用者（エージェント）が、`sakurascript` でゴーストに問わせ（`\q[はい,script:]` など）、利用者の答えやゴーストへの合図（クリック・なで）で次の作業を決める流れに使う。

**Impact**: kanade は選択肢・アンカーを受理した時点で「受けた答え」を 1 件の副作用指示として出し、殻がそれを外へ知らせる口を持つ。入力の側（`areka-input`）はプロセスに 1 つの応答の履歴を持ち、kanade の知らせとマウスの送りの 1 か所から積む。本体の MCP の層は、履歴を読むツールと、積んだ時と期限の時だけ起きる待ちの置き場を持つ。SHIORI へ送るイベントの名前・Reference・順は変わらない。

### Goals
- 選択肢・アンカーは kanade が受理したものだけを、kanade の受理の点を一次情報として積む（受理の判定を他の層で写さない）。
- マウスの操作は `MouseWiring::send_mouse` の 1 か所で、ゴーストへ渡した同じ値から積む。
- 種別ごと 256 件・256 KiB の上限と、取りこぼしの知らせを持つ。
- 待ちは毎フレームの仕事を足さず、積んだ時と期限の時だけ UI の tick を起こす。

### Non-Goals
- サーバーからの押し出し（MCP の購読・channels）。
- 入力欄・コミュニケートボックス・マウスの出入り・ホバー・選択肢の時間切れ・バルーンの閉じの記録。
- `get_log`（`log_history.rs`）の中身と上限の変更。
- 選択肢を出すツール・エージェント向けのスキルや文書。

## Boundary Commitments

### This Spec Owns
- 応答の履歴（`areka-input` の新しいモジュール `user_response`）: 記録の型・通し番号・種別ごとの件数とバイトの上限・項目の切り詰め・取りこぼしの印・積んだ時の起こし。
- kanade の「受けた答え」の語彙と外への口（`areka-kanade` の新しいモジュール `answer`）と、受理の点（`steady.rs` の `on_choice`・`anchor.rs` の `on_anchor`）での副作用指示の発行。
- `script:` の選択肢の第 3 引数以降の「使われない引数」の警告をやめること。
- MCP ツール `wait_user_response`（定義・引数の検査・答えの書式・待ちの置き場・終了時の打ち切り）。
- サーバーの案内文の 1 文と `doc/ssp-mcp/areka-tools.md` の節。

### Out of Boundary
- 選択肢・アンカーの受理・棄却の判定そのもの（kanade の今の規則のまま。この spec は判定を変えない）。
- `\q[…,script:…]` の再生の振る舞い（SHIORI へ送らない・台本を再生する）。
- マウスの間引き・当たり判定・ドラッグの判定（入力の層の今の規則のまま）。
- `choice_script_empty` の警告の扱い（OPEN QUESTION 3）。
- MCP の中継（`areka-mcp-bridge`）の上限（30 秒）と `REPLY_WAIT`（10 秒）。
- roadmap の C36 ⑥ の行の改め（設計の確定で進行役が直す）。

### Allowed Dependencies
- 依存の向き（左が下）: `areka-kanade` → `areka-input` → `areka-session` → `areka`。`areka-mcp` は `areka-actor` だけに依存する葉のまま（履歴を知らない）。
- `areka-input` の `user_response` が使ってよいもの: 標準ライブラリ（`std::sync::Mutex`・`std::time::SystemTime`・`VecDeque`・`Arc`）、`areka_kanade` の `AcceptedAnswer`・`MouseInput`・`MouseEventKind`、`wintf` の `TickWaker`。
- kanade の `answer` は標準ライブラリだけを使う（`OnceLock`）。
- 新しい依存クレートは 0。`windows`・`windows-core`・`windows-numerics` は新しいファイルでも使わない。時刻は `SystemTime` から協定世界時を手で計算する。

### Revalidation Triggers
- `AcceptedAnswer` の形・`Action::Answered` の発行点（受理の点）が変わるとき。
- `MouseInput`・`MouseEventKind` に種別が増えるとき（記録の種別の写しを見直す）。
- 入力欄を作る spec（`inputbox-user-input`）が履歴へ種別を足すとき（種別の名前の列・上限の const の確かめ）。
- 範囲の選択肢 `\__q` が選択肢として kanade へ届くようになったとき（`range-choice-tag` が確かめる）。
- `REPLY_WAIT` が変わるとき（待つ時間の上限 `WAIT_CAP` との const の確かめ）。

## Architecture

### Existing Architecture Analysis
- 選択とアンカーは「バルーンの押下 → `choice_drain`（判断しない）→ dispatcher → kanade の `on_choice`／`on_anchor`」と流れ、受理・棄却は kanade の中だけで決まり、外へ返らない。kanade の状態機械は純粋で、副作用は `Action` として返し、殻（`actor.rs` の `execute_batch`）が実行する。
- kanade は UI 側の `areka-input` に依存できない（`areka-input` が kanade に依存する）。kanade から UI 側への既存の線（`KanadeNotice`）は、受け手の網羅の `match` が `windows` を使うファイル（`areka-session/src/ghost_session_handle.rs` の `notice_kind`）にあるので使えない。
- kanade はプロセスに 1 つの静的な値を持つ先例がある（`online::PROCESS`）。`KanadeConfig::ghost_name` は `get_active_ghost_list` と同じ値（`areka_ghost::config::listed_name`）を持つ。
- マウスの 5 種別（と範囲外の出入り）はすべて `MouseWiring::send_mouse` を通って kanade へ渡る。
- MCP のツールは UI スレッドの `drain`（Input 段）で振り分けられ、`ReplyTo` は `Send` で後から送れる。`McpLater` は残る間は毎フレーム tick を起こすので、この待ちには使わない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Balloon[balloon press] --> ChoiceDrain[choice drain]
    ChoiceDrain --> Dispatcher[ghost dispatcher]
    Dispatcher --> KanadeStep[kanade on choice and on anchor]
    KanadeStep --> AnsweredAction[Action Answered]
    AnsweredAction --> KanadeShell[kanade execute batch]
    KanadeShell --> AnswerOutlet[kanade answer outlet]
    AnswerOutlet --> History[user response history]
    CharWindow[char window pointer] --> SendMouse[MouseWiring send mouse]
    SendMouse --> KanadeMouse[kanade mouse input]
    SendMouse --> History
    History --> Waker[TickWaker wake]
    Waker --> McpDrain[mcp drain on UI thread]
    McpTool[wait user response tool] --> McpDrain
    McpDrain --> WaitTool[wait user response handler]
    WaitTool --> History
    WaitTool --> Waits[response waits]
```

**Architecture Integration**:
- 採る形: 「一次情報の点で知らせ、1 つの置き場に積み、読む側は変化の知らせで起きる」。選択とアンカーの受理は kanade の受理の点から副作用指示で出し、マウスは送りの 1 か所で積む。
- 境界: kanade は「受けた答え」という事実と外への口だけを持ち、履歴を知らない。`areka-input` は履歴を持ち、MCP を知らない。本体の MCP の層は履歴を読んで待つだけで、記録を作らない。
- 既存の形を保つもの: kanade の純粋な状態機械と殻の分け方、`choice_drain` の「判断しない」設計（触らない）、`get_log` の続き読みの形（種別・`since_id`・`max_count`）、独自ツールの足し方（`areka-tools.md` ⑹）。
- 新しい部品の理由: kanade は UI 側へ依存できないので、受理の事実を外へ出す口（関数ポインタ 1 つ）が要る。履歴はマウスと答えの両方が積めて本体から読める層（`areka-input`）に置く。待ちは毎フレーム覗く `McpLater` と分ける。
- steering との整合: 依存の向きを守る・新しい依存 0・`windows` を新しく使わない・失敗の道は記録を残す（ログ無しの失敗経路を作らない）・試験は兄弟のファイル。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 状態機械 | `areka-kanade`（既存） | 受理の点で `Action::Answered` を出し、殻が外の口へ渡す | 新しいモジュール `answer`。`OnceLock<fn>` |
| 入力の層 | `areka-input`（既存）・`wintf::TickWaker` | 応答の履歴・マウスの記録・積んだ時の起こし | 新しいモジュール `user_response` |
| MCP | `areka-mcp`（既存）・本体 `crates/areka/src/mcp` | ツールの定義・引数の検査・答え・待ち | 新しいファイル 2 つ＋兄弟の試験 |
| 時刻 | `std::time::SystemTime` | 記録の時刻（UNIX 秒）と協定世界時の文字 | 暦の計算は `areka-impl-watch/src/status.rs` の `civil` を写す（依存にしない） |

## File Structure Plan

### Directory Structure
```
crates/areka-kanade/src/
├── answer.rs                     # 新規: AcceptedAnswer・AnswerKind・外への口（install_answer_outlet／publish）
├── answer_test_support.rs        # 新規（試験だけ）: 記録する口を冪等に設置し、ゴースト名ごとに届いた答えを返す
└── schedule/
    └── steady_answer_tests.rs    # 新規: 受理で Answered が 1 件・棄却で 0 件・script: の印・アンカー

crates/areka-input/src/
├── user_response.rs              # 新規: 履歴の型・上限・切り詰め・取りこぼし・プロセスの置き場・積む口・読む口・起こし
├── user_response_tests.rs        # 新規: 上限・バイトの和・capacity==len・番号・取りこぼし・種別の写し
└── send_mouse_record_tests.rs    # 新規: send_mouse が送れた時だけ同じ値で積む・出入りは積まない

crates/areka-mcp/src/tools/
├── wait_user_response.rs         # 新規: DEFINITION・SUMMARY_JA・Args・parse・check_values・WAIT_CAP・KIND_NAMES
└── wait_user_response_tests.rs   # 新規: 詰め替え・種別の名前と負の数の検査・WAIT_CAP < REPLY_WAIT

crates/areka/src/mcp/
├── wait_user_response.rs         # 新規: 入口・照会・答えの書式・協定世界時・待ちの置き場（ResponseWaits）と覗き
└── wait_user_response_tests.rs   # 新規: 絞り込み・書式・取りこぼし・待ちの登録と覗き（時計を注入）・終了の打ち切り・暦
```

### Modified Files
- `crates/areka-kanade/src/lib.rs` — `mod answer;` と公開の再輸出（`AcceptedAnswer`・`AnswerKind`・`install_answer_outlet`）。
- `crates/areka-kanade/src/schedule/types.rs` — `Action` に変種 `Answered(AcceptedAnswer)` を 1 つ足す。**並走の `sakura-raise-directive` の持ち場**（OPEN QUESTION 1）。
- `crates/areka-kanade/src/actor.rs` — `execute_batch` に腕 `Action::Answered(a) => answer::publish(ghost, a)` と引数 `ghost: &str` を足し、呼び手 2 か所（`drive_translating` は `&config.ghost_name`、試験の入口 `execute_actions` は `""`）を直す。**並走の `sakura-raise-directive` の持ち場**（OPEN QUESTION 1）。
- `crates/areka-kanade/src/schedule/steady.rs` — `on_choice` の受理の腕の各返し（`Script`・`Named`・`Canonical`）の一括の末尾に `Action::Answered` を足す。`#[cfg(test)]` の兄弟の宣言を 1 つ足す。
- `crates/areka-kanade/src/schedule/anchor.rs` — `on_anchor` の受理の一括の末尾に `Action::Answered` を足す。
- `crates/areka-kanade/src/schedule/steady_choice_script.rs` — `choice_script_unused_args` の警告と、それを述べる doc の行を消す。
- kanade の既存の試験（`steady_choice_tests.rs`・`steady_choice_script_tests.rs`・`steady_choice_timeout_tests.rs`・`anchor_step_tests.rs` ほか、受理の一括を `[...]` の形で丸ごと照合するもの）— 末尾の `Action::Answered` を照合に足す。`choice_script_unused_args` を 1 件と見る試験（`steady_choice_script_tests.rs` の 238 行付近）は「出ない」へ改める。`Action` を網羅の `match` で読む試験（`post_settle_idle_tests.rs`・`post_settle_shutdown_tests.rs`・`translate_path_tests.rs`）に腕を 1 つ足す。
- `crates/areka-kanade/src/actor_tests.rs` — 殻の試験を 1 本足す（`execute_actions` に `Answered` を渡すと口へ届き、`last_reply` は変わらない）。
- `crates/areka-input/src/lib.rs` — `pub mod user_response;`・`MouseWiring` に欄 `ghost: Arc<str>`（`new`／`with_clock` は空の名）・`send_mouse` が送れた後に `user_response::push_mouse(&self.ghost, input_copy)` を呼ぶ・`wire_mouse_input(world, sender, ghost: Arc<str>)` へ引数を足し、中で `user_response::connect_kanade()` を呼ぶ・兄弟の試験の宣言。
- `wire_mouse_input` の呼び手の試験（`crates/areka-input/src/{char_pointer_tests.rs, seat_route_tests.rs, seat_route_forget_tests.rs, seat_route_pair_tests.rs}`・`crates/areka-session/src/ghost_seats_pair_input_test_support.rs`）— 引数に名を足す（空でよい）。
- `crates/areka-session/src/ghost_session_runtime.rs` — `wire_mouse_input` に `areka_ghost::config::listed_ghost_name(runtime.mount())` を渡す（1 行）。
- `crates/areka-ghost/src/config.rs` — `listed_ghost_name` を `pub` にする（1 語）。
- `crates/areka-mcp/src/tools/mod.rs` — `pub mod wait_user_response;`・`ToolCall::WaitUserResponse(Args)` と `name()` の腕・`OWN_TABLE` を 3 行へ・`check_values` の腕。
- `crates/areka-mcp/src/tools/tools_own_tests.rs`・`tools_own_socket_tests.rs` — 本数 13・13 本目の名前・案内文の字の比べ（`FOUR_SENTENCES` を 5 文へ）。
- `crates/areka-mcp/src/handler.rs` — `INSTRUCTIONS` に 1 文足す。
- `crates/areka/src/mcp/mod.rs` — `mod wait_user_response;`・`install` で `ResponseWaits` を置く・`close` で外す・`drain` の末尾で `wait_user_response::poll(world)`・`dispatch` の腕。
- `doc/ssp-mcp/areka-tools.md` — 冒頭の本数と節 ⑼ `wait_user_response` を足す。
- `.kiro/steering/structure.md` — 「本番のツールは 11 本」を 13 本へ、`areka-input` のモジュールに `user_response` を足す。

**`windows` の確かめ**: 上の変更・新規のファイルはどれも `windows`・`windows-core`・`windows-numerics` を使っていない（語の境界で `windows::` を grep して 0 件。`areka-input` の `seat_windows` は `areka_placement` のモジュール名）。`Cargo.toml`・`Cargo.lock`・`crates/pilot`・`areka-runtime`・`log_history.rs`・`draw_metrics.rs` には触れない。`choice_drain.rs`・`click.rs`・`drag.rs`・`wheel.rs`・`char_watch.rs` も触れない（積む所が `send_mouse` と kanade の受理の点に集まるため）。

## System Flows

### 選択肢の答えが履歴に載るまで

```mermaid
sequenceDiagram
    participant UI as balloon and choice drain
    participant D as ghost dispatcher
    participant K as kanade step
    participant S as kanade shell
    participant H as user response history
    participant W as mcp waits on UI thread
    UI->>D: Choice input
    D->>K: KanadeMsg Choice
    alt rejected
        K-->>S: no actions
    else accepted
        K-->>S: ShioriRequest or ResolveChoice then Answered
        S->>S: send to SHIORI first
        S->>H: publish answer with ghost name
        H->>W: TickWaker wake if a waiter reads this kind
    end
```

- 受理の一括では `Action::Answered` を**末尾**に置く。殻は一括を順に実行するので、SHIORI への GET（または `ResolveChoice`・`StartTalk`）を出した後に積む＝積むことで SHIORI へ送る時点を遅らせない。
- その裏返しとして、SHIORI へ送る選択（`Named`・`Canonical`）とアンカーは、SHIORI の同期の往復が済んでから履歴に載る。SHIORI が遅いと、エージェントに答えが届くのも遅れる（SHIORI へ送る時点を先にする決まりの方を守る）。
- 棄却は今のとおり「状態不変・`Action` 無し」で、`Answered` も出ない。非定常の相での棄却（`schedule/mod.rs`）も同じ。

### 待ちの状態

```mermaid
stateDiagram-v2
    [*] --> Evaluate: tool call on UI thread
    Evaluate --> Answered: matching records exist or wait is zero
    Evaluate --> Waiting: no matching records
    Waiting --> Evaluate: history pushed a watched kind
    Waiting --> Answered: deadline passed with no records
    Waiting --> Dropped: mcp close on shutdown
    Answered --> [*]
    Dropped --> [*]
```

- 登録は「起こす種別の集合を先に入れてから照会する」順で行い、照会と積みの間の取りこぼし（起こされない待ち）を作らない。
- 待っている間、他の理由で回った tick では、置き場が空かの確かめ・最新番号の比べ・最も早い期限の比べだけをし、確保をしない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 選択肢の記録 | KanadeAnswer・ResponseHistory | `Action::Answered`・`push_answer` | 選択肢の流れ |
| 1.2 | アンカーの記録 | KanadeAnswer・ResponseHistory | `on_anchor` の受理の一括 | 選択肢の流れ |
| 1.3 | `script:` の印 | KanadeAnswer | `AcceptedAnswer::to_ghost = false`（`plan_cascade` が `Script`） | — |
| 1.4 | 送られる選択の印 | KanadeAnswer | `to_ghost = true` | — |
| 1.5 | 出どころによらず全部 | KanadeAnswer | 受理の点は出どころを見ない | — |
| 1.6 | 受けなかった押下は積まない | KanadeAnswer | 棄却の道は `Action` 無し | 選択肢の流れ |
| 2.1 | `script:` 空は SHIORI へ送らず記録だけ | KanadeAnswer | 既存の `Script` の腕＋末尾の `Answered` | — |
| 2.2 | `script:` 台本は再生して記録 | KanadeAnswer | `[ResolveChoice, StartTalk, Answered]` | — |
| 2.3 | 第 3 引数以降を記録 | KanadeAnswer・ResponseHistory | `AcceptedAnswer::references` | — |
| 2.4 | `script:` の扱いを保つ | KanadeAnswer | 既存の段列を変えない | — |
| 2.5 | アンカーに `script:` を設けない | KanadeAnswer | アンカーは常に `to_ghost = true` | — |
| 2.6 | 使われない引数の警告をやめる | ChoiceScriptWarn | `steady_choice_script::begin` | — |
| 3.1 | クリックの記録 | MouseRecorder | `send_mouse` → `push_mouse`（`ButtonUp`） | — |
| 3.2 | ダブルクリック | MouseRecorder | `DoubleClick`（右は預かりの送りも同じ口） | — |
| 3.3 | ホイール | MouseRecorder | `Wheel` | — |
| 3.4 | ドラッグ | MouseRecorder | `DragStart`／`DragEnd` | — |
| 3.5 | 移動 | MouseRecorder | `Move`（判定しない） | — |
| 3.6 | 渡さなかった操作は積まない | MouseRecorder | 送れた時だけ積む・送る前に落ちた操作は `send_mouse` に来ない | — |
| 3.7 | SHIORI の進み具合によらず積む | MouseRecorder | kanade へ渡した時点で積む | — |
| 3.8 | 値の一致 | MouseRecorder | 送った `MouseInput` の写しを積む | — |
| 4.1 | ツール 1 本 | WaitToolDef・WaitToolHandler | `OWN_TABLE` の 3 行目 | — |
| 4.2 | 通し番号 | ResponseHistory | `last_id`（全種別で 1 本・使い回さない） | — |
| 4.3 | `since_id` の続き | WaitToolHandler | `snapshot(kinds, since)` | — |
| 4.4 | 省略で全部 | WaitToolHandler | `since = 0` | — |
| 4.5 | 種別の絞り込み | WaitToolDef・WaitToolHandler | `kinds`（空・省略は全種別） | — |
| 4.6 | ゴースト名の解決 | WaitToolHandler | `resolve(.., Omitted::Reject)`＋`listed_value` | — |
| 4.7 | 最大件数 | WaitToolHandler | 新しい側から N 件を古い順 | — |
| 4.8 | 記録の項目と時刻 | WaitToolHandler | `render`・`utc_text` | — |
| 4.9 | 最新番号を返す | WaitToolHandler | 見出し行 `latest_id=` | — |
| 4.10 | 0 件は誤りにしない | WaitToolHandler | `(no responses)` | — |
| 4.11 | 1 件 1 行 | WaitToolHandler | 文字列の値は引用し改行を逃がす | — |
| 5.1 | 既にあれば即返す | WaitToolHandler | 登録前の照会 | 待ちの状態 |
| 5.2 | 無ければ保留 | ResponseWaits | 置き場へ登録 | 待ちの状態 |
| 5.3 | 積まれたら返す | ResponseHistory・ResponseWaits | 積んだ時の起こし → `poll` | 待ちの状態 |
| 5.4 | 期限で空を返す | ResponseWaits | `wake_after`・期限の比べ | 待ちの状態 |
| 5.5 | 上限に丸める | WaitToolDef | `WAIT_CAP = 8 秒` | — |
| 5.6 | 0 は即返す | WaitToolHandler | `wait_ms = 0` | — |
| 5.7 | 再生を止めない | ResponseWaits | UI スレッドで待たない（登録して返る） | — |
| 5.8 | 毎フレームの仕事をしない | ResponseHistory・ResponseWaits | 種別の集合で起こし・`wake_after` | 待ちの状態 |
| 5.9 | 終了で打ち切り | ResponseWaits | `mcp::close` が置き場を外す | 待ちの状態 |
| 5.10 | 省略は上限まで待つ | WaitToolDef | `wait_ms` 省略＝`WAIT_CAP` | — |
| 6.1 | イベントの名・Reference・順を保つ | KanadeAnswer | `Answered` は SHIORI の呼び出しを作らない | 選択肢の流れ |
| 6.2 | クリック待ちを作らない | KanadeAnswer・ResponseWaits | 再生層に触れない | — |
| 6.3 | 表示時間・閉じ方を変えない | KanadeAnswer | 選択待ちの帳簿・期限に触れない | — |
| 6.4 | 送る時点を遅らせない | KanadeAnswer・MouseRecorder | 一括の末尾・送った後に積む | 選択肢の流れ |
| 7.1 | 種別ごと 256 件 | ResponseHistory | `PER_KIND_CAP` | — |
| 7.2 | 種別ごと 256 KiB | ResponseHistory | `PER_KIND_BYTE_CAP`・`bytes[kind]`・const の確かめ | — |
| 7.3 | 1 項目 1,024 字 | ResponseHistory | `fit_text` | — |
| 7.4 | 取りこぼしの知らせ | ResponseHistory・WaitToolHandler | `dropped_through[kind]`・`missed` | — |
| 7.5 | メモリだけ | ResponseHistory | 書き出さない・記録の中身を tracing に出さない | — |
| 7.6 | 移動が他を押し出さない | ResponseHistory | 種別ごとの列と上限 | — |
| 8.1 | 知らない種別は誤り | WaitToolDef | `check_values` | — |
| 8.2 | 負の数は誤り | WaitToolDef | `check_values` | — |
| 8.3 | 動いていない名は誤り | WaitToolHandler | `resolve` の `CANNOT_FIND` | — |
| 8.4 | ゴースト 0 体でも受ける | WaitToolHandler | 履歴はゴーストの外 | — |
| 9.1 | ツールの説明 | WaitToolDef | `DEFINITION` の `description` | — |
| 9.2 | 案内文 | McpInstructions | `INSTRUCTIONS` の 1 文 | — |
| 9.3 | 文書の節 | ArekaToolsDoc | `areka-tools.md` ⑼ | — |
| 9.4 | 名前を重ねない | WaitToolDef | `tools_own_tests.rs` の重複 0 の検査 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| KanadeAnswer | kanade（状態機械と殻） | 受理の点で受けた答えを副作用指示で出し、殻が外の口へ渡す | 1.1–1.6, 2.1–2.5, 6.1–6.4 | `on_choice`・`on_anchor`（P0）・`execute_batch`（P0） | Service, Event |
| ChoiceScriptWarn | kanade | 使われない引数の警告をやめる | 2.6 | `steady_choice_script::begin`（P2） | — |
| ResponseHistory | 入力の層 | 応答の履歴・上限・取りこぼし・起こし | 1.1–1.2, 2.3, 4.2, 5.3, 5.8, 7.1–7.6 | `AcceptedAnswer`・`MouseInput`（P0）・`TickWaker`（P1） | Service, State |
| MouseRecorder | 入力の層 | 送れたマウスの操作を同じ値で積む | 3.1–3.8, 6.4 | `MouseWiring::send_mouse`（P0）・ResponseHistory（P0） | Service |
| WaitToolDef | `areka-mcp` | ツールの定義・引数・検査・上限 | 4.1, 4.5, 5.5, 5.10, 8.1, 8.2, 9.1, 9.4 | `OWN_TABLE`・`check_values`（P0） | API |
| WaitToolHandler | 本体の MCP の層 | 照会・答えの書式・時刻 | 4.3–4.11, 5.1, 5.6, 8.3, 8.4 | ResponseHistory（P0）・`resolve`（P0） | Service |
| ResponseWaits | 本体の MCP の層 | 待ちの置き場・覗き・終了の打ち切り | 5.2–5.4, 5.7–5.9 | `TickWaker`（P0）・`mcp::close`（P0） | State |
| McpInstructions・ArekaToolsDoc | 文書 | 案内文と文書の節 | 9.2, 9.3 | — | — |

### kanade

#### KanadeAnswer

| Field | Detail |
|-------|--------|
| Intent | 選択肢・アンカーを受理した点で「受けた答え」を 1 件出し、殻が外の口へ渡す |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 2.1, 2.2, 2.3, 2.4, 2.5, 6.1, 6.2, 6.3, 6.4 |

**Responsibilities & Constraints**
- 受理の判定は今の規則のまま（`on_choice` の 4 つの棄却・非定常の棄却・`on_anchor` の非定常の棄却）。この部品は受理の腕に `Action::Answered` を 1 件足すだけで、判定を写さない。
- `to_ghost` は `plan_cascade` の結論（`Script` なら偽）から決め、`"script:"` の綴りを他の層に持たない。アンカーは常に真。
- `Answered` は受理の一括の**末尾**に置く。SHIORI の呼び出し・`ResolveChoice`・`StartTalk` の順と中身は変えない。
- 殻は `Answered` を実行するとき `KanadeConfig::ghost_name`（一覧の値）を添えて外の口へ渡す。口が無ければ何もしない（`trace!` 1 件）。

**Dependencies**
- Inbound: `schedule::steady::on_choice`・`schedule::anchor::on_anchor` — 受理の腕（P0）
- Outbound: `answer::publish` → 入力の層が設置した関数（P0）
- External: なし

**Contracts**: Service [x] / Event [x]

##### Service Interface
```rust
// crates/areka-kanade/src/answer.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerKind { Choice, Anchor }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedAnswer {
    pub kind: AnswerKind,
    pub id: String,
    /// 選択肢のラベル、またはアンカーの範囲の文字。
    pub text: String,
    pub references: Vec<String>,
    pub scope: u32,
    /// SHIORI へイベントを送る答えか（`script:` の選択肢だけが偽）。
    pub to_ghost: bool,
}

pub type AnswerOutlet = fn(ghost: &str, answer: AcceptedAnswer);

/// 外の口を 1 度だけ設置する。2 度目以降は何もせず false。
pub fn install_answer_outlet(outlet: AnswerOutlet) -> bool;

pub(crate) fn publish(ghost: &str, answer: AcceptedAnswer);

// crates/areka-kanade/src/schedule/types.rs（Action の変種を 1 つ足す）
//     Answered(crate::answer::AcceptedAnswer),
```
- Preconditions: `publish` は殻の `execute_batch` からだけ呼ばれる。
- Postconditions: 受理 1 回につき `Answered` はちょうど 1 件。棄却では 0 件。
- Invariants: `Answered` は SHIORI への呼び出し・トーク・選択待ちの帳簿・`last_reply` に影響しない。

##### Event Contract
- Published events: `AcceptedAnswer`（ゴースト名つき）を設置された関数へ同期で渡す。
- Ordering / delivery guarantees: 同じ kanade の中では受理の順。口が未設置なら捨てる（記録は `trace!`）。届け先は呼ばれた場で積むだけで、kanade のスレッドを長く止めない（排他 1 回）。

**Implementation Notes**
- Integration: `on_choice` の `Script` の腕は `[ResolveChoice, StartTalk?, Answered]`、`Named`／`Canonical` は `[ShioriRequest, Answered]`、`on_anchor` は `[ShioriRequest, Answered]`。`AcceptedAnswer` は入力が帳簿や GET へ移る前に `id`・`label`・`references` を写して作る（受理 1 回の確保）。
- Validation: 新しい試験 `steady_answer_tests.rs`。既存の一括の照合を末尾の `Answered` 込みに改める。
- Risks: `types.rs`・`actor.rs` は同じウェーブの `sakura-raise-directive` の持ち場（OPEN QUESTION 1）。

#### ChoiceScriptWarn（summary）
- `steady_choice_script::begin` の `choice_script_unused_args` の `warn!` と、その doc の行を消す。`choice_script_empty` と `choice_script_started` は残す。試験は「引数つきでも `choice_script_unused_args` は出ない」へ改める。（2.6）

### 入力の層

#### ResponseHistory

| Field | Detail |
|-------|--------|
| Intent | プロセスに 1 つの応答の履歴。上限・切り詰め・取りこぼしの印・積んだ時の起こしを持つ |
| Requirements | 1.1, 1.2, 2.3, 4.2, 5.3, 5.8, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 |

**Responsibilities & Constraints**
- 置き場は `static STORE: Mutex<ResponseHistory>`。毒された排他は中身を取り出して続ける（パニックしない）。読みは排他の中で `Arc` を写すだけにし、深い複製と書式は排他の外。
- 積む入口は `push_answer`（kanade の外の口として設置する関数）と `push_mouse` の 2 つだけ。どちらも記録を作る所で `fit_text` を当て、ゴースト名は `Arc<str>` で持つ。
- 通し番号 `last_id` は全種別で 1 本、1 から 1 ずつ増え、減らず使い回さない。捨てても進めない。
- 種別ごとの列 `VecDeque<Arc<ResponseRecord>>` と、種別ごとのバイトの和 `bytes`、種別ごとの「捨てた最大の番号」`dropped_through` を持つ。積んでから、`len > PER_KIND_CAP || bytes > PER_KIND_BYTE_CAP` の間、同じ種別の先頭を捨てる（tracing を呼ばない・`None` は抜ける）。
- 数えるバイトは文字列の項目（ゴースト名・ID・テキスト・各引数・当たり判定の名）の UTF-8 の長さの和。番号・時刻・座標など大きさが決まった部分は数えない。
- 起こす種別の集合 `wake_kinds` を持ち、積んだ記録の種別が含まれるときだけ、排他を外してから `TickWaker::new().wake()` を呼ぶ。待ちが無い（集合が空）間は起こさない。
- 中身をファイル・ログへ書かない。

**Dependencies**
- Inbound: kanade の外の口（P0）・MouseRecorder（P0）・WaitToolHandler／ResponseWaits（P0）
- Outbound: `wintf::ecs::world::TickWaker`（P1）
- External: なし

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// crates/areka-input/src/user_response.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseKind { Choice, Anchor, Click, DoubleClick, Wheel, Drag, Move }

impl ResponseKind {
    pub const ALL: [ResponseKind; 7];
    /// 答えと引数に使う名前（choice, anchor, click, double_click, wheel, drag, move）。
    pub fn name(self) -> &'static str;
    pub fn from_name(name: &str) -> Option<ResponseKind>;
}

/// 種別の集合（空は「どれも」でなく空）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KindSet(u8);

#[derive(Debug, PartialEq, Eq)]
pub enum ResponseBody {
    Answer(areka_kanade::AcceptedAnswer),
    /// 出入り（Hover）は積まない。
    Mouse(areka_kanade::MouseInput),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResponseRecord {
    pub id: u64,
    pub at_unix_secs: u64,
    pub ghost: std::sync::Arc<str>,
    pub body: ResponseBody,
    /// 記録に残さなかった引数の数（引数の数の上限を超えた分）。
    pub dropped_references: usize,
}

impl ResponseRecord { pub fn kind(&self) -> ResponseKind; }

pub struct Snapshot {
    pub latest_id: u64,
    /// 選んだ種別の `since_id` より後の記録（番号の昇順）。
    pub records: Vec<std::sync::Arc<ResponseRecord>>,
    /// 選んだ種別のどれかで `since_id` より後の記録を捨てたことがある。
    pub missed: bool,
}

pub const PER_KIND_CAP: usize = 256;
pub const PER_KIND_BYTE_CAP: usize = 256 * 1024;
pub const TEXT_CAP_CHARS: usize = 1024;
pub const TRUNCATED_SUFFIX: &str = " ...(truncated)";
pub const REFERENCES_CAP: usize = 32;

/// 1,024 字に切って印を付け、確保を縮める（冪等）。
pub fn fit_text(text: &mut String);

/// kanade の外の口へ push_answer を設置する（2 度目以降は何もしない）。
pub fn connect_kanade();
/// kanade の外の口として設置する関数。
pub fn push_answer(ghost: &str, answer: areka_kanade::AcceptedAnswer);
/// 送れたマウスの操作を積む。Hover は捨てる。
pub fn push_mouse(ghost: &std::sync::Arc<str>, input: areka_kanade::MouseInput);
pub fn snapshot(kinds: KindSet, since_id: u64) -> Snapshot;
pub fn latest_id() -> u64;
pub fn set_wake_kinds(kinds: KindSet);

/// 置き場の型（試験は直に作る）。
pub struct ResponseHistory { /* last_id, lanes: [Lane; 7], wake_kinds */ }
impl ResponseHistory {
    pub fn new() -> Self;
    pub fn push(&mut self, ghost: std::sync::Arc<str>, body: ResponseBody, at_unix_secs: u64) -> PushResult;
    pub fn snapshot(&self, kinds: KindSet, since_id: u64) -> Snapshot;
}
pub struct PushResult { pub id: u64, pub wake: bool }
```
- Preconditions: なし（どのスレッドからでも呼べる）。
- Postconditions: `push` の後、積んだばかりの記録は必ず残り、種別ごとに件数とバイトの両方が上限の内。
- Invariants: `bytes[k]` は列 `k` の記録の数えたバイトの和に等しい。残す文字列の項目は `capacity() == len()`。`const _: () = assert!((3 + REFERENCES_CAP) * (TEXT_CAP_CHARS * 4 + TRUNCATED_SUFFIX.len()) <= PER_KIND_BYTE_CAP);`（答えの最大の 1 件＝ゴースト名・ID・テキスト＋引数 32 個が上限に収まる。マウスは 2 項目）。

##### State Management
- State model: `last_id: u64`・`lanes: [Lane { records: VecDeque<Arc<ResponseRecord>>, bytes: usize, dropped_through: u64 }; 7]`・`wake_kinds: KindSet`。
- Persistence & consistency: メモリだけ。プロセスを終えたら捨てる。
- Concurrency strategy: `Mutex` 1 つ。積むのは kanade のスレッド（答え）と UI スレッド（マウス）、読むのは UI スレッド。起こしは排他の外。

**Implementation Notes**
- Integration: 時刻は積む時に `SystemTime::now()` から UNIX 秒（エポック前は 0）。引数が `REFERENCES_CAP` を超えたら先頭から 32 個を残し、残さなかった数を `dropped_references` に入れる（OPEN QUESTION 2）。
- Validation: `user_response_tests.rs`（上限の両方・1 回で複数件捨てる・積むたびに数え直した和と `bytes` が等しい・`capacity() == len()`・`fit_text` の冪等と 1,024 字ちょうど・番号が使い回されない・`missed` が読んだ種別だけを見る・`wake` が集合に従う）。
- Risks: プロセスに 1 つの状態なので、他の試験の積みが混ざる。試験は型を直に作って確かめ、置き場の関数を通す試験は固有のゴースト名で自分の記録だけを見る。

#### MouseRecorder

| Field | Detail |
|-------|--------|
| Intent | `send_mouse` が kanade へ送れた操作を、送った値の写しで履歴に積む |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 6.4 |

**Responsibilities & Constraints**
- `MouseWiring` に欄 `ghost: Arc<str>`（`fit_text` 済みの一覧の値）を持つ。`wire_mouse_input(world, sender, ghost)` が入れ、`new`／`with_clock` は空の名で作る（既存の試験の構築子を変えない）。
- `send_mouse` は送る前に `MouseInput` を写し、送れたときだけ `push_mouse` を呼ぶ。送れなければ今のとおり `warn!` だけで積まない。出入り（`Hover`）は `push_mouse` が捨てる。
- 記録の値は送った `MouseInput` と同じ。違うのは当たり判定の名が 1,024 字を超えるときの切り詰め（7.3）だけ。
- 種別の写し: `ButtonUp` → click（`second_of_double` を含む）・`DoubleClick` → double_click・`Wheel` → wheel・`DragStart`／`DragEnd` → drag・`Move` → move。
- 送る前に入力の層が落とす操作（他の窓で離した・ドラッグだった・間引き）は `send_mouse` に来ないので積まれない。右ダブルクリックの預かりの送り（`send_pending_right_double_click`）も同じ口を通る。
- `wire_mouse_input` は `user_response::connect_kanade()` も呼ぶ（冪等。ゴーストの起動ごとに呼ばれる結線の口）。

**Dependencies**
- Inbound: クリック・ダブルクリック・ホイール・ドラッグ・移動の送り手（P0）
- Outbound: ResponseHistory（P0）
- External: なし

**Contracts**: Service [x]

**Implementation Notes**
- Integration: `crates/areka-session/src/ghost_session_runtime.rs` が `areka_ghost::config::listed_ghost_name(runtime.mount())` を渡す（kanade の `ghost_name` と同じ作り・同じ時点）。
- Validation: `send_mouse_record_tests.rs`（送れたら同じ値・送れなければ積まない・出入りは積まない・名が載る）。`windows` を使わない支え（`RegionSource::Mock`・閉じた受け口）で組む。
- Risks: 移動の記録は確保を伴う（移動 1 件につき当たり判定の名の写しと `Arc` 1 つ）。間引きで 1 秒に最大 10 件、利用者が動かしている間だけ。待機の毎フレームには乗らない。

### MCP

#### WaitToolDef

| Field | Detail |
|-------|--------|
| Intent | `wait_user_response` の定義・引数の型・検査・待つ時間の上限 |
| Requirements | 4.1, 4.5, 5.5, 5.10, 8.1, 8.2, 9.1, 9.4 |

**Contracts**: API [x]

##### API Contract

| 引数 | 型 | 省略時 | 検査（`check_values`） |
|------|----|--------|------------------------|
| `kinds` | string の配列 | 全種別（空の配列も全種別） | 名前が `choice`・`anchor`・`click`・`double_click`・`wheel`・`drag`・`move` のどれでもなければ誤り（受け付ける名を示す） |
| `ghost_name` | string | 全ゴースト | — |
| `since_id` | integer | 0 | 負は誤り |
| `max_count` | integer | 絞らない | 負は誤り |
| `wait_ms` | integer | `WAIT_CAP` | 負は誤り。`WAIT_CAP` を超える値は丸める |

```rust
// crates/areka-mcp/src/tools/wait_user_response.rs
pub const WAIT_CAP: std::time::Duration = std::time::Duration::from_secs(8);
const _: () = assert!(WAIT_CAP.as_millis() + 2_000 <= super::REPLY_WAIT.as_millis());
pub const KIND_NAMES: [&str; 7] = ["choice", "anchor", "click", "double_click", "wheel", "drag", "move"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub kinds: Vec<String>,
    pub ghost_name: Option<String>,
    pub since_id: Option<i64>,
    pub max_count: Option<i64>,
    pub wait_ms: Option<i64>,
}
pub(super) const DEFINITION: &str; // 名前・説明・inputSchema
pub(super) const SUMMARY_JA: &str;
pub(super) fn parse(args: &serde_json::Map<String, serde_json::Value>) -> super::ToolCall;
pub(super) fn check_values(args: &serde_json::Map<String, serde_json::Value>) -> Result<(), String>;
```
- 誤りは `check_values` の `Err` で返し、既存の独自ツールと同じく `-32602` の引数の誤りになる。
- `description` には、areka 独自であること・読める種別・`since_id` の続き読み・`wait_ms` の既定と上限（8 秒）・`\q[タイトル,script:]` でゴーストへ送らずに答えだけ受け取れること・時刻が協定世界時（`get_log` は現地時刻）であることを書く。
- `KIND_NAMES` と `ResponseKind::name` の一致は本体の試験で確かめる（`areka-mcp` は履歴を知らない葉のため）。

#### WaitToolHandler

| Field | Detail |
|-------|--------|
| Intent | 照会して答えを書く。条件に合う記録が無く待つ指定があれば ResponseWaits へ預ける |
| Requirements | 4.3, 4.4, 4.6, 4.7, 4.8, 4.9, 4.10, 4.11, 5.1, 5.6, 8.3, 8.4 |

**Responsibilities & Constraints**
- 振り分けは `get_log` と同じく `resolved!` を使わない。`ghost_name` があれば `resolve(actives, Some(name), Omitted::Reject)` で解き、誤りはその場で `NG:`。解けた名は `listed_value` に `fit_text` を当てて照合に使う（記録の名と同じ切り方）。
- 照会: `snapshot(kinds, since)` → ゴースト名で残す → 「合う記録がある」かを決める → `max_count` で新しい側から N 件（古い順）。`max_count = 0` は記録 0 件で、合う記録があれば待たずに返す。
- `wait_ms = 0` か合う記録があれば即返す。それ以外は ResponseWaits へ預けて返る（UI スレッドで待たない）。

##### Service Interface
```rust
// crates/areka/src/mcp/wait_user_response.rs
pub(super) fn handle(world: &mut World, actives: &[ActiveGhost], args: Args, reply: ReplyTo);
/// 純粋な答え（照会の結果から書式まで）。合う記録が無ければ None。
fn answer(snapshot: Snapshot, query: &Query) -> Option<String>;
/// 合う記録が無いときの答え（期限・待たない指定）。
fn empty_answer(latest_id: u64, missed: bool) -> String;
fn render(record: &ResponseRecord) -> String;
/// UNIX 秒 → `YYYY-MM-DDTHH:MM:SSZ`。
fn utc_text(secs: u64) -> String;

struct Query { kinds: KindSet, ghost: Option<String>, since_id: u64, max_count: Option<usize> }
```

**答えの書式**（行の区切りは `\r\n`）:
```
latest_id=<最新の番号> missed=<true|false>
#<番号> <YYYY-MM-DDTHH:MM:SSZ> [<種別>] <ゴースト名> : <項目>
```
- 記録が無いときは 2 行目以降が `(no responses)` の 1 行。
- 項目（文字列の値は `"` で囲み、`\`・`"`・CR・LF・TAB を `\\`・`\"`・`\r`・`\n`・`\t` に逃がす＝1 件はいつも 1 行）:
  - choice／anchor: `scope=<n> to_ghost=<true|false> id="…" text="…" refs=["…","…"]`（引数を残さなかった数があれば ` refs_truncated=<n>`）
  - click: `scope=<n> x=<x> y=<y> button=<left|right|middle|x1|x2> region=<"…"|none> second_of_double=<true|false>`
  - double_click: `scope=<n> x=<x> y=<y> button=<left|right> region=<"…"|none>`
  - wheel: `scope=<n> x=<x> y=<y> delta=<d> region=<"…"|none>`
  - drag: `scope=<n> x=<x> y=<y> edge=<start|end>`
  - move: `scope=<n> x=<x> y=<y> region=<"…"|none>`
- `latest_id` はその時点の履歴の最新番号（全種別・全ゴースト）。`missed` は Snapshot の印（読んだ種別に限る。ゴースト名では分けない）。

**Implementation Notes**
- Integration: `dispatch` の腕 `ToolCall::WaitUserResponse(args) => wait_user_response::handle(world, actives, args, reply)`。
- Validation: `wait_user_response_tests.rs`（種別・ゴースト・`since_id`・`max_count` の絞り込み・書式の逐語・逃がし・`missed`・動いていない名の誤り・ゴースト 0 体で全件・暦〔1970-01-01・2000-02-29・2100-03-01 の前後・2038 年の後〕）。
- Risks: `max_count` で切った古い側は `latest_id` を次の `since_id` に使うと読み飛ばす。説明と文書に書く。

#### ResponseWaits

| Field | Detail |
|-------|--------|
| Intent | 待ちの置き場。積んだ時と期限の時だけ起こされ、覗いて答える |
| Requirements | 5.2, 5.3, 5.4, 5.7, 5.8, 5.9 |

**Responsibilities & Constraints**
- World の NonSend `ResponseWaits(Vec<Waiter>)`。`mcp::install` が置き、`mcp::close` が外す（預かった `ReplyTo` が落ちて "areka is shutting down" になる）。外したら `set_wake_kinds(空)`。
- 登録: 起こす集合へ自分の種別を足して `set_wake_kinds` → 照会 → 合う記録があれば即答（集合を戻す）→ 無ければ `Waiter { query, deadline, checked_through, reply }` を積み、`TickWaker::new().wake_after(残り)`。`checked_through` は、その照会に使った同じ `Snapshot` の `latest_id` を入れる（照会の後に `latest_id()` を引き直すと、その間に積まれた記録を期限まで見落とす）。
- 覗き（`drain` の末尾で毎 tick 呼ぶ）: 置き場が無い・空なら即抜ける。`reply.is_abandoned()` は捨てる。`latest_id() > checked_through` の待ちだけ照会し、合えば答える。期限を過ぎた待ちは `empty_answer` を返す。抜ける前に、残る待ちの種別の和で `set_wake_kinds` を入れ直し、残る最も早い期限で `wake_after` を入れ直す（全体で最も早い 1 つだけを預かる口なので、毎回入れ直して消えないようにする）。
- 期限の物差しは `std::time::Instant`。覗きの中核は `now` を引数に取る純粋な関数にし、試験は時計を注入する。
- 期限は UI スレッドで登録した時点から数える。要求が受け口で待った時間の分だけ、`REPLY_WAIT` との 2 秒の余裕が減る（受け口の待ちは 1 フレーム程度で、余裕の内に収まる）。

##### State Management
- State model: `Waiter { query: Query, deadline: Instant, checked_through: u64, reply: ReplyTo }`。
- Persistence & consistency: プロセスの中だけ。答えた・捨てた待ちは列から外す。
- Concurrency strategy: UI スレッドだけで触る。履歴の側は `set_wake_kinds` で起こす種別だけを知る。

**Implementation Notes**
- Integration: `mod.rs` の `install`・`close`・`drain` に各 1 行。`McpLater` は使わない。
- Validation: 期限より前に積まれた → 答える・期限 → 空の答え・見ていない種別の積みでは照会しない・`close` で "areka is shutting down"・待ちが無いと `wake_kinds` は空。
- Risks: 他の理由で回った tick ごとに、置き場の取り出し・番号の比べ・期限の比べと `wake_after` の入れ直しが走る（確保なし）。待ちが無ければ取り出しの 1 回だけ。

#### McpInstructions・ArekaToolsDoc（summary）
- `INSTRUCTIONS` に 1 文足す: `wait_user_response` は SSP に無い areka 独自のツールで、利用者の選択・アンカーの答えとゴーストへのマウスの操作を `since_id` の続きから返し、最大 8 秒待てる。（9.2）
- `doc/ssp-mcp/areka-tools.md` に節 ⑼ を足す: 引数・答えの書式・待ちの上限・履歴の上限・取りこぼしの知らせ・`\q[はい,script:]\q[いいえ,script:]` を `sakurascript` で出して `wait_user_response(kinds=["choice"], since_id=…)` で待つ例・時刻の形の違い・`max_count` と `latest_id` の注意。冒頭の本数を直す。（9.3）

## Data Models

### Domain Model
- 集約は「応答の履歴」1 つ（プロセスに 1 つ）。記録は不変で、作られた後は `Arc` で共有して読むだけ。
- 記録の同一性は通し番号。時刻は人が見る補いで、順は番号で決まる。
- 不変条件: 番号は全種別で単調増加・種別ごとに件数とバイトが上限の内・積んだばかりの記録は残る・文字列の項目は 1,024 字以内で確保が長さと等しい。

### Data Contracts & Integration
- kanade → 入力の層: `fn(&str, AcceptedAnswer)` の同期呼び出し（同じプロセス・型で受け渡し）。
- 入力の層 → MCP: `Snapshot`（`Arc<ResponseRecord>` の列）。
- MCP → エージェント: 上の答えの書式（文字列）。

## Error Handling

### Error Strategy
- 引数の誤り（知らない種別・負の数）: `check_values` が断り、`-32602`。
- 動いていないゴースト名: `resolve` の `Cannot find active ghost from specified name` を `NG:` で返す。
- 条件に合う記録が無い・期限: 誤りにせず `(no responses)` と最新番号。
- 終了中: 置き場を外して `ReplyTo` を落とし、他のツールと同じ "areka is shutting down"。
- 外の口が未設置（kanade の試験・設置前）: 答えを捨て、`trace!` 1 件。
- 排他が毒された: 中身を取り出して続ける。履歴の働きはパニックしない。
- 待つ側が先に居なくなった（`is_abandoned`）: 黙って捨てる（中継の上限の後で、答えても届かない）。

### Monitoring
- 記録の中身は tracing に出さない（7.5）。待ちの登録・答え・期限は `debug!`（番号・件数・待ち時間だけ）。

## Testing Strategy

### Unit Tests
- kanade `steady_answer_tests.rs`: 定常で候補の ID を選ぶ → 一括の末尾に `Answered` が 1 件で、`id`・`text`・`references`・`scope` が入力と等しく `to_ghost` が真。`script:` → `to_ghost` が偽で `[ResolveChoice, StartTalk, Answered]`／空なら `[ResolveChoice, Answered]`。4 つの棄却と非定常で `Answered` が 0 件。アンカーの受理で 1 件・非定常で 0 件。
- kanade `steady_choice_script_tests.rs`（改め）: 引数つきの `script:` で `choice_script_unused_args` が出ない。
- `user_response_tests.rs`: 257 件目で同じ種別の最古が落ち、他の種別は変わらない／256 KiB を超える積みで 1 回に複数件捨てる／`bytes` と数え直しの和が積むたびに等しい／`capacity() == len()`／`fit_text` は 1,024 字で印を付け冪等／引数 33 個で 32 個と `dropped_references = 1`／`missed` は読んだ種別の捨てだけで真／`Hover` は積まない／`wake` は集合の種別だけ。
- `wait_user_response_tests.rs`（本体）: 種別・ゴースト・`since_id`・`max_count`（0 を含む）の組み合わせ・書式の逐語・逃がし・暦の境目・`KIND_NAMES` と `ResponseKind::name` の一致。
- `wait_user_response_tests.rs`（`areka-mcp`）: 詰め替え・知らない種別の誤り文・負の数 3 つの誤り・`WAIT_CAP` の丸め。

### Integration Tests
- kanade の殻（`actor_tests.rs`）: `execute_actions` に `Answered` を渡すと設置した口へゴースト名つきで 1 回届き、`last_reply` は変わらない。口はプロセスに 1 度しか置けないので、試験は `answer_test_support.rs` の記録する口を冪等に置き、固有のゴースト名で自分の答えだけを見る。
- `send_mouse_record_tests.rs`: `MouseWiring` で移動・クリック（2 回目の離し）・ダブルクリック・ホイール・ドラッグを送ると、kanade へ送った `MouseInput` と同じ値の記録が固有の名で積まれる。受け口を落とした後の送りは積まれない。
- 本体の待ち: 待ちを登録 → 履歴へ積む → `poll` で答えが 1 件届く／期限の時刻を注入して空の答え／`close` の後の答えが "areka is shutting down"。
- `tools_own_tests.rs`・`tools_own_socket_tests.rs`: 13 本・13 本目の名前・SSP の 10 本と名前の重複 0・案内文 5 文。

### E2E（実機・画面の操作の机）
- `sakurascript` で `\q[はい,script:]\q[いいえ,script:]` を出し、`wait_user_response(kinds=["choice"])` を呼んでから選ぶ → 待ちの中で `to_ghost=false` の記録が返り、SHIORI へ `OnChoiceSelectEx` が送られない（`ssp_shiori_log` 相当の記録で確かめる）。
- ゴーストの頭をクリック・なでる → click と move の記録が返り、当たり判定の名が一致する。
- 待ち 8 秒を何もせずに過ごす → `(no responses)` が 10 秒の内に返る。

### Performance
- 待ちが無い間、`drain` の追加の仕事は置き場の取り出し 1 回だけ（確保 0）。待ちがある間も、他の理由の tick で確保 0。履歴への積みは利用者の操作の数だけ。

## Security Considerations
- ツールは読むだけで、ゴーストに何もさせない。記録には利用者の操作（座標・選択の文字）が入るが、127.0.0.1 の MCP の受け口の外へは出ず、ファイルにもログにも書かない。

## Performance & Scalability
- メモリの上限: 種別 7 つ × 256 KiB ＝ 1.75 MiB に、記録の決まった大きさの部分（件数の上限で頭打ち）。待機の private の底の 1 % に満たない。
- 待ちは同時にいくつでも持てるが、MCP の呼び出しの数だけ（中継の上限 10 秒で必ず終わる）。

## Supporting References
- 正典: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html （`\q`・`\_a`）・https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html （選択・アンカー・マウスのイベント）。
- 調べの記録と案の比べ: `research.md` の §11。

## Open Questions / Risks

1. **kanade の触るファイルが同じウェーブの `sakura-raise-directive` の持ち場と重なる**: `schedule/types.rs`（`Action` に 1 変種）と `actor.rs`（`execute_batch` の腕 1 つと引数 1 つ・呼び手 2 か所）と `lib.rs`。ほかに kanade の `steady.rs`・`anchor.rs`・`steady_choice_script.rs`・新しい `answer.rs` と既存の試験を触る。ウェーブの約束 ⑷（kanade は ④ だけ）の改めが要る。`sakura-raise-directive` のセッションに確かめた答え: あちらは `Action` の変種も `execute_batch` の形・引数も変えない（`types.rs` は `Input` に 1 変種、`actor.rs` は網羅の `match` 3 か所に腕、`lib.rs` は `pub use` に 1 語）。どちらも足すだけで、先に着地した側に後の側が rebase で合わせることで合意した。
2. **答えの引数の数の上限**: 7.2 の「積んだばかりの記録は必ず残し、種別ごと 256 KiB 以下」を構造で保つには、1 件の大きさに上限が要る。仮定: 引数は先頭から 32 個を残し、残さなかった数を `refs_truncated=<n>` で示す（1 件の最大は約 140 KiB）。
3. **`choice_script_empty` の警告**: 2.1 の勧める使い方（`\q[はい,script:]`）は、選ぶたびに `warn!(choice_script_empty)` を 1 件残し、`get_log` の error に積まれる。決め D4 は `choice_script_unused_args` だけを対象にしている。仮定: この spec では変えない（`info!` へ下げるかは議題）。
4. **待つ時間の引数と上限**: 仮定: 引数の名前は `wait_ms`（ミリ秒の整数）、上限 `WAIT_CAP` は 8 秒（`REPLY_WAIT` 10 秒に 2 秒の余裕）。
5. **答えの書式**: 仮定: 見出し行 `latest_id=<n> missed=<bool>`・文字列の値は引用して改行を逃がす（1 件は常に 1 行）・当たり判定が無いときは `region=none`・0 件は `(no responses)`。`max_count = 0` は合う記録があれば待たずに 0 件で返す。`since_id` を省き、読んだ種別で捨てた記録があれば `missed=true`。
6. **マウスの記録のゴースト名の渡し方**: 一覧の値と揃えるため、`wire_mouse_input` に名の引数を足し、`areka-session/src/ghost_session_runtime.rs` から `areka_ghost::config::listed_ghost_name`（`pub` にする）を渡す。roadmap の ⑥ の触るファイルの一覧の外（`areka-session` の 2 ファイル・`areka-ghost` の `config.rs`）に触れ、逆に一覧の `choice_drain.rs`・`drag.rs`・`click.rs`・`wheel.rs` には触れない。名は実行系の起動の時点で決まり、kanade の `ghost_name` と同じく、その後の名の変更は追わない。
7. **取りこぼしの粒度**: `missed` は種別ごとで、ゴースト名では分けない（他のゴーストの記録が捨てられても真になりうる）。仮定: これで足りる（多く知らせる側に倒す）。
