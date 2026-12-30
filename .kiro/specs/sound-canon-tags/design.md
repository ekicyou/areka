# Design Document: sound-canon-tags

## Overview

**Purpose**: 正典の音のタグ・プロパティ・イベントを、音の土台 `flele` へつなぐ。

**Impact**: 今は素通りする `\_v`・`\_V`・`\8`・`\![sound,…]` が鳴り、止まり、待つようになる。待ちの区切りに番号を付けるので、`\![move,--event=]` が区切りを解く道も変わる（働きは変えない）。

基準は HEAD `7329789` のコード。Linux で書いた設計で、ビルドもテストも実機も動かしていない。働きの説明は、コードと文書を読んだ結果である。

### Goals

- 要件 1〜12 を満たす。音の状態を変える所を、1 本のスレッドの 1 つの受け箱にまとめる。
- 音の待ちを、時機に頼らずに 1 回だけ解く。遅れた解きが別の待ちを解かない。
- 音の装置もスレッドも無しに、時刻を渡して全部の決まりをテストできる形にする。

### Non-Goals

- 音楽 CD、動画、シークバーの窓、スペクトラム、URL、フェード、声と台詞の結び付き、口パク、系統の音量の設定。
- 曲のタグをファイルから読むこと（`flele-music-formats`）。
- 進める働きと既読スキップモード（`talk-fast-forward`）。

## Boundary Commitments

### This Spec Owns

- 新しいクレート `areka-sound`: 音の一覧、命令とオプションの読み、土台とのつなぎ、待ちの帳簿、プロパティの読み書き、音のイベントの送り出し。
- `\_v`・`\_V`・`\8` を既存の汎用の命令へ写すことと、`\![sound,wait]` の後ろの区切り。
- 区切りの番号（`TalkCue::barrier`）と、番号つきの解き。dola・`areka-talk`・`areka-sakura`・`areka-ghost` を通る。
- `flele` の小さい拡張 2 つ: 待たずに読む再生位置 `Mixer::playhead` と、移動の答えを待ってから始める再開。
- kanade が音のイベント 3 つを送ることと、トークの再生中に届いた返事の扱い、捨てた時の記録のレベル。
- 終了かゴーストの切り替えが受け付けられた時に、音の待ちに居るトークを終わらせること（kanade の控えと、番号つきの切る指示）。
- 区切りを解いて起点が後ろへ動いた時の、バルーンの表示の終わりの決め方（`balloon_visibility_decision.rs` の腕 1 つ）。
- 結線の無い起動で待つ合図を解く受け口 `UnheldReleaseSink`（`anim-script-control` が先に着地していれば、作らずに使う）。

### Out of Boundary

- 出し直しの印の「先頭」の決まり（`backlog-marks-rollback` の `head_len`）。この spec は表に音の待ちの行を足すだけである。先に着地するときの分担は「出し直しの印」に書く。
- 音の待ちを進める働きで解くこと（`talk-fast-forward`）。
- `flele` の再生・上限・デバイスの扱い。上の 2 つのほかは変えない。
- 網羅台帳の持ち主の登記（実装を始めるときに行う）。

### Allowed Dependencies

依存の向き: `dola` → `areka-talk`・`flele` → `areka-parsers`・`areka-sakura`・`areka-kanade`・`areka-sylphya` → `areka-ghost` → **`areka-sound`** → `areka-session` → `areka`。

- `areka-sound` は、上の列の左の物と `areka-actor`・`tracing` だけを使う。`areka-runtime`・`wintf`・bevy を使わない。`areka-runtime` も `areka-sound` を使わない。
- `flele` の型を外へ出さない。`areka-session` は `flele` を知らない。
- `flele` は areka を知らないままにする。
- 新しい外部クレートは足さない。

### Revalidation Triggers

- `TalkCue::barrier` の数え方、`ReleaseHandle`・`ReleaseLine` の形が変わる時 → `click-wait-tag`（続きの命令）・`sakura-embed-directive`（継ぎ目）・`talk-fast-forward`・`talk-linked-voice`・`anim-script-control`。
- `BootCueSink::clone_box` を呼ぶ所か、dispatcher が元の受け口を持つ期間が変わる時。音を閉じる時機がこれに頼る。
- `boot_runtime` の形が変わる時。`crate-tangle-interface` は `runtime_boot.rs`・`GhostRuntime` の持ち方・`BootCueSink` に触る。同 spec の後に着手し、つなぐ所を引き直す。
- `crate-tangle-src-folders` が `areka-session`・`areka-runtime` のファイルを動かした時。下の道を引き直す。この spec の新しいクレートは直下のファイルが少ないので、分ける対象にならない見込みである。
- `flele` の `Notice` と `EndReason` の意味、エンジンの終わり方が変わる時。
- `flele` の `Tags`・`Artwork`・`read_tags` の形か約束が変わる時（「曲のタグ」）。
- `anim-script-control` の `ReleaseGuard`・`holds_for_release`・`UnheldReleaseSink`、`talk-fast-forward` の「次の区切りへ進める手順」の表が変わる時。
- kanade の `on_close_request`・`on_change_ghost` が控えを置く形か、`Phase::Steady` の範囲が変わる時（「終了と切り替えでの打ち切り」）。
- `click-wait-tag` の `TalkLifecycleSignal::WaitEntered` が着地した時（「待った台詞のバルーン」）。
- SSP の測りが仮の答えと違った時。

## Architecture

### Existing Architecture Analysis

設計が頼る今の作りと場所は、`research.md` の 13 章の表に置く。ここで選んだ形は、どれも今の仕組みへの足し込みである。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[台本] --> Compile[parsers と sakura]
    Compile --> Sink[SoundCueSink]
    Sink -->|SoundMsg| Actor[SoundActor]
    Setter[プロパティの書き] -->|SoundMsg| Actor
    Mixer[flele Mixer] -->|知らせ| Actor
    Actor --> Desk[SoundDesk]
    Desk --> Mixer
    Desk --> Board[SoundBoard]
    Reader[プロパティの読み] --> Board
    Reader -->|playhead| Mixer
    Desk -->|ReleaseGuard| Dispatcher[dispatcher]
    Actor -->|RaiseEvent と SoundWaiting| Kanade[kanade]
    Kanade -->|CutWait| Dispatcher
    Tags[TagWorker] --> Board
```

**選んだ形**: 音のスレッド 1 本（`SoundActor`）が、音の一覧を変える唯一の場所である。台本のタグ・プロパティの書き・土台の知らせは、全部その受け箱に入る。

- 台本の順は受け箱の順で守られる。停止と、開いている途中の音の知らせが競り合っても、処理は 1 件ずつなので結果は 1 つに決まる。
- 判断の中身 `SoundDesk` は、時刻と伝言を受けて進む部品で、スレッドも時計も持たない。土台は trait `SoundOut` で差し替える。
- 読み手は、共有の表 `SoundBoard` の鍵を短く取るだけで答える。

### 設計の決定

| # | 問い | 決定 | 理由 |
|---|---|---|---|
| 1 | 置き場所 | 新しいクレート `areka-sound` | 窓も bevy も要らない働きを `areka-runtime` に入れない |
| 2 | 待ちの取り違え | 区切りに番号を付け、解きが番号を名指す | 届く順に頼らない |
| 3 | 受け口が番号を知る道 | 合図の欄 `TalkCue::barrier` で運ぶ | 包みの受け口が転送を忘れると黙って壊れる「知らせのメソッド」と違い、足し忘れをコンパイラが見つける |
| 4 | `loop`・`play` の直後の `option` | 先渡しの列から、同じ区間の `option` を 1 つの頼みに組む | 競り合いが無い |
| 5 | 位置の読み | `flele` が最新の再生位置を共有し、読んだ時刻まで足す | 返事を待たず、定期の刻みも増えない |
| 6 | 始まりの位置 | 一時停止で開き、移動し、再開する | 移れなければ先頭から始まり、失敗の種類を見分けなくてよい |
| 7 | 土台の持ち主 | 実行系ごとに 1 つ。音のタグが先渡しに初めて現れた時に開く | ゴーストの分離と後始末が 1 つの `close` で済む |
| 8 | 閉じる時機 | dispatcher が持つ元の受け口に見張りを持たせ、落ちる時に閉じる | 終了・切替・読み直し・起動の失敗の全部がここを通る。`GhostRuntime` を変えない |
| 9 | 記録 | 範囲と `--eq` は areka が先に収めて警告する。読み取り・移動・上限の失敗は `flele` の警告に任せ、areka は要素名を `debug!` に残す | 1 つの出来事に警告 1 行 |
| 10 | トークの再生中に届いた、音のイベントの返事 | `OnSoundStop`・`OnSoundError` は待ちの列へ、`OnSoundLoop` は捨てる | 今のトークと待ちを切らない（12.7）。ループのたびに列が伸びない |
| 11 | 終了と切り替えでの打ち切り | 音のスレッドが待ちの始まりを番号つきで kanade へ知らせ、kanade が番号つきで切る指示を出し、再生の側が今その区切りに居る時だけ閉じる | 待ちの終わりを知らせなくてよい。遅れた指示が、待ちを過ぎた話を切らない |

### Technology Stack

使うのはワークスペースの中の物だけである: 音は `flele`、時刻と合図は `dola`・`areka-talk`、スレッドは `areka-actor` の `spawn_actor`・`run_inbox`。

`areka.exe` に symphonia（MPL-2.0）が初めて入る。許可は `deny.toml` と `about.toml` に、一族の名前は `THIRD-PARTY-NOTICES.md` にもう在る。`Cargo.lock` に増えるのは `areka-sound` の 1 項目だけの見込みで、外部クレートは増えない。それでも `Cargo.lock` に触るので、1 ウェーブに 1 本の席を使う。

## File Structure Plan

かっこの数は今の行数、`+` は見込みである。1 ファイル 1,000 行の決まり（`file_length_guard_test.rs`）に収める。

### 新しいクレート `crates/areka-sound/`

| ファイル | 責務 | 行数 |
|---|---|---|
| `Cargo.toml` | `publish = false # areka の部品`。依存は「Allowed Dependencies」。`[dev-dependencies]` に `log-capture-kit`（記録を捕まえる）・`temp-path-kit`（検体の置き場）・`areka-shiori-client`（通しのテストの偽の SHIORI。テストだけで使う） | 40 |
| `src/lib.rs` | 宣言と公開（`start`・`SoundParts`・`SoundPort`・`handles`） | 60 |
| `src/command.rs` | `sound` と `\8` の引数を `SoundOp` へ読む。担当する命令の見分け `handles` | 180 |
| `src/options.rs` | オプションの読みと端への収め、`--eq`、重ね当て | 220 |
| `src/seektime.rs` | 時刻の書式 | 110 |
| `src/plan.rs` | 先渡しの列から、直後の `option` を組む | 120 |
| `src/sink.rs` | `SoundCueSink`・見張り `CloseGuard` | 210 |
| `src/wait.rs` | 待ちの帳簿 `WaitBook` | 100 |
| `src/board.rs` | 共有の一覧 `SoundBoard`・行 `SoundRow` | 220 |
| `src/desk.rs` | 判断の中身 `SoundDesk` | 480 |
| `src/out.rs` | 土台の口 `SoundOut` と `SoundKey`・`OutNotice` | 90 |
| `src/out_flele.rs` | `flele` のつなぎ `MixerOut` | 230 |
| `src/actor.rs` | `SoundMsg`・スレッド・イベントの送り出し・閉じ方 | 220 |
| `src/props.rs` | プロパティの読み手と書きの受け手、登録 | 230 |
| `src/tags.rs` | 曲のタグの読み出しと画像の一時ファイル（`read_tags` が在るときだけ作る） | 170 |
| `src/{command,options,seektime,plan,sink,wait,desk,desk_option,desk_wait,desk_failure,actor,props,tags,through}_tests.rs`・`src/out_test_support.rs` | 兄弟のテストと偽の土台 | 2,200 |

### Modified Files

