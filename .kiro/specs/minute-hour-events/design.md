# Design Document: minute-hour-events

## Overview

時計の分が変わるたびに `OnMinuteChange` を、毎正時に `OnHourTimeSignal` を SHIORI へ送る。この 2 つと `OnSecondChange` に、放置の秒数（Reference4）を載せる。辞書に時報や 1 分ごとの独り言を書いたゴーストの作者と利用者が使う。

タイマーは増やさない。今ある 1 秒の刻みを kanade が処理する時に、時計と放置の時間を 1 回読み、「何を送るか」を純粋な関数で決め、返事を受けながら 1 本ずつ送る。新しく作るのは、判定・送る列・値を読む口の 3 つである。

SSP で測る値（M1〜M5）は、どれもまだ確かめていない。この設計は仮の答えで組み、外れたときに直す所を「仮の答えと直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。

### Goals

- 時報 → 分 → 秒の順に、前の返事を受けてから次を送る。
- 時計の飛びと正時の待ちを、値を渡すだけで全部試せる 1 つの関数で決める。
- 値の口を結線しない構成（今のテスト）では、送る要求が 1 つも変わらない。

### Non-Goals

- Reference1・2 の実際の値（`overlap-offscreen-events`）と、Reference0 の数え方の変更。
- `OnSecondChange` を送る間隔と、GET・NOTIFY の決まりの変更。
- `OnAITalk`、プラグイン向けの `OnSecondChange`、`%month`・`%hour`、`\![timemachine,…]`、パッシブモード。

## Boundary Commitments

### This Spec Owns

- `OnMinuteChange`・`OnHourTimeSignal` を送る時機と、正時の待ち（`kanade/schedule/time_judge.rs`・`time_events.rs`）。
- 3 つの時刻のイベントの組み立て（`kanade/schedule/events_time.rs`）。`on_second_change` もここへ移す。
- 時計と放置の時間を kanade へ渡す型と口（`kanade/wall_clock.rs`・`KanadeConfig::read_clock`・`TickerConfig::read_clock`）。
- それを OS から読む小さな関数（`session/os_clock.rs`）。`system-property-values` が後に着地すれば、中身を引き取る（下の「OS を読む所」）。
- 許す名前の表の 2 行。表の置き場は `key-press-event` の決めに従う。

### Out of Boundary

- 台本の再生・翻訳・交代モードの順番待ち。今の `OnSecondChange` の返事の道をそのまま通す。
- 選択肢の時間切れ・終了の握手・切り替えの判断。相と順を変えない。
- 1 秒の刻みを作る所（`spawn_ticker`）。刻みの周期と `Tick` の中身を変えない。
- `system.idletime` などのプロパティ。

### Allowed Dependencies

- 今ある向き `areka-session` → `areka-ghost` → `areka-kanade` だけを使う。クレートの依存は足さず、`Cargo.toml` と `Cargo.lock` は変えない。
- `areka-kanade` は OS を読まない。`areka-ghost` は渡された関数を移すだけにする。
- 束縛は `areka-session` の指示書に 2 つ（`GetLastInputInfo`・`GetTickCount`）足す。

### Revalidation Triggers

- `system-property-values` が先に着地した → `os_clock.rs` を作らず、`InstantPort` の `local_time`・`idle_ms` を読む。
- `key-press-event`・`tasktray-balloon`・`os-state-events`・`shiori-capability-notify` のどれかが先に着地した → `events_allowed.rs` が在れば 2 行を足すだけにする。
- `step_with` の順、`on_tick` の順、`OnSecondChange` の返事の再生の決まりが変わる。
- 切り替えの相から定常へ戻る道か、終了の手順から定常へ戻る道が増える。
- `overlap-offscreen-events` が Reference1・2 を入れる → `events_time.rs` の 1 か所を直せば 3 つに入る。

## Architecture

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`ghost/`＝`crates/areka-ghost/src/`、`session/`＝`crates/areka-session/src/`。

### 今の作りで守ること

- kanade は受信箱を 1 通ずつ処理し、SHIORI の返事を入れ直しながら、行動が無くなるまで同じ 1 通の中で `step` をくり返す（`kanade/actor.rs` の `drive_translating`）。途中にほかの入力は入らない。
- 一括の最後の往復の返事だけが戻る。往復を 2 本並べると前の返事を捨てるので、1 本ずつ送る。
- 返事の台本は、再生の前に `OnTranslate` へ回る。翻訳を待つ間も相は `Steady{Some}` で、「話している」と数える。
- 定常の NOTIFY の返事は `on_shiori_reply` が先に受けて何も返さない。次を送る判断は、返事の腕でなく `step` の出口に置く必要がある。

### 流れ

```mermaid
flowchart TD
    T[Tick] --> R[殻が時計と放置の時間を読み State に置く]
    R --> P{相}
    P -- 切り替えの4相 --> SW[扱い済みの時刻だけ進める]
    P -- 終了と停止 --> N[何もしない]
    P -- 定常 --> C{選択肢の時間切れか}
    C -- はい --> CT[OnChoiceTimeout だけを送る 扱い済みの時刻は進めない]
    C -- いいえ --> Q{話していなくて終了の保留があるか}
    Q -- はい --> CL[終了の握手]
    Q -- いいえ --> J[judge が送る列を決める]
    J --> S[先頭を送り 残りを State に置く]
    S --> E{出口 一括に往復が残るか}
    E -- はい --> W[返事を待つ]
    W --> E
    E -- いいえ 残りあり --> S2[今の状態から次の1本を組んで足す]
    S2 --> E
    E -- いいえ 残りなし --> D[終わり]
```

「値を読む → 選択肢の時間切れ → 保留の終了 → 判定」の順にする。値を読んでも、判定に進まなければ扱い済みの時刻は動かない。したがって、時間切れを扱った刻みで変わった分は次の刻みで扱われる（6.8）。

### 決めたこと

| 決めること | 決定 | 理由 |
| --- | --- | --- |
| 値の運び方 | `KanadeConfig` に読む関数を渡す（既定は `None`） | `Tick` に欄を足すとテスト 101 か所が壊れる。処理する時に読むので、溜まった刻みは 1 回にまとまる |
| 関数の通り道 | `TickerConfig` に欄を足し、`boot_wired` が `KanadeConfig` へ移す | 下の「値を渡す道」 |
| 時計の形 | 年月日時分秒の組（`WallTime`）で渡し、kanade が暦から通しの分とミリ秒を計算する | OS の値を写すだけで済み、記録にも読める形で残る。日付をまたいでも引き算で比べられる |
| 判定 | 状態を持たない関数 `judge` | 飛びと待ちの場合分けを、値だけで全部試せる |
| 連鎖 | 残りを `State` に置き、`step` の出口が 1 本ずつ足す | 台本・204・NOTIFY・空の台本を 1 か所で扱える |
| 放置の秒数を組み立てへ渡す道 | `ExecutionSnapshot` に `idle_secs` を足す | `on_second_change(now, &snapshot)` の署名が変わらず、呼んでいるテスト 29 か所が残る。見切れと重なりの値を入れる場所の予定（同じ型の `SEAM`）とも揃う |
| 警告 1 回の置き場 | `State`（ゴーストごと） | 要件 7.3 の単位と同じで、`step` のテストで確かめられる |

