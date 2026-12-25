# Design Document

## Overview

**Purpose**: 話し始めたゴーストのキャラクターとバルーンを、1 本の台本につき 1 回だけほかのアプリの窓より手前へ出す。作業中の窓の裏にゴーストを置いている利用者が、台詞を見逃さないようにする。

**Users**: ほかの窓の裏にゴーストを置く利用者が使う。手前に出るのを好まない利用者は、設定の窓か MCP でゴーストごとに切る。

**Impact**: 今の areka が窓を手前へ 1 回出すのは、台本の `\v` と通知領域のアイコンの左クリックのときだけである。ここに「話し始め」を加える。手前へ出す処理は `\v` と同じ帯の指令（`BandOp::Raise`）を使い、窓の重ね方の決まりは変えない。

### Goals

- 台本の最初の字が画面に出るのと同じフレームで、`\v` と同じ出方で 1 回だけ手前に出す。
- メニューが開いている間と、同じモニタで全画面のアプリを使っている間は出さない。
- ゴーストごとの入／切を、設定の窓と MCP から変えられるようにする。
- 出した・出さなかった・調べられなかったを、記録で見分けられるようにする。

### Non-Goals

- 手前に留め続けること（設定の地図の P03）と、話し終わった後に裏へ沈めること。
- 「更新時以外」の選択肢、話しているキャラクターだけを前に出すこと、起動の挨拶の特別扱い。
- 全画面のアプリを使っている間にゴーストを隠すこと（設定の地図の P19）。
- メニューが開いている間に `\v` で窓が上がる問題（`reactor-popup-menu-followup` の件 2）。

## Boundary Commitments

### This Spec Owns

- 話し始めの判定（台本の頭と追記の始まりの数え方、字が見えたことの条件、1 本 1 回の状態）。
- 話し始めに出すか出さないかの判断と、その記録。
- 全画面のアプリの判定（`WindowView` とモニタの矩形から決める純粋な関数）。
- 全画面の判定に使う作業領域を、動作中にタスクバーが変わったときも読み直すこと（`wintf`）。
- 設定「話すときに手前に出る」の値（鍵 `areka.window.raiseontalk`）の読み・書き・席での持ち方と、設定の窓・MCP の入口。

### Out of Boundary

- 帯の指令の実行（`apply_window_band`）と、`--zorder=back` の直し（`apply_window_beside`）。頼むだけで、中身は変えない。
- バルーンを出す・隠す判断（`balloon_visibility`）と、文字の現れる時刻の計算。
- 台本のコンパイル（`ClearAll` と追記の合図の置き方）。
- 表示倍率の知らせの道（`ScalingChange`）。
- 交代モードでどのゴーストを隠すかの判断。

### Allowed Dependencies

- `areka-runtime` → `areka-placement`・`areka-emo-text`・`areka-emo-present`・`wintf`（今ある向き）。
- `areka-placement` → `wintf`・`areka-sylphya`（今ある向き）。
- `areka-runtime` から `areka-input` は引かない。メニューの開閉は `SessionHooks` の口で受け取る。
- 新しい crate と `Cargo.toml` の変更は無い。束縛は `wintf` に `SPI_SETWORKAREA` を 1 つ足す。題名バーの読みに使う `get_window_long_ptr`・`GWL_STYLE`・`WS_CAPTION` は `wintf` に在る。

### Revalidation Triggers

- 台本の頭に `ClearAll` を 1 つ置く決まり、または追記の合図を 1 つ置く決まりが変わるとき。
- `BalloonStatusLedger` の、最後に届けた組の意味か更新の時機が変わるとき。
- 相の順（文字の提示 → 状態の報告）、または確定段の順（帯 → 隣）が変わるとき。
- `WindowFacts` の `frame` の意味か、`SHELL_CLASSES` の用途が変わるとき。
- 右クリックメニューが `areka_input::hold` の門を使わなくなるとき。

## Architecture

### Existing Architecture Analysis

- 相の順は `frame.rs` の `run_seat_phases` が持つ。文字の層は最初の相で台本の合図を当て、`run_text_phase` で字を提示する。その直後の `run_status_report_phase` が、見えているバルーンの組を最後の姿で読む。
- `\v` は `frame/window_state.rs` が受け、席の全部の窓を対象に `BandOp::Raise` を `WindowBandQueue` へ積む。列は同じフレームの確定段が `apply_window_band` → `apply_window_beside` の順に処理する。
- `osuwari_follow::publish_beside` は、帯の指令が積まれたフレームで `WindowBesidePlan::request_check` を頼む。文字の提示より前に走るので、提示の後に積む指令は見えない。
- 内容のある台本の先頭には、`areka-sakura` のコンパイルが `ClearAll` か追記の合図のどちらか 1 つを置く。パラレルの流れにはどちらも置かない。
- `TalkStarted` は文字の合図と別の線で届くので、台本の頭より先に取り出されることがある。

### Architecture Pattern & Boundary Map

今ある口をつなぎ、判定だけを新しいファイルに置く。依存の向きは `wintf` → `areka-placement` → `areka-runtime` → `areka-session` → `areka` で、右のものが左のものを引く。