| ファイル | 変えること |
|---|---|
| `crates/dola/src/cue/command.rs`（385） | `TalkCue`・`PendingCue` に `barrier: u32`。`scheduled` は 0 を入れる |
| `crates/dola/src/cue/sheet.rs`（125） | `to_talk_schedule` が番号を振る |
| `crates/dola/src/cue/runtime.rs`（452） | `next_barrier`、番号つきの `resolve_release`、区切りを越える所を 1 つの関数へ |
| `crates/areka-talk/src/lib.rs`（222） | `ReleaseLine`・`ReleaseHandle` に番号、`TalkCommand::CutWait` |
| `crates/areka-talk/src/release_guard.rs`（新・50） | 札 `ReleaseGuard`。`anim-script-control` が先なら作らず、番号を渡すだけにする |
| `crates/areka-sakura/src/{contract,drive,playback,parallel_flow}.rs`（67・820・458・170） | `ReleaseWait` と `release` に番号。通り過ぎた番号の記録。番号の区切りに居る時だけ閉じる `Playback::close_main_at` |
| `crates/areka-sakura/src/compile.rs`（922） | `\![sound,wait]` の後ろの区切り。`surface_follows` の「時間を使う命令」に音の待ち（+8） |
| `crates/areka-sakura/src/timed.rs`（228） | 台本を待たせる `\!` かを答える `holds_for_release(name, raw_args)`（+12）。`anim-script-control` の設計と同じ名前と形。先に在れば条件を 1 行足す |
| `crates/areka-sakura/src/break_position.rs`（155） | 待ちの後の字の数え始めの判定を `holds_for_release` にする |
| `crates/areka-sakura/src/parallel.rs`（238） | `APPLIED_COMMANDS` に `\8` の運搬名 |
| `crates/areka-sakura/src/play_backlog.rs` | 「出し直しの印」の表のとおり |
| `crates/areka-parsers/src/sakura/{model,decode,mod}.rs`（196・508） | `WAVE_TAG_CARRIER`（`"\\8"`）と、`_v`・`_V`・`8` の腕 |
| `crates/areka-ghost/src/dispatcher.rs`（730） | `ReleaseWait` に番号。`CutWait` の腕（+25） |
| `crates/areka-ghost/src/unheld_release_sink.rs`（新・50）・`lib.rs` | 受け口 `UnheldReleaseSink`。`anim-script-control` が先なら作らない |
| `crates/areka-session/src/boot_config.rs`（833） | `ghost_boot_options` の `DiscardSink` を `UnheldReleaseSink` に替え、空だった流れの受け口にも 1 つ入れる（+3）。`DiscardSink` を名指す説明の行も直す（`areka-session/src/ghost_session.rs`・`areka-runtime/src/lib.rs`・`areka-ghost/src/{runtime,sink}.rs`・`areka-sakura/src/drive_strict_tests.rs`・`areka/src/main.rs`）。`anim-script-control` が先なら変えない |
| `crates/areka-ghost/src/config.rs` | `resolve_ghost_place` を公開する（音のプロパティの置き場に使う） |
| `crates/areka-runtime/src/move_cue.rs`（809） | `ReleaseToken` が合図の番号を持つ |
| `crates/areka-runtime/src/consumer_ledger.rs`（467） | 担当 `SoundSink` と 10 行 |
| `crates/areka-runtime/src/impact_table.rs`（482） | `\![sound,preload]` の行（低） |
| `crates/areka-runtime/src/balloon_visibility_decision.rs`（311） | `OriginMoved` の腕（+6） |
| `crates/areka-kanade/src/schedule/{events_allowed,events,steady}.rs`（200・815・954） | 3 つの名前、再生中の返事の扱い。`steady.rs` は打ち切りの呼び出しも（+3） |
| `crates/areka-kanade/src/schedule/sound_wait.rs`（新・90） | 音の待ちの控えと、打ち切るかの判断 |
| `crates/areka-kanade/src/{msg,actor,actor_talk}.rs`（770・968）・`schedule/{types,mod}.rs`（486・831） | `KanadeMsg::SoundWaiting`、`Input`・`Action::CutWait`、`State` の欄 2 つ（`actor.rs` は +5。1,000 行を超えるときは `click-wait-tag` の設計にある返信の 3 関数の移動を先に行う） |
| `crates/areka-kanade/src/schedule/change.rs`（470） | 捨てた音のイベントの記録を `debug!` にする。`on_change_ghost` に打ち切りの呼び出し（+8） |
| `crates/areka-session/src/runtime_boot.rs`（264）・`Cargo.toml` | `boot_runtime` が音の部品を作り、`runtime_sinks` と `parallel_sinks` の答えの末尾へ受け口を足し、成立した後に結ぶ（+20）。2 つの関数は変えないので、数と並びを固定する今のテストは直さない |
| `crates/flele/src/{api,lib}.rs`（354・50） | `Mixer::playhead` と公開 |
| `crates/flele/src/playhead.rs`（新・110） | `Playhead` と共有の置き場 |
| `crates/flele/src/engine/{mod,core,sound}.rs`（199・377・703） | 置き場への書き込み、移動の答えを待つ再開（+50） |
| `crates/flele/README.md` | `playhead` と、移動の答えを待つ間の `resume` の働き（`lib.rs` が取り込む公開の説明） |
| `crates/log-capture-kit/tests/temp_path_guard_test.rs` | `tags.rs` を作るときだけ: 表に 1 行（`Why::ProcessUnique`）、`ALLOWED_COUNT` と `PROCESS_UNIQUE_COUNT` に 1 を足す |
| `Cargo.lock` | `areka-sound` の項目 |

新しいテストのファイル: `crates/flele/src/playhead_tests.rs`・`crates/areka-session/src/runtime_boot_sound_tests.rs`（通し）・`crates/areka-kanade/src/schedule/sound_wait_tests.rs`・`crates/areka-ghost/src/dispatcher_cut_wait_tests.rs`・`crates/areka-talk/src/release_guard_tests.rs`（札を作るとき）・`crates/areka-ghost/src/unheld_release_sink_tests.rs`（受け口を作るとき）・`crates/areka-session/src/boot_config_unheld_release_tests.rs`（結線の無い起動。`\_V` の分は、受け口を使うだけのときも足す）。出し直しの印でこの spec が先のときは `crates/areka-sakura/src/play_backlog_tests.rs` も作る。

直す今のテスト:

| ファイル | 直すこと |
|---|---|
| `TalkCue { … }` を直に組むテスト 10 ファイル: `dola/tests/cue/{runtime_test_broadcast_tests,sink_test}.rs`・`areka-ghost/src/{prop_get_sink_tests,script_raise_sink_tests,prop_set_script_sink_tests}.rs`・`areka-runtime/src/{assets_composite_tests,frame_shell_carry_composite_tests,scope_cue_tests}.rs`・`areka-emo-text/src/actor_parallel_split_tests.rs`・`areka/src/offline_dump/offline_dump_composite_tests.rs` | 欄 `barrier: 0` を足す |
| 解きの口を呼ぶテスト: `dola/tests/cue/{runtime_test_release_barrier_tests,runtime_test_next_due_tests}.rs`・`areka-talk/src/tests.rs`・`areka-sakura/src/{drive_release,playback_release,parallel_flow,break_position}_tests.rs`・`areka-ghost/src/{dispatcher_release,dispatcher_choice,dispatcher_slot,dispatcher_panic}_tests.rs`・`areka-kanade/src/actor_move_complete_tests.rs`・`areka-runtime/src/{move_cue_timed_sink,move_cue_parallel}_tests.rs`・`areka-runtime/src/frame/{timed_window,timed_move,move_hold,move_hold_parallel,move_complete}_tests.rs` | 番号を渡す。期待値は変えない |
| `areka-parsers/src/sakura/parse_bare_tag_tests.rs` | 「素通りする綴り」から `_V` を外す |
| `areka-sakura/src/parallel_tests.rs` | 当てる命令に `\8` |
| `areka-runtime/src/{consumer_ledger_test_support,script_restriction_tests,impact_table_tests}.rs`・`areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` | 見本 10 組、担当の網羅の `match`、段の行数（「低」に 1、出し直しの印でこの spec が先なら 2） |
| `areka/src/runtime_tests/consumer_ledger_parallel_tests.rs` | 流れの受け口との一致を見る所で、`\8` を `parallel_sinks` の答えの外の担当として扱う。合図の数え方から区切りを除く（`\![sound,wait]` は合図 1 つと区切り 1 つになる） |
| `areka-session/src/ghost_quit_logsink_tests.rs` | `UnheldReleaseSink` を作るとき: 結線の無い起動の受け口の写しを、替えた後の組にする |
| `areka-kanade/src/schedule/events_tests.rs` | 許可の表と返事の扱い |
| `areka-kanade/src/schedule/raise_event_tests.rs` | 音の 3 つの名前は、捨てても警告が 0 件で `debug!` が 1 件。ほかの名前の期待値は変えない |
| `areka-runtime/src/balloon_visibility_held_tests.rs` | `re_origin_moves_only_a_display_end_after_the_effective_time` の 3 つ目の場合（効く時刻 1,500・表示の終わり 1,000・後ろへ 1,000）の期待を 1,000 から 1,500 へ直し、名前と説明を合わせる。前へ動く場合は、過ぎた終わりが動かないことを足す |

文書（実装のコミットと一緒に変える）: `doc/compat-architecture.md`・`doc/impact-tiers.md`（`preload` の 1 行）・`doc/parallel-script.md`（3 章の、音のタグがまだ働かないと書いた所を、働く形に直す）・`doc/ukadoc-coverage/`（該当の行と報告）・`.kiro/steering/{structure,tech}.md`（クレートの節、symphonia の項の「引くクレート」）。

`doc/compat-architecture.md` の音の節に、次を書く。番号は「決めたこと」の表である。

- 正典が黙る点の決めと、SSP で測ったか。`:130` の表の `sound,wait`。区切りの番号。
- **終了と切り替えでの打ち切り（1）**: 正典に無い areka の決め。範囲（主のトーク・受け付けた時に再生中・定常）と、別れの挨拶では切らないこと。
- `OnSoundError` のコード 1〜6（3）、先読みの音への `pause`・`resume` と `\8` の扱い（5）、`\_v` の後ろの引数（7）、曲のタグを 1 回だけ読むこと（9）。

作者向けの説明には次を書く。置き場は、マニュアルの `book/src/authors.md` の「台本と更新で SSP と違う所」に足す節とする（仮の答え）。ゴーストの作者が読む今の文書のうち、台本の動きの注意を集めた所は、パラレルの説明のほかではここである。版の印は `book/AUTHORING.md` の決まりで付ける。

- 台本の末尾の `\-` の前で鳴らした音を最後まで鳴らすには `\_V` を書く。別れの挨拶では、今の期限（既定 30 秒）が先に来れば、そこで終わる。
- `\_V` で音を待つ間に、利用者が終了かゴーストの切り替えを選ぶと、その台本はそこで終わる。後ろの字とタグは出ない。音は、ゴーストが降りるまで鳴り続ける。別れの挨拶の `\_V` は切られない。
- `OnSoundLoop` はループのたびに送られる。0.1 秒のループなら毎秒 10 回届く。
- `OnSoundLoop` に返した台本が捨てられるのは、トークの再生中だけである。再生中でなければ普通に再生される。

`structure.md` では、`log-capture-kit` と `temp-path-kit` の使い手の一覧にも `areka-sound` を足す。

## System Flows

### 音の待ち

```mermaid
sequenceDiagram
    participant P as 再生 dispatcher のスレッド
    participant S as SoundCueSink
    participant A as SoundActor
    participant F as flele
    P->>S: sound play の合図
    S->>A: Cue Start
    A->>F: play
    P->>S: sound wait の合図 barrier は k
    S->>A: Cue Wait と札 k
    Note over P: 区切り k で止まる
    alt 待つ相手が居ない
        A->>P: 解く k 合図の発火時刻
    else 居る
        F-->>A: Ended time T
        A->>P: 解く k 時刻 T
    end
    Note over P: k が今の区切りのときだけ解く
```

- 相手が居ないときは合図の発火時刻で解く。区切りの時刻と同じなので起点は動かず、後ろの時刻は変わらない（6.4）。
- 最後の音の終わりの時刻で解くと、起点がその時刻へ動き、過ぎた分は同じ処理の中で配られる（6.5）。

### 音 1 つの状態

```mermaid
stateDiagram-v2
    [*] --> Waiting: load
    [*] --> Playing: play と loop
    Waiting --> Playing: play
    Playing --> Paused: pause
    Paused --> Playing: resume
    Playing --> [*]: 停止 終わり 失敗
    Paused --> [*]: 停止 失敗
    Waiting --> [*]: 停止 失敗 loop での開き直し
```

`Playing` は開いている途中を含む。状態は areka が命令を当てた時に変わり、土台の読み込みを待たない。だから `playing` は開いている途中でも 1 になる（9.12）。

## 難所の決め

### 1. 区切りの番号

**番号**: 1 つの時刻の表（主のトーク、またはパラレルの流れ 1 つ）の中で、区切りを種類を問わずに 0 から数える。`TalkCue::barrier` は「この合図の後で最初に着く区切りの番号」、つまりこの合図より前に在る区切りの数である。

```rust
// dola
pub struct TalkCue { /* 今の欄 */ pub barrier: u32 }
impl CuePlayer {
    /// 番号 `barrier` の区切りを `at` に解く。今の区切りでも次の区切りでもなければ何もしない。
    pub fn resolve_release(&mut self, barrier: u32, at: TimePoint) -> Option<OriginNotice>;
    /// 今止まっている区切りか、次に着く区切りの番号。
    pub fn next_barrier(&self) -> u32;
}
// areka-talk
impl ReleaseLine {
    pub fn new(send: impl Fn(FlowId, u32, TimePoint) -> bool + Send + Sync + 'static) -> Self;
    pub fn send(&self, flow: FlowId, barrier: u32, at: TimePoint) -> Result<(), SendError<()>>;
}
impl ReleaseHandle { pub fn new(flow: FlowId, barrier: u32, line: ReleaseLine) -> Self; }
```