### Technology Stack

今ある Rust のクレートと `tracing`・`windows-core` だけを使う。版と依存の変更はない。

## File Structure Plan

行数は「今 → 見込み」。どれも 1,000 行に収める。

### 新しいファイル

| ファイル | 持つもの | 見込み |
| --- | --- | --- |
| `kanade/wall_clock.rs` | `WallTime`・`ClockReading`・`ClockReader`。暦の計算（テストは同じファイルの中） | 140 |
| `kanade/actor_clock.rs` | 殻が `Tick` を受けた時に値を読んで `State` に置く | 25 |
| `kanade/actor_clock_tests.rs` | 読む時機と回数（`actor.rs` の行を増やさないよう、宣言は `actor_clock.rs` に置く） | 130 |
| `kanade/schedule/time_judge.rs` | 純粋な判定 `judge` | 150 |
| `kanade/schedule/time_judge_tests.rs` | 判定の表の全部の行 | 320 |
| `kanade/schedule/time_events.rs` | 状態 `TimeEvents`・送る列・出口の規則・記録 | 260 |
| `kanade/schedule/time_events_tests.rs` | `step` を通した順・待ち・再生 | 450 |
| `kanade/schedule/time_events_phase_tests.rs` | 終了・切り替え・時間切れ・故障と、記録 | 400 |
| `kanade/schedule/events_time.rs` | 3 つのイベントの組み立て | 100 |
| `kanade/schedule/events_time_tests.rs` | 名前・GET と NOTIFY・Reference | 120 |
| `kanade/schedule/events_allowed.rs` | 許す名前の表（先に着地した側が作る） | 200 |
| `ghost/runtime_read_clock_tests.rs` | `TickerConfig` の関数が kanade に届くこと | 110 |
| `session/os_clock.rs` | OS から読む関数と、本番の `TickerMode` | 80 |
| `session/os_clock_tests.rs` | 写しと引き算、2 つの組み立て口 | 110 |

### 変えるファイル（本番）

| ファイル | 変えること | 行数 |
| --- | --- | --- |
| `kanade/actor.rs` | `KanadeMsg::Tick` の腕の 1 行を `actor_clock::tick` に置き換える | 988 → 988 |
| `kanade/lib.rs` | `wall_clock`・`actor_clock` の宣言、型の公開、`events` に 2 つの組み立て | 127 → 134 |
| `kanade/msg.rs` | `KanadeConfig::read_clock` | 740 → 745 |
| `kanade/status.rs` | `ExecutionSnapshot::idle_secs` と `INACTIVE`・説明 | 387 → 392 |
| `kanade/schedule/mod.rs` | 3 つの宣言・出口の 1 行・`Tick` の腕の呼び出し・0 文字の返事の腕 | 823 → 837 |
| `kanade/schedule/types.rs` | `State::time` と、スナップショットへの写し | 481 → 489 |
| `kanade/schedule/steady.rs` | `on_tick` の終わりの `match state.phase` は残し、`Steady` の腕だけを `time_events::begin` に替える。ほかの相で警告を残す腕と、それを見るテスト（`schedule_log_firing_tests.rs` の `warn_steady_phase_unexpected_logs`）は変えない。説明を直す | 935 → 932 |
| `kanade/schedule/post_settle.rs` | `is_round_trip` を `pub(super)` にする | 199（変わらない） |
| `kanade/schedule/events.rs` | 表と `on_second_change` と定数 3 つを移して再公開する。頭の表に 2 行、`value_replaces_active_talk` に 2 語 | 1000 → 770 |
| `ghost/ticker.rs` | `TickerConfig::read_clock`（既定 `None`） | 336 → 342 |
| `ghost/runtime.rs` | `boot_wired` の `choice_wake` と同じ腕で `KanadeConfig` へ移す | 891 → 893 |
| `session/lib.rs` | `mod os_clock;` | 181 → 182 |
| `session/boot_config.rs`・`session/ghost_session.rs` | `TickerMode::Real(Default::default())` を `os_clock::ticker_mode()` に替える（1 か所ずつ） | 811・763（変わらない） |
| `crates/tool-bindings/src/areka-session.txt`・`session/bindings.rs` | 名前を 2 つ足し、生成し直す | — |

### 変えるファイル（テスト）

- `ghost/ticker_tests.rs`: `TickerConfig` を全部の欄で組む 5 か所に `read_clock: None` を足す。
- `kanade/status_derive_tests.rs`: 全部の欄を書いている 1 か所に `idle_secs: None` を足す。
- `kanade/schedule/events_tests.rs`: 許す名前の等値の一覧に 2 語を足す（足さないと落ちる）。
- `kanade/schedule/events_change_tests.rs`・`start_kind_tests.rs`: 置き換えない語に 2 語を足す（足さなくても通るが、2 語の決まりを確かめるために足す）。
- `crates/areka/src/runtime_tests/spine_conformance_script.rs`: `OnSecondChange` の値の出所を `schedule/events.rs` と書いた説明のファイル名（6 か所）。

期待値を緩めたり、テストを消したりする所は無い。

### 変えるファイル（文書・実装のとき）

`doc/ukadoc-coverage/`（台帳の 3 行・報告・`briefing.md` の件数）と `doc/COMPAT_ARCHITECTURE.md` §8。中身は「文書」の節に書く。

## Components and Interfaces

| Component | 層 | 役割 | 要件 |
| --- | --- | --- | --- |
| `WallTime` と値の口 | kanade の公開の型 | 時計と放置の時間の形、読む関数 | 4.1, 5.1, 5.3, 8.4 |
| OS を読む所 | areka-session | 現地時刻と最後の入力を読む | 5.1, 5.4, 5.5 |
| `judge` | kanade・純粋 | 送るもの・待ち・扱い済みの時刻を決める | 1.1, 1.4, 2.1〜2.3, 2.6, 2.7, 4.1〜4.5, 6.4, 6.7 |
| `TimeEvents` | kanade | 状態・連鎖・相を出た時の後始末・記録 | 2.5, 3.1〜3.7, 5.3, 6.1〜6.8, 7.1〜7.4 |
| 3 つの組み立て | kanade | 名前・GET と NOTIFY・Reference | 1.2, 1.3, 2.4, 5.1〜5.4 |
| 返事の再生 | kanade（今ある決まり＋2 語） | 台本を `OnSecondChange` と同じに再生する | 3.4〜3.6, 6.3 |
| 許す名前の表 | kanade | 2 つの名前を許す | 1.1, 2.1 |