```mermaid
flowchart TB
    TextLayer[TextLayerRuntime talk_openings] --> Phase[raise_on_talk phase]
    Ledger[BalloonStatusLedger any_showing] --> Phase
    Setting[RaiseOnTalkSetting on seat] --> Phase
    Hooks[SessionHooks menu_open] --> Phase
    FullScreen[full_screen judgement] --> Phase
    OtherWindows[OtherWindows look] --> FullScreen
    Monitors[MonitorSnapshot and MonitorDpiTable] --> FullScreen
    Phase --> Band[WindowBandQueue Raise]
    Phase --> Beside[WindowBesidePlan request_check]
    SettingsWindow[settings window] --> Write[write_raise_on_talk]
    Mcp[MCP set_property] --> Write
    Write --> Kvs[Kvs ghost layer]
    Write --> Setting
```

**決めたこと**

- 台本の頭は、文字の層が合図を当てた回数で知る。字と同じ列を通るので、字と前後しない。`TalkStarted` は使わない。
- 新しい相は、文字の提示の後・状態の報告の前に置く。提示の後なので同じフレームの字が見え、状態の報告の前なので前のフレームの終わりにバルーンが見えていたかも読める。
- `--zorder=back` の直しは、新しい相が `request_check` を自分で頼む。帯の指令と隣の直しは同じフレームの確定段で処理されるので、遅れは出ない。`publish_beside` は動かさない。
- 設定の値は、席の Component が持つ共有の真偽値に置く。表示倍率の知らせは窓の拡大率がそろうまで取り出しを待つので、その道には載せない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 窓 | `wintf`（ワークスペース） | 帯の指令・前面の窓の事実 | `WindowFacts` に項目を 1 つ足す |
| 状態 | `bevy_ecs`（今の版） | 席の設定の値 | Component を 1 つ足す |
| 記憶 | `areka-sylphya` | 値の保存 | 鍵を 1 つ足す |
| 記録 | `tracing` | 出した・出さなかった・調べられなかった | 新しい依存は無い |

## File Structure Plan

### 新しいファイル

```
crates/
├── areka-emo-text/src/
│   └── actor_openings_tests.rs            # 台本の頭と追記の始まりの数え方のテスト
├── areka-placement/src/
│   ├── raise_on_talk.rs                   # 設定の値: 読み・席の Component・書き
│   ├── raise_on_talk_tests.rs
│   └── follow/
│       ├── full_screen.rs                 # 全画面のアプリの判定
│       └── full_screen_tests.rs
├── areka-runtime/src/frame/
│   ├── raise_on_talk.rs                   # 話し始めの状態・判断・相
│   ├── raise_on_talk_tests.rs             # 状態と判断と記録
│   └── raise_on_talk_beside_tests.rs      # 偽の画面での前後の順
└── areka/src/
    ├── settings/raise_on_talk.rs          # 設定の窓からの書きの仕事と、窓の外で書けた知らせ
    ├── settings/raise_on_talk_tests.rs
    ├── mcp/set_property_raise_on_talk.rs  # 名前・層・値の検査と断りの文
    └── mcp/set_property_raise_on_talk_tests.rs
```

### Modified Files

**文字の層・窓**

- `crates/areka-emo-text/src/actor.rs` — 回数の欄を足し、`apply_cue` の `ClearAll` の腕と追記の枝で 1 ずつ進める。
- `crates/areka-emo-text/src/actor_append.rs` — `TalkOpenings` と `talk_openings()` を置き、テストを宣言する。
- `crates/wintf/src/ecs/window/other_window.rs` — `WindowFacts` に `captioned: bool` を足し、`read_facts` で読む。所有された窓の枠も読む。手書きの `Debug` にも足す。
- `crates/wintf/src/ecs/window/other_window_tests.rs` — 題名バーの有無を読む確かめを足す。`an_owned_window_has_no_frame` を、所有された窓の枠も読める確かめに替える。
- `crates/wintf/src/ecs/window_proc/lifecycle.rs`・`crates/wintf/src/ecs/app.rs`・`crates/wintf/src/ecs/world/mod.rs`・`crates/wintf/src/runtime/wndproc_bridge.rs` — 作業領域の変化でモニタ表を読み直す。World を使っている最中に届いた分を控える。
- `crates/tool-bindings/src/wintf.txt` — `SPI_SETWORKAREA` を足す（`crates/wintf/src/bindings.rs` は道具が作る）。

**配置**

- `crates/areka-placement/src/lib.rs` — モジュールの宣言。`PreparedStages` と `PreparedPlacement` に `raise_on_talk: bool` を足し、表示倍率の読みの隣で読む。
- `crates/areka-placement/src/follow.rs` — `full_screen` の宣言と再輸出。
- `crates/areka-placement/src/follow/osuwari_target.rs`・`follow/visibility.rs` — `is_shell` と `rects_intersect` を `pub(super)` にする。
- `crates/areka-placement/src/test_support/other_windows.rs`・`follow_osuwari_target_tests.rs` — `WindowFacts` を全部の欄で組む所に `captioned` を足す。
- `crates/areka-placement/src/placement_prepare_scaling_tests.rs` — 覚えた値が準備の結果に載る確かめを足す。
- `crates/areka-placement/src/placement_prepare_tests.rs`・`scope_add_scaling_tests.rs` — `PreparedStages` を組む所に値を足す。
- `crates/areka-placement/src/display_scaling.rs`・`display_scaling_tests.rs` — `load_display_scaling` を消す。

**実行時**

