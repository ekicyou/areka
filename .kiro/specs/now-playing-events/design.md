# Design Document: now-playing-events

> 実物は **2026-12-30・本ブランチ**（`abb2240`）で確かめた。コードは定義の名前とファイルで指す。
> この環境は Linux で、Windows・SSP・再生アプリの動きは測っていない。確かめていない事には **未確認** と書き、仮の答えと「外れたら直す所」を「Windows で測ること」に置く。測ることを最初のタスクにする。
> 調べた経過と比べた案は `research.md`（12 章が設計の段の追記）。

## Overview

**Purpose**: Windows が持つ「再生中のメディア」の情報から、`OnMusicPlayEx`・`OnMusicPlay`・`OnVideoPlayEx` を起きているゴースト全部の SHIORI へ送る。

**Users**: 音楽や動画を流しながら使う利用者と、これらのイベントに返事を書くゴーストの作者。

**Impact**: `crates/areka` に `now_playing` を足す。形は着地済みの `os_notification` にならう。`areka-kanade` には、`OnMusicPlayEx` に台本が無いとき `OnMusicPlay` を続ける段を 1 つ足す。設定の窓に「通信とプライバシー」のページを初めて出す。

### Goals

- 曲か動画が替わるたびに 1 回だけ、正典の名前と Reference で送る。
- 項目が「切」の間は、スレッドも OS への問い合わせも持たない。
- 送る・送らないの判断を、偽の口と偽の時刻だけで全部試せる。

### Non-Goals

- 再生の操作・停止の知らせ・`system.*` の値・外から届く同名のイベント。
- 窓の題から曲名を読むなどの代わりの方法。
- 「通知を受け取る」（P31）を設定の窓へ移すこと。
- 起きているゴースト全部へ配る口を新しく作ること。

## Boundary Commitments

### This Spec Owns

- 再生の情報の読み取り・替わったかの判断・曲と動画の見分け・Reference の組み立て（`now_playing/`）。
- ブラウザの識別子の一覧（`now_playing/media.rs` の定数）。
- 一時フォルダ `%TEMP%\areka\now-playing\` と、その中の絵のファイルの寿命。
- kanade の「`OnMusicPlayEx` の次に `OnMusicPlay`」の段（`schedule/music_play.rs`）と、許す名前 3 つ。
- 記憶の鍵 `PersistKey::NowPlaying`、設定の項目、「通信とプライバシー」のページと `network2` の行き先。
- MSIX の能力 `globalMediaControl` と、その検査の期待値・利用者向けの説明。

### Out of Boundary

- 受け手の絞り・送る順（`send_get_to_all`）、kanade の受け付け（`drop_reason`）、返事の再生の決まり。どれも変えない。
- `os_notification` の動き。変えるのは、共有するための公開の範囲と、選択の読み書きの置き場・記録の名前だけ。
- `os-state-events` の `broadcast` を作ること。

### Allowed Dependencies

- `now_playing` → `areka-interface`（終了の知らせ `LayerNotice::ExitStarted`・終了が決まった印 `FirstExit`）・`areka-session`（`send_get_to_all`・`exit_wait`・`default_app_profile_dir`）・`app_switch`（下の表）・`os_notification` の `clean`・`code`・`elements`・`wintf` の `waking_channel`。
- `settings` → `now_playing` の `is_on`・`choose`。逆向きは無い。
- `areka-kanade` は OS もメディアも知らない。Reference を文字列で受け取るだけ。
- `crates/areka` が `windows-reference` 0.101 を直に引く。版は `Cargo.lock` に在る 0.101.0 のまま。ほかの依存は足さない。

### Revalidation Triggers

- `os-state-events` が `broadcast` を着地させる（切り替えは「配りの口の切り替え点」）。
- `send_get_to_all` の受け手の絞り、`KanadeMsg::RaiseEvent` の形が変わる。
- `settings/mod.rs` の系の登録か、席の表の持ち方が変わる。
- 絵のフォルダを、ほかの働きが使い始める（起動のときの掃除で消える）。

## Architecture

### Existing Architecture Analysis

- `os_notification` は、UI スレッドの窓口 `Desk`・裏のスレッドの判断 `Watcher`・OS の口 `Port` に分かれ、届け物を `waking_channel` で渡す。本 spec も同じ 3 つに分ける。
- `os_notification` は「切」でもスレッドを起こして許可を確かめる。本 spec は「切」の間に読まない（5.3）ので、「入」の間だけスレッドを持つ。
- kanade は 1 通の知らせの処理の中で、SHIORI の応答を入れ直して続きの GET を送れる（`mouse_events::on_click_reply` など 3 か所）。往復の間にほかの知らせは入らない。
- 設定の窓の書きの列（`Kvs::put`）は、書けないと areka を終わらせる。`save_scope` は警告で済む。`save_scope` はファイルの錠を取って 1 回のトランザクションで書くので、書きの列と同時でも互いの値を消さない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Settings[settings window] --> Desk[now_playing Desk on UI thread]
    Desk --> Watcher[Watcher on worker thread]
    Watcher --> Port[WindowsPort]
    Port --> OS[Windows media sessions]
    Watcher --> Media[media classify and references]
    Watcher --> Slot[PictureSlot]
    Desk --> Slot
    Watcher --> Desk
    Desk --> Notice[send_get_to_all]
    Notice --> Kanade[kanade per seat]
    Kanade --> MusicPlay[music_play fallback]
    Kanade --> Shiori[SHIORI per seat]
```

**Key Decisions**

| # | 決め | 理由と、採らなかった案 |
|---|---|---|
| 1 | 「入」にするたびに裏のスレッドを起こし、「切」で終わらせる | 「前に知らせた物」を忘れること・「入」の時点の物を送らないこと・読めなかった後の試し直し（7.2）が、作り直すだけで決まる。眠らせておく案は、状態を戻す処理が要る |
| 2 | 送り直しは kanade の段で行う | 返事の有無を UI スレッドへ返さずに済み、2 つの GET の間に何も入らない |
| 3 | 設定は `save_scope` で UI スレッドから書く。窓の書きの列は使わない | 5.5。「通知を受け取る」と同じ道 |
| 4 | WinRT の答えは `join()` で待たず、`when` と `recv_timeout` で 5 秒まで待つ | `windows-future` の `join()` には上限が無い |
| 5 | 絵は 1 枚ごとに新しい名前で書き、在る間はファイルを開いたままにする | パスが別の絵を指すことが無い。ほかの areka の掃除は、開いているファイルを消せない（下の「絵のファイル」） |
| 6 | 今の再生が替わった知らせのときだけ、再生の口を取り直す | 2 つの口が同じ再生かを比べる決まりが文書に無い |
| 7 | 入り切りの読み書きは、`os_notification` の約 45 行を `app_switch.rs` へ移して 2 つで使う | 写すと、書けなかったときの扱いが 2 か所でずれうる |

