# Design Document: backlog-canon-store

## Overview

**Purpose**: ゴーストが話した字を、1 本ごとの項目と、話者とサーフェスごとの行にしてメモリへ貯める。正典の `\__v[disable]` と `\__v[alternate,文字列]` の区間も、貯める時に効かせる。

**Users**: 直接使うのは、後の spec `backlog-viewer`（一覧の窓）と `backlog-marks-rollback`（目印と巻き戻し）である。ゴーストの作者は、`\__v` を書いて貯める字を選べるようになる。一覧の窓が着くまで、利用者の画面は変わらない。

**Impact**: 台本の合図を受ける受け口が 1 つ増え、`GhostSession` が置き場を 1 つ持つ。`\__v` は「知らないタグ」ではなくなる。バルーン、サーフェス、台本の時刻、SHIORI へ送るイベントは変わらない。

### Goals

- 要件 1〜7 を、置き場・受け口・引数の読み手・起動の手渡しの 4 つの新しい部品で満たす。
- 置き場の確保量を、台本の内容によらず 1 MiB 以下に抑える。
- 後の 2 本の spec が、置き場を作り直さずに読む口を使える形にする。

### Non-Goals

- 一覧の窓、目印、巻き戻し、バックログを空にする命令、`\![play,again]` の扱い。
- 選んだ答えと入力ボックスの文字の記録、ファイルへの保存、音声合成。
- パラレル、`\_q`、早送り、SSTP の受信。どれも今の areka に無い。

## Boundary Commitments

### This Spec Owns

- 項目と行の型、置き場 `BacklogStore`、読む口（`snapshot`・`revision`）、上限と捨て方。
- 台本の合図から項目と行を作る決まり（`BacklogCueSink`）。
- `\__v` の運搬名 `VOICE_TAG_CARRIER`、引数の読み方 `read_voice_tag`、読む段と組み立ての段の腕、受け取り手の表の行。
- 置き場の寿命。`GhostSession` が持ち、`GhostSession` と一緒に落ちる。欄は、席に据えた後も席の表 `GhostSeats` に残る部分 `SeatedSession` に置く。

### Out of Boundary

- 項目へ載せる目印と出どころ、ある項目から後ろを捨てる操作（`backlog-marks-rollback`）。
- 行のサーフェスの指定から顔の画像を作ること、別名を番号へ直すこと（`backlog-viewer`）。
- パラレルの流れへこの受け口を付けないこと（`parallel-visual-script`）。
- `\_q` の範囲を受け口へ知らせること（`sakura-time-directives`）。
- `\__v` を音声合成へ効かせること。

### Allowed Dependencies

- `areka-parsers` は `\__v` の名前と読み方だけを持ち、バックログを知らない。
- `areka-sakura` は `areka-parsers` の読み方を呼ぶ。置き場を知らない。
- `areka-ghost` の新しい 2 ファイルは `areka-parsers`・`areka-sakura`・`tracing`・標準ライブラリだけを使う。窓、World、kanade には触れない。
- `areka-session` は `areka-ghost` の置き場と受け口、`areka-runtime` の `ScopeGate` を使う。
- 新しい外部クレートは足さない。テスト用に、ワークスペース内の `alloc-count-kit` を `areka-ghost` へ足す。
- `crates/areka-runtime/src/lib.rs` と `crates/areka-ghost/src/runtime.rs` は変えない。

依存の向き: `areka-parsers` → `areka-sakura` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。左の層だけを使う。

### Revalidation Triggers

- `BacklogItem`・`BacklogLine`・`BacklogSnapshot` の欄、見分けの値、変化の印の意味が変わる時。
- 項目と行の分け方が変わる時（SSP の測りの結果を含む）。
- 置き場の持ち主が `GhostSession` でなくなる時。
- `\__v` の運搬名、引数の形、`compile.rs` の「合図が `\__v` だけなら空にする」条件が変わる時。
- 1 つの字のまとまりが、2 つ以上の合図に分かれて届くようになる時、または届かずに飛ばされるようになる時（早送り）。

## Architecture

### Existing Architecture Analysis

- `dispatcher.rs` の `play` は、台本ごとに全部の受け口を `BootCueSink::clone_box` で複製し、直後に `begin_talk` を呼ぶ。前の台本の複製は、次の複製より前に落ちる。**2 本の台本が同時に貯めることは無い。**
- 1 つの字のまとまりは `CueCommand::Text` 1 個で、表示の始まる時刻に丸ごと届く（`compile.rs` の `Instruction::Text` の腕）。
- `compile.rs` は、合図が 1 つでもあれば頭に `ClearAll` を置く。合図が 0 個の台本は `drive.rs` の `is_empty()` の道で即座に終わる。
- SHIORI だけの読み直し（`ghost_session_runtime.rs` の `rebuild_runtime_in_place`）は実行系を作り直すが、`GhostSession` は席に残る。ゴーストの切り替えと読み直し（`ghost_switch_boot.rs` の `take_down`）は `GhostSession` ごと降ろす。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[台本] --> Decode[decode の腕]
    Decode --> Compile[compile の腕]
    Reader[read_voice_tag] --> Decode
    Reader --> Compile
    Reader --> Sink
    Compile --> Gate[ScopeGate]
    Gate --> Sink[BacklogCueSink]
    Sink --> Store[BacklogStore]
    Session[GhostSession] --> Store
    Boot[backlog_boot] --> Sink
    Session --> Boot
    Viewer[後の spec の読み手] --> Session
```

**選んだ形**: 研究の案 C。型と受け口は `areka-ghost`、持ち主は `areka-session` に置く。

- 案 A（実行系が持つ）は、SHIORI だけの読み直しで置き場を取り出して渡し直す必要がある。案 C では置き場が `GhostSession` に残るので、寿命の決まりが 1 つで済む。
- `areka-session` の中だけで済ませる案 B は、純粋な部品を窓のあるクレートへ入れることになる。
- 今のコードに、案 C と食い違う所は見つからなかった。

**残した形**: 台本ごとの状態は受け口の複製が持ち（`script_raise_sink.rs` と同じ）、台本をまたぐ状態は置き場が持つ。タグは運搬名の汎用の合図で運ぶ（`\v`・`\j` と同じ）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読み | `areka-parsers`（ワークスペース内） | `\__v` の読み | 依存は増えない |
| 組み立て | `areka-sakura`（同） | 合図への写し、警告 | 同上 |
| 置き場 | `std::sync::{Arc, Mutex}`・`std::time::SystemTime` | 共有と日時 | 標準ライブラリだけ |
| 記録 | `tracing`（ワークスペースの版） | 警告とエラー | 同上 |

## File Structure Plan

### New Files

| ファイル | 責務 | 見込みの行数 |
|---|---|---|
| `crates/areka-parsers/src/sakura/voice_tag.rs` | 運搬名 `VOICE_TAG_CARRIER`、`VoiceTag`、`read_voice_tag` | 50 |
| `crates/areka-parsers/src/sakura/voice_tag_tests.rs` | 引数の形の表と、読む段の印のテスト | 110 |
| `crates/areka-sakura/src/compile_voice_tests.rs` | `\__v` の有無で合図の列が変わらないことのテスト | 160 |
| `crates/areka-ghost/src/backlog_store.rs` | 項目と行の型、置き場、上限、読む口 | 340 |
| `crates/areka-ghost/src/backlog_store_tests.rs` | 上限、メモリ、読む口、鍵のテスト | 320 |
| `crates/areka-ghost/src/backlog_sink.rs` | 合図から項目と行を作る受け口 | 190 |
| `crates/areka-ghost/src/backlog_sink_tests.rs` | 台本 → 項目の表のテスト | 300 |
| `crates/areka-ghost/src/backlog_talk_tests.rs` | dispatcher を通した置き換え、終了のテスト | 180 |
| `crates/areka-session/src/backlog_boot.rs` | 起動の手渡し（預ける・受け口にする・引き取る） | 80 |
| `crates/areka-session/src/backlog_boot_tests.rs` | 寿命のテスト（切り替え、読み直し、失敗、LogSink） | 320 |

### Modified Files

行数は 2026-12-23 の実測。どれも 1,000 行の上限に届かない。

| ファイル | 今 → 見込み | 変えること |
|---|---|---|
| `crates/areka-parsers/src/sakura/mod.rs` | 55 → 62 | `voice_tag` の宣言と `pub use` |
| `crates/areka-parsers/src/sakura/decode.rs` | 494 → 520 | `decode_bare` と `decode_tag` に `"__v"` の腕、共通の `decode_voice`。正典の URL の行（`// ukadoc:`）は `decode_tag` の腕だけに付ける |
| `crates/areka-sakura/src/compile.rs` | 667 → 705 | `\__v` の数え、警告、合図を空にする条件 |
| `crates/areka-ghost/src/lib.rs` | 85 → 95 | モジュールの宣言と説明。確保量を数えるための `#[cfg(test)]` の `#[global_allocator]`（`areka-seriko` などと同じ形） |
| `crates/areka-ghost/Cargo.toml` | — | テスト用の依存に `alloc-count-kit`（ワークスペース内）を足す |
| `crates/areka-runtime/src/consumer_ledger.rs` | 462 → 475 | `CommandConsumer::BacklogSink` と行 `(VOICE_TAG_CARRIER, None, BacklogSink)` |
| `crates/areka-session/src/lib.rs` | 181 → 184 | `backlog_boot` の宣言 |
| `crates/areka-session/src/runtime_boot.rs` | 238 → 246 | `boot_runtime` が受け口を末尾に足す。`runtime_sinks` は変えない |
| `crates/areka-session/src/ghost_session.rs` | 763 → 782 | `SeatedSession` の欄 `backlog`、`boot_wired` と `boot_ghost` の結線 |
| `crates/areka-session/src/ghost_session_handle.rs` | 224 → 234 | 読む口 `SeatedSession::backlog`、`for_test` の欄 |
| `crates/areka-session/src/ghost_session_runtime.rs` | 218 → 222 | `rebuild_runtime_in_place` が同じ置き場を預ける |
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | — | `\__v` の行（実装を始める時に登記） |
| `doc/compat-architecture.md` §8 | — | 角括弧なし `\_` タグの行から `\__v` を外し、持ち主を書く。バックログの行を足す（「実装の順番」の 6） |