- `crates/areka-runtime/src/frame.rs` — モジュールの宣言、相の呼び出し 1 行、先頭の相の一覧の 21 に説明を足す。
- `crates/areka-runtime/src/frame/wiring.rs` — `RuntimeWiring` に `raise_on_talk: RaiseOnTalkState` を足す。`new` の引数は変えない。
- `crates/areka-runtime/src/frame/window_state.rs` — 席の生きている窓を集める処理を `live_targets` に分け、`push_band_op` と一緒に `pub(super)` にする。
- `crates/areka-runtime/src/frame/status_report.rs` — `BalloonStatusLedger::any_showing()` を足す。
- `crates/areka-runtime/src/session_hooks.rs` — `menu_open` を足す（`NO_BODY` では偽）。
- `crates/areka-placement/src/test_support.rs`・`crates/areka-session/src/ghost_seats_test_support.rs`・`ghost_seats_pair_test_support.rs` — 表示倍率の値を据えるテスト用の席に、`RaiseOnTalkSetting` も据える。

**記憶・起動・本体**

- `crates/areka-sylphya/src/persist/mod.rs`・`keytable.rs` — `PersistKey::RaiseOnTalk` と、既定 `true` の行を足す。
- `crates/areka-sylphya/src/keytable_tests.rs`・`persist/persist_tests.rs` — 鍵の一覧に足す。ファイルの行の数を 24 に直す。
- `crates/areka-session/src/hooks.rs` — `menu_open: areka_input::hold::is_held` を据える。
- `crates/areka-session/src/ghost_session.rs` — `PreparedWindows` に `raise_on_talk: bool` を足して `PreparedPlacement` の値を渡し、`commit_ghost_windows` が席へ据える。
- `crates/areka-session/src/app_exit_seat_tests.rs`・`crates/areka/src/session_tests/ghost_session_restart_tests.rs` — `PreparedWindows` を組む所に値を足す。
- `crates/areka-session/src/boot_scopes_tests.rs` — 投函した時点で席に値が在る確かめを足す。
- `crates/areka-session/src/alert.rs`・`alert_memory_write_tests.rs` — 書けなかった値の名前「話すときに手前に出る」を足す。
- `crates/areka/src/settings/model.rs`・`apply.rs`・`mod.rs` — 項目・値の検査・記述の組み立て。
- `crates/areka/src/settings/model_tests.rs`・`settings_tests.rs` — `SettingsView` を組む所に値を足す。
- `crates/areka/src/mcp/set_property.rs` — 新しい名前の枝とテストの宣言。

**文書**

- `doc/settings-map.md`・`doc/COMPAT_ARCHITECTURE.md`・`doc/ssp-mcp/areka-tools.md`
- `book/src/usage-menu.md`・`book/src/trouble.md`・`book/src/usage.md`・`book/src/claude-desktop.md`

`balloon_visibility_phase_{tests,log_tests,test_support}.rs`・`crates/areka/src/main.rs`・`actor_box.rs`・`phase_cost.rs` は変えない。どのファイルも 1,000 行を超えない。

同じウェーブの spec と 2 つのファイルが重なる。`other_window.rs` の `read_facts` は `surface-overflow-draw`、`ghost_session.rs` は `audit-app-leftovers` も変える。直す行は違うので、後から着地する方が `main` を取り込み、両方の変更を残す。`settings/apply_tests.rs`（934 行）と `mcp/set_property_tests.rs`（858 行）には足さず、新しいテストのファイルに書く。

## System Flows

### 1 フレームの中の順

```mermaid
sequenceDiagram
    participant T as TextLayerRuntime
    participant V as balloon_visibility
    participant P as run_text_phase
    participant R as raise_on_talk
    participant S as status_report
    participant W as wintf finalize
    T->>T: apply cue and count openings
    V->>V: show or hide balloon windows
    P->>P: present glyphs and rebuild shown boxes
    R->>S: read what the previous frame showed
    R->>R: update armed state
    R->>R: glyph visible then decide
    R->>W: push Raise and request_check
    S->>S: record what this frame shows
    W->>W: band then beside
```

### 話し始めの状態

`armed` は「話し始めを待っている台本が在り、そのときの設定の値は何か」を表す（`Option<bool>`）。

| 前のフレームからの変化 | `armed` の新しい値 |
|---|---|
| 台本の頭の回数が変わった（追記の回数も変わった場合を含む） | `Some(今の設定の値)` |
| 追記の回数だけが変わり、前のフレームの終わりにバルーンが 1 つでも見えていた | `None` |
| 追記の回数だけが変わり、前のフレームの終わりにバルーンがどれも見えていなかった | `Some(今の設定の値)` |
| どちらも変わらない | そのまま |

`armed` が `Some` で字が見えていれば、出すか出さないかを決め、結果によらず `None` に戻す。このため 1 本の台本で決めるのは 1 回だけである。抑えた台本の途中でメニューが閉じても、出し直さない。

**追記の始まりの時点**: 追記の合図を当てたフレームの、1 つ前のフレームが最後に画面へ出した姿で判断する。値は、状態の報告が最後に届けた「見えているバルーンの組」が空かどうかである。組は見えているバルーンの窓と、字の出ているシェル内バルーンを含む。追記の合図とバルーンを隠す処理が同じフレームに重なったときは、始まりの時点では見えていたので出さない。

**途中で止まった台本**: 字を見せる前に止まれば、`armed` は使われないまま残り、次の台本の始まりが上書きする。止めた後のバルーンは隠れているので、残った `armed` で手前に出ることはない。

### 出すか出さないか