### WallTime と値の口（`kanade/wall_clock.rs`）

```rust
/// 利用者の PC の現地時刻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallTime {
    pub year: u16, pub month: u8, pub day: u8,
    pub hour: u8, pub minute: u8, pub second: u8, pub milli: u16,
}
impl WallTime {
    pub(crate) fn millis(self) -> i64;      // 暦から数えた通しのミリ秒
    pub(crate) fn minutes(self) -> i64;     // 通しの分（millis / 60,000）
    pub(crate) fn hours(self) -> i64;       // 通しの時（millis / 3,600,000）
    pub(crate) fn hour_start(self) -> WallTime; // 同じ「時」の 0 分 0 秒
}
impl std::fmt::Display for WallTime;        // 2026-12-23 10:00:05.120

/// 1 つの刻みで読む値。
#[derive(Debug, Clone)]
pub struct ClockReading {
    pub wall: WallTime,
    /// 最後の入力からのミリ秒。読めなければ、記録に残す理由。
    pub idle_ms: Result<u32, String>,
}
pub type ClockReader = Box<dyn Fn() -> ClockReading + Send>;
```

- 事前条件: `ClockReader` はすぐ戻る。kanade の糸で、`Tick` 1 通につき 1 回だけ呼ばれる。
- `KanadeConfig::read_clock: Option<ClockReader>`（既定 `None`）。`None` は「結線が無い」で、`idle_ms` の `Err`（読めなかった）とは別である。`None` のときは分も時報も起きず、Reference4 も載らず、警告も出ない。
- 通しの日数は、グレゴリオ暦の式で計算する（外部のクレートは足さない）。現地時刻どうしの引き算なので、夏時間の切り替わりは時計の飛びとして現れる。

### 殻の読み取り（`kanade/actor_clock.rs`）

```rust
/// `Tick` を受けた時に値を読み、運行状態に置いて入力を返す。
pub(crate) fn tick(state: &mut State, config: &KanadeConfig, now: TimePoint) -> Input;
```

- 毎回 `state.time.reading` を書き換えるので、前の刻みの値が残って使われることはない。
- 読むのは `KanadeMsg::Tick` の腕の中だけである。`makoto-dll-host` が溜まった `Tick` を捨てる判定は、受信した 1 通を腕へ渡す前に置かれるので、捨てた刻みでは読まれず、扱い済みの時刻も進まない。捨てるのは片付けの間だけで、その後に定常へ戻ることはない。

### 値を渡す道（`ghost/ticker.rs`・`ghost/runtime.rs`）

`TickerConfig` に `pub read_clock: Option<ClockReader>`（既定 `None`）を足す。`boot_wired` は、`TickerMode::Real` の腕で `choice_wake` を作る所（`runtime.rs:697`）で、`config.read_clock` へ移す。`spawn_ticker` は欄を使わない。

`TickerConfig` に置くのは、次の 3 つが成り立つからである。

- 値が要るのは本物の刻みが在るときだけである。`Disabled` に読む関数だけが付く組み合わせを作れない。
- 本番の刻み役を作る所は、通常の起動と倒れ先の起動の 2 か所だけで、どちらも `areka-session` に在る。
- `areka-runtime` の結線は `TickerMode` をそのまま運ぶので、間の関数の引数が増えない。

ほかの道は次の理由で採らない。

| 道 | 採らない理由 |
| --- | --- |
| `GhostBootOptions` に欄を足す | 全部の欄を書いて組む所を、本番とテストで全部直すことになる |
| `boot_with_gate` の引数を足す | 引数が既に 7 つで、もう 1 つ足すと clippy の上限を超える |
| `system-property-values` の `BootHooks` | まだ着地していない。先に着地していても、欄が 1 つ増えるだけで得るものが無いので、`TickerConfig` のままにする |
| プロセスに 1 つの置き場（`online::PROCESS` の形） | 同じ実行ファイルのほかのテストに分の境目が入る |

刻み役が使わない欄が 1 つ増えることは受け入れ、欄の説明に「刻みを処理する kanade が使う」と書く。

### OS を読む所（`session/os_clock.rs`）

```rust
/// 本番の刻み役の設定（既定の周期と、本物の時計を読む関数）。
pub(crate) fn ticker_mode() -> areka_ghost::TickerMode;

fn read() -> ClockReading;
fn wall_time(t: SYSTEMTIME) -> WallTime;
/// 起動からのミリ秒の下位 32 ビットどうしの差。`last` が `now` より少し先なら 0。
fn idle_between(last: u32, now: u32) -> u32;
```

- 現地時刻は、今ある `log_history::local_time()`（`GetLocalTime`）から写す。
- 放置の時間は `GetLastInputInfo`、続けて `GetTickCount` の順に読み、差を取る。差は 32 ビットで一周させて計算し、負（一周した値の上から 60,000 以内）なら 0 にする。約 49.7 日を超える放置では、数が一周する。
- `GetLastInputInfo` が返すのは最後の入力の時刻だけで、どのキーやボタンかは分からない（5.5）。呼んだセッションの入力だけを見る（`system-property-values` の `research.md` が文書で確認したと記す）。
- 失敗したら、OS のエラー番号を含む理由の文字列を `Err` に入れて返す。`system-property-values` の `EnvError` には番号の無い失敗もあるので、番号でなく文字列にする。記録は kanade が残す。
- **`system-property-values` との分け合い**: 先に着地した側の読み方を、後の側が使う。本書が先なら、その spec が `system_env/os/clock.rs` を作る時に `read` の中身を引き取り、`read` は `InstantPort` の `local_time`・`idle_ms` を呼ぶ形に変わる。そのとき、使わなくなった束縛（`GetLastInputInfo`・`GetTickCount`）を `areka-session.txt` から消す。その spec のタスクは、始める前に本書の設計を見ると書いている。どちらの順でも、kanade と `areka-ghost` は変わらない。

### judge（`kanade/schedule/time_judge.rs`・純粋）

```rust
/// 刻みを受けた場面。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scene {
    /// 定常で、トークを再生できる。
    Playable,
    /// 定常で、再生できない（台詞の再生中・選択肢の答え待ち）。
    Busy,
    /// 切り替えの 4 相。何も送らない。
    Switching,
}

/// 覚えておく 2 つの時刻。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Marks {
    /// 扱い済みの時刻（最も進んだもの）。
    pub handled: Option<WallTime>,
    /// 正時の待ち（待っている正時の 0 分 0 秒）。
    pub wait: Option<WallTime>,
}

#[derive(PartialEq, Eq, Debug)]
pub(super) struct Judged {
    pub marks: Marks,
    pub hour: bool,
    pub minute: bool,
    pub notes: Vec<Note>,
}

#[derive(PartialEq, Eq, Debug)]
pub(super) enum Note {
    WaitStarted { hour: WallTime },
    WaitSent { hour: WallTime },
    WaitDropped { hour: WallTime, reason: DropReason },
    HourSkipped { from: WallTime, to: WallTime, reason: SkipReason },
    ClockBack { from: WallTime, to: WallTime },
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DropReason { NextHour, HourPassed, ClockBack, Closing, Switched, Fault }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SkipReason { Jumped, Switching }

pub(super) fn judge(marks: Marks, now: WallTime, scene: Scene) -> Judged;
```