`doc/ukadoc-coverage/report/` は生成物なので、手で直さず作り直す。

### 直す既存のテスト

| ファイル | 直すこと |
|---|---|
| `crates/areka-parsers/src/sakura/parse_bare_tag_tests.rs` | `:32` の表から `__v` を外して 9 綴りにする。`:93-94` と `:134-141` の期待を `GenericCommand` にする |
| `crates/areka-runtime/src/consumer_ledger_test_support.rs`（192） | 見本 `(VOICE_TAG_CARRIER, None, ["disable"])` を足す |
| `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`（284） | `runtime_sink_of` の「外の担当」の腕に `BacklogSink` を足す。13 の受け口の数は変わらない |
| `crates/areka-runtime/src/script_restriction_tests.rs` | `probe_for` の網羅の `match` の `panic!` の腕に `BacklogSink` を足す（足さないとテストの組み立てが止まる） |
| `crates/log-capture-kit/tests/alloc_count_guard_test.rs` | `KNOWN_DEV_DEPENDENTS` に `areka-ghost` を足す |
| `crates/areka/src/mcp/check_script_judge_tests.rs` | `\__v` の正しい形と読めない形の例を足す |

`crates/areka-session/src/runtime_boot_tests.rs` の「受け口は 15」は**変わらない**。バックログの受け口は `runtime_sinks` の外で足すためである。`boot_runtime` を直に呼ぶテスト（`runtime_boot_tests.rs`・`readme_script_e2e_tests.rs`・`script_security_e2e_tests.rs`）は、置き場を預けないので警告 `backlog_not_offered` が 1 行出る。この 3 ファイルに、起動の警告の数を固定する行は見つからなかった。

## System Flows

### 置き場の手渡しと寿命

```mermaid
sequenceDiagram
    participant S as ghost_session boot_wired
    participant B as backlog_boot
    participant R as runtime_boot boot_runtime
    participant G as GhostSession
    S->>S: 空の置き場を作る
    S->>B: offer 置き場の写し
    S->>R: prepare_runtime の後に呼ぶ
    R->>B: take_sink
    B-->>R: ScopeGate で包んだ受け口
    R-->>S: 実行系 または 失敗
    S->>B: withdraw 残りを捨てる
    S->>G: 成功なら置き場を欄に入れる
```

席は起動の時にまだ無い。そのため席の表は使わず、置き場を `World` に一時的に預けて `boot_runtime` へ渡す。`boot_runtime` は `ghost_session::boot_wired` が `areka_runtime::prepare_runtime` の後に直に呼ぶ。引数は増やさない。

| 出来事 | 呼ばれる関数 | 置き場 | 要件 |
|---|---|---|---|
| 起動、切り替え先の起動、2 体目以降の起動 | `boot_ghost`・`boot_ghost_strict`・`boot_extra_strict` → `boot_wired` | 新しい空の置き場。`GhostSession` の欄に入る | 1.2・5.6・5.7 |
| 起動の結線の失敗 | `boot_wired` が `Err` | `boot_runtime` の前の失敗なら `withdraw` が、後の失敗なら受け口が落ちて捨てられる | 5.7 |
| LogSink の起動 | `boot_ghost` の倒れ先 | もう 1 つ新しく作り、`ghost_boot_options` の戻りの `sinks` の末尾に受け口を足す | 1.2 |
| LogSink の起動も失敗 | 同上 | 空の置き場を持つ `GhostSession` が残る。読むと空の並びが返る | 6.5 |
| SHIORI だけの読み直し | `rebuild_runtime_in_place` | `GhostSession` の置き場の写しを `offer` する。項目も直近のサーフェスも残る | 5.8・6.2 |
| 上の失敗（`BootFailed`） | 呼び手の `switch_to_default` → `take_down` | `GhostSession` と一緒に落ちる | 5.7 |
| ゴーストの切り替え、読み直し、終了 | `take_down`・`unseat` → `GhostSession::shutdown` | 同上 | 5.7 |
| シェル、バルーンの切り替え | 実行系も `GhostSession` も残る | 残る | 5.8 |

`rebuild_runtime_in_place` は、古い実行系の `shutdown` が台本のスレッドと合流した後に `offer` する。古い受け口が後から書くことは無い。

### `\__v` だけの台本

`compile.rs` の `scan` に、作った `\__v` の合図の数 `voice_marks` を持たせる。選択待ちの区切りを足した後、`ClearAll` を置く判定の直前に、次の条件を見る。

> `voice_marks > 0 && cues.len() == voice_marks` なら、合図の列を空にする。strict の控えは `cue_spans` を空にし、`pending` の順番を全部 0 にする。

その後の `if !append && !cues.is_empty()` は変えない。結果は次のとおり、今と同じになる。

| 台本 | 今の合図 | この設計の合図 |
|---|---|---|
| `\__v[disable]\e`・`\__v\1\e`・`\__v[bad]` | なし（即座に終わる） | なし |
| `\__v\*\e`・`\*\__v` | なし（`\*` は合図を作らない） | なし |
| `\__v\w9` | `ClearAll`・待ち | `ClearAll`・`\__v`・待ち |
| `\__v\p[2]`・`\__v\s[1]` | `ClearAll`・その合図 | `ClearAll`・`\__v`・その合図 |
| `\C\__v[disable]` | 追記の合図 | 追記の合図・`\__v` |
| `\__v\Cあ` | `ClearAll`・字（`\C` は先頭でない） | `ClearAll`・`\__v`・字 |
| `\__v` だけで、前の選択肢の待ちを引き継ぐ | `ClearAll`・選択待ちの区切り | `ClearAll`・`\__v`・選択待ちの区切り |