```mermaid
flowchart TB
    Armed[armed and glyph visible] --> Setting{setting on}
    Setting -- no --> SkipSetting[skip setting_off]
    Setting -- yes --> Menu{menu open}
    Menu -- yes --> SkipMenu[skip menu_open]
    Menu -- no --> Full{full screen on same monitor}
    Full -- yes --> SkipFull[skip full_screen]
    Full -- no --> Raise[raise once]
    Full -- unreadable --> Warn[log failure]
    Warn --> Raise
```

全画面の読みは Win32 を呼ぶので、設定とメニューで出さないと決まったときは読まない。読むのは 1 本の台本につき多くて 1 回である。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 話し始めに出す | RaiseOnTalkPhase | `run_raise_on_talk_phase` | 1 フレームの中の順 |
| 1.2 | 最初の字と同じフレーム | RaiseOnTalkPhase, TalkOpenings | 相の位置, `talk_openings` | 1 フレームの中の順 |
| 1.3 | 1 本 1 回 | RaiseOnTalkPhase | `RaiseOnTalkState` | 話し始めの状態 |
| 1.4 | 前のバルーンが見えていても出す | RaiseOnTalkPhase, TalkOpenings | 台本の頭の枝 | 話し始めの状態 |
| 1.5 | 字が無ければ出さない | RaiseOnTalkPhase | 字の見え方の条件 | 話し始めの状態 |
| 1.6 | 見えている間の追記は出さない | RaiseOnTalkPhase, BalloonStatusLedger | `any_showing` | 話し始めの状態 |
| 1.7 | 見えていないときの追記は出す | RaiseOnTalkPhase, BalloonStatusLedger | `any_showing` | 話し始めの状態 |
| 1.8 | 手前に留めない | RaiseOnTalkPhase | `BandOp::Raise` を 1 回だけ積む | 出すか出さないか |
| 1.9 | 入力先などを変えない | RaiseOnTalkPhase | `live_targets`, `push_band_op` | 出すか出さないか |
| 1.10 | `--zorder=back` の直し | RaiseOnTalkPhase | `WindowBesidePlan::request_check` | 1 フレームの中の順 |
| 1.11 | 常に手前の帯の最上 | RaiseOnTalkPhase | `BandOp::Raise` | 1 フレームの中の順 |
| 2.1 | メニューの間は出さない | MenuOpenHook, RaiseOnTalkPhase | `SessionHooks::menu_open` | 出すか出さないか |
| 2.2 | 全画面の間は出さない | FullScreenJudge, WindowFacts | `full_screen_over` | 出すか出さないか |
| 2.3 | 抑えた台本は出し直さない | RaiseOnTalkPhase | `RaiseOnTalkState` | 話し始めの状態 |
| 2.4 | 読めないときは全画面なし | FullScreenJudge, RaiseOnTalkPhase | `Result<bool, FullScreenUnreadable>` | 出すか出さないか |
| 2.5 | 台詞とバルーンは続ける | RaiseOnTalkPhase | 再生と可視性へ書かない | 出すか出さないか |
| 3.1 | 設定の窓の項目 | SettingsItemRaiseOnTalk | `RAISE_ON_TALK` | — |
| 3.2 | 既定は入 | RaiseOnTalkSetting | `raise_on_talk_from_entries` | — |
| 3.3 | 出しているゴーストだけ変えて覚える | RaiseOnTalkSetting, SettingsItemRaiseOnTalk | `write_raise_on_talk` | — |
| 3.4 | 次の台本から効く | RaiseOnTalkSetting, RaiseOnTalkPhase | `armed` に写す値 | 話し始めの状態 |
| 3.5 | 切なら順を変えない | RaiseOnTalkPhase | `SkipReason::SettingOff` | 出すか出さないか |
| 3.6 | `\v` と左クリックは今のまま | RaiseOnTalkPhase | 設定を読むのは新しい相だけ | — |
| 3.7 | 読み取りだけの起動 | SettingsItemRaiseOnTalk | `SettingsView::readonly` | — |
| 3.8 | 書けなかったとき | RaiseOnTalkSetting, RememberedText | `remembered_text` | — |
| 4.1 | MCP で書く | SetPropertyRaiseOnTalk | `write_raise_on_talk`, `written_outside` | — |
| 4.2 | 値と層の断り | SetPropertyRaiseOnTalk | `check` | — |
| 4.3 | MCP で読む | RaiseOnTalkKey | 鍵の表の既定 | — |
| 5.1 | 出した記録 | RaiseOnTalkPhase | `raise_on_talk` | 出すか出さないか |
| 5.2 | 出さなかった記録 | RaiseOnTalkPhase | `raise_on_talk_skipped` | 出すか出さないか |
| 5.3 | 調べられなかった記録 | RaiseOnTalkPhase, FullScreenJudge | `raise_on_talk_full_screen_unknown` | 出すか出さないか |
| 6.1 | 決定論テスト | Testing Strategy | — | — |
| 6.2 | 設定の地図 | Documents | — | — |
| 6.3 | 互換の対応表 | Documents | — | — |
| 6.4 | マニュアル | Documents | — | — |
| 6.5 | MCP の文書 | Documents | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| TalkOpenings | areka-emo-text | 台本の頭と追記の始まりを数える | 1.2, 1.4 | `apply_cue` | State |
| WindowFacts | wintf | 題名バーの有無を足し、所有された窓の枠も読む | 2.2 | `get_window_long_ptr` | State |
| FullScreenJudge | areka-placement | 全画面のアプリがゴーストと同じモニタに在るか | 2.2, 2.4, 5.3 | `OtherWindows`, `monitor_frames` | Service |
| RaiseOnTalkSetting | areka-placement | 席の設定の値の読み書き | 3.2, 3.3, 3.4, 3.8 | `Kvs`, `load_restored_state` | Service, State |
| RaiseOnTalkKey | areka-sylphya | 値の鍵と既定 | 4.3 | 鍵の表 | Data |
| MenuOpenHook | areka-runtime / areka-session | メニューが開いているか | 2.1 | `areka_input::hold::is_held` | Service |
| BalloonStatusLedger | areka-runtime | 前のフレームに見えていたか | 1.6, 1.7 | — | State |
| RaiseOnTalkPhase | areka-runtime | 話し始めを決めて手前に出す | 1.1〜1.11, 2.1〜2.5, 3.4〜3.6, 5.1〜5.3 | 上の全部 | Service, State |
| SettingsItemRaiseOnTalk | areka | 設定の窓の項目 | 3.1, 3.3, 3.7 | `write_raise_on_talk` | Service |
| SetPropertyRaiseOnTalk | areka | MCP の書き | 4.1, 4.2 | `write_raise_on_talk` | API |
| RememberedText | areka-session | 書けなかった値の名前 | 3.8 | `PersistKey` | Data |
| Documents | doc / book | 文書の更新 | 6.2〜6.5 | — | — |