### 配りの口の切り替え点

送る所は `now_playing/mod.rs` の `handle_deliveries` の中の 1 行だけにする。

- **`os-state-events` が `main` にまだ無いとき**: `send_get_to_all(world, telling.id, &telling.refs)` を呼ぶ。
- **先に着地していたとき**: `areka-session` の `seat_broadcast` モジュール・`SeatEvent`・`broadcast`（設計では `pub(crate)`）を `pub` に広げ、同じ行で `broadcast(world, &[SeatEvent { id, references, method: ShioriMethod::Get }], None)` を呼ぶ。`send_get_to_all` の中身も `broadcast` を呼ぶ形に替え、`os_notification` の呼び手は変えない。
- **本 spec が先に着地したとき**: 後から着地する `os-state-events` が、`send_get_to_all` の中身を `broadcast` に寄せる。本 spec のコードは変わらない。

送る相手はどちらでも同じになる。起動の途中のゴーストは、`broadcast` では送る側が、`send_get_to_all` では kanade の `drop_reason` が除く。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 実行系 | Rust 2024・`std::sync::mpsc`・`std::thread`・`wintf` の `waking_channel` | 裏のスレッドと届け物 | 新しい同期の部品は作らない |
| Windows の束縛 | `windows-bindgen` 0.103.1・`crates/tool-bindings/src/areka.txt` | `Windows.Media.Control` と `Windows.Storage.Streams` の一部 | 要る名前の全部で束縛を作り、x86_64-pc-windows-msvc 向けの `cargo check` が通った（リポジトリの外・動きは未確認） |
| 依存 | `windows-reference` 0.101 | 種類の値（`IReference`）の束縛が使う | `Cargo.lock` に在る版。`THIRD-PARTY-NOTICES.md` にも載っている |

## File Structure Plan

### Directory Structure

```
crates/areka/src/
├── app_switch.rs                  # areka 全体の入り切り 1 つの読み書き（os_notification から移す）
├── app_switch_tests.rs
└── now_playing/
    ├── mod.rs                     # 窓口 Desk・入り切り・届け物の配り・終了の片付け
    ├── mod_tests.rs
    ├── media.rs                   # Media・曲と動画の見分け・ブラウザの一覧・Reference
    ├── media_tests.rs
    ├── watcher.rs                 # Port の口と Watcher（前に知らせた物・1 秒の待ち）
    ├── watcher_tests.rs
    ├── picture.rs                 # PictureSlot（書く・消す・掃除・種類の見分け）
    ├── picture_tests.rs
    ├── windows_port.rs            # Port の本物
    └── windows_port_tests.rs
crates/areka-kanade/src/schedule/
├── music_play.rs                  # OnMusicPlayEx の次の段
└── music_play_tests.rs
crates/areka-kanade/tests/kanade/music_play_test.rs      # 2 体のゴーストの通し
crates/areka/src/settings/now_playing_tests.rs           # 窓から変える道
crates/pilot/examples/pilot-now-playing-probe/main.rs    # M1〜M3・M8 の測りの先進坑
.kiro/specs/now-playing-events/measure.md                # 測りの結果
```

どのファイルも 500 行より短い見込み。

### Modified Files

| ファイル（今の行数） | 変えること |
|---|---|
| `crates/areka/src/main.rs`（670） | モジュールの宣言 2 つ、`os_notification::install` の次で `now_playing::install` |
| `crates/areka/src/main_package_order_tests.rs` | `now_playing::install(` も 1 回だけで、ゴーストを出さない起動の後に在ること |
| `crates/areka/src/tick_gate_config_producers_tests.rs`（514） | 一覧に `areka/now_playing/mod.rs`（`waking_channel()`） |
| `crates/areka/src/os_notification/mod.rs`・`event.rs`・`windows_port.rs`・`mod_tests.rs` | `clean`・`code`・`elements` を `pub(crate)` で出す。選択の読み書きを `app_switch` に替える。記録の名前を見る 5 か所のテストを直す |
| `crates/areka/src/settings/model.rs`（277）・`apply.rs`（378）・`mod.rs`（562） | 項目・ページ・`network2`・`Write::NowPlaying` |
| `crates/areka/src/settings/model_tests.rs`（407）と、`SettingsView` を組む所・`pages` の位置を数字で引く所 | ページが 3 つになった期待値 |
| `crates/areka/Cargo.toml`・`Cargo.toml` | `windows-reference` の行（使い所の注記つき） |
| `crates/tool-bindings/src/areka.txt`・`crates/areka/src/bindings.rs` | 下の「Windows の口」の名前を足して作り直す |
| `crates/pilot/Cargo.toml`・`crates/tool-bindings/src/pilot.dev.txt` と生成物 | 先進坑の宣言と名前 |
| `crates/areka-kanade/src/private_event.rs`・`private_event_tests.rs` | 名前 3 つ |
| `crates/areka-kanade/src/schedule/script_log.rs`・`script_log_tests.rs` | 省略の文 |
| `crates/areka-kanade/src/schedule/events_allowed.rs`（200）・`events_tests.rs`（764） | 末尾に 3 行と、写しに 3 語 |
| `crates/areka-kanade/src/schedule/types.rs`（486）・`mod.rs`（831） | `State::music_play` と `route` の腕 2 つ（送り直し・空の台本） |
| `crates/areka-kanade/src/schedule/change.rs`（470） | `on_raise_event` が、`events::raise` の前に `music_play::on_raised` を呼ぶ |
| `crates/areka-kanade/tests/kanade.rs` | `music_play_test` の登録 |
| `crates/areka-sylphya/src/persist/mod.rs`・`persist_tests.rs`・`keytable.rs`・`keytable_tests.rs` | `PersistKey::NowPlaying`（`areka.nowplaying.tell`・既定 `false`） |
| `crates/areka-session/src/alert.rs`・`alert_memory_write_tests.rs` | 鍵の呼び名「再生中の曲と動画を知らせるか」 |
| `crates/log-capture-kit/tests/temp_path_guard_test.rs` | 一時フォルダを使ってよいファイルの表に `now_playing/picture.rs`（`ProcessUnique`。置き場を決める所と、プロセスの番号で名前を作る所を同じファイルに置く）と、件数 2 つを 4 から 5 へ |
| `dist/msix/AppxManifest.template.xml`・`tools/msix-common.ps1`・`tools/msix.selftest.ps1` | 能力（「マニフェスト」の節） |
| `.kiro/steering/tech.md` | `windows-core` の行の `windows-future`・`windows-time` の説明に、使い所と `windows-reference` を足す |
| `book/`・`doc/` | 「文書」の節 |