`Closing`・`Switched`・`Fault` は `judge` でなく、下の「相を出た時」が使う。

**段 1: 時計の動き**。`h`＝扱い済みの時刻、`w`＝正時の待ち、「戻り」＝`h.millis() − now.millis()`。上から見て、最初に当たった行だけを使う。

| 行 | 条件 | 分が変わったか | 正時を迎えたか | 扱い済みの時刻 | 待ち `w` | 要件 |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | `h` が無い・`Switching` | いいえ | いいえ | 無いまま | 無い | 1.4, 6.4 |
| A2 | `h` が無い・ほかの場面 | いいえ | いいえ | `now` | 無い | 1.4 |
| B | 戻り ≥ 60,000 | はい | `now` の分が 0 なら はい | `now` | 捨てる（`ClockBack`） | 4.5 |
| C | 0 < 戻り < 60,000 | いいえ | いいえ | `h` のまま | そのまま | 4.4 |
| D | 通しの分が同じ | いいえ | いいえ | `now` | そのまま | 1.1 |
| E | 通しの分が進み、`now` の分 ≠ 0 | はい | いいえ | `now` | 通しの時が `w` と違えば捨てる（`HourPassed`） | 1.1, 2.7, 4.1, 4.2 |
| F | 通しの分が進み、`now` の分 ＝ 0 | はい | はい | `now` | 捨てる（`NextHour`） | 1.1, 2.6, 4.1, 4.3 |

- E と F で、`h` から `now` までに越えた正時の数が、迎えた正時の数（E は 0、F は 1）より多ければ、`HourSkipped { from: h, to: now, reason: Jumped }` を 1 件残す（7.2）。`from` は前の刻みの時計で、1 分未満の戻りの後だけは戻る前の時計になる。B では `ClockBack { from: h, to: now }` を残す。
- A1 で時刻を置かないのは、起動の直後に切り替えへ入って取りやめになったときも、定常で処理する最初の刻みで何も送らないためである（1.4）。

**段 2: 場面**。段 1 の結果を使う。

| 場面 | 正時を迎えた | 迎えておらず、`w` が残っている | 分 |
| --- | --- | --- | --- |
| `Playable` | 時報を送る。待ちは無し（2.1） | `now` ≥ `w` なら時報を送り、待ちを終える（`WaitSent`・2.3）。`now` < `w` なら待ち続ける | 変わっていれば送る |
| `Busy` | 送らず、`w`＝`now.hour_start()`（`WaitStarted`・2.2） | 待ち続ける | 変わっていれば送る |
| `Switching` | 送らず、待ちにも入らない（`HourSkipped`・`Switching`） | 待ち続ける（6.7） | 送らない（6.4） |

**例**（テストの行。前の時刻は扱い済みの時刻、日付の無いものは同じ日）

| 番号 | 前 → 今 | 待ち | 場面 | 送る | 次の待ち |
| --- | --- | --- | --- | --- | --- |
| 1 | 無し → 10:00:00 | 無し | `Playable` | 秒 | 無し |
| 2 | 10:30:10 → 10:30:11 | 無し | `Playable` | 秒 | 無し |
| 3 | 10:30:59 → 10:31:00 | 無し | どちらでも | 分・秒 | 無し |
| 4 | 9:59:59 → 10:00:00 | 無し | `Playable` | 時報・分・秒 | 無し |
| 5 | 9:59:59 → 10:00:00 | 無し | `Busy` | 分・秒 | 10 時 |
| 6 | 10:00:09 → 10:00:10 | 10 時 | `Playable` | 時報・秒 | 無し |
| 7 | 10:00:59 → 10:01:00 | 10 時 | `Playable` | 時報・分・秒 | 無し |
| 8 | 10:59:59 → 11:00:00 | 10 時 | `Playable` / `Busy` | 時報・分・秒 / 分・秒 | 無し / 11 時 |
| 9 | 10:05:00 → 12:20:00 | 10 時 | `Playable` | 分・秒 | 無し（`HourPassed`） |
| 10 | 10:05 → 翌日 10:20 | 10 時 | `Playable` | 分・秒 | 無し（`HourPassed`） |
| 11 | 8:30:00 → 11:00:20 | 無し | `Playable` | 時報 1 回・分 1 回・秒 | 無し |
| 12 | 10:00:10 → 9:59:50 | 10 時 | `Playable` | 秒（時報は `w` より前なので待つ） | 10 時 |
| 13 | 10:00:10（12 の後）→ 10:00:00 | 10 時 | `Playable` | 時報・秒（分は送り直さない） | 無し |
| 14 | 10:00:30 → 10:00:00 → 9:59:31 | 無し | `Playable` | 秒・秒（扱い済みの時刻は 10:00:30 のまま） | 無し |
| 15 | 10:00:30 → 9:59:30（ちょうど 1 分） | 10 時 | `Playable` | 分・秒 | 無し（`ClockBack`） |
| 16 | 10:30:20 → 9:30:20 | 無し | `Playable` | 分・秒 | 無し |
| 17 | 夏時間の終わり 1:59:59 → 1:00:00 | 無し | `Playable` | 時報・分・秒 | 無し |
| 18 | 夏時間の始まり 1:59:59 → 3:00:00 | 無し | `Playable` | 時報・分・秒（2 時は飛び越しの記録） | 無し |
| 19 | 23:59:59 → 翌日 0:00:00（月末・年末も） | 無し | `Playable` | 時報・分・秒 | 無し |
| 20 | 10:20 → 11:00 | 10 時 | `Switching` | 無し | 無し（`NextHour`。11 時も待たない） |
| 21 | 10:20 → 10:40 | 10 時 | `Switching` | 無し | 10 時 |

秒は `judge` の外で、定常の刻みならいつも送る。切り替えの間は秒も送らない（今の決まり）。

### TimeEvents（`kanade/schedule/time_events.rs`）