### 文字の層と窓

#### TalkOpenings

ファイル: `crates/areka-emo-text/src/actor_append.rs`（型と口）・`actor.rs`（数える所）

```rust
/// 台本の頭と追記の始まりを当てた回数（減らない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalkOpenings {
    pub heads: u64,
    pub appends: u64,
}

impl TextLayerRuntime {
    pub fn talk_openings(&self) -> TalkOpenings;
}
```

- `heads` は `apply_cue` の `CueCommand::ClearAll` の腕で、`appends` は追記の合図（`is_append_carrier`）の枝で進める。
- 先読みは状態の写しに対して行われ、`apply_cue` を通らないので数えない。
- `\c`（`CueCommand::Clear`）は数えない。台本の途中で字が消えても、話し始めには戻らない。

#### WindowFacts

ファイル: `crates/wintf/src/ecs/window/other_window.rs`

- `pub captioned: bool` を足す。`GWL_STYLE` に `WS_CAPTION` の全部のビットが立っていれば真である。
- 題名バーを読めないのは窓が読みの途中で消えたときなので、偽にする。
- `read_facts` は、所有された窓でも `cloaked` と `frame` を読む。所有された窓が全画面になるアプリを見つけるためである。`unsittable` は `owned` を最初に見るので、所有された窓に座れない決まりは変わらない。2 つの欄の説明も合わせる。

### 配置

#### FullScreenJudge

ファイル: `crates/areka-placement/src/follow/full_screen.rs`

```rust
/// 全画面のアプリを使っているか調べられなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullScreenUnreadable {
    NoWindowPort,
    NoMonitors,
    NoFrame,
}

/// `windows`（見えている窓）のどれかと同じモニタを、前面の窓が全画面で覆っているか。
pub fn full_screen_over(
    world: &World,
    windows: &[Entity],
) -> Result<bool, FullScreenUnreadable>;

/// 読んだ事実だけで決める部分。
fn judge(
    view: &WindowView,
    monitors: &[MonitorFrame],
    ghost: &[RectPx],
) -> Result<bool, FullScreenUnreadable>;
```

`full_screen_over` は `OtherWindows::look` を 1 回呼ぶ。前面の窓だけを読み、実行ファイルの名は `needs_exe` が真のクラスだけで読む。ゴーストの窓の矩形は `window_rect_of` で求める。

`judge` は上から順に決める。

| 条件 | 答え |
|---|---|
| 前面の窓が無い、または読む前に消えた | `Ok(false)` |
| areka の窓、シェルの窓（`is_shell`）、非表示・最小化・隠れの窓 | `Ok(false)` |
| 前面の窓の枠が読めない | `Err(NoFrame)` |
| 下の「覆っている」モニタのどれかに、ゴーストの窓の矩形が 1 画素でも重なる | `Ok(true)` |
| それ以外 | `Ok(false)` |

**覆っている**: 枠がモニタの矩形（`bounds`・タスクバーの場所を含む）の全部を含み、次のどちらかを満たす。

- 作業領域がモニタの矩形と違う。タスクバーを残して最大化した窓は、作業領域までしか広がらないので、ここで除かれる。
- 題名バーが無い（`captioned` が偽）。タスクバーを自動で隠すモニタとタスクバーの無いモニタでは、最大化した窓もモニタの全部を覆う。このモニタでだけ、題名バーの有無で最大化と全画面を分ける。

作業領域は、`wintf` のモニタ表の値を使う。タスクバーの変化は `WM_SETTINGCHANGE`（`SPI_SETWORKAREA`）で届き、次の刻みでモニタ表を読み直す。World を使っている最中に届いた分は控えておき、次の刻みで読み直す。

`OtherWindows` が World に無ければ `Err(NoWindowPort)`、モニタの表が無いか 0 台なら `Err(NoMonitors)` を返す。モニタをまたぐゴーストの窓は、重なる全部のモニタに在るとみなす。

全画面のアプリが開いた小さなダイアログに入力先がある間は、前面の窓がモニタを覆わないので、全画面とは判定しない。

#### RaiseOnTalkSetting

ファイル: `crates/areka-placement/src/raise_on_talk.rs`