`steady.rs`・`actor.rs`・`other_ghost_notice.rs`・`msg.rs` は変えない。

## System Flows

### 1 曲が届くまで

```mermaid
sequenceDiagram
    participant OS as Windows
    participant W as worker thread
    participant U as UI thread
    participant K as kanade of each seat
    participant S as SHIORI
    OS->>W: media changed
    W->>OS: read media
    W->>W: new item then wait 1 second
    W->>OS: read media again and picture
    W->>W: write picture then forget old one
    W->>U: telling with id and references
    U->>K: RaiseEvent GET per seat
    K->>S: OnMusicPlayEx
    alt no script
        K->>S: OnMusicPlay
    end
```

- 知らせの受け口は `Command` を送るだけで、値は裏のスレッドで読む。溜まった知らせは 1 回の読みにまとめる。
- UI スレッドは返事を待たない。項目が「切」か、終了が決まった後（`FirstExit`）なら、届いた物を捨てる。

### 判断（`Watcher`）

覚える物は 3 つだけにする。`told`（アプリ → 題と歌手）・`pending`（アプリ・題・歌手・期限）・`at_start`（始めた時点で再生していたアプリ）。

`turn(now, session_changed)` は、口を 1 回読み（`session_changed` なら先に `attach` で取り直す）、上から順に当てはまる行を 1 つ行う。

| 読んだ物 | すること |
|---|---|
| 題か歌手を読めない・口を取れない | `pending` を消す。`told` は変えない。次の OS の知らせで読み直す |
| 再生中でない | `pending` を消す |
| 題が空か空白だけ・種類が画像（ブラウザを除く） | `pending` を消す。`told` は変えない |
| 題と歌手が、そのアプリの `told` と同じ | `pending` を消す |
| アプリ・題・歌手が `pending` と違うか、`pending` が無い | `pending` を置き直す（期限は今から 1 秒） |
| `pending` と同じで、期限の前 | 待つ |
| `pending` と同じで、期限を過ぎた | `told` に入れる。アプリが `at_start` なら送らずに `at_start` を消す。違えば送る |

- **始めた時点の物**（1.9）: 初めて読めた回に再生中の曲か動画が在れば、そのアプリを `at_start` に入れる。題がまだ空でも入れる。そのアプリで最初に 1 秒そろった物は、知らせずに `told` へ入れる。始めた時点で一時停止中だった物は入れないので、再開すると送る。
- **値がそろっているか**は、始めた時点でも 1 秒変わらないことで見る。だから、始めてから 1 秒の内に曲が替わると、替わった先が「始めた時点の物」になり、送られない。これは許す。
- **読み直し**（1.6）: 期限が来た回も `turn` の初めに口を読むので、送る値は待ちの後の値である。長さと種類もこの回の値を使う。長さだけが前の曲のまま残る場合は見分けられない（M3 で測る）。
- **アプリの行き来**（1.8）: `told` がアプリごとなので、戻っても送り直さない。
- `told` は 32 アプリまでとし、越えたら古い順に捨てる。捨てたアプリへ戻ると、同じ曲をもう 1 度送る。
- 待ちの時計は `Instant`。`turn` は次の期限を返し、`run` が `recv_timeout` で待つ。`pending` が無ければ期限なしで眠るので、決まった間隔では起きない（7.4）。

### 入り切りと終了

| 場面 | すること |
|---|---|
| 起動 | 残っていた絵を掃除し、覚えた値が「入」ならスレッドを起こす |
| 「切」→「入」 | スレッドを新しく起こす |
| 「入」→「切」 | `Quit` を送り、受け取り口を落とし、絵を消す。待たない |
| 終了（知らせ `ExitStarted`） | 「切」と同じ。値は書かない |
| スレッドを起こせない・口を用意できない | 警告を 1 回残し、スレッドは終わる。値は「入」のまま。入れ直すか次の起動まで試さない |