- `\__v` の合図は長さ 0 で、最初の合図にならない。`BalloonLifecycleSink` は最初の合図（`ClearAll` か追記）で `TalkStarted` か `TalkAppended` を送るので、送る時刻は変わらない。表示の終わりの時刻も、長さ 0 なので延びない。
- `\__v` は今も `Raw` として字のまとまりを 2 つに分けている。1 字ごとの時刻は変わらない。
- 確かめ: リポジトリの写しに同じ変更を入れ、21 本の台本を、選択肢の待ちの引き継ぎの有無と strict の有無で組み立てた。今も `Raw` になる `\__q` を同じ位置に置いた台本と比べ、`\__v` の合図を除いた列、終わりの理由、表示の終わりの時刻が一致した。Linux での試作の結果であり、リポジトリには入れていない。

**`parallel-visual-script` との合わせ方**: 同じ判定の行を両方が変えうる。`voice_marks` は「それだけでは台本を空でなくしない合図の数」という意味で書く。パラレルの側が同じ性質の合図を足すなら、この数に加える。パラレルの区間の表には `ClearAll` を置かないので、その表にはこの条件を使わない。後から着く側が合わせる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 1 本を 1 項目で末尾に足す | BacklogCueSink, BacklogStore | `append` | 台本 → 項目の表 |
| 1.2 | 届いた道と窓によらず起動から貯める | backlog_boot, GhostSession | `offer`・`take_sink`・`sink_for` | 手渡しと寿命 |
| 1.3 | 字の無い 1 本は項目なし | BacklogStore | `append` の空白の決まり | 表の 16・20 |
| 1.4 | 選択肢の文を改行で区切って貯める | BacklogCueSink | `after_choice` | 表の 11〜13 |
| 1.5 | 選んだ文字は貯めない | BacklogCueSink | 合図に無いので受けない | — |
| 1.6 | バルーンに出る字と同じ字 | BacklogCueSink | `CueCommand::Text` をそのまま使う | 表の 17 |
| 1.7 | パラレルは貯めない | 引き継ぎの約束 | 受け口を付けない | 引き継ぎの約束 |
| 1.8 | `\_q` だけの 1 本は貯めない | 引き継ぎの約束 | — | 引き継ぎの約束 |
| 1.9 | `\![embed]` の続きは同じ項目 | BacklogCueSink, BacklogStore | 書きかけの状態の受け渡し | ほかの spec との順 |
| 2.1 | スコープで行を分ける | BacklogStore | `append` | 表の 1・2 |
| 2.2 | サーフェスで行を分ける | BacklogStore | `note_surface`・`append` | 表の 3・4 |
| 2.3 | 行の中身 | BacklogLine | 4 つの欄 | — |
| 2.4 | 指定が無ければ「指定なし」 | BacklogStore | `surface: None` | 表の 2 |
| 2.5 | 前の 1 本のサーフェスを引き継ぐ | BacklogStore | 直近のサーフェスの表 | 表の 21 |
| 2.6 | `\n` を行の中に残す | OpenLine | `newline` | 表の 5 |
| 2.7 | `\c` は改行で区切る | OpenLine | `separate` | 表の 6〜8 |
| 2.8 | `\_l` は改行で区切る | OpenLine | `separate` | 表の 9 |
| 2.9 | 頭と終わりに改行を残さない | OpenLine, BacklogStore | 改行の保留 | 表の 5・10 |
| 2.10 | 上限を越えるスコープは貯めない | backlog_boot | `ScopeGate` で包む | 手渡しと寿命 |
| 2.11 | `\x` は改行で区切る | BacklogCueSink | `ClearPage` で `separated` | ほかの spec との順 |
| 3.1 | `disable` の区間 | BacklogCueSink | `Section::Disable` | 表の 22・23 |
| 3.2 | `alternate` の区間 | BacklogCueSink | `Section::Alternate` | 表の 24・25 |
| 3.3 | 閉じ | read_voice_tag | `VoiceTag::Close` | 表の 27 |
| 3.4 | 区間の中の新しい指定 | BacklogCueSink | 区間の置き換え | 表の 27 |
| 3.5 | 次の 1 本へ持ち越さない | BacklogCueSink | `clone_box` で初期化 | 表の 21 |
| 3.6 | スコープとサーフェスは区間で止めない | BacklogCueSink | `Emote` は区間を見ない | 表の 28 |
| 3.7 | 全部 `disable` なら項目なし | BacklogCueSink | `append` を呼ばない | 表の 23 |
| 3.8 | 字の無い区間は `alternate` を貯めない | BacklogCueSink | 最初の字で 1 回だけ取り出す | 表の 26 |
| 3.9 | 読めない引数 | read_voice_tag, compile | `VoiceTag::Unreadable`・`voice_tag_unreadable` | 表の 29 |
| 3.10 | 表示を変えない | compile | `voice_marks` の条件 | `\__v` だけの台本 |
| 3.11 | 区間を `\![embed]` の続きへ持ち越す | BacklogCueSink | 書きかけの状態の受け渡し | ほかの spec との順 |
| 4.1 | `\C` は新しい項目 | BacklogCueSink | 台本ごとに項目を作る | 表の 19 |
| 4.2 | 止まるまでの字を残す | BacklogCueSink | 届いた合図だけを貯める | `backlog_talk_tests.rs` |
| 4.3 | まとまりは丸ごと | BacklogStore | `append` は 1 まとまりを 1 回で足す | 同上 |
| 4.4 | 速く出ても同じ項目 | BacklogCueSink | 合図の時刻を読まない | 引き継ぎの約束 |
| 4.5 | 次の 1 本に混ぜない | BacklogCueSink | `clone_box` で `OpenLine` を空に戻す | 表の 21 |
| 5.1 | 100 行 | BacklogStore | `MAX_LINES` | 捨て方 |
| 5.2 | 256 KiB | BacklogStore | `MAX_BYTES` | 捨て方 |
| 5.3 | 1 行の切り詰め | BacklogStore, BacklogCueSink | `Appended::Clipped`・`backlog_line_clipped` | 捨て方 |
| 5.4 | 空の項目を無くす | BacklogStore | 捨て方 | 捨て方 |
| 5.5 | メモリを増やし続けない | BacklogStore | 確保の上限 | メモリの見積もり |
| 5.6 | ゴーストごとに分ける | GhostSession | 置き場は 1 体に 1 つ | 手渡しと寿命 |
| 5.7 | 終了、切り替え、読み直しで捨てる | GhostSession | `take_down` で落ちる | 手渡しと寿命 |
| 5.8 | シェル、バルーン、SHIORI だけなら残す | GhostSession, backlog_boot | `rebuild_runtime_in_place` の `offer` | 手渡しと寿命 |
| 5.9 | ファイルに保存しない | BacklogStore | 書く口を持たない | — |
| 6.1 | 古い順の全部 | BacklogStore | `snapshot` | — |
| 6.2 | 変わらない見分けの値 | BacklogItemId | 通し番号 | — |
| 6.3 | 変化を知る | BacklogRevision | `revision` | — |
| 6.4 | 壊れた形で返さず、再生を止めない | BacklogStore | 1 つの鍵と写し | 鍵 |
| 6.5 | 空の並び | BacklogStore | `snapshot` | — |
| 7.1 | 今の動きを変えない | compile, BacklogCueSink | 受け口は読むだけ | `\__v` だけの台本 |
| 7.2 | 失敗を記録して続ける | BacklogCueSink, BacklogStore | 記録の表 | Error Handling |
| 7.3 | 正しい `\__v` は知らせない | decode, ConsumerLedger | 腕と行 | — |
| 7.4 | 読めない `\__v` を知らせる | decode | `ReadNote::ArgumentDefaulted` | — |
| 7.5 | 網羅台帳 | 網羅台帳の行 | `degraded` と `note` | 実装の順番 |
| 8.1 | 最初に SSP で測る | 実装の順番 | — | Windows でしか測れない値 |
| 8.2 | 違えば直すか理由を残す | 同上 | — | 同上 |
| 8.3 | 骨組みが変われば止める | 同上 | — | 同上 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| VoiceTag（`voice_tag.rs`） | areka-parsers | `\__v` の引数を読む唯一の関数 | 3.3・3.9・7.3・7.4 | なし | Service |
| ScriptCompile（`compile.rs`） | areka-sakura | 合図への写し、警告、空の判定 | 3.9・3.10・7.1 | VoiceTag（P0） | Service |
| BacklogStore（`backlog_store.rs`） | areka-ghost | 項目と行、上限、読む口 | 1.1・1.3・2.1〜2.9・5.1〜5.5・5.9・6.1〜6.5 | std（P0） | Service, State |
| BacklogCueSink（`backlog_sink.rs`） | areka-ghost | 合図を区間の決まりに通して貯める | 1.1・1.4〜1.6・3.1〜3.8・4.1〜4.5・7.2 | BacklogStore（P0）, VoiceTag（P0） | Event, State |
| BacklogBoot（`backlog_boot.rs`） | areka-session | 起動の手渡し | 1.2・2.10・5.7・5.8 | `ScopeGate`（P0） | Service |
| ConsumerLedger の行 | areka-runtime | `\__v` に担当がいると宣言する | 7.3 | VoiceTag（P1） | State |