```rust
/// 席の「話すときに手前に出る」の値（席の entity の Component）。
#[derive(Component, Clone, Debug)]
pub struct RaiseOnTalkSetting(Arc<AtomicBool>);

impl RaiseOnTalkSetting {
    pub fn new(on: bool) -> Self;
    pub fn is_on(&self) -> bool;
}

/// 読んだ記憶の並びから決める。無ければ入。読めない値は警告を残して入。
pub(crate) fn raise_on_talk_from_entries(entries: &[(PersistKey, String)], ghost: &str) -> bool;

/// 席の値。席に無ければ error を残して入の値を返す。
pub fn seat_raise_on_talk(world: &World, seat: GhostSeatId) -> RaiseOnTalkSetting;

/// ゴーストの層へ書き、書けたときだけ席の値を変える。置き場の書きを待つので UI スレッドの外で呼ぶ。
pub fn write_raise_on_talk(kvs: &Kvs, setting: &RaiseOnTalkSetting, on: bool) -> WriteOutcome;
```

- 記憶は `lib.rs` の準備の段で 1 回だけ読み、表示倍率（`display_scaling_from_entries`）とこの設定の両方に渡す。読めない記憶の警告を 2 回出さないためである。`load_display_scaling` は使い手がテストだけになるので消し、そのテストを `load_restored_state` と `display_scaling_from_entries` を続けて呼ぶ形に直す。
- 書式の読みは `display_scaling::parse_balloon_sync`（`true`・`false` だけ）を使う。
- 値を読むのは毎フレームの相と設定の窓、書くのは書きの列のスレッドである。真偽値 1 つなので、順序は `Relaxed` でよい。
- 書けなかった（`Withheld` を含む）ときは席の値を変えない。読み取りだけの起動では、覚えている値に従い続ける。
- `commit_ghost_windows` が、窓を作る閉包を作業プールへ渡す前に、上書きで席へ据える。ゴーストの切り替えと読み直しでは、記憶から読み直した値に替わる。
- 起動・切り替え・読み直し・2 体目以降の起動は、席に実行系を入れた後、同じ同期の処理の中で `commit_ghost_windows` を呼ぶ。MCP と設定の窓が宛先にできる席には、窓が着く前でも新しい値が在り、その間に届いた書きも席の値を変える。

### 実行時

#### MenuOpenHook

`SessionHooks` に `pub menu_open: fn() -> bool` を足す。`NO_BODY` は偽を返し、`areka-session` の `HOOKS` は `areka_input::hold::is_held` を据える。門は右クリックメニューと通知領域のメニューの両方が閉じる。

#### BalloonStatusLedger

`pub(super) fn any_showing(&self) -> bool` を足す。最後に届けた組（`last_sent`）が空でなければ真を返す。組はゴーストの kanade が据わっている間だけ更新されるが、据わっていない間は台本も始まらない。

#### RaiseOnTalkPhase

ファイル: `crates/areka-runtime/src/frame/raise_on_talk.rs`

```rust
/// 話し始めを 1 本 1 回にする状態（`RuntimeWiring` が持つ）。
#[derive(Debug, Default)]
pub(super) struct RaiseOnTalkState {
    seen: TalkOpenings,
    /// 話し始めを待つ台本の、始まったときの設定の値。
    armed: Option<bool>,
}

/// 手前に出さない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkipReason {
    SettingOff,
    MenuOpen,
    FullScreen,
}

impl RaiseOnTalkState {
    /// 台本の始まりを当てる（「話し始めの状態」の表）。
    fn note(&mut self, now: TalkOpenings, open_before: bool, setting_on: bool);
}

fn decide(
    setting_on: bool,
    menu_open: bool,
    full_screen: impl FnOnce() -> bool,
) -> Result<(), SkipReason>;

/// 相が画面と文字の層から読んだ値。
struct TalkObservation {
    openings: TalkOpenings,
    /// 前のフレームの終わりにバルーンが見えていたか。
    open_before: bool,
    glyph_visible: bool,
    /// 全画面の判定に渡す、見えている窓。
    visible_windows: Vec<Entity>,
}

/// 観測から先の段。状態を進め、出すか決め、帯の指令と記録を残す。
fn raise_observed(
    state: &mut RaiseOnTalkState,
    seat: GhostSeatId,
    world: &mut World,
    menu_open: bool,
    observed: &TalkObservation,
);

/// 話し始めなら手前に出す。文字の提示の後、状態の報告の前に呼ぶ。
pub(super) fn run_raise_on_talk_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
);
```

`run_raise_on_talk_phase` は値を集めて `raise_observed` へ渡すだけにする。画面の無いテストではバルーンの窓を表示中にできないので、テストは観測の値を組んで `raise_observed` を動かす。`frame/status_report.rs` の `report_observed` と同じ分け方である。見えている窓の列は、`armed` が在るか回数が変わったフレームのうち、字が見えているものだけで集める。表情だけの台本の後は `armed` が残るので、字を待つフレームで確保しないためである。字が見えていなければ空の列を渡す。

**相の処理**

1. 文字の層から `talk_openings()` を読む。借りられなければ何もしない。同じフレームの状態の報告が、借りられないことを記録する。フレームの時刻が無いときも、`armed` を残して何もしない。
2. 回数が変わっていれば、`any_showing()` と席の設定の値で `note` を呼ぶ。
3. `armed` が `None` なら終わる。
4. 字が見えているかを確かめる。見えていなければ `armed` を残して終わる。
5. `armed` を取り出し、`decide` の答えに従って出すか、理由を記録する。

**字が見えているの条件**: どれかのスコープで、次のどちらかが成り立つ。