- 「切」の直後は、前のスレッドが OS の答えを待っていることがある（1 つの答えにつき 5 秒まで）。その間に届いた物は受け取り口が無いので送られず、絵の置き場も閉じているので書かれない。答えの後に OS の知らせを取り消して終わる。
- OS への答えを待たない呼び出し（`GetPlaybackInfo` など）が戻らないときは、上限を付けられない。止まるのは裏のスレッドだけで、窓と終了は止まらない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | 替わったら 1 回送る | Watcher・media | `turn`・`event_of` | 判断 |
| 1.3, 1.4, 1.5, 1.8 | 同じ物を送り直さない・アプリごとに覚える | Watcher | `told` | 判断 |
| 1.6, 1.7 | 1 秒待って読み直す・空の題 | Watcher | `pending`・`SETTLE` | 判断 |
| 1.9 | 始めた時点の物は送らない | Watcher | `at_start` | 判断 |
| 1.10 | areka の音 | — | `crates/` に OS の再生の一覧へ出す物が無い。コードは足さず、実機で確かめる | — |
| 2.1, 2.2, 2.3, 2.4 | 曲と動画の見分け | media | `event_of`・`BROWSERS` | — |
| 3.1, 3.2, 3.3, 3.4, 3.5 | Reference の並びと置き換え | media | `references`・`clean` | — |
| 3.6, 3.7 | 絵のパス | PictureSlot・WindowsPort | `replace`・`Port::picture` | 1 曲が届くまで |
| 3.8, 4.2, 4.3, 4.4 | `OnMusicPlay` への送り直し | music_play | `on_raised`・`on_reply` | 1 曲が届くまで |
| 4.1, 4.6, 4.8 | 起きているゴースト全部へ | Desk | `send_get_to_all` | 1 曲が届くまで |
| 4.5 | 返事の再生 | kanade（変えない） | `value_replaces_active_talk` | — |
| 4.7 | 起動・終了・切り替えの途中 | kanade（変えない）・music_play | `drop_reason`。2 つの GET は 1 通の処理の中で続く | — |
| 4.9 | 送信の失敗 | music_play | `Failed` を `on_shiori_reply` へ渡す | — |
| 5.1, 5.2 | 項目とページ・既定は「切」 | settings・app_switch | `PageKind::Communication`・`read` | — |
| 5.3 | 「切」の間は読まない | Desk | スレッドを持たない | 入り切りと終了 |
| 5.4, 5.5 | すぐ従う・覚える・書けなくても続ける | Desk・app_switch | `choose`・`save` | 入り切りと終了 |
| 5.6 | 台本と MCP から変えられない | PersistKey | `keytable.rs` の名前での書きを断る行。MCP に口を作らない | — |
| 5.7 | 読み取り専用の起動 | settings | `enabled` | — |
| 6.1 | 残さない・送信しない | PictureSlot | 書くのは絵だけ | — |
| 6.2 | 今の 1 枚だけ | PictureSlot | `replace`・`close`・`sweep` | 入り切りと終了 |
| 6.3, 6.4 | 記録の伏せ | private_event・script_log・music_play・Desk | `is_private`・`OMITTED_SCRIPT` | — |
| 6.5, 8.3, 8.4, 8.5 | 利用者向けの説明 | 文書 | 「文書」 | — |
| 7.1, 7.2 | 受けられないとき | Desk・WindowsPort | `now_playing_start_failed` | 入り切りと終了 |
| 7.3 | 1 つの物を読めないとき | Watcher・WindowsPort | `look` の `Err` | 判断 |
| 7.4, 7.6 | 間隔で調べない・負担 | Watcher | `turn` が返す期限 | 判断 |
| 7.5 | 窓を止めない | Desk | UI スレッドは待たない | 1 曲が届くまで |
| 7.7, 7.8 | 終了 | Desk | `close`・`FirstExit` | 入り切りと終了 |
| 8.1, 8.2 | MSIX の能力・版で差を作らない | マニフェスト | `globalMediaControl`。コードは入れ方を見ない | — |
| 9.1, 9.2, 9.3 | 測りと直し | pilot-now-playing-probe・`measure.md` | 「Windows で測ること」 | — |
| 9.4, 9.5, 9.6 | 決定論のテスト | 全部の `_tests.rs`・`music_play_test.rs` | 「Testing Strategy」 | — |
| 9.7 | 実機 | — | 「実機」 | — |
| 9.8, 9.9 | 台帳と文書 | 文書 | 「文書」 | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| Desk（`now_playing/mod.rs`） | UI スレッド | 入り切りと配り | 4.1, 5.3〜5.5, 7.1, 7.7, 7.8 | `send_get_to_all` P0・app_switch P0 | State |
| media | 純粋 | 見分けと Reference | 2, 3.1〜3.5 | `clean` P0 | Service |
| Watcher | 裏のスレッド | 送る・送らないの判断 | 1, 7.3, 7.4 | Port P0 | State |
| WindowsPort | OS の口 | 読み取りと知らせ | 3.6, 7.1, 7.3 | 束縛 P0 | Service |
| PictureSlot | ファイル | 絵の 1 枚の寿命 | 3.6, 3.7, 6.1, 6.2 | 一時フォルダ P0 | State |
| app_switch | 記憶 | 入り切りの読み書き | 5.2, 5.4, 5.5 | `save_scope` P0 | Service |
| music_play | kanade | 送り直し | 3.8, 4.2〜4.4, 4.9 | `events::raise` P0 | State |
| settings の項目 | 設定の窓 | ページと項目 | 5.1, 5.7 | Desk P0 | State |

### 窓口（`now_playing/mod.rs`）

```rust
struct Desk {
    on: bool,
    app_dir: PathBuf,
    picture_dir: PathBuf,
    /// 「入」の間だけ `Some`。
    running: Option<Running>,
    start: StartWorker,
}
struct Running {
    commands: Sender<Command>,
    tellings: Receiver<Telling>,
    picture: Arc<PictureSlot>,
}
/// 裏のスレッドを起こす口（テストは偽の Port を入れる）。
type StartWorker = Box<dyn Fn(&Path) -> Option<Running>>;

/// 窓口を据え、残っていた絵を掃除し、「入」なら裏のスレッドを起こす（起動のときに 1 回）。
pub(crate) fn install(world: &mut World);
/// 項目が「入」か。
pub(crate) fn is_on(world: &World) -> bool;
/// 入り切りを変えて保存する。書けなくても、この起動の間は選んだとおりに動く。
pub(crate) fn choose(world: &mut World, on: bool);
```

- `choose` は、今と同じ値なら何もしない。`send_get_to_all` を呼ぶ系は `os_notification` と同じ `Input` 段の `dispatch_pointer_events` の後に置く。
- 終了の片付けは、`os_notification/mod.rs` の `take_exit_notice` と同じ形で、知らせ `LayerNotice::ExitStarted` を受けて行う（`subscribe` し、`LayerNoticeDrain` の `LayerNoticeOrder::Body` に受け手の系を置く）。門は `exit_wait::register_gate` に登記し、「書いている最中」にしない。
- 記録に書くのは、始まり・終わり・失敗の番号だけ。題も、アプリの識別子も書かない。送った記録は `send_get` の `debug!`（イベントの名前・席・ゴースト）を使う。

### 見分けと Reference（`now_playing/media.rs`）

```rust
/// 読んだ 1 つの物。中身を持つので Debug を付けない。
pub(super) struct Media {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub kind: Kind,
    pub album: String,
    pub album_artist: String,
    pub subtitle: String,
    pub genres: Vec<String>,
    /// 秒。取れないか 0 以下なら `None`。
    pub duration: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind { Unknown, Music, Video, Image }

/// UI スレッドへの届け物。中身を持つので Debug を付けない。
pub(super) struct Telling { pub id: &'static str, pub refs: Vec<String> }

/// 送るイベントの名前。画像なら `None`。
pub(super) fn event_of(app: &str, kind: Kind) -> Option<&'static str>;
pub(super) fn references(media: &Media, picture: Option<&str>) -> Vec<String>;
```

- `event_of`: ブラウザ → `OnVideoPlayEx`。`Video` → `OnVideoPlayEx`。`Music`・`Unknown` → `OnMusicPlayEx`。種類の値が無いときと知らない番号は `Unknown` にする。
- `references`: Reference0・1 は `clean` を通した題と歌手。2 以降は `album`・`albumartist`・`subtitle`・`source`・`duration`・`genre`・`artwork` の順に、空でない物だけを `名前\u{1}内容` にする。`artwork` のパスだけは `clean` を通さない。
- 「同じ物」を比べるときは、`clean` を通す前の値を使う。

**ブラウザの一覧**