```rust
/// 時刻のイベントの状態（`State::time`・ゴーストごとに新品）。
#[derive(Default)]
pub(crate) struct TimeEvents {
    /// 殻が刻みごとに置く値。定常と切り替えの刻みが取り出す。
    pub reading: Option<ClockReading>,
    marks: Marks,
    /// この刻みで送るイベントに載せる放置の秒数。
    idle_secs: Option<u32>,
    /// 放置の時間を読めない間は真（警告を 1 回にする印）。
    idle_unreadable: bool,
    /// まだ送っていない残り。刻みを処理している間だけ在る。
    rest: Option<Rest>,
}
struct Rest { now: TimePoint, events: VecDeque<TimeEvent> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TimeEvent { Hour, Minute, Second }

/// 1 つの刻みの中の送る順。
const SEND_ORDER: [TimeEvent; 3] = [TimeEvent::Hour, TimeEvent::Minute, TimeEvent::Second];

/// 定常の刻みの判定。先頭の 1 本を返し、残りを置く。
pub(super) fn begin(state: State, now: TimePoint) -> (State, Vec<Action>);
/// 切り替えの相の刻み。扱い済みの時刻だけを進める。ほかの相では何もしない。
pub(super) fn note_switching(state: &mut State);
/// `step` の出口。残りの次の 1 本を足し、相を出ていれば後始末をする。
pub(super) fn settle(state: &mut State, actions: Vec<Action>) -> Vec<Action>;
```

**`begin`**: `on_tick` が、選択肢の時間切れと保留の終了のどちらにも当たらなかったときに呼ぶ。

1. `reading` を取り出す。無ければ `idle_secs` を `None` にして、秒だけを送る。
2. 放置の時間を写す。`Ok(ms)` なら `idle_secs = Some(ms / 1000)` にする。`Err` なら `None` にし、`idle_unreadable` が偽のときだけ警告を残して真にする。`Ok` に戻ったら偽にする。
3. 話していれば `Busy`、いなければ `Playable` として `judge` を呼び、`marks` を置き換え、`notes` を記録する。話しているかは `State::snapshot().talk_active` で見る。今の Reference3 と同じ値である。`surface-restore-event` がパッシブモードとインダクションモードを足すと、話していなくても「話せない」場面ができる。話せるかどうかの値は 1 つの関数から読む形にし、後に実装する側がつなぐ。
4. `SEND_ORDER` の順に送るものを並べる。先頭を組んで返し、残りを `rest` に置く。

**`settle`**: `step_with` の `translate::after` の直後、`post_settle` の `settle` の前に 1 行で呼ぶ。

1. 相を出ていれば、下の「相を出た時」の後始末をする。
2. `rest` が無ければ何もしない。一括に往復（`ShioriRequest`・`ShioriUnload`・`Translate`）が在れば、返事を待つので何もしない。往復かどうかは `post_settle.rs` の `is_round_trip` を `pub(super)` にして使う。
3. どちらでもなければ次の 1 本を取り出し、今の `State::snapshot()` から組んで、一括の末尾に足す。

呼ぶ場所はこの 1 つに限られる。`translate::after` より前に置くと、翻訳に預ける前の台本の開始を見て次を送ってしまう。`post_settle` より後に置くと、列で待つ台本や `OnHostComplete` が連鎖の途中で始まる。`note_last_round_trip` より後に置くと、次の返事の翻訳に渡す元のイベントが 1 つ前のものになる。

**返事ごとの動き**

| 前のイベントの結果 | 一括 | 次のイベント |
| --- | --- | --- |
| GET が 204・エラー応答（400・500） | 空 → 次の 1 本 | 話していないままなので GET・Reference3＝1 |
| GET が台本 | 翻訳の依頼 → 返事の後に `[再生の開始, 次の 1 本]` | 相が `Steady{Some}` なので NOTIFY・Reference3＝0 |
| 時報・分の GET が 0 文字の台本（200） | 空 → 次の 1 本 | 204 と同じ。GET・Reference3＝1（3.5） |
| NOTIFY の返事 | 空 → 次の 1 本 | NOTIFY |
| 輸送の失敗（翻訳の失敗を含む） | 終了の手順へ | 送らない |

- 0 文字の返事は、`route`（`schedule/mod.rs`）の `SCRIPT_RAISE_ORIGIN` の空の返事の腕の隣に、名前が `OnMinuteChange`・`OnHourTimeSignal` の腕を足し、行動なしで返す。扱わないイベントに 200 と空の値を返す SHIORI で、時報への空の返事が 0 分の `OnMinuteChange` を NOTIFY に変え、そこに書いた時報を消すのを防ぐ。`OnSecondChange` への 0 文字の返事は、今までどおり再生を始める。
- 時報が 204、分も 204 なら、`OnSecondChange` は今と同じ GET・Reference3＝1 で届く。分だけの刻みでも同じである。
- 時報を送るのは再生できるときの先頭だけなので、いつも GET・Reference3＝1 になる（2.4）。
- `Status` は同じスナップショットから作るので、再生が始まった後の NOTIFY には `talking` が載る。
- 1 つの刻みの往復は多くて 3 本と翻訳 1 回である。先に台本が返れば後は NOTIFY なので、翻訳は 2 回にならない。

**相を出た時**

`settle` は、`step` のたびに相を見る。

| 相 | 残り（`rest`） | 正時の待ち |
| --- | --- | --- |
| 起動の前と起動の各段（`shiori-capability-notify` が足す段を含む） | 無い | 無い。何もしない |
| 定常 | 続ける | 続ける |
| 切り替えの 4 相 | 捨てる | 続ける（取りやめで戻れば生きる・6.7） |
| 終了の握手・`Unloading`・`Stopped` | 捨てる | 捨てて記録する |

- 相は `_` を使わずに全部を書いて分ける。後の spec が相を足したら、コンパイラが扱いを決めさせる。
- 残りを捨てたら `debug!(time_events_dropped)` を 1 行残す。残りが在る間に相が変わるのは、往復が失敗したときだけである。
- 待ちを捨てる理由は、原因が故障なら `fault`、`State::change` が在れば `switched`、それ以外は `closing` とする。`State` は次のゴーストへ渡らないので、引き継ぎは起きない（6.6）。
- `ondestroy-on-exit` が降ろす相の入口を 1 つにしても、`settle` は相だけを見るので影響を受けない。
- 終了の手順から定常へ戻る道は無い。切り替えから戻る道は、送り出しの台詞の中断（`cancel_by_user_break`）と終了要求による取りやめ（`yield_to_close`・`on_yielded_reply`）である。後の 2 つは定常に戻っても終了の保留が残り、台詞の後に終了へ進む。

**切り替えの刻み**: `route` の `Input::Tick` の腕で、`dispatch_phase` の前に `note_switching` を呼ぶ。4 相のときだけ `reading` を取り出し、`Scene::Switching` で `judge` を呼ぶ。`change.rs` は変えない。シェルとバルーンの切り替えは定常のまま進むので、`OnSecondChange` と同じに送る。

**ほかの働きとの重なり**