### areka-parsers

#### VoiceTag

```rust
/// `\__v` を載せる汎用コマンドの運搬名。
pub const VOICE_TAG_CARRIER: &str = "\\__v";

/// `\__v` の引数の読み。
pub enum VoiceTag<'a> {
    Close,
    Disable,
    Alternate(&'a str),
    Unreadable,
}

/// 命令の引数（`&[String]`）と合図の引数（`&[&str]`）の両方から読む。
pub fn read_voice_tag<S: AsRef<str>>(args: &[S]) -> VoiceTag<'_>;
```

| 引数 | 答え |
|---|---|
| 無い（`\__v`・`\__v[]`）、空の 1 つだけ（`\__v[""]`） | `Close` |
| 第 1 引数が `disable`（第 2 引数から後ろは読まない） | `Disable` |
| 第 1 引数が `alternate` で、第 2 引数が空でない（第 3 引数から後ろは読まない） | `Alternate(第 2 引数)` |
| それ以外（`\__v[Disable]`・`\__v[alternate]`・`\__v[alternate,]`・`\__v[,x]`） | `Unreadable` |

- 綴りは大文字と小文字を区別し、前後の空白を落とさない。`,` を含む文字列は、ほかのタグと同じく `"…"` で囲む。
- `decode_voice` は `GenericCommand { name: VOICE_TAG_CARRIER, raw_args }` を作り、`Unreadable` の時だけ `ReadNote::ArgumentDefaulted` を付ける。`check_script` と strict は、この印から `unreadable_argument` を出す。`check_script_judge.rs` は変えない。
- `alternate` の文字列の中の `%username` は展開しない。今の読み方では、角括弧の中のシステム変数は展開されない。

### areka-sakura

#### ScriptCompile

- `GenericCommand` の腕で、名前が `VOICE_TAG_CARRIER` なら、合図の `actor` を今のスコープでなく**いつも 0** にして出し、`voice_marks` を 1 増やす。区間はスコープに依らない（要件 3.6）。今のスコープを書くと、上限を越えるスコープで書かれた `\__v` を `ScopeGate` が捨て、`\p[3000000000]\__v[disable]\p[0]秘密` の字が貯まってしまう。`read_voice_tag` が `Unreadable` なら、警告 `voice_tag_unreadable` を 1 行出す（綴りは先頭 64 字まで）。
- **警告を出すのはここだけ**である。組み立ては台本 1 本につき 1 回なので、書かれた読めない `\__v` 1 つにつき 1 行になる。受け口は `Unreadable` を閉じとして扱い、何も記録しない。`\__v[bad]` だけの台本は合図が空になって受け口へ届かないので、受け口で出すと記録が漏れる。
- 組み立ての時に出すので、着く前に止まった台本でも警告が出る。`choice_timeout_unreadable` と同じ扱いである。
- **中断位置の控えを作らない**（2026-12-30・親セッションの判断）。`scan` は、合図を作った命令ごとに `ReachMark` を積む。`\__v` の命令だけは積まず、`OnBalloonBreak` の位置を今の値に保つ（要件 7.1）。例えば `\q[はい,OnYes]\__v\e` の選択待ちで中断した位置は、`\q[…]` の終わりのままである。ほかの命令の控えの `items` は、`\__v` の合図も含めた合図の数で数える。合図の列を空にする時は、控えも空にする。
- strict の台本では、これとは別に strict の記録（`ReadDefaulted`）が 1 行出る。これも `choice_timeout_unreadable` と同じである。

### areka-ghost

#### BacklogStore

| Field | Detail |
|-------|--------|
| Intent | 1 体のゴーストの項目と行を、決まった量の中で持つ |
| Requirements | 1.1, 1.3, 2.1〜2.9, 5.1〜5.5, 5.9, 6.1〜6.5 |

##### Service Interface

```rust
pub const MAX_LINES: usize = 100;
pub const MAX_BYTES: usize = 256 * 1024;
pub const MAX_SURFACE_BYTES: usize = 1024;
pub const MAX_SCOPES: usize = 64;

/// 項目の見分けの値。後に作った項目ほど大きい。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BacklogItemId(u64);

/// 中身の変化の印。等しければ、前に読んだ時から変わっていない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BacklogRevision(u64);

#[non_exhaustive]
pub struct BacklogLine {
    pub scope: u32,
    /// `\s[…]` に書かれた綴り。指定が無ければ `None`。
    pub surface: Option<String>,
    pub spoken_at: std::time::SystemTime,
    pub text: String,
}

#[non_exhaustive]
pub struct BacklogItem {
    pub id: BacklogItemId,
    pub lines: Vec<BacklogLine>,
}

pub struct BacklogSnapshot {
    pub revision: BacklogRevision,
    pub items: Vec<BacklogItem>,
}

/// 写し（`Clone`）は同じ中身を指す。
#[derive(Clone)]
pub struct BacklogStore { /* Arc<Mutex<Inner>> と時計 */ }

impl BacklogStore {
    pub fn with_clock(clock: Arc<dyn Fn() -> SystemTime + Send + Sync>) -> Self;
    pub fn snapshot(&self) -> BacklogSnapshot;
    pub fn revision(&self) -> BacklogRevision;
    pub(crate) fn note_surface(&self, scope: u32, key: &str) -> SurfaceNoted;
    pub(crate) fn append(&self, open: &mut OpenLine, scope: u32, text: &str) -> Appended;
}
impl Default for BacklogStore { /* SystemTime::now を使う */ }

pub(crate) enum Appended { Stored, Clipped, Nothing }
pub(crate) struct SurfaceNoted { pub cut: bool, pub forgot_scope: Option<u32> }
```

- 事後条件: `items` は古い順で、どの項目も行を 1 つ以上持つ。どの行も空白でない字を 1 つ以上持ち、改行で始まらず、改行で終わらない。
- 不変条件: 行の数は `MAX_LINES` 以下、行の字とサーフェスの合計は `MAX_BYTES` 以下。

##### 項目の見分けの値と変化の印

どちらも、プロセスに 1 つの増える番号（`static AtomicU64`）から取る。

- 置き場ごとに 0 から数えると、ゴーストを切り替えた後の新しい置き場の印が、読み手の覚えている印と偶然等しくなりうる。1 つの番号から取れば、別の置き場とも重ならない。
- トークの番号は使わない。SHIORI だけの読み直しで 1 に戻るためである。
- 印は、字が足された時と行が捨てられた時に変わる。直近のサーフェスだけが変わった時は変わらない。