- `to_talk_schedule` は、合図と区切りを時刻の安定な順に並べてから番号を振る。先渡しと実際の合図は同じ中身から作られるので、番号も同じになる。文字の層が 2 つを等しさで比べる所（`lookahead.rs:217`）は壊れない。
- `CuePlayer` は区切りを越えるたび（解いた時と、選択肢が無くて素通りした時）に `next_barrier` を 1 進める。越える所は今 4 つ在るので、1 つの私有の関数にまとめる。
- `resolve_release` は、番号が `next_barrier` と違えば捨てる。同じで、まだ着いていなければ `early_release` に番号と時刻を覚える。
- 捨てたことは、呼び手（`drive.rs`・`parallel_flow.rs`）が `next_barrier` と比べて `debug!`（`release_wait_passed`）に残す。
- 番号の型は `u32` のままにする。`click-wait-tag` の `TalkWaitRef::ordinal` と同じ流儀である。

**取り違えが起きない理由**

1. 番号 `k` を持つ合図は、区切り `0..k` を越えた後にしか配られない。だから正しい解きの番号は、いつも `next_barrier` 以下である。より大きい番号は来ない。
2. 区切り `k` が別の者に解かれると、`next_barrier` は `k+1` になる。遅れて届いた `k` の解きは番号が違うので、次の区切りも `early_release` も触らない（6.8）。
3. 覚える解きは「次の区切り」の分だけなので、枠は 1 つで足りる。
4. ほかの流れとほかのトークは `FlowId` で分かれる。SHIORI だけの読み直しでトークの番号は 1 に戻るが、送り口は古い dispatcher の受け箱を指すので、新しいトークには届かない。

**今の使い手 `\![move,--event=]`**: 受け口が札 `ReleaseToken` を作る時に `cue.barrier` を入れる。札の等しさは流れと番号の両方で比べ、`Debug` にも番号を出す。合図と区切りの間に別の区切りは入らないので、番号は自分の区切りを指す。窓の移動が区切りより先に終わる場合の `early_release` も、今と同じに働く。kanade の側（`actor_move_complete.rs`）は取っ手を使うだけなので変わらない。

**待った台詞のバルーン**

選択肢の無いトークの時間切れは、「表示の終わりと、止まった時刻の早い方」から数える（`balloon_visibility_wait.rs:92-107`）。解いて起点が動いても、効く時刻以前の表示の終わりは動かない（`talk_lifecycle.rs:135`）ので、`\0ただいま。\_v[song.wav]\_V` で 40 秒待った台詞は、終わるとすぐ消える。そこで `balloon_visibility_decision.rs` の `OriginMoved` の腕を次の形にする。

- 起点が後ろへ動いた知らせなら、表示の終わり ＝ `moved_time` の値と `effective_at` の遅い方。
- 前へ動いた知らせ、最初の起点、表示の終わりがまだ無い時は、今のまま。`moved_time` と `BalloonLifecycleSink` の控えは変えない（字の時刻と口の動きに触れない）。

時間切れは、音が鳴り終わった時刻から数えるようになる。本番で起点を後ろへ動かすのは区切りの解きだけなので、ほかの再生は変わらない。末尾が `\![move,--event=]` の台本も、解けた時刻から数える。その移動のテスト（`timed_window_integration_tests.rs`・`parallel_window_tests.rs`・`parallel_seat_tests.rs`・`areka-sakura` の解きのテスト）は表示の終わりも時間切れも見ていないので、変わると分かっているのは `balloon_visibility_held_tests.rs` の 1 場合だけである。

`click-wait-tag` の `WaitEntered`（`\x` で待ったトークの起点を「止まった時刻」にする）とは独立に働き、どちらが先に着地しても両方を残す。`\![sound,wait]` は `WaitEntered` を送らない。待ちの途中でトークが切れるのは、利用者の中断と交代モード（隠す）、置き換え（計測を捨てる）、終了と切り替えの打ち切り（すぐ別れの手順へ進む）だけだからである。

**ほかの設計との共存**

| 設計 | 合わせ方 |
|---|---|
| `click-wait-tag` | `TalkWaitRef::ordinal` は `\x` と続きの命令だけの番号で、`WaitForInput` を解く道 `ResolveWait` に使う。この番号とは別の物で、互いに変えない。続きの命令の `PlayNextAsk::release` は `ReleaseHandle` なので、`PlayNextCueSink` が `cue.barrier` を渡すだけで守られる。この spec が後なら、同じ 1 行をこの spec が直す。`resolve_click(at)` も、区切りを越える 1 つの関数を通す |
| `talk-flow-tags` | 区切りを足さない。衝突は無い。SSP の測りで `\4`・`\5` に `WaitForRelease` を置くことになったら、同じ番号を使う |
| `sakura-time-directives` | 合図 `\_q` が増えるだけで、区切りの番号は変わらない。`\![sound,wait]` の長さは速さの指定に依らない |
| `talk-fast-forward`（設計済み） | 音の待ちは「飛ばす待ち」で、進める・既読スキップ・出し直しのどれでも `now` で解く。同設計が後の側に求める 2 つのうち、⑵「飛ばした区切りの札を無効にする」は上の 2 で済む。⑴「飛ばす待ちと、解けるまで待つ待ちの見分け」は、後に着地する側が `CompiledTalk` に飛ばせる区切りの番号の列 `skippable: Vec<u32>` を足し、「次の区切りへ進める手順」の表に音の待ちの行を足す。`CueSink::advanced` は使わない。引き取りの比べは台本の時刻なので、起点が動いても変わらない |
| `anim-script-control`（設計済み） | 札 `ReleaseGuard` と判定 `holds_for_release` は、同じ名前と形で先の側が作り、後の側が使う。`ReleaseHandle::new` の番号は後の側が足す。同 spec の `SerikoGate` は `animation_wait_target` で札を作るので、音の待ちに 2 枚目の札はできない。結線の無い起動の `UnheldReleaseSink` も、同じ名前・形・置き場で先の側が作る（下の「結線の無い起動」） |
| `sakura-embed-directive`（設計済み） | `\![embed]` の区切りも `WaitForRelease` なので、同じ番号に数える。継ぎ目の受け口が作る取っ手にも `cue.barrier` を渡す（後の側が足す）。続きは新しいトークの番号と新しい時刻の表で始まるので、番号は 0 に戻り、区切りの前のトークへの遅れた解きは `FlowId` で捨てられる。音の受け口は続きの識別と置き場を `begin_talk` で受け直し、落ちる時に何も送らないので、`talk_continues` への対応は要らない。`\![embed]` は後ろを組まないので `holds_for_release` に足さず、`option` の引き取りも継ぎ目をまたがない。kanade の控え `sound_wait`・`cut_talk` は、同設計の `carry_notes` で付け替えない。続きの前に受け付けた終了は続きを断るか止め、後に受け付けた終了は続きのトークを控えるためである |

### 2. 待ちを必ず解く

待ちの責めは、`anim-script-control` の設計の札 `areka_talk::ReleaseGuard`（取っ手と発火時刻）1 枚が持つ。使わずに落ちた時は、合図の発火時刻で 1 回だけ解く。

| 起きること | 解き方 |
|---|---|
| 相手が最後まで鳴った | `Notice::Ended` の時刻 |
| 相手が止められた・一時停止された・失敗した | 命令の合図の発火時刻。プロパティの書きは処理した時刻、失敗は知らせの時刻 |
| 土台を起こせない | 相手が居ないので、合図の発火時刻 |
| 頼んだ土台がもう閉じていた（`Closed`） | 開き直す前に、その場で「土台を失った」の処理をし、前の土台の全部の行を閉じて札を解く |
| エンジンのスレッドが panic した | 知らせの関数が持つ見張り `EngineGuard` の `Drop` が `EngineLost` を受け箱へ入れる。全部の行を失敗として閉じ、札を解く |
| 音のスレッドが panic した | 札がスレッドの巻き戻しで落ちて解く。受け箱に残った伝言の中の札も、伝言と一緒に落ちて解く |
| 音のスレッドが止まった後に待ちが来た | 送りが失敗し、返された伝言が落ちて解く |
| 終了か切り替えで打ち切られた | トークごと閉じる（難所 9）。後の解きは捨てられる |
| 音の受け口の無い起動 | `UnheldReleaseSink` が、合図の発火時刻でその場で解く |
| 流れが置き換え・中断・終了で無くなった | 何もしない。後の解きは番号か流れの識別で捨てられる。札は音が終わる時に無くなる |

- 知らせの関数はエンジンのスレッドの `serve` の中に在り、panic でも正常な終わりでも必ず落ちる（`engine/mod.rs:65`・`:78`）。release の設定も `panic = 'unwind'` である。
- `EngineLost` は開いた回数の番号を持ち、今の土台の番号と違えば捨てる。開き直した後に、古い見張りの知らせが新しい土台の音を消すことは無い。
- 捨ててよいのは、開き直すより先に必ず前の行を閉じるからである。土台を開き直すのは `play` と `warm` だけで、どちらも `Closed` を受けたら `on_engine_lost` を済ませてから 1 回だけ開き直す。受け箱が `[Start A, Start B, EngineLost 1]` の順でも、A の処理の中で前の行と待ちが片付く。
- 前の土台の番号の対応も同じ時に捨てる。遅れて届いた前の音の知らせは、対応が無いので何もしない。
- 守れないのは、エンジンのスレッドが panic せずに OS の呼び出しの中で止まり続ける場合である。`flele` のほかの使い手と同じ前提とし、期限は付けない（長い音と見分けられないため）。

**結線の無い起動**: 窓の結線が成り立たない時の予備の起動（`ghost_boot_options`）は `boot_runtime` を通らず、受け口は `LogSink` と `DiscardSink` だけで、流れの受け口は空である。音の受け口が付かないので、区切りを置くだけでは `\_V` の台本が終わらず、終了も進まない。そこで `UnheldReleaseSink` を入れる。

```rust
// areka-ghost: unheld_release_sink.rs（anim-script-control の設計と同じ名前・形・置き場）
/// 待つ合図を引き受ける受け口が無い起動で、区切りをその場で解く受け口。
#[derive(Default)]
pub struct UnheldReleaseSink { line: Option<ReleaseLine>, flow: Option<FlowId> }
```

- `holds_for_release` が真の合図で札を作り、すぐに落とす。ほかの合図は捨てる。取っ手には `cue.barrier` を渡す。
- `DiscardSink` をこれに替え、空だった流れの受け口にも 1 つ入れる。`LogSink` は 1 本のままなので、合図ごとの記録の数は変わらない。本体の受け口の空きを埋める `body_systems.rs` の `DiscardSink` は変えない。
- `--event=` つきの `\![move]` も同じ判定で解ける。今この台本が止まることはコードを読んだだけの見込みなので、直す前のテストで確かめる。
- 先に着地した側が作り、後の側が使う。

### 3. `loop`・`play` の直後の `option`

`SoundCueSink::preview` が、自分の担当の合図だけを配る順に控える。`play`・`loop`・`load`・`\_v` の 1 つについて、後ろの合図を順に見て、次の全部に当てはまる `option` を引き取る。

- 台本の時刻 `at` が同じで、`barrier` も同じである。どちらかが違う合図に着いたら、探すのをやめる。
- 要素名が、半角の英字の大小を除いて同じである。
- 間に、同じ要素名の別の命令や、名前を省いた `stop`・`pause`・`resume`、`\![play,again]` が無い。

`emit` は控えの先頭と 1 対 1 で進む。引き取られた `option` は `Start` の欄 `followed` に入れ、その `option` の合図では何もしない。値の読みと警告は `emit` の時に行うので、再生されなかった台本の警告は出ない。

- `loop` に直に付いたオプションは無視して記録し（1.8）、引き取った `option` だけを当てる。
- `barrier` は種類を問わない番号なので、間に `\_V`・`\x`・`--event=` つきの `\![move]`・選択肢の待ちが在れば、値が変わって引き取らない。どのタグが待つかを受け口が知る必要は無い。
- 同じ時刻の合図は 1 回の処理で続けて配られるので、引き取った後に `option` の手前で台本が切れることは無い。
- `Start` が行を作らずに終わる時は、`followed` を捨てず、`option` の命令として当てる。`load` の後の `option` は、先読みの音がもう在るときも、前からの値を変える（4.4・4.5）。
- 先渡しの無い受け口（テスト）では引き取らず、`option` を普通に当てる。

### 4. 始まりの位置と位置の移動