- バルーンの窓が見えていて（`target_visible` が `Some(true)`）、`balloon_shown_glyphs` が 1 以上で、窓に `WindowHidden` が無い。
- `shown_boxes` が空でなく、キャラクターの窓に `WindowHidden` が無い。

空白も字に数える。`balloon_shown_glyphs` が空白も数え、空白だけの台本でもバルーンが開くためである。`\_b` の絵だけを出す台本は字が無いので出さない。

**交代モード**: 隠れているゴーストの窓には `WindowHidden` が付いている。字は画面に出ていないので話し始めに数えず、記録も残さない。`armed` は残るので、字が残ったまま画面に出れば、台本が終わった後でも、そのフレームで 1 回だけ手前に出す。

**手前に出す**: `window_state::live_targets` で席の全部の窓を集める。隠れている窓も含める。`push_band_op(world, BandOp::Raise, …)` を 1 回積み、`WindowBesidePlan` が在れば `request_check(seat.chain_key())` を頼む。席が相手の窓に座っていなければ、この頼みは何もしない。入力先・位置・大きさ・`StayOnTop` の印には触らない。

**全画面の判定に渡す窓**: 表示中（シェルとバルーンのそれぞれの `target_visible` が `Some(true)`）で、`WindowHidden` の無い窓だけを渡す。

**相の所要の記録**: 状態の報告の相と同じ区間に入れる。相の名前と数（`PHASE_NAMES`）は変えない。

### 記憶・設定の窓・MCP

#### RaiseOnTalkKey

`PersistKey::RaiseOnTalk` の鍵は `areka.window.raiseontalk`、既定は `true`、書く層はゴーストである。鍵の表に行が在るので、`get_property` は覚えた値か既定を返す。

#### SettingsItemRaiseOnTalk

- `RAISE_ON_TALK: SettingId = SettingId(7)`。「このゴースト」のページの「大きさ」の次に見出し「置き方」を足し、入／切の項目「話すときに手前に出る」を 1 つ置く。
- `SettingsView` に `raise_on_talk: bool` を足し、`describe` が席の値を渡す。読み取りだけの起動では、ほかの項目と同じに変えられなくする。
- `apply.rs` の `Write` に `RaiseOnTalk(bool)` を足す。書きの仕事は `settings/raise_on_talk.rs` の `write_job` が作り、`written_outside` が窓の外で書けた知らせを組む。どちらも `log_keep.rs` と同じ形である。

#### SetPropertyRaiseOnTalk

| 場合 | isError | 本文 |
|---|---|---|
| 書けた | false | `OK:written to the ghost layer` |
| ほかの層 | true | `NG:this property can be written only to the ghost layer; nothing was written` |
| ほかの値 | true | `NG:areka.window.raiseontalk must be true or false (lower case); nothing was written` |

- 層、値の順に確かめ、断ったときは warn を 1 件残す（`event = "mcp_set_property_raise_on_talk_refused"`）。
- 書けたら `written_outside` を設定の窓へ送り、開いている窓の表示を合わせる。
- 書けなかったときと控えたときの答えは、今ある共通の答えを使う。

#### RememberedText

`alert.rs` の `remembered_text` に `PersistKey::RaiseOnTalk => "話すときに手前に出る"` を足す。書けなかったときの知らせと記録は、今ある記憶の書き込みの失敗の道がそのまま受け持つ。

### 文書

#### Documents

- `doc/settings-map.md` — P04 の行の働き・足す spec・今の変え方を、項目が在る状態にする。P04 を挙げている 3 節の段の表と図、7.2 節の扱い、7.4 節の `set_property` で書ける鍵の行と数も合わせる。「喋り終わると裏へ沈む」を持たないことも書く。
- `doc/COMPAT_ARCHITECTURE.md` — 8 節に 1 行を足す。UKADOC に定めが無いこと、SSP のヘルプの 3 択と「喋り終わると裏へ沈む」との違い、`areka-P0-ghost-window-zorder` の決まりの例外であること、SSP の動きは測っていないことを書く。
- `book/src/usage-menu.md` — 設定の表に 1 行を足す。効く時期は「次の台詞から」とする。
- `book/src/trouble.md`・`book/src/usage.md` — キャラクターが見つからないときの説明に、話し始めると手前に出ることと、メニューと全画面のアプリの間は出ないことを書く。
- `doc/ssp-mcp/areka-tools.md` — 答えの表に、この名前の値の断りの行と層の断りの行を足す。表示倍率の層の断りの行は、`set_property_scaling_tests.rs` が文で引くので変えない。名前ごとの説明も足す。
- `book/src/claude-desktop.md` — 書ける名前の表に 1 行を足し、名前の数を 3 つに直す。

## Data Models

記憶の `Ghost` の範囲に 1 つの鍵を足す。

| 鍵 | 値 | 既定 | 書き手 |
|---|---|---|---|
| `areka.window.raiseontalk` | `true` / `false` | `true` | 設定の窓・MCP の `set_property` |

前の版の記憶にはこの鍵が無く、既定の入になる。記憶のファイルの書式の版は変えない。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| 全画面を調べられない | 全画面は無いものとして出す（2.4） | `warn!(event = "raise_on_talk_full_screen_unknown", seat, ghost, reason)` を 1 本の台本に 1 件 |
| 覚えた値が読めない | 入として扱う（3.2） | `warn!(event = "raise_on_talk_unusable", ghost, value)` |
| 席に設定の値が無い | 入として扱う | `error!(event = "raise_on_talk_missing", seat, ghost)` |
| 値を書けない | 席の値を変えず、窓の表示を覚えた値へ戻す（3.8） | 今ある書き込みの失敗の記録と知らせ |
| 席に窓の一式が無い | 字が見えないので何もしない | なし |