##### 貯め方の決まり

`OpenLine` は台本 1 本の書きかけの状態で、受け口の複製が持つ。

```rust
#[derive(Default)]
pub(crate) struct OpenLine {
    item: Option<BacklogItemId>,
    scope: Option<u32>,
    newlines: usize,   // \n の数
    separated: bool,   // \c・\_l・隣り合う選択肢
    clipped: bool,
}
```

1. **今の行**は、この台本の項目の最後の行である。字を出すスコープと、そのスコープの直近のサーフェスが両方とも等しければ、同じ行に足す。違えば新しい行を作る。項目は最初の行と一緒に作る。
2. **行は字が届くまで作らない。** スコープやサーフェスを替えただけ、改行だけでは作らない。
3. **改行は保留する。** `\n` は、今の行と同じスコープなら `newlines` を 1 増やす。`\c`・`\_l`・隣り合う選択肢は、同じスコープなら `separated` を立てる。次の字が同じ行に届いた時、`newlines` が 1 以上ならその数だけ、0 で `separated` なら 1 つだけ、改行を足す。新しい行になったら保留を捨てる。
   - `\n\c` も `\c\n` も改行 1 つになる。順番で結果が変わらない。
   - ほかのスコープへの `\n`・`\c`・`\_l` は、今の行に影響しない。
4. **空白だけのまとまり**は、同じ行の字に直接続く時だけ足す。行の頭と、改行の保留がある時は捨てる。空白は「字」ではないので（要件の語の定義）、項目も行も作らない。後の字が来るまで持つ形にすると、空白だけの長い台本で持つ量に別の上限が要る。
5. **まとまりの中の生の改行**（LF・CRLF）は `\n` と同じに扱い、単独の CR は捨てる。行の頭と終わりに改行を残さない決まり（要件 2.9）を、生の改行にも同じに効かせるためである。文字の層は生の LF を 1 字として積むので、バルーンでの見え方は Windows で確かめる（測りの 12）。
6. **比べるのは綴り**である。`\s[0]` と、同じ絵を指す別名は別のサーフェスになる。`None` と `"0"` も違う。受け口からは別名を解けない（解くのは seriko だけ）。行が持つのは**最後に書かれた綴り**であり、画面に出たサーフェスとは限らない。無い番号、無い別名、`\s[-1]` もそのまま持つ。シェルの切り替えで画面のサーフェスが替わっても、綴りは替えない。

##### 捨て方

1. 足す前に、行に残っている余裕（`MAX_BYTES` − 行の字 − 行のサーフェス）を求める。入らない分は文字の境で切り、切った後の終わりの改行も落とす。切ったら `clipped` を立て、その行には以後何も足さない。最初に切った 1 回だけ `Clipped` を返す。新しい行を作る時に、残る部分に空白でない字が無ければ、行を作らずに `Clipped` を返す（警告は出る）。
2. 足した後、行の数か合計のバイト数が上限を超えている間、最も古い行を捨てる。行の無くなった項目は一緒に無くす。
3. 今の行は最も新しく、1 行で上限を超えないので、捨てられない。

##### メモリの見積もり

行ごとの `String` を、行が古くなったら捨てる形にする。輪の形の入れ物は使わない。

| 物 | 上限 |
|---|---|
| 閉じた行の字とサーフェス | 256 KiB。次の行を作る時に `shrink_to_fit` で余りを返す |
| 今の行の字の余り | 256 KiB。`String` の伸び方は最大で 2 倍 |
| 行と項目の入れ物 | 約 50 KiB。行は 101 個、項目は 101 個を超えない |
| 直近のサーフェス | 約 70 KiB。64 スコープ × 1 KiB |

- 合計は **1 MiB 以下**とし、テストで固定する。Linux での試作では、300 スコープを使う長さの違う台本 3,000 本で最大 351,010 バイト、30 万バイトの字を 2 つずつ持つ台本 50 本で最大 334,111 バイトだった。
- **確保の檻**（`crates/areka/src/runtime_tests/alloc_talk_tests.rs`）には入れない。檻の足場（`crates/areka/src/runtime_tests/spine.rs`）は受け口の列を自分で組み、`boot_runtime` を通らないので、今の結果は変わらない見込みである。この檻は「同じ台本の 2 回目で残りが 0」を求めるが、置き場は 100 行に届くまで増えるのが正しい動きなので、式が合わない。代わりに、上限に届いた後の確保量が増えないことを `backlog_store_tests.rs` で確かめる。
- 1 時間の走りの判定（後半の傾き 0.010 MB/分）は、256 KiB を 30 分で貯めきっても約 0.0083 MB/分なので内に収まる見込みである。実測は Windows で行う。

##### サーフェスの綴りとスコープの上限

合計 256 KiB の決まりは行にだけ掛かるので、直近のサーフェスの表に別の上限を置く。

- 綴りは 1,024 バイトまで。超えた分は文字の境で切り、警告 `backlog_surface_clipped` を出す。
- 覚えるスコープは 64 個まで。65 個目が来たら、最後に指定されたのが最も古いスコープを忘れ、警告 `backlog_scope_forgotten` を置き場につき 1 行出す。忘れたスコープの次の行は「指定なし」になる。

##### 鍵

- 鍵は `Mutex` 1 つ。書く側は、まとまり 1 つを足す間だけ持つ。読む側は、写しを作る間だけ持つ（最大 100 行と 256 KiB）。鍵を持つ間は、記録を出さず、時計も読まない。
- 試作では、上限いっぱいの写しに平均 26 マイクロ秒かかった（Linux・最適化なし）。台本の刻みは 50 ミリ秒なので、再生を止める長さではない。Windows では測っていない。
- 読む側は、まず `revision` を比べ、違う時だけ `snapshot` を呼ぶ。
- 鍵が壊れていたら（持ったまま panic）、中身を捨てずに続ける。バイト数を数え直し、`clear_poison` で直し、`backlog_lock_poisoned` をエラーで 1 行出す。

##### 日時

`SystemTime`（UTC の時刻）で持つ。現地の時刻へ直すのは読み手である。合図の時刻は眠りの間を数えない単調な時計なので使わない。テストは `with_clock` で時計を差し替える。

#### BacklogCueSink

| Field | Detail |
|-------|--------|
| Intent | 合図を順に読み、区間の決まりに通して置き場へ足す |
| Requirements | 1.1, 1.4〜1.6, 3.1〜3.8, 4.1〜4.5, 7.2 |

作り口は `pub fn new(store: BacklogStore) -> Self`。`Clone` を持たず、`BootCueSink` を自分で実装する。`clone_box` は置き場だけを写し、ほかの状態を空に戻す。`begin_talk` は記録に載せるゴーストの名前を受け取る。

| 合図 | 区間の外 | `disable` | `alternate` |
|---|---|---|---|
| `Text` | 足す | 捨てる | 空白でない最初の字の時、文字列を 1 回だけ足す |
| `Choice` | 文を足す。直前も選択肢なら `separated` を立てる | 捨てる | 同上（選択肢として数える） |
| `NewLine` | `newlines` を増やす | 捨てる | 捨てる |
| `Clear`・`Cursor` | `separated` を立てる | 同じ | 同じ |
| `Emote` | 直近のサーフェスを覚える | 同じ | 同じ |
| `\__v` | 新しい区間にする | 同じ | 同じ |
| ほか（`ClearAll`・`\C`・`\![*]`・アンカー・待ち・`BalloonSurface`・`ShowSurface`） | 何もしない | 同じ | 同じ |

- 「直前も選択肢」は、間に字も空白も貯めていないことを言う。`\q[はい,a]続き\q[いいえ,b]` は区切らない。
- `alternate` の区間の `\n` は、置き換えられる字の一部とみなして捨てる。`\c` と `\_l` は要件 2.7・2.8 が区間を例外にしていないので、区切りとして残す。
- `actor` が番号として読めない合図は貯めず、警告 `backlog_scope_unreadable` を台本につき 1 行出す。`compile` は番号だけを作るので、ふつうは起きない。