- 位置の指定が無い音は、`PlayRequest` の欄だけで頼む。最初の音から効く。
- 位置の指定が在る音は、一時停止で開き、`seek`、`resume` の順に送る。移れれば、その位置から鳴り始める。移れなければ先頭から鳴る（5.7）。鳴らし直しは要らない。
- このために `flele` を直す。今の `resume` は、移動の答えを待つ間でも今の voice を始めるので、先読みの音を `--seektime=` つきで鳴らすと、古い位置の音が一瞬出る。答えを待つ間の `resume` は「始めたい」とだけ覚え、答えが出た時に始める。移れたら新しい位置のブロックから、移れなければ今の voice を始める。覚えている間は、音が動いていないものとして数える（途切れの記録と、出力の見張りのため）。
  - 待つ間に `pause` が来たら取り消す。移動が 2 つ以上在れば、最後の答えまで待つ。
  - 待つ間に出力が替わると、`rebuild_voice` が voice を作り直す（`engine/sound.rs:336`）。`build_voice` が始める条件にも「再開を待っていない」を入れ、古い位置を鳴らさない。
  - まだ鳴らしたことの無い音は、始める時にもう 1 度 `make_room` を通す。頼みから始まりまでの間に、ほかの音が場所を埋めうるためである。空けられなければ、`begin` と同じく上限の失敗で終える。
- 相対の指定（`@`）は、areka が今の位置を求め、0 に収めてから先頭からの時間で送る（5.4）。今の位置は次の順で決める。
  1. 前に頼んだ移動の `Answer` が届いていなければ、前に頼んだ行き先。
  2. 成功の答えを取り出した後でも、`Playhead::time` がその取り出しの時刻より前なら、前に頼んだ行き先。答えは、新しい位置が書かれるより先に届くためである。失敗の答えなら、行き先を捨てる。
  3. 分かっていれば、`playhead` の今の位置。
  4. 開いている途中なら、頼んだ始まりの位置（無ければ 0）。
- 移動の失敗は `flele` が警告を残す。`error` の葉のために、返事の口 `Answer` を行に持たせ、読まれた時と、次の移動を頼む前に、届いた分を取り出す。読まれなくても貯まり続けない。待たない。

### 5. 待たずに読む再生位置

```rust
// flele
/// 開いている音 1 つの、最後に分かった再生位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playhead {
    /// この値を読んだ時刻（100ns）。
    pub time: i64,
    pub frame: u64,
    /// 開くまでは `None`。
    pub sample_rate: Option<u32>,
    pub length: Option<u64>,
    pub rate: f32,
    /// 音が進んでいるか（一時停止でなく、voice が始まり、鳴らすブロックが在り、再開を待っていない）。
    pub moving: bool,
    /// 移動の答えを待っているか。
    pub seeking: bool,
    pub looping: Option<(u64, u64)>,
}
impl Playhead {
    /// 時刻 `now` の位置（先頭からの 100ns）。開くまでは `None`。
    pub fn position_at(&self, now: i64) -> Option<i64>;
    /// 長さ（100ns）。分からなければ `None`。
    pub fn duration(&self) -> Option<i64>;
}
impl Mixer { pub fn playhead(&self, id: SoundId) -> Option<Playhead>; }
```

- エンジンは、伝言をまとめて処理した後に、`Mutex` で守った列を書き直す。列は使い回し、鳴り続ける間の確保を 0 にする。
- 出力の合図だけを処理した回は、前に書いてから 10 ミリ秒たっていなければ書かない。次の回は、間隔によらず必ず書く: 命令か読み手の知らせを処理した回、どれかの音の `moving` か `seeking` が前に書いた値と違う回。
- 一時停止を頼まれた音は、絞りが終わるまで voice が動いているが、`moving` はその時から偽にする。真のままにすると、絞りの後の書き直しが省かれた時に、止まった音の `position` が進み続ける。
- 再生中は約 50 ミリ秒のブロックの終わりごとに新しくなる見込みである。読み手は `moving` の間だけ、経過に速度を掛けて足す。長さで止め、ループなら区間の中へ折り返す。
- 鍵を持つ間に、エンジンは値の写しだけを、読み手は 1 行の写しだけを行う。

### 6. 出し直しの印

働きは「主のトークの合図 `play,again` を受けたら、`Waiting` でない単発を全部止める」だけである。印の後ろのタグは受け箱で後になるので、順は守られる（7.5）。

「先頭に在るか」は、`backlog-marks-rollback` の設計の `head_len` が決める。先頭でない印は合図にならないので、音の受け口は位置を見ない。

`head_len` の置き場は、`backlog-marks-rollback` かこの spec が先なら `play_backlog.rs`、`talk-fast-forward` が先なら `play_order.rs` である。後の側は在る物を使い、2 つ目を作らない。

| 部品 | この spec が先 | 相手（`backlog-marks-rollback` か `talk-fast-forward`）が先 |
|---|---|---|
| `crates/areka-sakura/src/play_backlog.rs` | 相手の設計と同じ名前で作る。入れるのは `head_len` と、変種が `Again` だけの `PlayBacklog`・`play_backlog_of`。`play_backlog_tests.rs` に、先頭の表・警告の数・合図の `actor` のテストを置く | 作らない |
| `compile.rs` の腕 | `Again` の合図を `actor` 0 で出し、先頭でなければ合図を作らずに警告 `play_again_not_first` を 1 行出す | 触らない |
| `head_len` の表 | 相手の表の全部の行と、下の行 | 下の行だけを足す |
| 台帳の `("play", Some("again"), ScriptCompile)` | 足す。`ScriptCompile` の説明に「合図は音とバックログの受け口も読む」と書く | 足さない（2 行目は台帳を組む時に panic する） |
| `impact_table.rs` と `doc/impact-tiers.md` の行（低） | 足す。`impact_table_tests.rs` の「低」の数は、`preload` と合わせて 2 増える | 足さない（`preload` の 1 だけ増える） |

`head_len` に足す行: 「音の待ち（`\_V`・`\![sound,wait]`）は先頭を終える」。相手の表の「台本を待たせる `\![…]`」に当たるので、判定は `holds_for_release(name, raw_args)` を呼ぶ形にする。

担当の形は相手の設計に従う。1 つの印を 2 つ以上の受け口が読むが、台帳の行は、効くかを決める組み立ての 1 行だけである。配送は全部の受け口へ行くので、7.6 は台帳を変えずに満たされる。パラレルの流れの中の印は `APPLIED_COMMANDS` に無いので、今と同じに読み捨てられる。本体の一致のテストでは、`talk-fast-forward` が作る「印は `MoveCueSink` にも届く」の 1 か所に、音の受け口を足す。

`compile.rs` は 922 行で、この spec の分は、後なら約 6 行、先なら約 20 行である。`backlog-canon-store`・`click-wait-tag` の分と合わせて 1,000 行を超えるときは、`backlog-marks-rollback` の設計と同じく、選択肢の待ち時間の読み手を `choice_timeout.rs` へ移す。

### 7. 音のイベント

- 音のスレッドは `KanadeMsg::RaiseEvent`（GET・返信端なし）で頼む。名前は `events_allowed.rs` の表の末尾に 3 つ足す。
- kanade の送り口は実行系が成立した後に `Bind` で届く。それより前に起きたイベントは貯め、`Bind` で送る。
- 起動の途中、終了か切替の保留中は、kanade が今の決まりのとおり捨てる。記録は、音のイベント 3 つだけ `debug!` にする。短いループの間に終了を選ぶと、同じ警告が毎秒何行も出るためである。ほかのイベントは `warn!` のまま変えない。
- `OnSoundLoop` は間引かない。0.1 秒のループなら毎秒 10 回の GET になる（12.3）。作者向けの説明に書く。
- 待ちを解くのが先、イベントを頼むのが後である。SHIORI が返事に時間を掛けても、待ちは遅れない。

トークの再生中に台本の返事が届いた時の扱い:

| 出来事 | 扱い | 直す所 |
|---|---|---|
| `OnSoundStop`・`OnSoundError` | 今のトークが終わった後に再生する（`wait_reply`。`OnRaiseOtherFailure` と同じ道） | `value_replaces_active_talk` と `steady.rs` の腕 |
| `OnSoundLoop` | `info!` を残して捨てる（倍率の 2 語と同じ） | 同上 |
| 先頭が `\![parallel]` の返事 | どれも、すぐにパラレルで再生する（今の決まり） | なし |

トークの再生中でなければ、どれも普通のイベントの返事として再生する。

| イベント | 送る時 | Reference |
|---|---|---|
| `OnSoundStop` | 単発の `Completed` | 要素名、`end` |
| `OnSoundLoop` | ループの `Looped` | 要素名 |
| `OnSoundError` | `Failed` と、エンジンを失った時に開いていた音 | `play`、コード、要素名、文 |

コードは、開けない 1・形式を読めない 2・途中で読めない 3・上限 4・音声の外 5・土台が止まった 6 とする。正典は「内部のエラーコード（数値）」とだけ書くので、番号は areka が決め、互換の文書に載せる。上限で土台が古い単発を止めた時（`Stopped`）と、閉じる時は送らない。

### 8. 起こし方と閉じ方

起こすのは `boot_runtime` で、順は「音のスレッドを起こす → 受け口を dispatcher へ渡す → 成立した後に `Bind`」である。閉じる順は「dispatcher の本体が終わる → 見張りの `Drop` が `Close` を送る → 音のスレッドが土台を閉じる → 済んだと返す」である。

- 見張り `CloseGuard` を持つのは、dispatcher が登録の列に持ち続ける、主の受け口の元の 1 つだけである。トークごとの複製（`clone_box`）と、流れの列の元は持たない。
- `GhostRuntime::shutdown` は kanade を止めてから dispatcher を止める。別れの挨拶は kanade が止まる前に済むので、挨拶の間は鳴り続ける（8.3）。シェルとバルーンの切替は実行系を作り直さないので、音に触れない（8.4）。
- `Drop` は `Close` を送り、済んだ知らせを 500 ミリ秒まで待つ。待つ間は dispatcher のスレッドだけが止まり、`shutdown` の join に含まれる。土台を開いていなければすぐ済む。上限を超えたら警告を残して先へ進む。Windows の終了の期限を食いつぶさないための上限である。
- 起動に失敗した時も、受け口の列が落ちるので閉じる。dispatcher が panic した時も同じである。
- 音のスレッドは、曲のタグの送り口を落とし、`SoundOut::close` が返した物で `Mixer::close` の返事を待ってから、済んだと知らせる。エンジンの知らせの関数は送るだけなので、互いに待ち合うことは無い。
- 音のスレッドが panic した時は、`MixerOut` の `Drop` が `Mixer::close` を頼み、`SoundDesk` の `Drop` が一覧を空にする。読み手の側に `Mixer` の写しが残っていても、曲は止まる。
- 閉じ始めた後は、イベントを送らず、一覧を空にし、後から来た書きを捨てる。

スレッド: 音のスレッドは実行系ごとに 1 本で、受け箱を待つだけの間は動かない。`flele` のエンジン 1 本は初めて音のタグが先渡しに現れた時、読み手は音ごとに 1 本、曲のタグのスレッドは初めて音を開いた時に起きる。

### 9. 終了と切り替えでの打ち切り

終了かゴーストの切り替えが受け付けられたら、音の待ちを切ってトークを終わらせる。正典に無い areka の決めである。選択肢の待ちの前例（`on_close_request`・`on_change_ghost` → `release_for_pending` → `CancelChoice`）と同じ所で判断し、同じ閉じ方をする。

```mermaid
sequenceDiagram
    participant A as SoundActor
    participant K as kanade
    participant D as dispatcher
    A->>K: SoundWaiting talk と barrier
    K->>K: 控えを置く
    Note over K: 終了か切り替えの受け付け
    K->>D: CutWait talk と barrier
    alt 今その区切りで止まっている
        D-->>K: TalkDone Interrupted
        K->>K: 控えた終了か切り替えを始める
    else もう過ぎた
        D->>D: 捨てる
    end
```

```rust
// areka-kanade
KanadeMsg::SoundWaiting { talk_id: TalkId, barrier: u32 }
// schedule/sound_wait.rs（`State` に `sound_wait: Option<(TalkId, u32)>` と `cut_talk: Option<TalkId>` を足す）
/// 待ちの始まりを控え、切るべきなら指示を返す。
pub(super) fn on_waiting(state: State, talk_id: TalkId, barrier: u32) -> (State, Vec<Action>);
/// 定常で受け付けた時に呼ぶ。今のトークを切る相手として控え、待っていれば指示を返す。
pub(super) fn on_accepted(state: &mut State) -> Option<Action>;
// areka-talk
TalkCommand::CutWait { talk_id: TalkId, barrier: u32 }
// areka-sakura
impl Playback<D> {
    /// 主のトークが番号 `barrier` の区切りで解きを待っていれば閉じる。閉じたら真。
    pub fn close_main_at(&mut self, talk: TalkId, barrier: u32) -> bool;
}
```