| 決め | 中身 |
|---|---|
| 持ち主と置き場 | 本 spec。`media.rs` の `const BROWSERS: &[&str]`。設定にも記憶にも出さない |
| 合わせ方 | 大文字と小文字を区別せず、識別子が一覧の値と等しいか、「一覧の値 + `.`」で始まる。前方だけの一致にすると、`Chrome` で始まる別のアプリも当たる |
| 仮の中身【M2・未確認】 | `MSEdge`・`Chrome`・`Chromium`・`Firefox`・`Brave`・`OperaStable`・`Vivaldi` と、それぞれの実行ファイルの名前（`msedge.exe` など）。どれも記憶と第三者の記述によるので、測った値に置き換える。Firefox は入れ先ごとに作られる番号を名乗る可能性がある |
| ブラウザから入れたウェブアプリ | 識別子が「ブラウザの名前 + `.`」で始まれば、ブラウザと同じ扱いになる。別の識別子なら、OS の種類に従う。測って決める |
| 足し方 | 新しいブラウザは、識別子を測って一覧に 1 行足す。§8 の表に、測った版と日を書く |

一覧に無いブラウザは OS の種類に従う。音楽と申告すれば `OnMusicPlayEx` になる。

### 判断（`now_playing/watcher.rs`）

```rust
pub(super) enum Command { SessionChanged, Changed, Quit }

/// 再生の情報の口。エラーは HRESULT の数だけを返す。
pub(super) trait Port {
    /// 今の再生の口を取り直し、知らせを受け始めてから戻る。
    fn attach(&mut self) -> Result<(), i32>;
    /// 今の再生中の物。再生中でなければ `None`。
    fn look(&mut self) -> Result<Option<Media>, i32>;
    /// 最後に `look` で読んだ物の絵。無ければ `None`。
    fn picture(&self) -> Result<Option<Vec<u8>>, i32>;
}

/// 題と歌手が変わらないのを待つ時間。
pub(super) const SETTLE: Duration = Duration::from_secs(1);

impl<P: Port> Watcher<P> {
    pub(super) fn new(port: P, picture: Arc<PictureSlot>, out: Box<dyn FnMut(Telling)>) -> Self;
    /// `Quit` が来るか送り手が居なくなるまで動く。
    pub(super) fn run(&mut self, commands: &Receiver<Command>);
    /// 今の物を 1 回見て、次に見直す時刻を返す。
    fn turn(&mut self, now: Instant, session_changed: bool) -> Option<Instant>;
}
```

- `run` は初めに `turn(now, true)` を 1 回行う。`attach` が失敗したら、成功するまで次の知らせのたびに取り直す。
- 読めなかったときの `warn!(now_playing_read_failed, code)` は、続けて同じ番号なら繰り返さない。1 度読めたら忘れる。
- 送るときの順: `picture` で絵を読む → `PictureSlot::replace` で書き、前の絵を消す → `Telling` を送る。絵を読めないか書けないときは `artwork` を省く。前の絵はそのときも消す。

### Windows の口（`now_playing/windows_port.rs`）

**足す束縛**

- `Windows.Media.Control` の Manager の `RequestAsync`・`GetCurrentSession`・`CurrentSessionChanged`。
- Session の `SourceAppUserModelId`・`TryGetMediaPropertiesAsync`・`GetTimelineProperties`・`GetPlaybackInfo`・`MediaPropertiesChanged`・`PlaybackInfoChanged`。
- MediaProperties の `Title`・`Artist`・`AlbumTitle`・`AlbumArtist`・`Subtitle`・`Genres`・`Thumbnail`・`PlaybackType`、TimelineProperties の `StartTime`・`EndTime`、PlaybackInfo の `PlaybackStatus`、状態の `Playing`、`MediaPlaybackType` の 4 つ、知らせの引数 3 つ。
- `Windows.Storage.Streams` の `IRandomAccessStreamReference::OpenReadAsync`・`IRandomAccessStreamWithContentType`・`IRandomAccessStream::Size`・`DataReader` の `CreateDataReader`・`LoadAsync`・`ReadBytes`。

**用意**: `os_notification` と同じく、専用のスレッドを MTA で初期化し、`CoUninitialize` は呼ばない。入れ直すたびに、終わったスレッドの初期化の数が 1 つ残るだけである。`RequestAsync` → `CurrentSessionChanged` の登録の順に行い、どちらかが失敗したら起こさない（7.1）。

**受け始めてから読む**: `attach` は、前の再生の登録を落とす → `GetCurrentSession` → `MediaPropertiesChanged` と `PlaybackInfoChanged` の登録、の順に行う。値はその後の `look` で読む。逆にすると、間の変化を失う。片方でも登録できなければ、その再生を持たずに `Err` を返す。`TimelinePropertiesChanged` は受けない。

**答えの待ち**:

```rust
/// WinRT の答えを `ANSWER_LIMIT`（5 秒）まで待つ。過ぎたら取り消しを頼み、失敗として返す。
fn answer<T: RuntimeType + 'static>(operation: &IAsyncOperation<T>) -> windows_core::Result<T>;
```

`when` で「済んだ」だけを列へ送り、`recv_timeout` の後に `GetResults` で値を取る。遅れて届いた答えは、受け手の無い列へ送られて捨てられる。

**読み方**

- 再生が無いときと、種類・絵の値が無いときは、成功の番号の `Err` になる（`os_notification/windows_port.rs` の `texts` と同じ）。失敗と分けて扱う。
- 題と歌手の失敗は `look` の `Err`。ほかの値の失敗は、その値を空にする。
- 長さは `EndTime − StartTime` を秒に切り捨てる。0 以下は `None`。
- 絵は `OpenReadAsync` → `Size` → `DataReader` の `LoadAsync` → `ReadBytes`。`Size` が 0 か 8 MiB を越えるときは読まない。読めた長さが `Size` と違うときも使わない。
- 絵が題より遅れて届き、送る時点で無ければ `artwork` を省く。後から届いても送り直さない（1.5）。前の曲の絵が残っているかは見分けられない（M3 で測る）。

### 絵のファイル（`now_playing/picture.rs`）

```rust
/// 今の絵の置き場。閉じた後は何も書かない。
pub(super) struct PictureSlot { /* dir と Mutex */ }
impl PictureSlot {
    pub(super) fn new(dir: PathBuf) -> Self;
    /// 前の絵を消し、`bytes` を新しい名前のファイルに書いてフルパスを返す。
    pub(super) fn replace(&self, bytes: Option<&[u8]>) -> Option<PathBuf>;
    /// 今の絵を消し、以後の `replace` を無効にする。
    pub(super) fn close(&self);
}
/// 本番の置き場 `%TEMP%\areka\now-playing\`。
pub(super) fn default_dir() -> PathBuf;
/// 使われていない絵を全部消す（起動のとき）。
pub(super) fn sweep(dir: &Path);
```