**ふだんの記録**

- 出した: `info!(event = "raise_on_talk", seat, ghost, windows)`。`windows` は手前に出す対象の窓の数で、隠れている窓も数える。
- 出さなかった: `info!(event = "raise_on_talk_skipped", seat, ghost, reason)`。`reason` は `setting_off`・`menu_open`・`full_screen` のどれかである。
- `ghost` は `seat_ghost_name` で引いた名前である。前面のアプリの題名は読まず、記録にも出さない。

## Testing Strategy

実の窓を作るのは `other_window_tests.rs` の 1 件だけで、今ある `with_test_window` を使う。ほかは World と偽の口だけで動き、画面を占有しない。

### Unit Tests

| 対象 | 確かめること | 要件 |
|---|---|---|
| `actor_openings_tests.rs` | 台本の頭と追記の合図で 1 ずつ進み、`\c`・字・`\s`・先読みでは進まない | 1.3, 1.4 |
| `raise_on_talk_tests.rs` の `note` | 「話し始めの状態」の表の 4 行と、頭と追記が同じフレームに重なる場合 | 1.3, 1.4, 1.6, 1.7, 3.4 |
| `raise_on_talk_tests.rs` の `decide` | 理由の優先の順。設定とメニューで決まるときは全画面を読まない | 2.1, 2.2, 3.5 |
| `full_screen_tests.rs` の `judge` | 全画面、作業領域までの最大化、自動で隠すタスクバーのモニタでの最大化と全画面、別のモニタ、またぐ窓、所有された全画面の窓、シェルの窓、areka の窓、前面の窓なし、枠が読めない | 2.2, 2.4 |
| `placement` の `raise_on_talk_tests.rs` | 値なし・`true`・`false`・読めない値の読み。書けたときだけ席の値が変わり、別の席は変わらない | 3.2, 3.3, 3.7 |
| `other_window_tests.rs` | 題名バーの有無と、所有された窓の枠を読む | 2.2 |

### Integration Tests

| 対象 | 確かめること | 要件 |
|---|---|---|
| `raise_on_talk_tests.rs` の `raise_observed` | 字が見えたフレームで帯の列に `Raise` が 1 件積まれる。字の前と 2 つ目の字では積まれない。表情だけの台本では積まれない | 1.1, 1.2, 1.3, 1.5 |
| 同上 | `WindowHidden` の付いたゴーストは出ず、記録も無い。印が外れたフレームで出る | 1.9 |
| 同上 | 抑えた後にメニューが閉じても、その台本では出ない。次の台本で出る | 2.3 |
| 同上 | 途中で設定を変えても、その台本は始まりの値に従う | 3.4 |
| 同上 | 出した・3 つの理由・調べられなかったの記録が、それぞれ 1 件だけ残る | 5.1, 5.2, 5.3 |
| `raise_on_talk_beside_tests.rs` | 偽の画面で、`--zorder=back` で座るゴーストが、同じフレームの確定段の後に相手の奥に居る。常に手前なら帯の最上に居る。ほかのゴーストの順は変わらない | 1.9, 1.10, 1.11 |
| `settings/raise_on_talk_tests.rs` | 見出しと項目が出る。変えると出している席だけに書き、読み取りだけなら変えられない | 3.1, 3.3, 3.7 |
| `mcp/set_property_raise_on_talk_tests.rs` | 答えの文が `areka-tools.md` の表と一致する。書いた値を読み返せ、開いている設定の窓の表示も替わる | 4.1, 4.2, 4.3 |
| 同上 | ゴーストを読み直している間に届いた書きが、窓が着いた後も席と記憶に残る | 3.3, 3.4, 4.1 |
| `boot_scopes_tests.rs` | 覚えた値が、投函した時点で席に在る | 3.3 |
| `alert_memory_write_tests.rs` | 知らせの文に「話すときに手前に出る」が出る | 3.8 |

字の提示は GPU を使うので、シェル内バルーンの字は、観測の値（`glyph_visible`）として渡して確かめる。

### 実機の確かめ

実装の最後に 1 回、10 分ほどで行う。画面を占有するので、排他テストの机を取ってから始める。下の場面ごとに、MCP の `sakurascript` で短い台本を 1 本送り、記録の `event` と `reason` を読む。

1. 普通の窓の裏に置く → `raise_on_talk`。入力先が変わらず、台詞の途中でほかの窓を前に出せることも見る。
2. ブラウザの F11、動画の全画面、スライドショー、枠の無い全画面のゲーム（無ければ、枠の無い全画面の窓を出す小さなスクリプトで代える） → `full_screen`。
3. 最大化した窓 → `raise_on_talk`。タスクバーを自動で隠す設定と、タスクバーを出していない 2 台目のモニタでも同じになることを見る。
4. 右クリックメニューを開く → `menu_open`。

タスクバーの設定は、確かめた後に元へ戻す。全画面が期待どおりに読まれなかったアプリは、クラス名・枠・題名バーの有無を調べ、`judge` の条件とテストを直す。

## Performance & Scalability

話し始めを待っていないフレームで増えるのは、席ごとに回数を 2 つ読んで比べる処理だけである。前面の窓の読みは、手前に出す前に 1 本の台本につき多くて 1 回である。