**台本 → 項目の表**（試作の出力で確かめた。行は「スコープ・サーフェス・字」、`—` は指定なし、`⏎` は改行）:

| # | 台本 | 貯まる行 |
|---|---|---|
| 1 | `\0\s[0]こんにちは。\1\s[10]やあ。` | (0・0・こんにちは。) (1・10・やあ。) |
| 2 | `A\1\0B` | (0・—・AB) |
| 3 | `A\s[1]B` | (0・—・A) (0・1・B) |
| 4 | `\s[0]A\s[1]\s[0]B` | (0・0・AB) |
| 5 | `A\n\nB\n` | (0・—・A⏎⏎B) |
| 6 | `A\n\cB`、`A\c\nB` | (0・—・A⏎B) |
| 7 | `A\1\c\0B` | (0・—・AB) |
| 8 | `A\c` | (0・—・A) |
| 9 | `A\_l[0,20]B` | (0・—・A⏎B) |
| 10 | `\nA` | (0・—・A) |
| 11 | `どれ？\n\q[はい,a]\q[いいえ,b]` | (0・—・どれ？⏎はい⏎いいえ) |
| 12 | `\q[はい,a]\n\q[いいえ,b]` | (0・—・はい⏎いいえ) |
| 13 | `\q[はい,a]続き\q[いいえ,b]` | (0・—・はい続きいいえ) |
| 14 | `　\w1あ`、`あ\n　\w1い` | (0・—・あ)、(0・—・あ⏎い) |
| 15 | `あ\w1　\w1い` | (0・—・あ　い) |
| 16 | `　\n\e` | 項目なし |
| 17 | `\\s[1]\%x` | (0・—・`\s[1]%x`) |
| 18 | `\_a[x]字\_aの後` | (0・—・字の後) |
| 19 | `\CA` | 新しい項目に (0・—・A) |
| 20 | `\s[1]\e` | 項目なし（サーフェスは覚える） |
| 21 | `\s[5]A\__v[disable]x` の次に `B` | 項目 1 に (0・5・A)、項目 2 に (0・5・B) |
| 22 | `A\__v[disable]秘密\n\q[x,y]\__vB` | (0・—・AB) |
| 23 | `\__v[disable]全部\__v` | 項目なし |
| 24 | `A\__v[alternate,X]漢\n字\__vB` | (0・—・AXB) |
| 25 | `\__v[alternate,X]\1漢\0字\__vB` | (1・—・X) (0・—・B) |
| 26 | `\__v[alternate,X]\s[1]\__vB` | (0・1・B) |
| 27 | `A\__v[disable]b\__v[alternate,Y]c\__v[]D` | (0・—・AYD) |
| 28 | `A\__v[disable]b\1c\s[11]\__vD` | (0・—・A) (1・11・D) |
| 29 | `A\__v[bad]B` | (0・—・AB)、警告 1 行 |

### areka-runtime

#### ConsumerLedger の行

- 担当の種類 `CommandConsumer::BacklogSink` を足す。担当の受け口は `areka-ghost` にあるので、`PropertyWrite` や `ScriptRaise` と同じ「外の担当」である。
- 1 つの（名前, 第 1 引数）には担当を 1 つしか書けない。音声合成が後から `\__v` を読む時は、その spec が `BacklogSink` を 2 つの働きを表す名前に改めるか、表の形を直す。

### areka-session

#### BacklogBoot

```rust
/// 次に起こす実行系へ渡す置き場を World に預ける（前の預かりは置き換わる）。
pub(crate) fn offer(world: &mut World, store: &BacklogStore);
/// 預かった置き場を取り出し、受け口にする。`boot_runtime` が起動のたびに 1 回呼ぶ。
pub(crate) fn take_sink(world: &mut World) -> Box<dyn BootCueSink>;
/// 使われなかった預かりを捨てる。
pub(crate) fn withdraw(world: &mut World);
/// 置き場から受け口を作る（`ScopeGate` で包む）。LogSink の起動も使う。
pub(crate) fn sink_for(store: &BacklogStore) -> Box<dyn BootCueSink>;
```

- `take_sink` に預かりが無い時は、警告 `backlog_not_offered` を出し、誰にも読まれない置き場の受け口を返す。起動は止めない。本番の 2 つの呼び手は必ず先に預ける。
- `boot_runtime` は、`runtime_sinks` の列の**末尾**に受け口を足す。受け口は合図を読むだけで、ほかの受け口の順番に関わらない。
- `SeatedSession::backlog(&self) -> &BacklogStore` が、本体と後の spec の読む口になる。読み手は毎回 `GhostSeats` の席から引き、写しを席の寿命より長く持たない。

## Data Models

- `GhostSession` 1 つに置き場 1 つ、置き場に項目 0〜100 個、項目に行 1〜100 個。
- 後の spec が足せること（この spec では作らない）:
  - 「この項目から後ろを捨てる」は、`items` が見分けの値の順に並ぶので、値の位置で切ってバイト数を引けばできる。走っている台本の項目が捨てられた後に字が届くと、今の決まりでは新しい項目が作られる。足さない形にするのは `backlog-marks-rollback` が決める。
  - 目印と出どころは `BacklogItem` に、声は `BacklogLine` に欄を足す。`#[non_exhaustive]` なので、外のクレートの読み手は壊れない。受け口は `begin_talk` で出どころを受け取れる。
  - 台本の外から項目を足す口（入力ボックス）は、`append` と同じ中身を `pub` で出せば足りる。

## Error Handling

どの失敗も台本を止めず、メッセージボックスを出さない。記録は鍵を放した後に出す。

| 起きること | 扱い | 記録（`event`） | レベル | 回数 |
|---|---|---|---|---|
| `\__v` の引数が読めない | 閉じとして扱う | `voice_tag_unreadable` | warn | 書かれた 1 つにつき 1 行 |
| 1 行が 256 KiB を超えた | 頭を残し、後ろを貯めない | `backlog_line_clipped` | warn | 行につき 1 行 |
| サーフェスの綴りが 1,024 バイトを超えた | 切って覚える | `backlog_surface_clipped` | warn | 指定につき 1 行 |
| 65 個目のスコープ | 最も古い指定を忘れる | `backlog_scope_forgotten` | warn | 置き場につき 1 行 |
| スコープの番号が読めない | 貯めない | `backlog_scope_unreadable` | warn | 台本につき 1 行 |
| 置き場が預けられていない | 読まれない置き場で起動する | `backlog_not_offered` | warn | 起動につき 1 行 |
| 鍵が壊れた | 数え直して続ける | `backlog_lock_poisoned` | error | 壊れるたびに 1 行 |

受け口が出す記録には `ghost`（`TalkMeta` の `runner.name`）と `scope` を載せる。貯めた字は記録に載せない。

## 引き継ぎの約束

| 渡す先 | 約束 |
|---|---|
| `parallel-visual-script`（1.7） | パラレルの流れの受け口の列に、バックログの受け口を入れない。主の流れの中の区間は、主の流れの受け口へ字を配らない |
| `sakura-time-directives`（1.8） | `\_q` の範囲を受け口へ知らせる形を決め、全部が範囲の中の 1 本で項目を作らないようにする。`BacklogCueSink` の区間の状態と同じ所に足せる |
| `talk-fast-forward`・`sakura-time-directives`・`talk-flow-tags`（4.4） | 速く進める時も、残りの字の合図を飛ばさずに順に配る。受け口は時刻を見ないので、配れば同じ項目になる |
| `sstp-receive`（1.2） | SSTP の台本も dispatcher の `play` を通す。通せば貯まる |
| `backlog-viewer` | 行のサーフェスは書かれた綴りなので、今のシェルで描けない指定がありうる。その時の顔の出し方を決める |
| `inputbox-user-input` | 確定した文字を貯める時に、置き場へ足す口を出す |