**kanade が知る道**: 知らせるのは音のスレッドである。待つ相手が居るかを知っているのはここだけで、相手の居ない `\_V` は何も待たせない。`WaitBook` に主のトークの待ちを足した時に送る。`Bind` の前なら、イベントと同じ列に貯める。待ちの終わりは知らせない。

**切る条件**: 相が `Phase::Steady`、控えの終了か切り替えが在り、待ちのトークが今のトークで、かつ `cut_talk` と同じ。`cut_talk` を置くのは `on_close_request` と `on_change_ghost` の「定常で再生中」の腕だけである。`pending_close` だけでは見分けられない。起動の途中の終了（`boot.rs:340`）や、切り替えの台詞の間の終了（`change.rs:381`）も同じ欄を使い、控えの間にアンカーから新しいトークが始まることも在る。

**どの順でも成り立つ理由**

1. **終了が先、待ちが後**: kanade は 1 件ずつ読む。`SoundWaiting` を読んだ時に控えが在れば、その場で切る指示を出す。
2. **待ちが先、終了が後**: 控えた待ちを、受け付けた時に使う。
3. **待ちが先に解けていた**: 切る指示の番号は、もう今の区切りではない。`close_main_at` は偽を返し、`debug!`（`cut_wait_passed`）だけを残す。待ちを過ぎた話が途中で切れることは無い。
4. **その後の 2 つ目の `\_V`**: 新しい `SoundWaiting` が届き、1 に当たる。控えの終了はトークの終わりまで残っている。
5. **指示が区切りより先に着くか**: 着かない。待ちの合図と区切りは dispatcher の 1 回の処理で続けて進み、知らせはその合図より後に出る。
6. **解きと切る指示が競り合う**: 先に着いた方だけが効く。解きが先なら 3、切る指示が先なら、後の解きは居ないトークへの解きとして捨てられる。

dispatcher は `CancelChoice` と同じく枠を残して閉じるので、`TalkDone{Interrupted}` が届き、今の道（`steady.rs:872-884`・`mod.rs:614-618`）が終了か切り替えを始める。利用者の中断ではないので、`OnBalloonBreak` は送らず、台本の `\-` の予約も効かない。音は止めない。ゴーストが降りる時に閉じる（8.3）。

**切らない物**

| 物 | 理由 |
|---|---|
| 別れの挨拶・切り替えの挨拶の `\_V` | 相が定常でないので、kanade は知らせを捨てて `debug!` に残す。`\_v[bye.wav]\_V\-` は最後まで待つ。今の期限（`close_talk_deadline`・既定 30 秒）は変えない |
| パラレルの流れの中の音の待ち | 知らせを送らない。流れは終了を遅らせず、dispatcher が止まる時に一緒に終わる |
| `\![move,--event=]` の待ち | 今のまま。移動の長さで終わり、終了の控えが在っても区切りは解かれる（`actor_move_complete.rs`） |
| シェルとバルーンの切り替え・読み直し・呼び出し、交代モードの番待ち | 今のまま、トークの終わりを待つ。選択肢の待ちも、今これらでは解かれない |

**`click-wait-tag` の帳簿との共存**: 同 spec の `talk_wait`（クリックの待ち）とは別の欄にし、どちらが先でも互いに変えない。1 本のトークが同時に居る区切りは 1 つである。古い控えが残って両方が指示を出しても、`CutWait` は番号が合わなければ捨てられる。同 spec の `stop_reason` は、音の待ちには使わない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3 | 単発とループを鳴らす | TagDecode, SoundCommand, SoundDesk | `SoundOp::Start` | 音 1 つの状態 |
| 1.4 | 土台が読める形式 | MixerOut | `flele` の既定の機能 | — |
| 1.5, 1.6, 1.7 | 重ねる・鳴らし直す | SoundDesk | 「始める手順」 | — |
| 1.8 | `loop` のオプションを無視 | SoundCommand | 警告 `sound_option_ignored` | 難所 3 |
| 1.9 | 台本と画面を止めない | SoundCueSink, SoundActor | 送るだけ | — |
| 1.10 | パラレルの流れ | SoundCueSink, SessionWiring, TagDecode | `begin_flow`・`APPLIED_COMMANDS` | — |
| 1.11, 1.12 | 系統を受けない・音量を変えない | SoundOptions, MixerOut | 系統の命令を呼ばない | — |
| 2.1, 2.2, 2.3, 2.4 | 探す順 | SoundDesk | `talk_path::resolve_in` | 始める手順 |
| 2.5 | 見つからない | SoundDesk | 警告 `sound_file_unresolved` | — |
| 2.6 | 名前が無い | SoundCommand | 警告 `sound_name_missing` | — |
| 3.1, 3.2, 3.3 | 名前で止める・一時停止・再開 | SoundDesk, SoundBoard | `newest` | 音 1 つの状態 |
| 3.4, 3.5 | 省略形 | SoundDesk | `Target::All` | 同上 |
| 3.6 | 名前の比べ方 | SoundBoard | `NameKey` | — |
| 3.7 | 一致なし | SoundDesk | 警告 `sound_not_found` | — |
| 3.8 | 開いている途中の操作 | SoundActor, MixerOut | 受け箱と命令の順 | — |
| 4.1, 4.4 | 先読み | SoundCommand, SoundDesk | `PlayRequest::paused`・`followed` | 音 1 つの状態 |
| 4.2, 4.3 | 先読みから鳴らす | SoundDesk | 「始める手順」 | 同上 |
| 4.5 | 書いた物だけ変える | SoundOptions, SoundDesk | `SoundOptions` の欄は `Option` | — |
| 4.6 | 最初の音から効かせる | PreviewPlan, SoundDesk | `barrier` と `at`・`followed` | 難所 3 |
| 4.7, 4.8, 4.9, 4.10 | 範囲・`--eq`・知らないオプション | SoundOptions | `parse` | — |
| 4.11 | 引き継がない | SoundDesk | 新しい行は既定の値 | — |
| 5.1, 5.7 | 始まりの位置 | SoundDesk, HeldResume | 開く・移す・再開 | 難所 4 |
| 5.2, 5.6 | 位置の移動 | SoundDesk, MixerOut | `SoundOut::seek` | 難所 4 |
| 5.3, 5.5 | 時刻の書式 | SeekTime | `parse_seek_time` | — |
| 5.4 | 相対の指定 | SoundDesk | `base_of` | 難所 4 |
| 5.8 | 長さの分からない形式 | HeldResume | 理由を見ない | 難所 4 |
| 6.1, 6.2, 6.3 | 待つ相手 | WaitBook, SoundDesk | `begin` | 音の待ち |
| 6.4, 6.5 | 解く時刻 | WaitBook, BarrierSerial, DisplayEndAfterWait, UnheldReleaseSink | `resolve_release`・`OriginMoved` | 音の待ち・難所 1 |
| 6.6 | 相手から外す | WaitBook, SoundDesk | `leave`・`on_engine_lost` | 難所 2 |
| 6.7 | 流れが無くなる | BarrierSerial, WaitCut | 番号と `FlowId`・`CutWait` | 難所 2・9 |
| 6.8 | 遅れた解き | BarrierSerial | `next_barrier` | 難所 1 |
| 6.9 | 終了と切り替えで待ちを切る | WaitCut | `SoundWaiting`・`CutWait` | 難所 9 |
| 7.1, 7.2, 7.3 | 進めても変わらない | SoundActor, BarrierSerial | 時計は `flele` | 難所 1 |
| 7.4, 7.5 | 単発だけを止める | SoundDesk | `SoundOp::StopSingles` | 難所 6 |
| 7.6, 7.7 | 印の届き方と先頭 | PlayAgainHead | `head_len` | 難所 6 |
| 8.1, 8.2 | トークと流れの終わり | SoundCueSink | 複製の `Drop` は何もしない | — |
| 8.3, 8.4 | ゴーストを降ろす・着せ替えの切替 | CloseGuard, SessionWiring, WaitCut | `CloseGuard`・`CutWait` | 難所 8・9 |
| 8.5 | ゴーストの分離 | SessionWiring | 実行系ごとに 1 組 | — |
| 9.1, 9.2, 9.3, 9.4, 9.5 | 一覧の読み | SoundProps, SoundBoard | 「葉の値」の表 | — |
| 9.6, 9.7, 9.9 | 位置・長さ・待たない | SoundProps, PlayheadShare | `Playhead` | 難所 5 |
| 9.8, 9.13 | 曲のタグと画像 | TagWorker | `flele::read_tags` | 曲のタグ |
| 9.10 | 綴りを返す | SoundBoard | `SoundRow::name` | — |
| 9.11, 9.12 | 状態の葉 | SoundBoard | `SoundState` | 音 1 つの状態 |
| 10.1, 10.2, 10.3, 10.4, 10.5 | 書き込み | SoundSetter, SoundDesk | `SoundMsg::Write` | — |
| 10.6 | 読めない値・対象なし | SoundDesk | 警告 `sound_write_ignored` | — |
| 10.7 | 書けない葉 | sylphya（変えない） | 受け手を登録しない | — |
| 11.1, 11.2, 11.5 | 音の失敗 | SoundDesk, MixerOut | `EndReason` | Error Handling |
| 11.3 | 装置が無い | `flele`（変えない） | 無音で時間を進める出力 | 実機で確かめる |
| 11.4 | 土台を起こせない | MixerOut, SoundDesk | `PlayFail`・警告 `sound_engine_unavailable` | 難所 2 |
| 11.6 | 知らない命令 | SoundCommand | 警告 `sound_command_unknown` | — |
| 11.7 | メッセージボックスを出さない | 全部 | 記録だけ | — |
| 11.8 | 台本の検査 | LedgerRows, TagDecode | 10 行 | — |
| 11.9 | 決定論のテスト | SoundDesk, SoundOut | 偽の土台 | Testing Strategy |
| 12.1, 12.2, 12.3, 12.4, 12.5, 12.6 | イベント | SoundActor, KanadeEvents | `RaiseEvent` | 難所 7 |
| 12.7 | 再生中のイベント | KanadeEvents | `value_replaces_active_talk` | 難所 7 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| BarrierSerial（`dola/src/cue/*`・`areka-talk`・`areka-sakura`・`areka-ghost`・`move_cue.rs`） | 再生 | 番号つきの区切りと解き | 6.4〜6.8 | — | Service, Event |
| DisplayEndAfterWait（`balloon_visibility_decision.rs`） | areka-runtime | 待ち終えた時刻を表示の終わりにする | 6.5 | BarrierSerial（P1） | State |
| PlayheadShare（`flele/src/playhead.rs`・`engine/mod.rs`・`engine/core.rs`） | 土台 | 待たずに読む位置 | 9.6, 9.7, 9.9 | — | Service |
| HeldResume（`flele/src/engine/sound.rs`） | 土台 | 移動の答えを待つ再開 | 5.1, 5.7, 5.8 | — | State |
| TagDecode（`decode.rs`・`compile.rs`・`parallel.rs`・`timed.rs`・`break_position.rs`） | 台本 | 3 つのタグと待ちの区切り | 1.1, 1.2, 1.10, 6.1 | — | — |
| PlayAgainHead（`play_backlog.rs`） | 台本 | 先頭の判断 | 7.6, 7.7 | `backlog-marks-rollback` の設計（P0） | Service |
| SoundCommand（`command.rs`）・SoundOptions（`options.rs`）・SeekTime（`seektime.rs`） | areka-sound | 引数の読み | 1.8, 2.6, 4.7〜4.10, 5.3, 5.5, 11.6 | — | Service |
| PreviewPlan（`plan.rs`） | areka-sound | 直後の `option` を引き取る | 4.6 | BarrierSerial（P0） | Service |
| SoundCueSink・CloseGuard（`sink.rs`） | areka-sound | 合図を伝言へ写す・閉じる | 1.9, 1.10, 8.1〜8.3 | `BootCueSink`（P0） | Event |
| WaitCut（`areka-talk` の `lib.rs`・`playback.rs`・`drive.rs`・`dispatcher.rs`・`schedule/sound_wait.rs`・`steady.rs`・`change.rs`・`msg.rs`・`actor.rs`） | kanade・再生 | 終了と切り替えで音の待ちを切る | 6.7, 6.9, 8.3 | BarrierSerial（P0）, WaitBook（P0） | Event, State |
| WaitBook（`wait.rs`）・`ReleaseGuard`（`areka-talk/src/release_guard.rs`） | areka-sound・areka-talk | 札と相手の集まり | 6.1〜6.6 | BarrierSerial（P0） | State |
| UnheldReleaseSink（`areka-ghost/src/unheld_release_sink.rs`・`boot_config.rs`） | 再生 | 結線の無い起動で解く | 6.4 | `ReleaseGuard`（P0） | Event |
| SoundBoard（`board.rs`） | areka-sound | 共有の一覧 | 3.6, 9.1〜9.12 | — | State |
| SoundDesk（`desk.rs`） | areka-sound | 音の決まりの全部 | 1〜7, 10, 11 | SoundOut（P0）, `talk_path`（P0） | Service, State |
| SoundOut（`out.rs`）・MixerOut（`out_flele.rs`） | areka-sound | 土台の口とつなぎ | 1.4, 1.12, 11.x | `flele`（P0） | Service |
| SoundActor（`actor.rs`） | areka-sound | スレッド・受け箱・イベント | 1.9, 3.8, 12.x | `areka-actor`（P0）, kanade（P1） | Event |
| SoundProps・SoundSetter（`props.rs`） | areka-sound | プロパティの読み書き | 9, 10 | `areka-sylphya`（P0） | Service |
| TagWorker（`tags.rs`） | areka-sound | 曲のタグと画像 | 9.8, 9.13 | `flele::read_tags`（P1） | Event |
| KanadeEvents（`events_allowed.rs`・`events.rs`・`steady.rs`・`change.rs`） | kanade | 3 つの名前と、返事と記録の扱い | 12.1〜12.7 | — | Event |
| LedgerRows（`consumer_ledger.rs`・`impact_table.rs`） | areka-runtime | 担当の宣言 | 11.8 | — | — |
| SessionWiring（`runtime_boot.rs`） | areka-session | 起こして結ぶ | 8.3〜8.5 | `areka-sound`（P0） | Service |