| 決め | 中身と理由 |
|---|---|
| 置き場 | `std::env::temp_dir()` の下の `areka\now-playing\`。同じ形の先例は `areka\download\`（`install/fetch_url.rs`）と通知領域のアイコン（`reactor/desk.rs`） |
| 名前 | `<プロセスの番号>-<連番>.<拡張子>`。連番はプロセスの中で戻さない。題も歌手も入れない |
| 拡張子 | 初めのバイトで決める。PNG → `png`、JPEG → `jpg`、GIF → `gif`、BMP → `bmp`、WebP → `webp`。どれでもなければ書かずに `artwork` を省く。アプリの申告（`ContentType`）は使わない |
| 大きさ | 8 MiB まで |
| 書き方 | `create_new` で書いて閉じ、読み取り用に開き直して持つ。共有は読み取りだけを許す。読み取りを共有して開くゴーストは読めるが、排他で開くゴーストは開けない。書き換えとほかのプロセスからの削除もできない。書き込みが途中で失敗したときと、開き直せないときは、そのファイルを消して `artwork` を省く |
| 消し方 | 持っている口を閉じてから消す。ゴーストが開いていて消せなければ残し、次の起動の掃除に任せる |
| 掃除 | `install` が、項目が「切」でも行う。フォルダの中のファイルを全部消してみる。動いているほかの areka の絵は、相手が開いているので消えない。落ちた areka の絵は、口が閉じているので消える |
| 錠 | 持ったまま落ちた錠は中身を取り出して使い、`close` は必ず絵を消す（`exit_wait.rs` の `WorkGate` と同じ）。`replace` は、書く間も錠を持つ。`close` の後に絵が書かれることは無い。UI スレッドが待つのは、長くても 1 枚の書き込みの間である |

- **パスが別の絵を指さない**: 名前を使い回さない。遅れて読んだゴーストに起きるのは「ファイルが無い」だけである。
- **MSIX 版でも読める**: 文書は「`AppData` に新しく作るファイルは、パッケージ専用の場所へ回され、そのアプリにだけ見える」と書く。`%TEMP%` は `AppData\Local\Temp` なので当たりうる。しかし、MSIX 版が `%TEMP%` に書いたファイルを、パッケージの外から同じパスで読めることが実機で測ってある（`.kiro/specs/completed/msix-app-identity/verification/measure.md` の M15）。SHIORI を読み込む補助プロセスは areka が起こす。補助プロセスからと、その外からの両方を M8 と一緒に確かめる。
- **パスの文字**: 利用者の名前に、ゴーストの文字コードで表せない文字が在ると、そのゴーストはファイルを開けない。パスを文字列に直せないときは `artwork` を省く。

### 入り切りの読み書き（`app_switch.rs`）

```rust
/// 覚えた入り切りを読む。無いときと、`true` でも `false` でもない値は「切」。
pub(crate) fn read(app_dir: &Path, key: PersistKey) -> bool;
/// 入り切りを書く。書けなければ警告を残して戻る（areka は終わらない）。
pub(crate) fn save(app_dir: &Path, key: PersistKey, on: bool);
```

古い記録の名前 `os_notification_choice_unreadable`・`_saved`・`_withheld`・`_unsaved` を引くのは、リポジトリの中では `os_notification/mod.rs`（4 か所）と `mod_tests.rs`（5 か所）だけである（2026-12-30 に全ファイルを検索）。`read_choice` を直に呼ぶ `mod_tests.rs` の所も `app_switch::read` に替える。`completed/msix-notification-listener/design.md` は当時の記録なので直さない。「通知を受け取る」の値・既定・失敗したときの動きは変えない。

中身は `os_notification` の `read_choice`・`save_choice` を移した物で、`app_switch_unreadable`・`_saved`・`_withheld`・`_unsaved` に鍵の名前を添えて記録する。

### 設定の窓（`settings/`）

- `PageKind::Communication`（鍵は `SettingsPageId(3)`・名前は「通信とプライバシー」）を、「このゴースト」と「詳しい設定」の間に出す。今の 2 つの鍵の番号は変えない。
- 見出し「ほかのアプリとのやりとり」に、項目 `NOW_PLAYING`（`SettingId(8)`）を 1 つ置く。名前は「再生中の曲と動画をゴーストに知らせる」、注記は「題・歌手・絵などが、動いているゴースト全員に渡ります。」。「通知を受け取る」は置かない。
- `page_for_dialog_id` の `"network2"` は `PageKind::Communication` を返す。
- `Write::NowPlaying(bool)` は書きの列に積まない。`on_changed` が `now_playing::choose` を呼び、続けて `acknowledge` で番号を受けて窓を今の値で描き直す。書けなかったときも窓は選んだ値を出す（5.5）。`SettingsWritten` は変えない。
- 読み取り専用の起動では、ほかの項目と同じ `enabled` で変えられない。
- Windows App Runtime が無い PC では設定の窓が開かないので、この項目を入れる手段も無い。設定の窓だけに置く決めの結果で、マニュアルに書く。

### 送り直し（`areka-kanade` の `schedule/music_play.rs`）

```rust
/// `OnMusicPlayEx` を送ったとき、続きに使う Reference0・1 を控える。ほかのイベントでは何もしない。
pub(super) fn on_raised(state: &mut State, id: &str, references: &[String], method: ShioriMethod);
/// 控えが在るときの応答。`references` は呼び手が `State::music_play` から取り出した控え。
pub(super) fn on_reply(
    state: State, references: Vec<String>, outcome: ShioriOutcome,
    origin: &'static str, config: &KanadeConfig,
) -> (State, Vec<Action>);
/// `OnMusicPlay`・`OnVideoPlayEx` に空の台本が返った。状態を変えない。
pub(super) fn on_empty_reply(state: State) -> (State, Vec<Action>);
```

- `on_raised` は `change::on_raise_event` が、受け付けて送るときにだけ呼ぶ。`route` は `state.sstp_notify` の腕の次に、`state.music_play` が在るときの腕を 1 つ足す。

| 応答 | すること |
|---|---|
| `NoContent`（204 と、エラー応答を殻が直した物） | `OnMusicPlay` の GET を積む |
| `Value` で `has_script` が偽（空文字） | 同じ |
| `Value` で台本あり（空白だけも含む） | `on_shiori_reply` へ渡す。`OnMusicPlay` は送らない |
| `Failed` | `on_shiori_reply` へ渡す。`OnOSNotification` の失敗と同じくゴーストを終える |
| `Notified`・`Unloaded` | `on_shiori_reply` へ渡す |

- `OnMusicPlay` を送ったら `debug!(music_play_fallback_sent, ghost)` を残す。
- `OnMusicPlay` と `OnVideoPlayEx` に空の台本が返ったら、何もしない（話している台詞を途切れさせない）。`route` に、`origin` がこの 2 つで `has_script` が偽の `Value` を受ける腕を 1 つ足し、`music_play::on_empty_reply` を呼ぶ。形は `script_raise::on_empty_reply`・`other_ghost::on_empty_reply` と同じ。ほかの応答は、今の定常の決まりのまま扱う。
- `OnOSNotification` の空の台本の扱い（今の台詞を置き換える）は変えない。
- 送り直しは、`KanadeMsg::RaiseEvent` で届いた `OnMusicPlayEx` の全部に効く。選択肢の ID に書いた同名のイベントには効かない。

### 記録の伏せ

- `private_event::is_private` に 3 つの名前を足す。`shiori_request`・`OnTranslate`・返事の台本が、今の仕組みで伏せられる。
- `OMITTED_SCRIPT` は、4 つのイベントに合う 1 文「（中身を記録しないイベントへの返事のため、台詞を省きました）」に替える。イベントの名前は、同じ行の表示の語（`Ghost:<名前>`）が持つ。`book/src/trouble.md` の引用も直す。

### マニフェスト

- `xmlns:uap7="http://schemas.microsoft.com/appx/manifest/uap/windows10/7"` を足し、`IgnorableNamespaces` に `uap7` を加える。`uap3` の能力の次に `<uap7:Capability Name="globalMediaControl"/>` を置く。
- 包みの検査が能力の一覧を固定しているので、一緒に直す。`tools/msix-common.ps1` の F4 に `"$uap/7 Capability globalMediaControl"`、`tools/msix.selftest.ps1` の `Capabilities` の期待値に `globalMediaControl`。壊した例の一覧に、`globalMediaControl` を抜いた物を 1 行足す。

## Error Handling

| 失敗 | 扱い |
|---|---|
| スレッド・`RequestAsync`・`CurrentSessionChanged` の失敗 | `warn!(now_playing_start_failed)` を 1 回。メッセージボックスは出さない |
| 題・歌手・再生の口を読めない | その物を飛ばし、次の知らせで読み直す |
| 拡張情報・絵を読めない | その項目を省く。`debug!` に値の種類と番号だけを残す |
| 絵を書けない・消せない | `artwork` を省く・次の起動に任せる。`debug!` に残す |
| 記憶に書けない | `warn!`。その起動の間は選んだとおり |
| 1 体のゴーストに送れない | `send_get_to_all` が次へ進む |

## Testing Strategy

### Unit Tests

- `watcher_tests.rs`: 偽の `Port` と、足し算で作った `Instant` を使う。
  - 替わる・同じ物の再開・別の物から戻る・拡張情報だけの変化（1.1〜1.5）。
  - 1 秒の内の 2 回の変化・待つ間の一時停止と再開・読み直した長さと種類（1.6）。
  - 空の題・画像（1.7・2.4）、2 つのアプリの行き来（1.8）。
  - 始めた時点の物: 題が在る・題が遅れて届く・一時停止中（1.9）。
  - 読めない回の次で読み直す・同じ番号の警告は 1 回（7.3）。物が変わらない間は次の期限が `None`（7.4）。
  - 33 個目のアプリで、いちばん古い物だけを忘れる。
- `media_tests.rs`: 見分けの表の全部（2.1〜2.4）。一覧の値と等しい・`.` が続く・ほかの字が続く。Reference の順・省き・置き換え・ジャンルのつなぎ・パスを置き換えない（3.1〜3.6）。
- `picture_tests.rs`: 5 つの種類と知らない種類。替えると前のファイルが消える。`close` の後は書かない。開いている間は `sweep` で消えず、閉じると消える（6.2）。同じ名前を 2 度使わない。
- `music_play_tests.rs`: 上の応答の表の全部。`OnMusicPlay` の Reference が 2 つだけ（3.8）。`OnVideoPlayEx` では送らない（4.4）。話している最中に `OnMusicPlay`・`OnVideoPlayEx` へ空の台本が返っても、台詞が変わらない。
- `model_tests.rs`: ページの順・見出し・項目が 1 つだけ・`network2`・読み取り専用（5.1・5.7）。

### Integration Tests

- `mod_tests.rs`: 2 体の席に 1 回ずつ、起きた順に届く（4.1）。「切」の間はスレッドを起こす口が呼ばれない（5.3）。「切」→「入」で新しく始まる（5.4）。書けない置き場でも動く（5.5）。始められないときの警告は 1 回で、ほかは動く（7.1・7.2）。答えない口が在っても `close` がすぐ戻る（7.7）。終了の後は送らない（7.8）。
- `crates/areka-kanade/tests/kanade/music_play_test.rs`: 台本を返すゴーストと、返さないゴーストの kanade を 1 つずつ動かし、返さない方にだけ `OnMusicPlay` が届く（9.5）。送信の失敗では届かない（4.9）。
- `settings/now_playing_tests.rs`: 窓で変えると窓口が従い、番号を受け、書きの列に何も積まれない。
- 記録（9.6）: `private_event_tests.rs`・`script_log_tests.rs` の名前の一覧に 3 つを足す。`mod_tests.rs` で、どの失敗の場面でも、題・歌手・アプリの識別子・絵のパスが最も細かい段の記録に出ないことを見る。

全部のテストと `cargo run -p crate-survey -- gate`・`cargo run -p tool-bindings -- --check` は Windows の PC で回す。

### 実機（開発者の手が要る）

- 再生アプリとブラウザで再生・一時停止・曲送り・くり返しを行い、`claudia`・`emily4` の台詞を見る（9.7）。
- 曲の途中で誰も話していない 60 秒の CPU 時間を、「入」と「切」で比べる（7.6）。ブラウザの動画でも測る。
- areka の音（`flele`）を鳴らし、イベントが出ないことを見る（1.10）。
- zip 版と MSIX 版の両方で、`artwork` のパスをゴーストの DLL から読む。「切」・終了・落とした後の起動で、絵が残っていないことを見る。

## Windows で測ること

先進坑 `pilot-now-playing-probe` は、OS の知らせのたびに、時刻・識別子・状態・種類・値の在り無し・長さ・絵の大きさと初めの 16 バイトを標準エラーへ出す。題と歌手は、同じか変わったかだけを出す。SSP の側は、受けた Reference をそのまま書き出す測り用のゴーストで見る。結果は `measure.md` に書く。

| 番号 | 測り方 | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|
| M1 | 音楽・動画のアプリと、種類を申告しないアプリを、SSP と先進坑で同時に見る | ブラウザは動画・ほかは OS の種類・不明は曲 | `media.rs` の `event_of` | 変わらない |
| M2 | Edge・Chrome・Firefox・Brave・Opera・Vivaldi と、Edge と Chrome から入れたウェブアプリの識別子を出す | 一覧で見分けられる | `BROWSERS` と合わせ方。識別子で見分けられないブラウザが在れば、限りとしてマニュアルに書く | 変わらない |
| M3 | 曲送りのときに、題・歌手・長さ・種類・絵が届く時刻を並べる | 1 秒変わらなければそろっている | `SETTLE` の秒数。長さか絵だけが遅れるなら、それを省く条件を `watcher.rs` に足す | 変わらない |
| M4 | SSP で一時停止・再開・くり返し・停止の後の再生 | どれも送らない | `watcher.rs` の `told` を消す場面 | 変わらない |
| M5 | 再生中に SSP を起動する・項目を入れる | 送らない | `watcher.rs` の `at_start` を消す | 変わらない |
| M6 | 測り用のゴーストで `source`・`duration`・`genre` と、欠けた値を見る | 識別子・秒の整数・`, `・省く | `media.rs` の `references` | 変わらない |
| M7 | `\`・`%`・改行を含む題の曲と、絵の在る曲 | 打ち消す・パスは打ち消さない | `media.rs` の `references` | 変わらない |
| M8 | 能力の在る包み・無い包み・zip 版で `RequestAsync` と `TryGetMediaPropertiesAsync` を呼ぶ。絵のファイルを補助プロセスと外のプロセスから、`fopen` と、`FILE_SHARE_READ` だけの `CreateFile` で読む | 宣言があれば読める・zip 版も読める・絵も読める | 絵だけ読めないなら置き場を替える（`picture.rs` の `default_dir`） | **変わりうる**。zip 版で読めなければ、zip 版の利用者にこの働きを出せない。作る前に開発者へ報告する（9.2） |
| M9 | SSP を新しく入れて設定の画面を見る | 分からない | 「入」なら開発者へ報告する。既定は変えない | 変わらない |

M1〜M9 と一緒に、答えが 5 秒を越える場面が在るか・ブラウザが再生中に出す知らせの数（7.6）・絵の種類と大きさも見る。知らせが 1 秒に何度も来るなら、`watcher.rs` に読みの間隔の下限を足す。

## 文書

| 文書 | 書くこと |
|---|---|
| `book/src/privacy.md`（日本語と英語） | 「最後に直した日」と新しい見出し。読む物・入れるまで読まないこと・渡す相手・絵の 1 枚のほかは保存せず送信もしないこと・止め方・ゴーストが保存しうること。「PC に残る情報」の表に絵の行と `%TEMP%\areka\now-playing\` |
| `doc/store/certification-notes.md`（日本語と英語） | `globalMediaControl` を使う理由と、設定の窓での入れ方。英語の欄は 6,000 字まで（今は 4,563 字） |
| `book/src/usage-menu.md` の「設定の窓」 | ページが 3 つになったことと、項目・対応するアプリの条件・Windows App Runtime が要ること |
| `book/src/authors.md` | 3 つのイベント・Reference の表・送り直し・ブラウザの扱い・`\` と `%`。`artwork` のファイルは次の曲で消えるので、残したければ写すこと・ファイルは読み取りを共有して開くこと・パスを台詞に書くときは自分で `\` を打ち消すこと |
| `book/src/trouble.md` | 届かないときの確かめ方・記録に残りうる物・省略の文 |
| `doc/settings-map.md` | N56 を欠番にし、7.2 に P32 を足す。2・3・4 節と 7.6 の数（P は 32 行、SSP の行は 24 + 67 = 91、「持つ」9・「持たない」57）。5.6 節の「P01〜P31」と「29 項目」を P01〜P32 と 30 に直す。段 2 の表で、このページを初めて出す spec を本 spec に直す |
| `doc/compat-architecture.md` §8 | `OnOSNotification` の節と同じ形の表。正典が黙る点の決めと、測った版 |
| `doc/ukadoc-coverage/ledger/shiori.toml` | 3 行の `status`・`owner`・根拠。`list_shiori_event_ex:OnMusicPlay:1` は変えない |

`.kiro/steering/structure.md` への `now_playing/` と `app_switch.rs` の記載は、`/kiro-complete` の文書の同期で行う。

`doc/store/listing.md` は変えない。店の説明にこの働きを載せるかは、リリースのときに決める。

## 作る順

1. 測り（先進坑・SSP・`measure.md`）と、要件・設計の直し。M8 で zip 版が読めなければここで止める。
2. 束縛と依存。
3. kanade: 許す名前・伏せ・`music_play`。
4. `media.rs`・`picture.rs`・`watcher.rs`（3 と並行できる。3 つは互いに並行できる）。
5. `app_switch.rs`・記憶の鍵・`windows_port.rs`・`mod.rs`・`main.rs`。
6. 設定の窓。
7. マニフェストと検査。
8. 文書と台帳。
9. 実機の確かめ。

タスクの数は `tasks.md` が持つ。

## 話し合いで決めたこと（2026-12-30）

開発者から判断を任された `/kiro-wave` の親セッションが、次の 9 件を承認した。

1. `OnMusicPlay`・`OnVideoPlayEx` に空の台本が返ったら何もしない。
2. `artwork` のパスは打ち消さない。
3. 始めた時点で再生していたアプリで、最初に 1 秒そろった物を「鳴っていた曲」とする。
4. 絵が遅れて届いたら `artwork` を省き、送り直さない。
5. ブラウザは、識別子が一覧の名前と等しいか「名前 + `.`」で始まることで見分ける。
6. 入り切りの読み書きを `app_switch.rs` で共有する。「通知を受け取る」の動きは変えない。
7. 台詞を省いたことを書く文を、通知と共有する。
8. 設定の項目の名前と注記は、「設定の窓」の節のとおり。
9. N56 は欠番にして P32 を足す。`doc/store/listing.md` は変えない。