| 場面 | 結果 |
| --- | --- |
| 待っている間に話が終わり、列に次の台本がある | 話の終わりと同じ `step` で列の先頭が始まる（`post_settle` の `start_queued`）。時報は列が空くまで待つ。同じ「時」が過ぎたら捨てる |
| 待っている間に、毎秒の雑談を返すゴーストが話を終えた | 次の刻みでは時報が先頭なので、雑談より先に届く |
| 話の終わりと次の刻みの間（1 秒以内）に、クリックや MCP の台本が来た | その台本が先に始まり、時報は待つ |
| 台詞の切れ目の見張り（`talk_gap`） | 見張りは話が終わった同じ `step` で決まる。刻みの連鎖の途中で新しく始まることはない |
| 隠れているゴースト | 刻みは止まらない。台本は「話していないときだけ」の種類で門に渡り、`OnSecondChange` の返事と同じに順番を待つ。待つ間は `Steady{Some}` なので後の刻みは NOTIFY になる |
| 終了か切り替えが台詞の終わりを待っている | 話している間は時報を送らない。台詞が終わった `step` で終了か切り替えへ進むので、間に刻みは入らない（6.5） |

**記録**（どれも `target: "kanade"`）

| `event` | レベル | 欄 | 要件 |
| --- | --- | --- | --- |
| `hour_wait_started` | `debug` | `hour` | 7.1 |
| `hour_wait_sent` | `debug` | `hour`・`now` | 7.1 |
| `hour_wait_dropped` | `debug` | `hour`・`reason`（`next_hour`・`hour_passed`・`clock_back`・`closing`・`switched`・`fault`） | 7.1 |
| `hour_skipped` | `debug` | `from`・`to`・`reason`（`jumped`・`switching`） | 7.2 |
| `wall_clock_back` | `debug` | `from`・`to` | 7.1 の補い |
| `time_events_dropped` | `debug` | `count`・`phase` | 6.4 |
| `idle_time_unreadable` | `warn` | `error` | 5.4, 7.3 |

- 台本が返らない刻みで増えるのは、今ある `trace!(shiori_request)` だけである（7.4）。
- 放置の時間を調べるのは、時刻のイベントを送る刻みだけにする。切り替えの間と、時間切れを扱った刻みでは使わないので、読めなくても警告しない。

### 3 つの組み立て（`kanade/schedule/events_time.rs`）

```rust
pub fn on_second_change(now: TimePoint, snapshot: &ExecutionSnapshot) -> ShioriCall;
pub fn on_minute_change(now: TimePoint, snapshot: &ExecutionSnapshot) -> ShioriCall;
/// いつも GET・Reference3＝1。再生できるときにだけ呼ぶ。
pub fn on_hour_time_signal(now: TimePoint, snapshot: &ExecutionSnapshot) -> ShioriCall;
```

| 番号 | 値 |
| --- | --- |
| 0 | 今と同じ（`now` を 1 時間で割った 10 進） |
| 1・2 | 今と同じ `0`（定数 2 つもこのファイルへ移す） |
| 3 | 話していなければ `1`、話していれば `0`。時報はいつも `1` |
| 4 | `snapshot.idle_secs` が在ればその 10 進。無ければ載せない（列は 4 つで終わる） |

- 3 つは、名前と「いつも GET か」だけを受け取る同じファイルの中の 1 つの関数から作る。
- `ExecutionSnapshot::idle_secs: Option<u32>` は、`State::snapshot`・`snapshot_with_choice` が `State::time` から写し、`snapshot_without_talk` は `None` にする。`Status` の計算には使わない。`sakura-time-critical` が同じ型に足す `time_critical` と、`currentghost-property-others` が写しを取る `StatusBoard` は、この欄の影響を受けない（どちらも `Status` だけを使う）。
- `events.rs` は `pub use super::events_time::{…};` で 3 つを再公開し、`lib.rs` の `events` にも 2 つを足す。今の `events::on_second_change` の道は変わらない。

### 返事の再生（`kanade/schedule/events.rs`）

`value_replaces_active_talk` の「置き換えない」側に `OnMinuteChange`・`OnHourTimeSignal` を足す。働きは 2 つある。

- 開始の種類が `StartKind::WhenIdle` になる（`start_kind.rs`）。交代モードで順番を待つゴーストに譲る今の決まりが、そのまま当たる。
- 話している最中に台本が届いても、`on_reply` の最後の腕が警告を残して捨てる。NOTIFY で送るので、ふだんは届かない。

同じ名前が、ほかの入口から来たときの動きは次のとおりで、どれも今の `OnSecondChange` と同じである。

| 入口 | 動き |
| --- | --- |
| `\![raise,OnMinuteChange]`・`\![notify,…]` | 今と変わらない。返事の名札は `ScriptRaise` で、台本は今の話を置き換える |
| MCP の `raise_event`・SHIORI の post | 今と変わらない。名札は SSTP のもの |
| 汎用の入口（`KanadeMsg::RaiseEvent`） | 許す名前になる。areka の中にこの名前で送る所は無い |

script 種別の記録は、台本が返ったときに元のイベントの名前を載せる今の仕組みに乗るので、`get_log` には `OnMinuteChange`・`OnHourTimeSignal` として現れる。`crates/` の本番のコードに、`OnSecondChange` の名前で特別扱いする所はほかに無い（grep で確認）。SHIORI/2.x の相手には、名前を選り分けない今の道で送られる。

### 許す名前の表

`key-press-event` の設計「許す名前の表」のとおりにする。`ALLOWED_EVENT_IDS` を説明ごと `schedule/events_allowed.rs` へ移し、`events.rs` に `#[path = "events_allowed.rs"] mod allowed;` と `pub use allowed::ALLOWED_EVENT_IDS;` を置く。`key-press-event`・`tasktray-balloon`・本書のうち、最初に実装した側が移し、後の側は表の末尾に行を足す。足す 2 行は次のとおりである。

```rust
    // 時刻の 2 語。分が変わったとき・正時に送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMinuteChange:1
    "OnMinuteChange",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnHourTimeSignal:1
    "OnHourTimeSignal",
```

`OnTalk`・`OnHour` を載せない今の決まりは変えない。

## 仮の答えと直す所

**M1〜M5 を測ることが、実装の最初のタスクである。** 送る順と時機を作る前に測り、SSP の版・手順・結果をこのフォルダに記録する（8.1）。違っていれば `requirements.md` の該当する要件と仮の答えの表を直す。正典の記述とも違うときは、直す前に開発者へ報告する（8.2）。測れなかった項目には「未確認」と書く（8.3）。