### 台本の側

#### TagDecode

| 綴り | 写す先 |
|---|---|
| `\_v[f,…]`・裸の `\_v` | `GenericCommand { name: "sound", raw_args: ["play", f, …] }` |
| `\_V` | `GenericCommand { name: "sound", raw_args: ["wait"] }` |
| `\8[f,…]`・裸の `\8` | `GenericCommand { name: WAVE_TAG_CARRIER, raw_args: [f, …] }` |

- `\8` は探す順が違うので、`sound,play` へ畳まない。運搬名は `\j` と同じ流儀で、台本が `\![\8,…]` と書いても落ちる。
- どの腕も「知らないタグ」の印を付けない。
- `timed.rs` には、`\![move]` だけを見る同じ名前のメソッドがもう在る。下の関数はそれを中で使い、`compile.rs` と `break_position.rs` の呼び手を関数へ替える。
- `holds_for_release(name, raw_args) -> bool` は、`\![sound,wait]` と、知らせつきの同期の `\![move]` で真を返す。`compile` は真なら合図の直後に `WaitForRelease` を置く。`\![sound,wait,…]` の後ろの引数は見ない。`surface_follows` は音の待ちを「時間を使う命令」とし、`\p[2]\_V\s[20]` で既定の面を出してから待つ。

#### LedgerRows

担当の種類 `SoundSink` を足し、次の 10 行を登記する: `("sound", Some(x))` の `play`・`load`・`preload`・`loop`・`stop`・`pause`・`resume`・`wait`・`option` と、`(WAVE_TAG_CARRIER, None)`。`cdplay` と知らない命令は登記しないので、`check_script` が知らせ続ける。

表と受け口の一致は、両方を引ける `areka-session` のテストが `areka_sound::handles(name, first)` で確かめる。本体の一致のテストでは `runtime` の外の担当として扱う。

### areka-sound

#### SoundCommand・SoundOptions

```rust
/// 担当の命令か（台帳の一致のテストが使う）。
pub fn handles(name: &str, first: Option<&str>) -> bool;

pub(crate) enum Target { All, Named(String) }
pub(crate) enum StartKind { Single, Loop, Preload }
pub(crate) enum SoundOp {
    Start {
        kind: StartKind, name: String, order: SearchOrder,
        /// 命令に直に付いたオプション（`loop` では空）。
        options: SoundOptions,
        /// 引き取った `option` の分。`options` の後に重ねる。
        followed: SoundOptions,
    },
    Stop(Target), Pause(Target), Resume(Target),
    Change { name: String, options: SoundOptions },
    /// `main` は、主のトークの待ちならその番号（トークと区切り）。
    Wait { guard: ReleaseGuard, main: Option<(TalkId, u32)> },
    /// 出し直しの印。
    StopSingles,
}

/// 書かれた物だけが `Some`。値は端に収めた後の物。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SoundOptions {
    pub volume: Option<f32>, pub balance: Option<f32>, pub rate: Option<f32>,
    pub eq: Option<Vec<f32>>, pub preamp: Option<f32>,
    /// 書かれた順。後の物が前の結果に重なる。
    pub seeks: Vec<SeekTime>,
    /// 無視した物の文（`error` の葉に入れる。最後の 1 つ）。
    pub refused: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SeekTime { At(i64), By(i64) }   // 100ns
```

- 綴りの頭が `--` の引数をオプションとして読む。名前は半角の英字の大小を区別しない。同じオプションが 2 回在れば後の物を使う。
- 数は前後の空白を落とし、10 進の整数か小数だけを受ける。`NaN`・`inf`・指数の形は「読めない」とする。範囲の外は端へ収めて `sound_option_clamped` を警告する。
- `--eq` は `:` で割る。空なら全部 0（`Vec` は空）。個数の誤りか読めない値が在れば全体を無視する。
- 無視した物は、どれも `sound_option_ignored`（要素名・綴り・理由）を警告し、`refused` に文を残す。効かせない 7 つも同じである。
- 時刻は、数字の並びを確かめてから読む。小数は 3 桁までで、後ろを切り捨てる。読めない形と `@` の無い負の値は `At(0)` にして `sound_seektime_unreadable` を警告する。桁あふれは端に張り付ける。

#### SoundCueSink と PreviewPlan

- `Clone` を持たず `BootCueSink` を自分で実装する。`begin_talk` と `begin_flow` で流れと置き場を控える。
- `preview` は担当の合図が 1 つも無ければ何も確保しない。`Start` が在れば、最初に `SoundMsg::Warm` を送る。音のスレッドは土台を開き、`prepare_output` を呼ぶ。最初の音の遅れを縮める見込みである（測る）。
- 担当は名前が `sound`・`\8` の合図と、`play` で第 1 引数が `again` の合図である。`sound` の知らない命令は `sound_command_unknown` を警告して捨てる。
- 合図のスコープは見ない。`ScopeGate` には包まない。
- 流れか送り口が無いまま待ちの合図が来たら、解けない待ちになるので `error!` を残す。本番では起きない。

#### WaitBook

```rust
#[derive(Default)]
pub(crate) struct WaitBook { /* Vec<(ReleaseGuard, BTreeSet<SoundKey>, 最後の時刻)> */ }
impl WaitBook {
    /// 相手が居なければ、その場で発火時刻に解いて偽を返す。真なら待ちに入った。
    pub fn begin(&mut self, guard: ReleaseGuard, on: impl Iterator<Item = SoundKey>) -> bool;
    /// 音を全部の待ちの相手から外す。最後の 1 つだった待ちは、外した時刻の最も遅い物で解く。
    pub fn leave(&mut self, key: SoundKey, at: TimePoint);
}
```

相手は、待ちを処理した時に `Single` かつ `Playing` の行の全部である。受け箱の順は台本の順なので、先に書かれた単発は開いている途中でも含まれる。`begin` が真で `main` が在れば、`SoundDesk` は知らせ `SoundWaiting` を出す（難所 9）。

#### SoundBoard と SoundRow

```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SoundKey(u64);              // プロセスで一意
pub(crate) enum SoundState { Waiting, Playing, Paused }
pub(crate) struct SoundRow {
    pub key: SoundKey, pub name: String, pub path: PathBuf,
    pub looping: bool, pub preload: bool, pub state: SoundState,
    pub options: SoundOptions,               // 今の値（`loop` の開き直しに使う）
    pub target: Option<(i64, i64)>,          // 最後に頼んだ行き先と、頼んだ時刻
    pub error: String,
    probe: Probe,                            // `Arc<dyn Fn() -> Option<Playhead> + Send + Sync>`
    answers: Vec<Answer>,                    // 届いていない移動の返事
}
/// 行の列（新しい順）を守る鍵。行を足す・消す・状態を変えるのは音のスレッドだけ。
/// `error` の読み手は、届いた返事を取り出して `answers` と `error` を書き換える。
#[derive(Clone)]
pub(crate) struct SoundBoard(Arc<Mutex<Vec<SoundRow>>>);
```

- 名前の比べは `eq_ignore_ascii_case`。プロパティの名前は小文字に畳まれて届くので、これで一致する。数字だけの名前は番号として届くので、行の名前が数字だけなら数として比べる。`sound(001)` と `sound(1)` は区別できない。
- 鍵を持つ間に `flele` の命令を呼ばない。

**葉の値**

| 葉 | 値 |
|---|---|
| `name`・`path`・`id` | 書かれた綴り・解いた後の絶対パス・`SoundKey` の数 |
| `position`・`duration` | `Playhead` の値をミリ秒へ切り捨て。分からなければ `-1` |
| `playing` | `Playing`・`Paused` なら 1 |
| `pause` | `Paused` なら 1 |
| `preload` | `load` で開かれた行なら 1。鳴らし始めた後と、`loop` で開き直した行でも 1 のまま |
| `loop` | ループなら 1 |
| `error` | 届いた返事を取り出してから、直近の文 |

#### SoundDesk

```rust
pub(crate) struct SoundDesk<O: SoundOut> { /* out, board, waits, closing */ }
impl<O: SoundOut> SoundDesk<O> {
    /// 台本の命令。`at` は合図の発火時刻。
    pub fn on_op(&mut self, op: SoundOp, place: Option<&GhostPlace>, at: TimePoint);
    pub fn on_write(&mut self, write: PropWrite, home: Option<&GhostPlace>, now: TimePoint);
    pub fn on_notice(&mut self, notice: OutNotice);
    /// 開いている全部の行を失敗として閉じ、待ちを解き、土台を手放す。行が無ければ何も知らせない。
    pub fn on_engine_lost(&mut self, now: TimePoint);
    /// kanade へ送る物（音のイベントと、待ちの始まり）を取り出す。
    pub fn drain_notes(&mut self) -> std::vec::Drain<'_, SoundNote>;
}
```

**始める手順**（`Start`）

1. 単発（`\8` を除く）かループで、同じ名前の `Waiting` の行が在れば、最も新しい 1 つを使う。
   - 単発: 書かれたオプションを当て、位置が在れば移し、`resume` して終わる。
   - ループ: 土台はループの有無を後から変えられないので、その行のパス・オプション・位置を写して行を閉じ、4 へ進む。書かれた物は後から重ねる。
2. 先読みで、同じ名前の `Waiting` の行が在れば、開き直さず、`options` も使わずに終わる。
3. パスを解く。解けなければ `sound_file_unresolved` を警告して終わる。イベントは送らず、鳴っているループも止めない。
4. ループなら、同じ名前の、`Waiting` でないループを全部止める。
5. 土台へ頼み、行を先頭に足す。`Closed` なら `on_engine_lost` を済ませ、1 回だけ開き直して頼む。

行を足さずに終わる時（2・3 と、5 で土台を起こせない時）は、`followed` が空でなければ `Change { name, options: followed }` と同じ処理へ渡す。一致する音が無ければ、ふつうの `option` と同じに `sound_not_found` を警告する。

- 名前つきの操作は、行の列で最初に一致した行に効く。`Waiting` の行に `pause` か `resume` が来たら、何もせずに `sound_not_playing` を警告する。`Playing` への `resume` と `Paused` への `pause` は何もしない。
- 省略形の `pause` は `Playing`、`resume` は `Paused` の全部に効く。省略形の `stop` は全部の行を閉じる。1 つも無くても警告しない。
- 単発を `Paused` にするか閉じたら `WaitBook::leave` を呼ぶ。
- `OutNotice::Ended` が、もう無い行に届いたら何もしない。停止は行を先に消すので、停止した音の終わりがイベントになることは無い（12.2）。

**書き込み**（`on_write`）: 名前か番号から要素名を決め、同じ処理へ渡す。

| 書き込み | 処理 |
|---|---|
| `pause` の 1・0 | `Pause`・`Resume` |
| `playing` の 0 | `Stop` |
| `playing` の 1 | 一致する行がループなら `Start(Loop)`、ほかは `Start(Single)`。探す順は `MasterOnly`、置き場はこのゴースト |
| `position` | `Change`（`--seektime` だけ） |

番号の形は、その番号の行の要素名を引き、その名前で最も新しい行に効かせる。番号が外なら、どの葉でも `sound_write_ignored` を警告する。名前の形は、`playing` の 1 だけが一致なしでも鳴らす。使う綴りは `selector_text` で取る書かれたままの名前である。

#### SoundOut と MixerOut