## ほかの spec との順

後から着地する側がつなぐ。どちらも 2026-12-30・親セッションの判断である。

**`click-wait-tag`**（要件 2.11）

- 相手の設計は「貯める側は `ClearPage` で何もしない」と書くが、この spec はそれと違い、`ClearPage` で `separated` を立てる。`\x` はクリックの後にバルーンの字を消すので、`\c` と同じに区切るためである。区間の中でも `\c` と同じに扱う。
- 2 つの綴りは、相手が渡す合図で見分けられる。`\x` は待ちの後に `ClearPage` を出し、`\x[noclear]` は出さない（相手の設計の合図の並びの表と、要件 2.2 の行）。受け口が待ちの印の引数を読む必要は無い。
- `ClearPage` は全部のスコープを消す合図で、`actor` はいつも 0 である。`\c` の「同じスコープの時だけ」の決まりを当てず、今の行のスコープによらず `separated` を立てる。
- 待ちの印は字ではないので、受け口は何もしない。「`\__v` だけの台本」の数えでは中身に数える（相手の設計のとおり）。

| 台本 | 貯まる行 |
|---|---|
| `A\xB` | (0・—・A⏎B) |
| `A\x[noclear]B` | (0・—・AB) |
| `A\n\xB` | (0・—・A⏎B) |
| `\1A\x\1B` | (1・—・A⏎B) |
| `A\x` | (0・—・A) |

**`sakura-embed-directive`**（要件 1.9・3.11）

- 続きは新しい番号のトークなので、受け口が複製し直され、このままでは別の項目になる。書きかけの状態（`OpenLine`・区間・`alternate` を貯め終えたか・直前が選択肢か）を、前の複製から続きの複製へ渡す。
- 前の複製は、相手が足す知らせ `CueSink::talk_continues` を受けた時に、自分のトークの番号と一緒に状態を置き場へ預ける。続きの複製は `begin_talk` で `meta.seam` を見て、その `of` が預かりの番号と同じなら引き取る。番号が違う時と、`meta.seam` の無い台本が始まった時は、預かりを捨てて空から始める。
- 状態は受け口だけが読むので、相手の `SeamState` には欄を足さない。預かりは置き場に 1 つだけで、読む口の写しには載せず、変化の印も変えない。
- 待つ間に書きかけの行が上限で捨てられることは無い（「捨て方」の 3）。空にする・巻き戻すで項目が消えた時の扱いは `backlog-marks-rollback` が決める。返事が無い時も、後ろの台本は同じ項目に続く。`\![play,next,…]` の続きは `meta.seam` を持たないので、別の項目になる。
- `\_q` と重なる時（両方の相手が着地した時だけ）は、仮の決めとして、`\![embed]` の区切りで終わるトークとその続きでは要件 1.8 の判定をせず、貯める側に倒す。続きの字を先に知れないためである。

| 台本と返事 | 貯まる行 |
|---|---|
| `A\![embed,OnX]B`、返事 `X` | 1 項目に (0・—・AXB) |
| `A\n\![embed,OnX]B`、返事 `X` | 1 項目に (0・—・A⏎XB) |
| `A\__v[disable]\![embed,OnX]B\__vC`、返事 `X` | 1 項目に (0・—・AC) |
| `\__v[alternate,Y]A\![embed,OnX]B\__vC`、返事 `X` | 1 項目に (0・—・YC) |
| `\![embed,OnX]`、返事 `X` | 1 項目に (0・—・X) |

## Testing Strategy

### どこで動くか

2026-12-23 に Linux で試した結果。

| クレート | テストの組み立て | 理由 |
|---|---|---|
| `areka-sakura` | **動く**。単体テストは 234 件が成功、3 件が失敗（`talk_path` の Windows のパス。今のコードでも失敗する） | — |
| `areka-parsers` | できない。本体は組み立てられる | テスト用の依存 `sample-ghost-kit` が引く `areka-nar` が Windows 専用 |
| `areka-ghost` | できない | `areka-shiori-client` が Windows 専用 |
| `areka-runtime`・`areka-session`・`areka` | Windows だけ。`areka-session` は組み立てに失敗した。残りの 2 つは試していない | 窓と Windows の API を使う |

実装の合格は、すべて Windows のテストで判定する。

### 受け入れ条件とテストの置き場

| 受け入れ条件 | テスト | 確かめること |
|---|---|---|
| 3.3・3.9・7.4 | `voice_tag_tests.rs` | 引数の表の全部の行。読めない形だけに `ArgumentDefaulted` が付く |
| 3.9・3.10・7.1 | `compile_voice_tests.rs` | 「`\__v` だけの台本」の表。`\__q` を置いた台本と合図の列、終わりの理由、表示の終わりが一致する。strict の控えの順番。警告は 1 つにつき 1 行。どのスコープで書いても `\__v` の合図の `actor` は 0 |
| 1.1・1.3・1.4・1.6・2.1〜2.9・3.1〜3.8・4.1・4.5 | `backlog_sink_tests.rs` | 「台本 → 項目の表」を `parse` → `compile` → 受け口の複製で流す |
| 1.5 | `backlog_talk_tests.rs` | 選択肢を選んだ後も項目が増えない |
| 4.2・4.3・4.5 | `backlog_talk_tests.rs` | dispatcher に本物の受け口を付け、2 つ目のまとまりの前で次の台本に置き換える。1 つ目のまとまりだけが丸ごと残り、次の台本は別の項目になる。最初の刻みの前の置き換えは項目なし |
| 5.1〜5.5 | `backlog_store_tests.rs` | 101 行目、256 KiB の前後 1 バイト、日本語の文字の境、1 行だけで超える時の警告 1 行、項目の消え方。長さの違う 1 万本を流した後の確保量が 1 MiB 以下 |
| 2.3・2.4・2.5 | `backlog_store_tests.rs` | 差し替えた時計の値が、行の最初の字の時の値になる |
| 6.1〜6.5・7.2 | `backlog_store_tests.rs` | 空の並び。見分けの値の順。`revision` が、足す、捨てるで変わり、読むだけでは変わらない。別の置き場と印が重ならない。書きながら読んでも行の決まりが守られる。鍵を壊した後も貯まる |
| 1.2・5.6・5.7・5.8・6.2 | `backlog_boot_tests.rs`（`SwitchRig` を使う） | 話した後に SHIORI だけを読み直すと、項目と見分けの値とサーフェスが残り、次の台本の値が大きい。切り替え、ゴーストの読み直し、起動の失敗の後は空。2 体で混ざらない。LogSink の起動でも貯まる |
| 2.10 | `backlog_boot_tests.rs` | 上限を越えるスコープの字が貯まらない。そのスコープで始めた `disable` の区間は、次のスコープでも効く |
| 7.3・7.4 | `check_script_judge_tests.rs`、台帳の 2 つの檻 | 正しい形は知らせなし。読めない形は `unreadable_argument` が 1 件 |
| 5.8（シェルとバルーン） | `backlog_boot_tests.rs` | 切り替えの前後で同じ置き場を指す |
| 5.9 | レビュー | 新しいファイルにファイルの読み書きが無い |
| 7.1 | 既存の全体テスト | バルーンと台本のテストが、上の「直す既存のテスト」のほかは無変更で通る |
| 7.1（中断位置） | `compile_voice_tests.rs` | `\__v` の有無で中断位置が変わらない |
| 1.9・2.11・3.11 | 相手が先に着地した時だけ、`backlog_sink_tests.rs` と `backlog_talk_tests.rs` | 「ほかの spec との順」の 2 つの表 |
| 1.7・1.8・4.4 | この spec では試さない | 働きを足す spec が確かめる |
| 7.5・8.1〜8.3 | 文書の確かめ | 網羅台帳の行と、測りの記録 |

## 実装の順番