| 番号 | 仮の答え | 外れたら直す所 |
| --- | --- | --- |
| M1 順 | 時報 → 分 → 秒 | `SEND_ORDER`。時報が先頭でなくなるなら、送る時に話していれば待ちへ入れる分岐を `settle` に 1 つ足す |
| M1 台本の後 | 後のイベントは NOTIFY・Reference3＝0 | 送らないなら、`settle` で話し始めていたら `rest` を空にする。GET のまま送るなら、開発者に聞く（返った台本の置き場が要る） |
| M1 空の返事 | 200 で 0 文字は「返事なし」。後のイベントは GET のまま | `route` の 0 文字の返事の腕を外す |
| M2 | 時計の分が変わったとき | 起動から 60 秒ごとなら、段 1 の「分が変わったか」を `now`（`TimePoint`）の 60 秒の区切りで見る。正時の判定は時計のまま残す |
| M3 | 分は 1 回。正時は着いた分が 0 のときだけ | 飛び越した正時も送るなら、段 1 の E で「正時を迎えた」を はい にする。分を数だけ送るなら `Judged::minute` を回数に替える。Windows の夏時間の切り替わりで `GetLocalTime` が例 17・18 のように動くかも、ここで見る |
| M4 | 同じ「時」の間だけ待つ | 段 1 の E の `HourPassed` の条件。短い期限なら、`now` と `w` の差で比べる |
| M5 | 秒の切り捨て・10 進の整数。眠りの分は足し引きしない | 書き方は `events_time.rs`、眠りの扱いは `os_clock.rs` の `idle_between`。`GetTickCount` が眠りの間も進むかも測る |

どの値が外れても、直しは上の所で済み、値を渡す道・連鎖・相の扱いは変わらない見込みである。

## Requirements Traceability

| 要件 | 実現する所 | テスト |
| --- | --- | --- |
| 1.1 | `judge` の E・F、許す名前の表 | J・S |
| 1.2, 1.3 | `on_minute_change`・`settle` が送る直前に組む | R・S |
| 1.4 | `judge` の A1・A2 | J・S |
| 2.1, 2.2, 2.3 | `judge` の段 2 | J・S |
| 2.4 | `on_hour_time_signal` | R |
| 2.5 | `begin` が送る刻みの `now` と放置の秒数を使う | S |
| 2.6, 2.7 | `judge` の F・E | J |
| 3.1, 3.2 | `SEND_ORDER`・`settle` | S・A |
| 3.3 | 送る直前のスナップショット | S |
| 3.4, 3.6 | `value_replaces_active_talk` の 2 語・`start_kind` | S |
| 3.5 | 今の 204 の腕（何も返さない）・0 文字の返事の腕 | S |
| 3.7 | `on_tick` の順（変えない） | P |
| 4.1, 4.2, 4.3, 4.4, 4.5 | `judge` の B・C・E・F | J |
| 5.1 | `os_clock`・`begin` の切り捨て | O・S |
| 5.2, 5.4 | `events_time.rs` の Reference4・`idle_secs` | R・S |
| 5.3 | 1 つの関数で組む・`actor_clock` が刻みに 1 回読む | R・A |
| 5.5 | `GetLastInputInfo` だけを使う | レビュー |
| 6.1 | `State::time` はゴーストごと | A |
| 6.2, 6.3 | 刻みは止めない・`StartKind::WhenIdle` | S |
| 6.4 | `note_switching`・`Scene::Switching`・終了の相は何もしない | J・P |
| 6.5 | 話の完了から直に進む今の道 | P |
| 6.6 | 相を出た時の後始末・次のゴーストは新しい `State` | P |
| 6.7 | 切り替えの 4 相で待ちを残す | J・P |
| 6.8 | 判定に進むまで扱い済みの時刻を動かさない | P |
| 7.1, 7.2, 7.3, 7.4 | 「記録」の表 | P |
| 8.1, 8.2, 8.3 | 「仮の答えと直す所」・最初のタスク | — |
| 8.4 | 値はどのテストでも渡す | J・S・P・A |
| 8.5 | `read_clock` が `None` の今のテスト＋分が変わらない刻みのテスト | S・今のテスト |
| 8.6, 8.7 | 「文書」の節 | `ukadoc-survey` |

テストの記号は次の節の見出しに対応する。

## Error Handling

- 放置の時間を読めない: Reference4 を載せずに送り、警告を 1 回だけ残す（`TimeEvents`）。
- SHIORI のエラー応答: 今の殻が「返事なし」に写すので、連鎖は続く。
- 輸送の失敗・手伝いのプロセスの終わり: 今の `OnSecondChange` と同じに故障として降ろし、残りを捨てる。クリックや選択肢のような免除には入れない。
- どの場合もメッセージボックスを出さず、送り直さない。

## Testing Strategy

どのテストも、時刻と放置の時間を値で渡す。本物の時計と入力を読むのは、`#[ignore]` を付けた 1 本だけである。

- **J・`time_judge_tests.rs`**: 「例」の表の 21 行を、場面を替えて 1 行ずつ確かめる。戻りが 59,999 ミリ秒と 60,000 ミリ秒の境目、記録の材料（`notes`）も等値で比べる。加えて、種を固定した乱数で刻みの列を作り、「1 つの正時に時報は 1 回まで（時計が 1 分以上戻ったときを除く）」「待っている正時より前に時報を送らない」「1 つの刻みで分は 1 回まで」が破れないことを確かめる。
- **`wall_clock.rs` の中**: 通しの分が、月末・年末・2 月 28 日と 29 日（うるう年とそうでない年・2100 年）をまたいで 1 ずつ増える。
- **R・`events_time_tests.rs`**: 3 つの名前で、GET と NOTIFY・Reference の 5 要素・放置の秒数が無いときの 4 要素を確かめる。`on_second_change` の Reference0〜3 は、値を直に書いた期待で今と同じことを確かめる。
- **S・`time_events_tests.rs`**（`step` に刻みと返事を順に入れる）:
  - 全部 204 なら時報 GET → 分 GET → 秒 GET。時報に台本が返ると、翻訳の後に再生の開始が 1 つ出て、分と秒が NOTIFY・Reference3＝0 になる。分に台本が返ったときと、話している最中も同じに確かめる（1.2, 1.3, 3.1〜3.3）。
  - 時報と分に 0 文字の台本が返ると、再生の開始が 0 件で、次のイベントが GET・Reference3＝1 で届く。時報に 0 文字、分に台本を返すと、分の台本が再生される。`OnSecondChange` への 0 文字の返事は今と同じである（3.5）。
  - 前の返事を入れるまで、次の要求が出ない（3.2）。
  - 台詞の間に正時を迎え、終わった次の刻みで時報が 1 回だけ出る。Reference0・4 は送る時の値になる（2.2, 2.3, 2.5）。列に台本があれば、それが先に始まる。
  - 再生の開始が `WhenIdle` で、204 では行動が 0 件になる（3.4, 3.5, 6.3）。
  - 放置 64,999 ミリ秒で `64`。読めないときに 4 要素（5.1, 5.4）。
  - 分が変わらない刻みで、値の口が在っても、送るのは秒の 1 本だけで、Reference0〜3 が値の口の無いときと同じ（8.5）。