```rust
pub(crate) type Answer = Box<dyn FnMut() -> Option<Result<(), String>> + Send>;
pub(crate) enum OutNotice {
    Ended { key: SoundKey, time: TimePoint, reason: flele::EndReason },
    Looped { key: SoundKey, time: TimePoint },
}
pub(crate) enum PlayFail { Closed, Unavailable(String) }
pub(crate) trait SoundOut {
    /// 土台を開いていなければ開く。
    fn play(&mut self, key: SoundKey, request: flele::PlayRequest) -> Result<(), PlayFail>;
    /// 土台を開き、出力を用意する。
    fn warm(&mut self) -> Result<(), PlayFail>;
    /// 土台と番号の対応を手放す。次の `play` か `warm` が開き直す。
    fn forget(&mut self);
    /// 土台に閉じるよう頼む。返した物を呼ぶと、手放し終わるまで待つ。開いていなければすぐ戻る。
    fn close(&mut self) -> Box<dyn FnOnce() + Send>;
    fn stop(&mut self, key: SoundKey); // pause・resume も同じ形
    fn seek(&mut self, key: SoundKey, to: i64) -> Answer;
    /// `seeks` は見ない。
    fn change(&mut self, key: SoundKey, options: &SoundOptions);
    fn probe(&self, key: SoundKey) -> Probe;
    /// 土台の知らせの番号を引き直す。対応の無い知らせは `None`。
    fn read(&mut self, notice: flele::Notice) -> Option<OutNotice>;
}
```

- `MixerOut` が `Mixer` を持ち、`SoundKey` と `flele::SoundId` の対応を持つ。知らせの番号は、音のスレッドの受け箱で取り出した後に対応を引く。`play` が番号を返す前にエンジンが知らせを出しても、対応は必ず先に入っている（頼みと取り出しが同じスレッドだから）。
- 系統は、ループが `Bus::Bgm`、ほかが `Bus::Effect`。系統とマスターの音量・ミュート・ダッキング・リミッターの命令は 1 つも呼ばない。先読みは `Effect` で開き、ループにするときは開き直すので `Bgm` になる。
- `resume` が上限で断られることは無い。`Effect` の系統にはループが無く、土台はいつも古い単発を止めて場所を空けられる（`engine/limits.rs`）。
- `Mixer::open` に失敗したら `Unavailable`、開いていた土台が `Error::Closed` を返したら `Closed` とする。
- `Unavailable` か、開き直した後も `Closed` なら `sound_engine_unavailable` を警告し、行を作らない。イベントも送らない（11.4「何もせず」）。次のタグで開き直しを試みる。
- `Drop` で `Mixer::close` を頼む。返事は待たない。`Probe` が `Mixer` の写しを持つので、これが無いとエンジンが残りうる。

#### SoundActor

```rust
pub(crate) enum SoundMsg {
    Cue { op: SoundOp, place: Option<Arc<GhostPlace>>, at: TimePoint },
    Warm,
    Write(PropWrite),
    Engine(flele::Notice),
    /// 偽の土台の知らせ。`flele::SoundId` は外から作れないので、テストは引き直した後の形で送る。
    #[cfg(test)]
    Out(OutNotice),
    EngineLost { opened: u32 },
    Bind { kanade: Sender<KanadeMsg>, home: Option<GhostPlace> },
    Close { done: ReplySender<()> },
}
/// 音の部品を 1 組作り、スレッドを起こす。
pub fn start() -> SoundParts;
pub struct SoundParts {
    /// 主の列の末尾へ足す受け口（見張りつき）。
    pub sink: Box<dyn BootCueSink>,
    /// パラレルの列の末尾へ足す受け口。
    pub parallel_sink: Box<dyn BootCueSink>,
    pub port: SoundPort,
}
impl SoundPort {
    /// 実行系の成立後に 1 回だけ呼ぶ。プロパティを登録し、kanade の送り口と置き場を渡す。
    pub fn bind(self, reader: &SylphyaReader, kanade: Sender<KanadeMsg>, home: Option<GhostPlace>);
}
```

- 知らせの関数は `Sender<SoundMsg>` を持つので、受け箱は自分からは切れない。終わりは必ず `Close` で決める。
- `areka-session` は `home` を、トークの付帯情報と同じ決め方（`areka-ghost/src/config.rs` の `resolve_ghost_place`）で求める。今は私有なので、マウントから答える関数として公開する（`config.rs` +3）。

#### SoundProps

- 登録する形: `currentghost.sound.count`、`currentghost.sound(*).葉`、`currentghost.sound.index(0).葉`。葉は 10 個で、`read_tags` が在れば `meta.` の 8 個も足す。書きの受け手は `playing`・`pause`・`position` の 2 つの形だけである。
- 受け手は `SoundMsg::Write` を送って `Ok` を返す。値の検査と記録は音のスレッドが行う。送れなければ `Err("the sound is closed")` を返す。
- 書きは番人のスレッドを通るので、同じ台本の後ろの音のタグより後に着くことがある。正典も「非同期」と書く。

#### TagWorker（曲のタグ）

`flele-music-formats` の設計の「`sound-canon-tags` との約束」に従う。使うのは `flele::read_tags(path) -> Result<Tags, OpenError>` で、`Tags` と `Artwork` の欄を読むだけにする（どれも `#[non_exhaustive]`）。

| 着地の順 | すること |
|---|---|
| 相手が先（相手の設計が勧める順） | この spec が `tags.rs` を作り、`meta.` の 8 葉を登録する |
| この spec が先 | `tags.rs` を作らず、8 葉を登録しない。読むと値の無いプロパティになる（9.8）。相手の「`meta.*` へのつなぎの持ち主を確かめる」タスクが、下の決めのとおりにつなぐ |

| 葉 | `Tags` の欄 |
|---|---|
| `meta.title`・`meta.artist`・`meta.albumartist`・`meta.album`・`meta.genre` | `title`・`artist`・`album_artist`・`album`・`genre` をそのまま（複数の値は相手がつないで返す） |
| `meta.year`・`meta.track` | `year`・`track` を 10 進の文字列にする |
| `meta.artwork` | `Artwork::data` を書いたファイルのパス。拡張子は `media_type` が JPEG・PNG・GIF・BMP・WebP なら `jpg`・`png`・`gif`・`bmp`・`webp`、ほかと `None` は `bin` |