1. **SSP の測り**（要件 8.1）。次の節の表の 1〜8 を測り、結果を `research.md` に書く。骨組みが変わる結果なら、ここで止めて開発者に報告する。
2. 網羅台帳の `owner` の登記と、`/kiro-validate-design` による今のコードとのずれの確かめ。
3. 読む段（`areka-parsers`）、組み立て（`areka-sakura`）、表の行（`areka-runtime`）。`\__v` が汎用の合図になった時点で表の行が無いと `unknown_command` が出るので、同じ変更に入れる。
4. 置き場と受け口（`areka-ghost`）。3 の `read_voice_tag` だけを待つ。
5. 起動の手渡しと寿命（`areka-session`）。4 を待つ。
6. 網羅台帳の `\__v` の行を `degraded` にし、`note` に「バックログの分は対応、音声合成の分は未対応」と書く。今の `note` の「`debug!` 記録」は誤りなので一緒に直す。`compat-architecture.md` §8 の既存の行から `\__v` を外し、バックログの行を足す。載せるのは、選択肢の文を貯めて選んだ文字を貯めないこと、入力ボックスの文字を貯めないこと、256 KiB の上限、シンボルフォントの字を元のまま貯めること、途中で止まった台本の扱い、サーフェスを書かれた綴りで持つことである。
7. 1 時間の走りの判定。

## Windows でしか測れない値

どれも測っていない。1〜8 を最初のタスクで測る。「止める」は、結果しだいで項目と行の分け方か読む口の形が変わるもの（要件 8.3）。

| # | 測ること | 仮の答え | 測り方 | 外れたら直す所 | 止める |
|---|---|---|---|---|---|
| 1 | 置き換えと中断の後に残る字 | 届いたまとまりまで丸ごと | SSP で `あああ\w9\w9いいい` の途中に別の台本を送り、バックログを見る。中断も同じ | `backlog_sink.rs` の `Text` の腕。字の途中で切るなら、合図の時刻と長さを使う形に変わる | 切る位置だけなら止めない |
| 2 | `\C` の 1 本の区切り | 新しい項目 | `A` の後に `\CB` を送る | 「BacklogCueSink」の `\C` の行、`backlog_store.rs` の項目の作り方 | **止める**（1 本 = 1 項目が崩れる） |
| 3 | 長い吹き出しと 101 個目 | 100 行、行の単位で古い順。1 行の上限は areka だけの決まり | スコープを交互に替えて 101 回話す。10 万字の台本を送る | `backlog_store.rs` の `MAX_LINES` と「捨て方」 | 捨てる単位が項目なら**止める** |
| 4 | `\c`・`\n`・`\_l` の出方 | 改行。`\n\c` は 1 つ | 台本の表の 5〜10 を送る | 「貯め方の決まり」の 3（`OpenLine`） | 行が分かれるなら**止める** |
| 5 | `\__v` の重なり、知らない引数、区間の中のスコープの切り替え、`alternate` の中の改行、第 3 引数 | 表の 22〜29 | 同じ台本を送る | `voice_tag.rs` の表、「BacklogCueSink」の合図の表 | 行や項目の分かれ方が変わるなら**止める** |
| 6 | 選択肢とアンカーの文、選んだ文字、隣り合う選択肢の区切り | 選択肢の文を貯め、選んだ文字を貯めない（SSP と違うと分かっている） | 表の 11〜13・18 を送って選ぶ | 違いの記録だけ。「決めたこと」の 1 で確定済み | 選択肢とアンカーの扱いでは止めない。ほかの行の分かれ方が変わるなら**止める** |
| 7 | 別名と番号が同じ絵の時に分かれるか。無い番号、無い別名、`\s[-1]` で分かれるか | 綴りが違えば分かれる | 別名を持つシェルで `\s[0]A\s[別名]B`。`別名` を、無い番号、無い別名、`-1` に替えても送る | 「貯め方の決まり」の 6。番号で比べるなら、seriko の解決を受け口へ渡す道が要る | **止める**（依存の向きが変わる） |
| 8 | 行の頭の空白だけのまとまり | 捨てる | 表の 14・15 を送る | 「貯め方の決まり」の 4 | 行や項目の分かれ方が変わるなら**止める** |
| 9 | 写しを作る時間 | 1 ミリ秒未満 | 上限いっぱいの置き場で `snapshot` を 1,000 回（リリースの組み立て） | 「鍵」。項目を `Arc` で分ける形にする | 止めない |
| 10 | 1 時間の走りの判定 | `mem verdict=settled` | `tools/perf/README.md` 19 節 | 「メモリの見積もり」。`MAX_BYTES` か入れ物の形 | 止めない |
| 11 | 確保の檻 | 変わらない | `alloc_talk_tests.rs` を走らせる | 「BacklogBoot」の受け口を足す所 | 止めない |
| 12 | 字の中の生の改行の見え方 | 改行に見えるか、何も出ない | 生の LF を含む台本を areka で再生し、バルーンを見る | 「貯め方の決まり」の 5 | 止めない |

9〜12 は、実装の後に測る。

## 決めたこと / Risks

2026-12-23 に開発者が、設計の議題 5 件をすべて推奨案で承認した。

| # | 問い | 決めたことと理由 |
|---|---|---|
| 1 | SHIORI だけの読み直しの後、直近のサーフェスを残すか（要件 2.4 の「読み直し」に SHIORI だけの読み直しを含むか） | 残す。要件 5.7・5.8 は「読み直された」と「SHIORI だけが読み直された」を書き分けている。画面のサーフェスも残っている |
| 2 | サーフェスの綴り 1,024 バイトと、覚えるスコープ 64 個の上限 | この数にする。要件に数が無いが、上限を置かないと 5.5 を守れない。ふつうのシェルの別名と人数では届かない |
| 3 | `alternate` の区間の中の `\n` | 捨てる。要件 3.1 は `disable` の改行だけを書いている。置き換えられる字の一部とみなした。要件 3.2 に書き足した |
| 4 | 行の頭と改行の直後の、空白だけのまとまり | 捨てる。1 字目の前に待ちを挟んだ字下げは失われる |
| 5 | `\__v[alternate,a,b]` の第 3 引数 | 読まず、警告も出さない。`\b[2,--fallback=4]` の前例に合わせた |
| 6 | 読めない `\__v` の警告を、組み立ての時に出すか、着いた時に出すか | 組み立ての時。着いた時に出すと、`\__v[bad]` だけの台本で記録が漏れる |
| 7 | 画面に出なかったサーフェスの指定を行に残すか（要件 2.2・2.3） | 残す。最後に書かれた綴りを持つ。食い違うのは主に台本の書き間違いとシェルの切り替えの時だけで、実際に出た顔を知るには描画の側から受け口への道が要る |
| 8 | 字の中の生の改行 | `\n` と同じ改行として貯める |

2026-12-30・親セッションの判断で、次の 3 件を足した。

| # | 問い | 決めたことと理由 |
|---|---|---|
| 9 | `\__v` が合図になると、中断位置が動く | 控えを作らず、今の値を保つ。要件 7.1 の文のとおり |
| 10 | `\![embed]` の続きの貯め方 | 元の 1 本と同じ項目に貯め、`\__v` の区間も持ち越す。じかに書いた時と同じにする |
| 11 | `\x` の前後の字 | `\c` と同じに改行で区切る。`\x[noclear]` は区切らない |

**リスク**

- 利用者が中断した時、バルーンが隠れてから台本が止まるまでの間に次のまとまりが届くと、見えなかった字が 1 まとまり残りうる。台本の刻みは 50 ミリ秒である。この間を無くすには、UI の中断を受け口へ知らせる道が要るので、許す差とする。
- `sakura-time-directives`・`sound-canon-tags`・`parallel-visual-script`・`talk-fast-forward` と、`decode.rs`・`compile.rs`・`consumer_ledger.rs` が重なる。同じウェーブに置かない。