- **P・`time_events_phase_tests.rs`**:
  - 時間切れの刻みで分が変わり、次の刻みで分が 1 回届く（6.8）。話していない終了の保留では時刻のイベントを送らない（3.7）。
  - 切り替えの間に分と正時が過ぎ、取りやめの後に送られない。切り替えの前からの待ちは、同じ「時」なら取りやめの後に送られ、違えば送られない（6.4, 6.7）。
  - 終了・切り替え・強制の終了・故障で待ちを捨て、理由つきの記録が 1 件ずつ出る（6.5, 6.6, 7.1）。連鎖の途中の故障で、残りが送られない。
  - 読めない → 読めない → 読める → 読めない、で警告が 2 件（7.3）。台本が返らない正時の刻みで `info` 以上が 0 件（7.4）。記録は `log-capture-kit` で捕まえる。
- **A・`actor_clock_tests.rs`**（本物の殻と偽の SHIORI）: `Tick` 1 通で読む関数が 1 回呼ばれ、ほかのメッセージでは呼ばれない。SHIORI が最初の返事を止めている間に溜まった 3 通が、時計を 3 分進めた後の処理で分 1 回にまとまる（4.1）。連鎖の途中に届いた `CloseRequest` は、3 本を送り終えてから処理される。2 つの kanade が別々に待ちを持つ（6.1）。
- **areka-ghost・`runtime_read_clock_tests.rs`**: `runtime_choice_wake_tests.rs` と同じ組み立てで、`TickerConfig` に渡した関数の値が Reference4 に載る。渡さなければ 4 要素のまま。
- **O・`os_clock_tests.rs`**: `SYSTEMTIME` の写し、`idle_between` の一周・0・少し先の値。`ghost_boot_options` と `GhostBootInputs::production` の両方が読む関数を持つ。本物の OS を 1 回読むテストは `#[ignore]` にする。
- **今のテスト**: `KanadeConfig` と `TickerConfig` の既定が `None` なので、本物の刻み役を使うテストにも分の境目は入らない見込みである。直すのは「変えるファイル（テスト）」の所だけにする。
- **実機**: M1〜M5 の後、「紺野ややめ」で 0 分の時報・台詞の途中の正時・`OnMinuteChange` の Reference4 を見る。

### 本物の `areka.exe` を起こすテストが 0 分に当たったとき

`crates/areka/tests/` のこの群では、本物の時計を読むので分の境目が入る。本番に試験用の止め口は作らない。

- `emo2` を起こすテストは、`emo2` の辞書に 2 つの名前が無いので、要求が増えるだけで台詞は増えない見込みである。
- 台詞が増えうるのは、0 分に時報を返す `konnoyayame` を使う `startup_install_real_run.rs`・話の長さを時間で待つ `window_link_real_run.rs`（検体 `pasta-in-windows` の返事は未確認）・`emily4` を呼ぶ `reactor_real_run.rs` の通知領域の組・`dot_sakura_alias_real_run.rs`（`#[ignore]`）の 4 本である。後の 2 つの検体が 0 分に何を返すかは調べていない。
- 実装の最後に、この 4 本を 0 分をまたがない時刻と、またぐ時刻に 1 回ずつ回す。またぐと落ちるテストが在れば、時間で待つ所を記録の行で待つ形に直す。判定を緩めない。

## 文書（実装のときに書く）

- **実装の始め**: 網羅台帳の `OnMinuteChange`・`OnHourTimeSignal` の `owner` を登記し、`roadmap-draft.md` に `[[spec]]` の行（`owner_count = 2`）が無ければ足して、`[briefs].count` を行数に合わせる。
- **網羅台帳 `ledger/shiori.toml`**: 2 行を `implemented` にし、根拠に許す名前の表・`events_time.rs`・送る所・テストを書く。`OnSecondChange` の行は、構築関数の場所を `events_time.rs` に直し、Reference4 を載せたことを足す（8.6）。`OnHourTimeSignal` の行に在る「`OnHour` は載せない」の説明は残す。測れなかった項目は「未確認」と書く。報告を道具で作り直し、`briefing.md` の件数を直して `cargo test -p ukadoc-survey` を通す。
- 許す名前の表をこの spec が移すなら、台帳と `briefing-shiori.md` に在る「許可表は `schedule/events.rs`」の記述を `events_allowed.rs` に直す。
- **`doc/COMPAT_ARCHITECTURE.md` §8**（8.7）: 次の行を足す。
  - 3 つが重なるときの順と、先に台本が返ったときの後のイベント。
  - 「1 分ごと」の数え方と、時計が飛んだとき（進んだ・1 分未満の戻り・1 分以上の戻り）。
  - 正時の待ちの期限と、終了・切り替えで捨てること。
  - Reference4 の数え方と、読めないときに載せないこと。
  - 隠れているゴーストへの `OnSecondChange` の今ある行を、3 つのイベントの行に広げる。

## 隣の spec と実装の順

どの spec の着地も待たない。後から実装する側が、その時の `main` に合わせる。

| 隣の spec | 重なる所 | 決まり |
| --- | --- | --- |
| `key-press-event`・`tasktray-balloon` | 許す名前の表 | 先の側が移し、後の側は末尾に足す |
| `os-state-events` | 許す名前の表・起動の相・`KanadeConfig`・`runtime.rs` | 表は同じ形で移す。相手が足す起動の相 `BootBattery` は、「相を出た時」の表の「何もしない」に入る。値を読む口は別々の欄なので重ならない |
| `shiori-capability-notify` | `events.rs`・`mod.rs`・`types.rs` | 同時に実装しない。本書が先なら、相手の 2 行は `events_allowed.rs` に入る |
| `sakura-time-critical` | `step_with`・`steady.rs`・`msg.rs`・`status.rs`・`status_derive_tests.rs` | 相手は `choice_carry::settle` の次、本書は `translate::after` の次に足すので、行は重ならない |
| `currentghost-property-others` | `actor.rs` に 2 行・`KanadeConfig` | `StatusBoard` の写しに `idle_secs` が入るが、使われない |
| `ondestroy-on-exit` | `mod.rs`・`actor.rs` に 2 行 | 上の「相を出た時」のとおり、影響しない |
| `makoto-dll-host`・`shell-tooltip` | `actor.rs` に数行 | 本書は `actor.rs` の行を増やさない。全部が着地すると 1,000 行に近いので、後の側が数える |
| `system-property-values` | 時計と放置の時間・`runtime.rs` | 「OS を読む所」のとおり |

## Security Considerations

読むのは最後の入力の時刻だけで、キーやボタンの種類は読まない。放置の秒数は SHIORI の要求にだけ載せ、`info` 以上の記録には残さない。`debug` の記録に残すのは時計の時刻だけである。

## Performance & Scalability

ゴースト 1 体につき、1 秒に OS の呼び出しが 3 つ（どれもすぐ戻る）、1 分に SHIORI の往復が 1 本増える。正時の刻みは、時報の分がもう 1 本増える。往復の上限は今と同じである。待機の CPU への影響は測っていないので、実装の終わりに `idle-cpu-load` の判定（定常の平均 3.0% 未満）で見る。