- `None` と `Err` は、どちらも値の無いプロパティにする。`Err` は相手が記録しないので、`sound_tags_unreadable` を `debug!` に 1 行残す（鳴らせないファイルの警告は再生の側が出す）。panic は相手が受け止めて `Err` にする。
- 音を開いた時に、`PlayRequest` と同じ解決後のパスを専用のスレッドへ渡す。`read_tags` は読み終えるまで戻らず、画像も全部メモリーに載せるので、音のスレッドとプロパティの読み手からは呼ばない。結果は `SoundBoard` の隣の表に、パスを鍵にして置く。読み終わるまでは「値なし」である。
- 同じパスは、ゴーストが起きている間に 1 回だけ読む。効果音を何度鳴らしても読み直さない。途中でファイルが変わっても古い値のままになる。
- 画像は `%TEMP%\areka-sound-<プロセス番号>-<通し番号>\` に書き、葉はそのパスを返す。フォルダは最初の画像で作る。書けなければ警告して値なしにする。
- フォルダの持ち主はこのスレッドで、受け箱が切れたら消して終わる。音のスレッドは `Close` の中で送り口を落とし、残りの時間だけ終わりを待つ。プロセスが強制終了されると残る。

## Error Handling

どの失敗も台本を止めず、メッセージボックスを出さない。

| 起きること | 扱い | 記録（`event`） | イベント |
|---|---|---|---|
| 名前が無い | 何もしない | `sound_name_missing` warn | — |
| 解けないパス | 開かない | `sound_file_unresolved`（名前・理由・最後に試した道）warn | — |
| 知らない命令・`cdplay` | 何もしない | `sound_command_unknown` warn | — |
| 一致する音が無い | 何もしない | `sound_not_found` warn | — |
| 無視したオプション・収めた値 | 残りを効かせる | `sound_option_ignored`・`sound_option_clamped` warn | — |
| 移れない位置 | 今の位置か先頭のまま | `flele` の `could not seek` warn | — |
| 開けない・読めない・上限で断られた | 行を閉じる | `flele` の warn、`sound_failed` debug（要素名つき） | `OnSoundError` |
| 上限で古い単発が止まった | 行を閉じ、待ちから外す | `flele` の warn、`sound_dropped` debug | — |
| 土台を起こせない | 行を作らない | `sound_engine_unavailable` warn | — |
| 終了か切替の保留中・起動の途中の音のイベント | 送らない | `raise_event_not_steady` debug | — |
| エンジンの panic（`EngineLost` か `Closed` で気付く） | 全部の行を閉じ、待ちを解く | `flele` の error、`sound_engine_lost` debug | 音ごとに `OnSoundError` |
| 待ちを過ぎた後に着いた切る指示 | 捨てる | `cut_wait_passed` debug | — |
| 終了か切り替えで音の待ちを切った | トークを終える | `sound_wait_cut` info（理由・トークの番号） | — |
| 閉じるのが 500 ミリ秒を超えた | 先へ進む | `sound_close_timeout` warn | — |

**安全**: 絶対パスは要件 2.3 のとおり、外から来た台本でも受ける。`\\サーバー\共有` の形も絶対パスなので、開くとその相手へつなぎに行く。今の `\![open,file,…]` と同じ `talk_path` の扱いで、この spec では狭めない。プロパティの `path` は、このゴーストの SHIORI にだけ見える。

## Testing Strategy

`flele` と `areka-ghost` が Windows に依存するので、`areka-sound` のテストは Windows で動かす。`dola`・`areka-sakura` のテストは Linux でも動く見込みだが、合格は Windows で判定する。

**偽の土台**: `out_test_support.rs` の `FakeOut` は、届いた命令を文字列で控え、`Playhead` と `Answer` をテストが決める。知らせはテストが `on_notice` で渡す。時計もスレッドも使わない（11.9）。スレッドを通すテストでは、`SoundMsg::Out` で受け箱へ送る。

| 受け入れ条件 | テスト | 確かめること |
|---|---|---|
| 6.4〜6.8 | `dola` の `runtime_test_release_barrier_tests.rs` | 番号が前・同じ・次の解き。先に越えた区切りの後に古い番号が届いても、次の区切りも `early_release` も変わらない。先渡しと実際の合図が等しい。選択肢の無い区切りも番号に数える |
| 6.8 | `playback_release_tests.rs` | 流れと主のトークが同じ番号で待っても、名指した方だけが解ける |
| 1.1〜1.3・6.1・7.7 | `areka-parsers`・`compile` のテスト | 3 つのタグの写し先。`\_V` と `\![sound,wait]` の合図の直後に区切りが 1 つ。`\_V` は先頭を終える。`holds_for_release` が真の命令と区切りの数が一致する（後ろを組まずに止める `\![play,next,…]`・`\![embed]` は、在れば除く）。`\_V` の後の中断位置（`break_position_tests.rs`） |
| 2.6・4.7〜4.10・5.3・5.5 | `command_tests.rs`・`options_tests.rs`・`seektime_tests.rs` | 値の表。端、端の外、空の `--eq=`、4 個と 5 個、`1:30.5`・`0:01:30.5`・`90500`・`1.2345`・`@-5000`・`-1` |
| 4.6・1.8 | `plan_tests.rs` | 引き取る例と、`\w1`・`\_V`・選択肢・同じ名前の別の命令を挟んで引き取らない例。大小の違う綴り |
| 4.4〜4.6 | `desk_option_tests.rs` | `load`＋`option 60` の後の `load`＋`option 30` で、同じ先読みの音の音量が 30 になる。パスを解けない `play` の後の `option` が、鳴っている同じ名前の音に効く。効く音が無ければ `sound_not_found` が 1 件 |
| 1.5〜1.7・3.1〜3.8・4.1〜4.5・4.11・5.1〜5.8 | `desk_tests.rs`・`desk_option_tests.rs` | 命令の列と一覧。先読み → `play`・`loop`。同じ刻みの `@` 2 回、答えが届いた後で位置がまだ古い間の `@`、失敗した移動の後の `@`。開いている途中の停止の後に終わりの知らせが届く |
| 6.1〜6.6・7.4・7.5 | `desk_wait_tests.rs` | 相手の決め方、解く時刻、2 つの流れの待ち、一時停止・停止・失敗・出し直しでの外れ方 |
| 6（panic）・11.1・11.4・11.5・12.1〜12.6 | `desk_failure_tests.rs`・`wait_tests.rs` | 札が落ちると発火時刻で 1 回だけ解く（札のテストは `release_guard_tests.rs`）。`on_engine_lost` で全部の待ちが解ける。`Closed` → 開き直し → 古い `EngineLost` の順で、前の待ちが 1 回だけ解け、新しい音は残る。`warm` が `Closed` のときも同じ。イベントの Reference。行が無い終わりでイベントが出ない |
| 1.10・8.1〜8.3 | `sink_tests.rs`・`actor_tests.rs` | 主と流れの識別。複製が落ちても閉じない。元の受け口が落ちると閉じる。音のスレッドが panic しても一覧が空になる。`Bind` の前のイベントが後で送られる |
| 9.8・9.13 | `tags_tests.rs` | 8 葉の写し方、`None` と `Err`、同じパスは 1 回だけ読む、画像の拡張子、受け箱が切れるとフォルダが消える |
| 9.1〜9.13・10.1〜10.7 | `props_tests.rs` | 葉の表、大小の違う名前、数字だけの名前、番号の範囲の外、書きの 3 つ。別のスレッドが鍵の外で止まっていても読める |
| 5.1・5.7・9.6・9.7 | `flele` の `core_seek_tests.rs`・`playhead_tests.rs` | 移動の答えの前の再開で古い位置が鳴らない。移れなければ先頭から始まる。答えを待つ間の装置の喪失・`pause`・2 つの移動。一時停止の後に時刻だけを進めても位置が変わらない。足し算が長さとループの区間に収まる |
| 6.5（表示） | `balloon_visibility_held_tests.rs`・`balloon_visibility_talk_end_tests.rs` | 表示の終わりを過ぎてから起点が後ろへ動くと、効く時刻が表示の終わりになる。40 秒待って終わった台詞が、待ち終えた時刻から 30 秒後に隠れる。同じことを、`\![move,--event=]` と同じ形の知らせの列でも見る |
| 6.7・8.3（打ち切りの判断） | `sound_wait_tests.rs` | 終了が先と待ちが先の両方、切り替えでも同じ、同じトークの 2 つ目の待ちで、指示がそのつど 1 つ。控えが無ければ 0。`\_v[bye.wav]\_V\-` の別れの挨拶（`CloseTalkWait`）と切り替えの挨拶では 0。起動の途中の終了の後の挨拶、控えの間にアンカーから始まったトークでも 0 |
| 6.7・8.3（打ち切りの当て方） | `dispatcher_cut_wait_tests.rs` | 番号が合えば `Interrupted` が 1 回。解きが先に着いていれば何も起きず、後ろの字が最後まで出る。流れの待ちと `\![move,--event=]` の待ちは切れない。閉じた後に着いた解きは捨てられる |
| 12.7 | `steady` のテスト・`raise_event_tests.rs` | 再生中の返事が、待ちの列に入る・捨てられる・パラレルで始まる。保留中に捨てた音のイベントは `debug!` |
| 11.8 | `check_script_judge_tests.rs`・台帳の一致 | 受けるタグで診断が 0 件。`cdplay` で 1 件 |
| 3.8・6・6.7・6.9・8.3（通し） | `areka-sound` の `through_tests.rs` | 偽の土台と、本物の dispatcher・kanade・偽の SHIORI で、台本 → 受け口 → 音のスレッド → 解き → 後ろの字。長い音を待つ間に終了を頼むと `OnClose` が送られ、返事 `\_v[bye.wav]\_V\-` は音の終わりまで待ってから終わる。前の音は、別れの挨拶の間も一覧に残る |
| 1.4・8.3〜8.5・11.1・11.2（通し） | `areka-session` の `runtime_boot_sound_tests.rs` | `flele` の実物で、起動の結線・ゴーストの寿命・読める形式。検体は、中身が無音の短い wav か、`--volume=0` で鳴らす `flele` の検体 |
| 6.4（結線の無い起動） | `unheld_release_sink_tests.rs` と、`areka-session` の `boot_config_unheld_release_tests.rs` | `ghost_boot_options` の受け口をそのまま使い、`\_V` の台本が最後まで進む。流れでも同じになる |
| 11.3 | 実機で確かめる | 出力の装置を無効にし、待ちが鳴る時と同じ長さで解ける。`flele` の公開の口からは無音の出力を選べないので、自動のテストでは確かめない |

**直す前の動きで赤になるテスト**: 検証の重大な 3 件に 1 つずつ置く。1 と 2 は新しいコードなので、名前の後の「直す前の動き」をわざと入れて赤を見てから直す。3 は今のコードのままで赤になる。

| 件 | テスト | 直す前の動き |
|---|---|---|
| 1 | `desk_option_tests.rs` の `followed_option_changes_the_preloaded_sound_on_a_second_load`・`followed_option_reaches_the_playing_sound_when_the_path_is_unresolved` | 行を作らずに終わると `followed` が消える（音量が 60 のまま） |
| 2 | `desk_failure_tests.rs` の `a_wait_on_a_closed_engine_is_released_before_the_engine_reopens` | `Closed` の後にすぐ開き直し、番号の古い `EngineLost` を捨てる（待ちが解けない） |
| 3 | `balloon_visibility_talk_end_tests.rs` の `a_talk_that_waited_past_its_text_times_out_from_the_release` | 今の `OriginMoved` の腕（待ちに入った時刻から 30 秒で消える） |

`flele` の実物を通すテストは `runtime_boot_sound_tests.rs` の 1 組だけで、時刻の値は比べず、順だけを比べる。偽の土台の通しは、`start` の中身を、受け箱の送り口から土台を作る関数を受ける形にして（クレートの中だけの口）使う。音の終わりは、テストが `SoundMsg::Out` で受け箱へ送る。

## 測って決める値

どれも Windows の PC で、実装の最初のタスクで測る（W2〜W6 は、部品ができた後に測る）。**骨組みが変わる値は無い。** 外れても、下の「直す所」の中で済む。

### SSP

| # | 測る点 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| S1 | 待ちの相手（6.1・6.3） | ゴーストの単発の全部。一時停止中は数えない | `SoundDesk` が `WaitBook::begin` へ渡す条件。「この台本の音だけ」なら、行に流れの識別を足す |
| S2 | `\8` の探す順（2.2） | master、最上位の順 | `SoundCommand` の `SearchOrder` |
| S3 | 同じ名前の単発とループ（1.5・1.6） | 重ねる・鳴らし直す | 「始める手順」の 4 |
| S4 | `loop` に付いたオプション（1.8） | 無視 | `SoundCommand` の `loop` の腕 |
| S5 | `@` で先頭より前（5.4） | 先頭へ | `SoundDesk` の行き先の計算 |
| S6 | 先読みの `playing`・`pause`（9.11） | どちらも 0 | 「葉の値」の表 |
| S7 | 対象の無い `playing=1`（10.3） | 鳴らす | 書き込みの表 |
| S8 | 止めた音の `OnSoundStop`（12.2） | 送らない | 行を消す時に理由つきで送る |
| S9 | ファイルが無い時の `OnSoundError`（12.5） | 送らない | 「始める手順」の 3 |
| S10 | 再生ファイル名（12.6） | 書いた綴り | イベントを作る所で `path` を使う |
| S11 | トークの再生中に `OnSoundStop`・`OnSoundLoop` が台本を返した時 | 後で再生・捨てる | `value_replaces_active_talk` と `steady.rs` の腕 |

### Windows

| # | 測る点 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| W1 | `areka.exe` に `flele` を入れた大きさと、`cargo deny`・`cargo about` | 依存は増えず、検査は通る | `about.toml`・`THIRD-PARTY-NOTICES.md` |
| W2 | 最初の音の遅れと、`Warm` の効き目 | 約 0.4〜0.7 秒が、先渡しから鳴らすまでの分だけ縮む | `boot_runtime` の成立の時に開く |
| W3 | 5 秒の静けさの後の再開の遅れ | 気にならない | `Warm` をトークごとに送るのは今の形のまま。`flele` の休みの決まりを開発者に諮る |
| W4 | `position` の誤差 | 50 ミリ秒より小さい | 書き直しの間隔 10 ミリ秒 |
| W5 | 閉じる時間 | 100 ミリ秒より短い | 上限の 500 ミリ秒。この値は、測った後に確定する |
| W6 | 64 個の音を同時に鳴らした時の、再生位置の書き直しの負担 | 気にならない | 書き直しを、読まれたことのある時だけに絞る |

arm64 では動かして確かめられない見込みなので、互換の文書に「未確認」と書く。

## 実装の順とタスクの見積もり

| 順 | まとまり | 数 |
|---|---|---|
| 1 | 着手の時の照合（`main` に在る部品・行数・道）と台帳の登記／SSP の測り | 2 |
| 2 | 区切りの番号と札: dola と `areka-talk`／sakura・dispatcher・`\![move]` と今のテスト | 2 |
| 3 | `flele` の再生位置／移動の答えを待つ再開 | 2 |
| 4 | 3 つのタグと待ちの区切り・パラレルの表／台帳と影響の段の行 | 2 |
| 5 | 出し直しの印（相手が先なら、表の 1 行と確かめだけ）／待ち終えた時刻を表示の終わりにする（2 の後） | 2 |
| 6 | クレートの骨組みと命令の読み／オプションと時刻の読み | 2 |
| 7 | 一覧と始める・止める／先読み・オプション・位置／待ちの帳簿／失敗とイベントの元 | 4 |
| 8 | `flele` のつなぎ／音のスレッドと閉じ方／受け口と先渡し | 3 |
| 9 | プロパティの読み／書き | 2 |
| 10 | kanade のイベントと返事の扱い／打ち切り: `CutWait` の再生の側／打ち切り: kanade の控えと判断 | 3 |
| 11 | `areka-session` のつなぎ／通しのテスト | 2 |
| 12 | 条件つき: 曲のタグ（`read_tags` が在るとき）／飛ばす待ちの見分け（`talk-fast-forward` が先のとき） | 2 |
| 13 | 文書と台帳／実機の確かめと W2〜W6 | 2 |
| 計 | | **30**（条件つきの 2 つを除くと 28） |

この表は、設計の段の見積もりである。タスクの分解は `tasks.md` に在り、1 本ずつの粒度で決めた。

2・3・4・6 は触るクレートが違うので、並べて進められる（4 は 2 の後）。10 の打ち切りは 2 と 7 の後に行う。

`compile.rs`・`decode.rs`・`consumer_ledger.rs`・`runtime.rs`（dola）・`runtime_boot.rs`・`crates/flele` を触る spec（`backlog-canon-store`・`backlog-marks-rollback`・`click-wait-tag`・`sakura-time-directives`・`talk-flow-tags`・`talk-fast-forward`・`anim-script-control`・`sakura-embed-directive`・`flele-music-formats`・`crate-tangle-interface`）とは、同じウェーブで実装しない。

## 決めたこと（2026-12-30）とリスク

設計の討議で、全件が決まった。未解決の問いは無い。

| # | 決めたこと | 当たる所 |
|---|---|---|
| 1 | 終了かゴーストの切り替えが受け付けられたら、その時に再生中の主のトークの音の待ちを切り、トークを終わらせる。別れの挨拶の待ちは切らない | 難所 9 |
| 2 | トークの再生中に届いた返事は、`OnSoundStop`・`OnSoundError` を待ちの列へ入れ、`OnSoundLoop` を捨てる | 難所 7 |
| 3 | `OnSoundError` のコードは areka が 1〜6 を決める | 難所 7 |
| 4 | 土台を起こせない時は `OnSoundError` を送らない。途中で止まった時は、開いていた音ごとに送る | 難所 7 |
| 5 | 先読みの音への `pause`・`resume` は、何もせずに警告する。`\8` は先読みの音を使わない | SoundDesk |
| 6 | `error` の葉には、`--eq` に限らず、無視したどのオプションの文も入れる。持つのは最後の 1 つだけである | SoundOptions |
| 7 | `\_v[ファイル名,--volume=50]` の後ろの引数は、`play` のオプションとして効かせる | TagDecode |
| 8 | 閉じるのを待つ上限は仮に 500 ミリ秒とし、Windows の測り（W5）の後に確定する | 難所 8 |
| 9 | 曲のタグは、同じパスをゴーストが起きている間に 1 回だけ読む | TagWorker |

**リスク**

- `ReleaseLine` の形を変えるので、`click-wait-tag`・`anim-script-control` と触る所が重なる。後に着地する側が 1 引数を足す。型が変わるので、直し忘れはコンパイルが止める。
- エンジンのスレッドが OS の中で止まり続けると、待ちは解けない（難所 2）。終了と切り替えは、難所 9 の打ち切りで進める。
- 完了した `dola-interrupt-ticks` が固定した期待値が 1 つ変わる。起点を動かすほかのテスト（`receivers_follow_tests.rs`）が変わらないことは、Windows で走らせて確かめる。
- 閉じる時機は「dispatcher が元の受け口を持ち続ける」ことに頼る。`actor_tests.rs` と通しのテストで守る。
- `actor.rs`（968 行）・`steady.rs`（954 行）・`compile.rs`（922 行）は 1,000 行に近い。着手の時に数え直す。
