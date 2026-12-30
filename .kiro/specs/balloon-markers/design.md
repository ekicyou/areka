# 設計: balloon-markers

## Overview

**Purpose**: バルーンの descript.txt に書かれた「状態の印」を、バルーンの定義どおりに画面へ出す。状態の印は、通信中のオンラインの印・進み具合の字・SSTP の印の絵・送り主の字の 4 つである。普通のバルーンにも、シェル内バルーン（箱）にも同じ規則を使う。

**Users**: ゴーストの利用者は、通信中であることと更新の残りを画面で知る。バルーンの作者は、SSP 向けに作った印がそのまま出る。ゴーストの作者は、4 つの `\!` のタグで印と字を出し入れする。`sstp-receive` を作る開発者は、値を渡すだけで SSTP の印と送り主を出せる。

**Impact**: 今は印の鍵を 1 つも読まない。本 spec は次の 5 つを足す。⑴ 鍵の読みと印の絵の選び。⑵ 文字の層（`areka-emo-text`）の、当たりを持たない「状態の印の面」。⑶ 通信の数の「始まりの回数」と起こし。⑷ 更新のスレッドから文字の層へ進み具合を渡す道。⑸ 台詞の付帯情報に載せる SSTP の表示の値。矢印の面・文字の提示・時間切れの数え方は変えない。

### Goals

- 状態の印の鍵を正典の座標の読み方と既定値で読み、検体のバルーンで決めた絵を選ぶ（要件 1・2）。
- 通信の間だけオンラインの印を出し、連番と 1 枚の動く絵を実際に過ぎた時間で動かす。出ていない間は起きない（要件 3・4）。
- 台本の 4 つのタグ、ネットワーク更新、MCP の台本で印と字が変わる（要件 5〜9）。
- 印が台詞・クリック・時間切れの邪魔をせず、`dump_balloon` に写り、`hide` で除ける（要件 10）。
- 正典に無い点の答えを純粋な関数 1 つずつに閉じ、測った値と違えばそこだけを直せる形にする（要件 12）。

### Non-Goals

- SSTP の受信（`sstp-receive`）と、SHIORI の応答の `Marker`・`MarkerSend` ヘッダの読み。
- 矢印・手動スクロール・クリック待ちの印・行の中の印。
- `overlay_outside_balloon`（既定値 0 の見え方だけを持つ）。
- フォントファイルの読み込み、縦中横と禁則、OS の通知。
- ネットワーク更新のイベントの順。

## Boundary Commitments

### This Spec Owns

- 読み手（`areka-parsers`）の状態の印の鍵の型 `StatusKeys` と、別名（`number.x`／`number.xr`、`number.y`／`number.yb`）の 2 層の勝ち負け。
- 印の族の表 `ONLINE_FAMILY`・`SSTP_FAMILY` と、番号の続く組の選び・絵の束 `StatusImages`（`areka-emo-present`）。
- 絵 1 枚を、透け方の指定と上限つきで読む公開の口 `load_picture_with_alpha`（`areka-emo-atlas`）。
- 状態の印の置き場・時計・状態・出す物の選び（どれも純粋）と、当たりを持たない 3 枚の面（`areka-emo-text`）。
- `OnlineCounter` の始まりの回数と、数が変わったときの起こし（`areka-kanade`）。
- 台詞の付帯情報の欄 `TalkMeta::sstp`（型 `SstpShow`・`areka-talk`）と、それを文字の層へ運ぶ伝言 `TextMsg::TalkBegan`。
- 可視性の判断のうち「`\![enter,onlinemode]` が字の無い本体側を開いて閉じる」規則（`areka-runtime`）。
- 更新の窓口の頼み `DeskAsk::FileStarted` と、進み具合の出し消し（`areka`）。
- 受け取り手の表の 4 行（`(enter, onlinemode)`・`(leave, onlinemode)`・`(set, balloonnum)`・`(set, balloonmarker)`）。
- `dump_balloon` で状態の印の面を重ねることと、`hide` で除くこと。
- 互換の対応表・網羅台帳・既定バルーンの説明書・MCP の差の文書のうち、要件 11 が挙げる行。

### Out of Boundary

- 矢印の面（`marker_surface.rs`）の描画と当たり。直すのは、窓の子の並びを決める関数の答えだけである。
- 文字の状態機械 `TextLayerState`・配置・送り・`present_frame` の門。状態の印はここに入れない。
- `\![enter,onlinemode]` 以外で見える・隠すを決める規則。通信だけを理由にバルーンを開かない。
- SHIORI へ渡す `Status` の `online`。台本のタグは通信の数に触れない。
- 出どころの型 `ScriptOrigin`。値を足さず、SSTP の印の判断にも使わない。
- エンジン `areka-update`。今の `Progress::DownloadBegin` を読むだけにする。

### Allowed Dependencies

- 依存の向きは今のままにする: `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-emo-present` → `areka-emo-text` → `areka-runtime` → `areka-session` → `areka`（左を右が使う）。`areka-talk` は葉、`areka-kanade` は `areka-actor` と `areka-talk` を使う。
- `areka-emo-text` は `areka-kanade` と `areka-ghost` に依存しない。通信の数は値 `OnlineSeen` で受け、SSTP の値は `areka_talk::SstpShow` を直接引く。
- `areka-emo-text` は `areka-seriko` に依存しない。時計は自分で持つ。
- 外の crate は足さない。areka-emo-text に areka-talk の行を足す（既に在れば足さない）。使う COM の口は、束縛に在る物だけにする（`IDWriteTextLayout::GetMetrics` は `bindings.rs:3115` に在る）。
- ファイルを読むのは読み込みの時だけにする。毎フレームの処理はファイルを読まない。

### Revalidation Triggers

- `SstpShow` の欄、`TalkMeta::sstp` を埋める場所、`TextMsg::TalkBegan` の順の約束が変わったとき（`sstp-receive`）。
- `StatusImages`・`FaceDefinition`・`BoxMarkerImages` の形が変わったとき（`click-wait-tag`・`talk-fast-forward`・`balloon-canon-residue`）。
- 窓の子の並び（手前から 矢印・SSTP・進み具合・オンライン・文字）が変わったとき（印の面を足す spec と `dump_balloon`）。
- `OnlineCounter` の数え方が変わったとき（通信を足す spec）。
- `ResolvedFont` の組み立ての口が変わったとき（`balloon-font-file`・`text-typesetting`）。
- `Progress::DownloadBegin` の意味が変わったとき（`network-update-canon-order`）。
- SSP の測り（要件 12.1）の答えが「[測って決める値](#測って決める値)」の仮の答えと違ったとき。

## Architecture

### Existing Architecture Analysis

コードは作業ブランチ（`main` `e563434` 基準）を読んで確かめた。実行はしていない。

- **鍵の読み**: `parse`・`parse_str` は descript.txt に面の設定ファイルを重ねてから 1 回だけ読む（`crates/areka-parsers/src/balloon/parse.rs:41-66`）。座標の 3 形は `MarkerCoord` が持つ（`marker.rs:13-20`）。
- **定義の束**: `load_scope_balloon_definitions` が面ごとのモデルと矢印の絵を 1 度だけ作る（`crates/areka-emo-present/src/balloon_definitions.rs:82`）。設定ファイルを持たない面は面 0 の定義になる（同 `:101-104`）。`select_balloon_face` が、それを文字の層へ入れる唯一の口である（`crates/areka-runtime/src/frame/balloon_face.rs:34`）。
- **印の面**: 矢印の面は窓の直接の子で、文字の面の直前に在る。当たりは矢印が出ている間だけ面の α で受ける（`crates/areka-emo-text/src/marker_surface.rs:181-198`）。
- **文字の提示の門**: `present_frame` は入力の鍵が前と同じなら抜ける（`actor_present.rs:87`・`actor_frame_whole.rs:176`）。字も面も無い場所は対象にならない（`actor_frame_whole.rs:114-121`）。
- **合図の受け取り**: 届いた合図は列に入り、フレームの頭で時刻の来た物が順に当たる（`actor_held.rs:50-61`）。先読みの空回しは `TextLayerState` にだけ当てるので、`TextLayerRuntime::apply_cue` の側で受ければ先走らない。
- **トークの始まり**: 配送は、トークごとに複製した受け口へ `begin_talk` を 1 回呼んでから再生を始める（`crates/areka-ghost/src/dispatcher.rs:443-466`）。`Clone` の受け口はこれを上書きできない（`crates/areka-ghost/src/sink.rs:51-58`）。文字の受け口は `ScopeGate` に包まれている（`crates/areka-session/src/runtime_boot.rs:94`）。
- **出どころの限界**: `HOST_POST` は `MCP_SEND` と同じ値で（`crates/areka-talk/src/origin.rs:150`）、出どころだけでは MCP の台本と SHIORI の post を見分けられない。
- **通信の数**: 上げるのは更新（`crates/areka/src/update/worker.rs:314`）と URL の取得（`crates/areka/src/install/fetch_url.rs:297`）の 2 か所。数は起こしを呼ばず、始まりの回数も持たない（`crates/areka-kanade/src/online.rs`）。
- **期限の予約**: `TickWaker::wake_at` は最も早い 1 つだけを覚える。相が走るたびに預け直すのが今の流儀である（`crates/areka-runtime/src/frame/scale_text.rs:63-69`）。

### Architecture Pattern & Boundary Map

採るのは research.md の案 C である。状態の印を矢印とは別の面に描き、文字の提示の後に別の段で回す。判断は純粋な 4 つのファイルに置き、COM を触る部分を 2 つのファイルに閉じる。

```mermaid
graph TB
    subgraph Sources
        Online[OnlineCounter]
        Worker[Update worker]
        Kanade[Kanade sstp ask]
        Script[Script cues]
    end
    subgraph Load
        Keys[StatusKeys]
        Images[StatusImages]
        Picture[load picture]
        Defs[Face definitions and box images]
    end
    subgraph EmoText
        State[StatusState pure]
        Marks[ResolvedStatusMarks pure]
        Clock[Reel clock pure]
        Plan[StatusPlan pure]
        Actor[actor status]
        Surface[StatusSurface COM]
        Line[status line COM]
    end
    subgraph Runtime
        Phase[Text phases]
        Visibility[Online body decision]
        Gate[ScopeGate]
    end
    Desk[UpdateDesk]
    Dump[dump balloon]
    Keys --> Defs
    Picture --> Images
    Images --> Defs
    Defs --> Actor
    Keys --> Marks
    Online --> Phase
    Phase --> Actor
    Worker --> Desk
    Desk --> Actor
    Kanade --> Gate
    Gate --> State
    Script --> State
    State --> Plan
    Marks --> Plan
    Clock --> Plan
    Actor --> Plan
    Plan --> Surface
    Line --> Surface
    State --> Visibility
    Dump --> Surface
```

**Architecture Integration**:

- Selected pattern: 純粋な判断と副作用の口を分ける今の流儀を保つ。状態・置き場・時計・選びは値だけを返し、`actor_status.rs` がそれを World と COM へ写す。
- Domain/feature boundaries: 鍵は parsers、絵は present、出す物と描画は emo-text、起こしと開閉は runtime、値の出どころは kanade と本体が持つ。
- Existing patterns preserved: `SeriesFamily` の連鎖、`with_…` でモデルに足す形、`PlaceKey` の表、`wake_at` の預け直し、`WakingSender` による窓口への頼み、log-first。
- New components rationale: 矢印の面に描くと当たりが混ざる（`marker_surface.rs:210-233` は面の α を読む）。seriko の時計は入力の型が違い、クレートの中だけの関数である（`crates/areka-seriko/src/timeline.rs:204`）。この 2 つは新しく作る。
- Steering compliance: 1 ファイル 1,000 行、テストは兄弟のファイル、`unsafe` は COM の層だけ、失敗は記録してから返す。

### 設計の決定

research.md 9 章の 18 項目の答えである。

| # | 項目 | 決定 | 理由 |
| ---- | ---- | ---- | ---- |
| 1 | 面の分け方 | 場所ごとに 3 枚（SSTP の絵と字・進み具合・オンライン）。当たりは `HitTest::none()`。手前から 矢印・SSTP・進み具合・オンライン・文字の順に固定する | `hide` は重ねるときに飛ばすだけで済む。並びを作った順に任せると、`dump_balloon` と画面が食い違う |
| 2 | 状態の置き場 | `TextLayerRuntime` の欄 `status`。`TextLayerState` には入れない | 空回しで、まだ再生していない命令が効かない |
| 3 | 字の無い場所 | `present_frame` の後の段 `present_status_marks` で描く。描く道具（D2D の文脈・`FontCatalog`）は `StatusPainter` が自分で持つ | 文字の描き手は、字を出すまで作られない |
| 4 | 印の時計 | 連番も動く絵も `Reel` の 1 つの関数で扱う。始まりは、その場所で印が出たフレームの時刻とし、場所ごとに持つ | 要件 4.7 は「印が出たとき」を場所ごとに読むのが素直である |
| 5 | 動く絵の読み | 既に在る `load_picture` の隣に、透け方を受ける `load_picture_with_alpha` を足し、読みの中身を共有する。コマの下限 50 ミリ秒は時計の側で当てる | 上限の判定と 1 枚への縮め方を 2 つ持たない |
| 6 | 通信の知らせ | 数に始まりの回数を足し、始まりと終わりで `areka_actor::delivered()` を呼ぶ。結線は `&'static OnlineCounter` を持ち、フレームの頭で値を渡す | 通信を足す spec が起こしを書き忘れない |
| 7 | `onlinemode` の状態 | 「従う・出す・始まりの回数 N まで隠す」の 3 値。後から来たタグが勝つ | 始まりの回数が N を越えたら普段へ戻る（Q8） |
| 8 | 本体側を出す契機 | `decide` に段を 1 つ足す。規則は「[OnlineBodyDecision](#onlinebodydecision)」 | 真実源を表示層のまま保つ |
| 9 | 箱との出し分け | スコープの台詞の行き先（`TextLayerState::destination`）が、今出ている箱ならその箱、そうでなければ普通のバルーン | 要件 6.10・7.1・8.2・9.1 が同じ規則を使う |
| 10 | 別名と 2 層 | 重ねる前に、面の層がどちらかの名前を持てば下の層から両方の名前を除く | 書かれた名前が残るので、警告に作者の書いた鍵の名前が出る |
| 11 | 1 行の字 | `ResolvedFont` を名前・大きさ・色から作る口を足す。描きは行の字と同じ関数を通す。切り取りは絵の寸で行う | `U8`・`F16` の色が台詞とそろう |
| 12 | 進み具合の道 | `UpdatePorts::file_started` をイベントより先に呼び、`DeskAsk::FileStarted` で窓口へ送る。`OrderDone`・`WorkerPanicked` で消す | イベントの送りは返事を待つ（`worker.rs:147-160`） |
| 13 | SSTP の口 | `TalkMeta::sstp: Option<SstpShow>`。追記（`\C`）も「次の台詞」と数え、始まりで入れ替える | 要件 8.7 の字のとおり。値を埋めるのは kanade の `SstpAsk` だけになる |
| 14 | MCP の台本 | `SstpAsk::mcp_send` だけが `SstpShow` を入れる。post と `raise_event` は `None` | 出どころの値では見分けられない |
| 15 | 出すスコープ | スコープ 0 と、その台詞の合図が 1 つでも当たったスコープ | 切り替えだけで何も続かないスコープは、合図が無いので見えない |
| 16 | `dump_balloon` | 面を「種類つきの層」の列にし、文字の面が無くても写す | 字の無い本体側の印も写る |
| 17 | 箱の警告 | シェルの読み込み 1 回につき、箱の名前ごとに 1 回出す | スコープを足すたびに繰り返さない |
| 18 | 既定バルーンの書庫 | 説明書の文を直した後、実装の最後に作り直す | 一致の検査が在る（`crates/areka-emo-atlas/tests/default_balloon_drift_test.rs`） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み手 | `areka-parsers`（既存） | 状態の印の鍵 | 新しい依存なし |
| 絵の読み込み | `areka-emo-atlas` の `ElementDecoder`・`Normalizer`・`AnimationLimits`（既存） | 1 枚・全コマの読みと上限 | 公開の口を 1 つ足す |
| 描画 | wintf の `OwnSurface`・`VisualDrawContent`、D2D・DirectWrite（既存の束縛） | 絵と 1 行の字 | 矢印と行の字と同じ口 |
| 時刻と起こし | `dola` の `TimePoint`・`TimeSpan`、wintf の `TickWaker` | 次の切り替えの予約 | 時計は読まず、フレームの時刻を受ける |
| スレッドの受け渡し | `WakingSender<DeskAsk>`・`UiSender<TextMsg>`・`areka_actor::delivered` | 更新・台詞・通信の知らせ | 新しい線を作らない |

## File Structure Plan

行数は 2026-12-23 に `wc -l` で測った。どのファイルも、変えた後に 1,000 行を越えない見込みである。

### Directory Structure（新しいファイル）

```
crates/areka-parsers/src/balloon/
├── status_marks.rs                  # StatusKeys と読み・別名の 2 層の勝ち負け・足りない鍵の数え上げ
└── status_marks_tests.rs
crates/areka-emo-present/src/
├── status_images.rs                 # 族の表・連番の選び（純粋）・絵の束の読み・鍵の警告
├── status_images_tests.rs           # 選びの純粋なテスト
└── status_images_specimen_tests.rs  # 検体のバルーンの答え
crates/areka-emo-text/src/
├── status_marks.rs                  # 純粋: 置き場と書体の解き・字の組み立て
├── status_marks_tests.rs
├── status_clock.rs                  # 純粋: Reel と、経過時間から選ぶ絵
├── status_clock_tests.rs
├── status_state.rs                  # 純粋: 通信・タグ・進み具合・SSTP の状態
├── status_state_tests.rs
├── status_plan.rs                   # 純粋: 場所と種類ごとの「今出す物」と記録のきっかけ
├── status_plan_tests.rs
├── status_surface.rs                # COM: 状態の印の面の持ち主・節・描き直し・読み戻し
├── status_surface_tests.rs
├── status_line.rs                   # COM: 1 行の字を測って絵に焼く
├── status_line_tests.rs
├── actor_status.rs                  # 結線: TextLayerRuntime の口と present_status_marks
├── actor_status_tests.rs
└── actor_status_present_tests.rs
crates/areka-runtime/src/
├── balloon_visibility_online.rs     # 純粋: 字の無い本体側を開いて閉じる判断と観測
├── balloon_visibility_online_tests.rs
└── frame/
    ├── status_marks.rs              # 通信の数の受け渡し・提示の呼び出し・期限の予約
    └── status_marks_tests.rs
crates/areka/src/
├── update/progress_show.rs          # 窓口から文字の層へ進み具合を出し消しする
├── update/progress_show_tests.rs
├── mcp/dump_balloon_layers.rs       # 重ねる面の列・hide の写し・待たない読み
├── mcp/dump_balloon_layers_tests.rs
└── mcp/dump_balloon_status_gpu_tests.rs
```

emo-text の新しいファイルは `lib.rs` の 2 つの一覧に載せる。純粋な 4 つとそのテスト 4 つは `PURE_SOURCES` へ入れ、数の検査（`lib.rs:624` の 122）を 130 に直す。残りは `SOURCES_OUTSIDE_THE_PURE_SCAN` へ入れる。着手までに数が動いていれば、そのときの数に 8 を足す。

### Modified Files

| ファイル | 行数 | 変える中身 |
| ---- | ---- | ---- |
| `crates/areka-parsers/src/balloon/marker.rs` | 128 | `parse_marker_coord` を `pub(super)` にする |
| `crates/areka-parsers/src/balloon/parse.rs` | 259 | 2 つの入口で別名の除きを呼び、`with_status_keys` を足す |
| `crates/areka-parsers/src/balloon/model.rs` | 828 | 欄 `status_keys` と `with_…`・読み口だけ |
| `crates/areka-parsers/src/balloon/mod.rs` | 35 | 宣言と再公開 |
| `crates/areka-emo-atlas/src/picture.rs`・`picture_tests.rs`・`lib.rs` | 108・307・421 | `load_picture_with_alpha` とそのテスト・再公開 |
| `crates/areka-emo-present/src/balloon_marker.rs` | 400 | 絵の読み `load_marker_image`・`to_marker_image` を `pub(crate)` にする |
| `crates/areka-emo-present/src/balloon_definitions.rs` | 195 | `FaceDefinition` に `status: StatusImages` を足し、名前ごとに 1 回だけ解く |
| `crates/areka-emo-present/src/lib.rs` | 104 | 宣言 |
| `crates/areka-emo-text/src/lib.rs` | 702 | 宣言・2 つの一覧・数 |
| `crates/areka-emo-text/src/actor.rs` | 888 | 欄 `status`・子の宣言・`apply_cue` の 1 行・`ResolvedBalloonText` の欄 1 つ |
| `crates/areka-emo-text/src/actor_decoration.rs` | 360 | `resolve_with_background` で `status` を解く |
| `crates/areka-emo-text/src/actor_box.rs` | 582 | `marker_child_index`・`box_child_index` を状態の面を数える形にする。面が箱を持つかの読み口を足す |
| `crates/areka-emo-text/src/actor_scroll.rs` | 217 | 箱の絵の束の型を `BoxMarkerImages` にする |
| `crates/areka-emo-text/src/actor_held.rs` | 164 | `Held::TalkBegan` |
| `crates/areka-emo-text/src/actor_forget.rs` | 75 | actor の印の絵・時計・状態の印の面を捨てる（字は残す） |
| `crates/areka-emo-text/src/sink.rs` | 569 | `TextMsg::TalkBegan` と、それだけを送る `TextTalkLine` |
| `crates/areka-emo-text/src/draw.rs` | 518 | `ResolvedFont::plain` と、名前の列の読みの切り出し |
| `crates/areka-emo-text/src/viewbox_draw.rs`・`viewbox_draw_record.rs` | 430・496 | `bake_tile` の字の描きを `draw_line_text` に切り出し、クレートの中へ開く |
| `crates/areka-talk/src/meta.rs`・`lib.rs` | 85・201 | `SstpShow` と `TalkMeta::sstp` |
| `crates/areka-kanade/src/online.rs` | 67 | 始まりの回数・`snapshot`・起こし・モジュールの説明 |
| `crates/areka-kanade/src/schedule/sstp.rs`・`wait_queue.rs` | 333・99 | `SstpAsk::show`・`Waiting::show` と、付帯情報へ書く手 |
| `crates/areka-kanade/src/schedule/host_complete.rs`・`other_ghost.rs` | 137・119 | `Waiting` を組む所に `show: None` を足す |
| `crates/areka-kanade/src/status_query_tests.rs`・`schedule/{sstp_notify_post,sstp_post,wait_queue,host_complete_reply}_tests.rs` | 132・314・328・248・223 | `Waiting` を組む所に欄を足す |
| `crates/areka-runtime/src/scope_cue.rs` | 198 | `ScopeGate::for_text` と `begin_talk` の送り |
| `crates/areka-runtime/src/shell_box_assets.rs` | 149 | `resolve_box_markers` が状態の絵も解く。値の型は `BoxMarkerImages` |
| `crates/areka-runtime/src/assets.rs` | 702 | 箱の鍵の警告を 1 回呼ぶ。`empty_definitions` の欄 |
| `crates/areka-runtime/src/scope_build.rs`・`frame/scope_add.rs` | 202・633 | 箱の絵の束の型だけ |
| `crates/areka-runtime/src/frame/balloon_face.rs` | 120 | `set_status_images` の 1 行 |
| `crates/areka-runtime/src/frame/wiring.rs` | 451 | 欄 `online`・箱の絵の束の型 |
| `crates/areka-runtime/src/frame/scale_text.rs` | 373 | 進める相で通信の数を渡し、文字の相で状態の印の段と箱の変化の起こしを呼ぶ |
| `crates/areka-runtime/src/balloon_visibility.rs` | 580 | 契機 `OnlineMode`・観測の欄・状態の欄・子の宣言 |
| `crates/areka-runtime/src/balloon_visibility_decision.rs` | 311 | 新しい段の呼び出しと `hide_reaches_boxes` の腕 |
| `crates/areka-runtime/src/balloon_visibility_phase.rs` | 973 | 観測の 1 行と、`issue_show` へ契機を渡す引数だけ。増えるのは 10 行ほどで、983 行前後になる |
| `crates/areka-runtime/src/consumer_ledger.rs`・`…_tests.rs`・`…_test_support.rs` | 462・589・192 | 表の 4 行・`onlinemode` の期待・見本 4 つ |
| `crates/areka-runtime/src/strict_judges_tests.rs` | 243 | 伝言の種類の `match` に腕を足す |
| `crates/areka-session/src/runtime_boot.rs` | 238 | `ScopeGate::for_text(text)` |
| `crates/areka/src/runtime_tests/zorder_wiring_tests.rs` | 118 | 受け口の並びの字の期待（`:50`） |
| `crates/areka/src/update/procedure.rs`・`worker.rs`・`desk.rs`・`mod.rs` | 430・341・839・267 | `file_started`・`DeskAsk::FileStarted`・依頼のゴーストのフォルダの控え・腕 2 つ・宣言 |
| `crates/areka/src/update/procedure_test_support.rs` | 351 | 偽の口が `file_started` を順に控える |
| `crates/areka/src/mcp/dump_balloon.rs` | 249 | 面の列を使う形に直す |
| `crates/areka-emo-atlas/examples/gen_default_balloon/texts.rs` と `vendors/sample_ghost/areka-balloon.nar` | 429・書庫 | 説明書の 2 行を除き、書庫を作り直す |
| `doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/{assets,sakura-script}.toml`・`doc/ssp-mcp/{dump-images-diff-areka,areka-tools}.md` | — | 要件 11.4・11.5・11.7 の行 |

`crates/areka-emo-text/src/actor_present.rs`（962）・`frame/switch.rs`（937）・`viewbox_draw_glyphs.rs`（941）は変えない。型が替わる箱の絵の束は、`frame/switch.rs:695` と `frame/attach.rs:263` が写すだけなので、そのまま通る。欄が増えた型を直に組むテストは、欄を足して合わせる。

## System Flows

### 通信の始まりから印が消えるまで

```mermaid
sequenceDiagram
    participant Net as Network thread
    participant Counter as OnlineCounter
    participant Tick as Frame phases
    participant Text as Text layer
    Net->>Counter: begin
    Counter->>Tick: delivered wakes a tick
    Tick->>Text: note_online with count and begun
    Tick->>Text: present_status_marks
    Text-->>Tick: next change time
    Tick->>Tick: wake_at next change
    Net->>Counter: guard dropped
    Counter->>Tick: delivered wakes a tick
    Tick->>Text: note_online offline
    Text->>Text: surfaces removed
    Text-->>Tick: no next change
```

- 数を変えた後に起こす。先に起こすと、変わる前の数を読んだまま次の起こしまで待つことがある。
- 印の出ていない場所からは期限を預けない。通信が終わった後は、状態の印のための tick が 0 になる（要件 4.9）。
- バルーンが隠れたら、その場所の面を片付けて時計も捨てる。次に出たときは 0 番の絵から始まる。

### `onlinemode` の状態

```mermaid
stateDiagram-v2
    [*] --> Follow
    Follow --> Forced: enter
    Forced --> Forced: enter
    Hidden --> Forced: enter
    Follow --> Hidden: leave remembers begun
    Forced --> Hidden: leave remembers begun
    Hidden --> Follow: begun grows
```

`Follow` は通信中だけ、`Forced` はいつも、`Hidden` は出さない。ゴーストごとの値なので、ほかのゴーストと `Status` に届かない（要件 5.5・5.6）。

### 更新の進み具合

```mermaid
sequenceDiagram
    participant Engine as Update engine
    participant Proc as Procedure
    participant Desk as UpdateDesk
    participant Text as Text layer
    participant Ghost as SHIORI
    Engine->>Proc: DownloadBegin
    Proc->>Desk: FileStarted
    Proc->>Ghost: OnDownloadBegin and wait
    Desk->>Text: set_update_progress some
    Note over Proc: next target keeps the last text
    Proc->>Desk: OrderDone
    Desk->>Text: set_update_progress none
```

### 台詞の始まりと SSTP の印

```mermaid
sequenceDiagram
    participant Kanade
    participant Dispatcher
    participant Gate as ScopeGate
    participant Queue as Held queue
    participant State as StatusState
    Kanade->>Dispatcher: StartTalk with meta sstp
    Dispatcher->>Gate: begin_talk
    Gate->>Queue: TalkBegan
    Dispatcher->>Queue: cues of the talk
    Queue->>State: begin_talk
    Queue->>State: apply_cue marks the scope
```

`TalkBegan` は合図と同じ口に積むので、前の台詞の合図の後、次の台詞の合図の前に必ず当たる。前のトークのスレッドは、複製を作る前に合流している（`dispatcher.rs:442`）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 鍵の読みと既定値 | StatusKeys, ResolvedStatusMarks | `read_status_keys`, `ResolvedStatusMarks::resolve` | — |
| 1.2 | 面ごとの上書き | StatusKeys, FaceDefinition | `parse_str`, `for_face` | — |
| 1.3 | 箱の定義の鍵 | StatusKeys, ResolvedStatusMarks | `resolve(model, 箱の大きさ)` | — |
| 1.4 | 座標の 3 形 | StatusKeys, ResolvedStatusMarks | `parse_marker_coord` | — |
| 1.5 | 別名と層の勝ち | StatusKeys | `drop_overridden_aliases` | — |
| 1.6 | 足りない鍵 | StatusKeys, StatusImages | `StatusKeys::missing`, `report_status_keys` | — |
| 1.7 | 読めない値 | StatusKeys, StatusImages | `StatusKeyIssue`, `report_status_keys` | — |
| 1.8 | 50 未満の間隔 | StatusKeys | `StatusIssueReason::BelowMinimum` | — |
| 1.9 | 鍵の無いバルーン | StatusPlan | `StatusPlan::build` が空 | — |
| 2.1 | オンラインの名前の順 | StatusImages | `ONLINE_FAMILY` | — |
| 2.2 | SSTP の名前の順 | StatusImages | `SSTP_FAMILY` | — |
| 2.3 | 書かれた名前 | StatusImages | `marker_chain`, 警告 | — |
| 2.4 | 番号の続く組 | StatusImages | `select_series_names` | — |
| 2.5 | 番号の無い絵 | StatusImages | `select_series_names` | — |
| 2.6 | 大小と拡張子 | StatusImages | `face_digits_of`, `plain_image_rank` | — |
| 2.7 | 箱の絵の探す順 | BoxMarkerImages, ActorStatus | `images_for` | — |
| 2.8 | 絵が無いとき | StatusPlan | 字だけの項目 | — |
| 2.9 | 読めない途中の絵 | StatusImages | `load_online_images` | — |
| 3.1 | 通信中に出す | StatusState, StatusPlan | `online_shown` | 通信 |
| 3.2 | 新しく出たバルーン | ActorStatus | `present_status_marks` | 通信 |
| 3.3 | 終わりで消す | OnlineCounter, StatusState | `OnlineGuard` の drop | 通信 |
| 3.4 | 重なった通信 | OnlineCounter | `snapshot().online` | 通信 |
| 3.5 | 開かない | OnlineBodyDecision | `forced` だけを見る | — |
| 3.6 | 全部のゴースト | StatusPhases | 席ごとの `note_online` | 通信 |
| 4.1 | 連番の切り替え | Reel | `Reel::series`, `view_at` | — |
| 4.2 | 1 枚の動く絵 | PictureLoad, Reel | `load_picture_with_alpha`, `Reel::film` | — |
| 4.3 | 間隔を使わない記録 | StatusImages | 読み込みの記録 | — |
| 4.4 | 連番に混ざった動く絵 | StatusImages | 1 枚読みと記録 | — |
| 4.5 | 静止画 1 枚 | Reel | `Reel::still` | — |
| 4.6 | 回数つき | Reel | `laps` | — |
| 4.7 | 0 番から始める | ActorStatus, Reel | 場所ごとの始まり | — |
| 4.8 | 経過時間で選ぶ | Reel | `view_at(elapsed)` | — |
| 4.9 | 出ない間は起きない | StatusPhases | `StatusPresent::next` が `None` | 通信 |
| 5.1 | `enter` で出す | StatusState | `apply_cue` | onlinemode |
| 5.2 | 本体側を開閉する | OnlineBodyDecision | `settle_online_body` | — |
| 5.3 | 効果を保つ | StatusState | 消去で変えない | onlinemode |
| 5.4 | `leave` | StatusState | `OnlineAsk::HiddenSince` | onlinemode |
| 5.5 | `Status` を変えない | StatusState | 数に触れない | — |
| 5.6 | ほかのゴースト | ActorStatus | ゴーストごとの状態 | — |
| 6.1 | 字を出す | StatusState, StatusPlan | `apply_cue`, `number_of` | — |
| 6.2 | スコープごと | StatusState | `ActorKey` の表 | — |
| 6.3 | 並べ方 | ResolvedStatusMarks | `number_text` | — |
| 6.4 | 数でない値 | ResolvedStatusMarks | `number_text` | — |
| 6.5 | 消す | StatusState | `number_text` が `None` | — |
| 6.6 | 横書きの寄せ | ResolvedStatusMarks, StatusLine | `LinePlacement::EndAtRight` | — |
| 6.7 | 縦書きの寄せ | ResolvedStatusMarks, StatusLine | `LinePlacement::EndAtBottom` | — |
| 6.8 | 保つ・捨てる | StatusState | `set_update_progress` | 更新 |
| 6.9 | 隠れている間 | StatusState, StatusPlan | 覚えて出さない | — |
| 6.10 | 箱へ出す | StatusPlan | `text_place` | — |
| 7.1 | 進み具合を出す | UpdateProgressRoute | `file_started`, `set_update_progress` | 更新 |
| 7.2 | 置き換え | StatusState | `set_update_progress` | 更新 |
| 7.3 | 台本の字を捨てる | StatusState | 使い始めで全スコープ | 更新 |
| 7.4 | 終わりで消す | UpdateProgressRoute | `OrderDone`・`WorkerPanicked` | 更新 |
| 7.5 | 開かない | OnlineBodyDecision | 字の状態を見ない | — |
| 7.6 | 0 件 | UpdateProgressRoute | `DownloadBegin` が来ない | 更新 |
| 7.7 | 途中の台本の字 | StatusState | 後から来た方が勝つ | 更新 |
| 8.1 | 値の口 | SstpShow, TalkBegan | `TalkMeta::sstp` | SSTP |
| 8.2 | 印の絵 | StatusState, StatusPlan | `message_of` | SSTP |
| 8.3 | 字 | StatusState | `message_of` | SSTP |
| 8.4 | 横書きの切り方 | ResolvedStatusMarks, StatusLine | `LinePlacement::StartAtLeft` | — |
| 8.5 | 縦書きの切り方 | ResolvedStatusMarks, StatusLine | `LinePlacement::StartAtTop` | — |
| 8.6 | 改行 | ResolvedStatusMarks | `single_line` | — |
| 8.7 | 消す | StatusState, StatusPlan | `begin_talk`・見えない場所 | SSTP |
| 8.8 | MCP の台本だけ | KanadeSstpAsk | `SstpAsk::mcp_send` | SSTP |
| 8.9 | 決定論のテスト | StatusState | `begin_talk` へ直に渡す | — |
| 9.1 | タグの字 | StatusState, StatusPlan | `apply_cue` | — |
| 9.2 | 印の絵も出す | StatusPlan | 字が在れば絵も出す | — |
| 9.3 | 取り消す | StatusState | `message_of` | — |
| 9.4 | 渡された字が勝つ | StatusState | `message_of` | — |
| 9.5 | SSTP の始まりで捨てる | StatusState | `begin_talk` | SSTP |
| 9.6 | 保つ・捨てる | StatusState | 消去で変えない | — |
| 9.7 | 開かない・スコープごと | StatusState, OnlineBodyDecision | `ActorKey` の表 | — |
| 10.1 | 手前に出す | StatusSurface | `status_child_index` | — |
| 10.2 | 拡大率 | StatusSurface | `StatusGeometry::scale` | — |
| 10.3 | 絵の外を切る | StatusSurface | 面の寸＝絵の寸 | — |
| 10.4 | 面の切り替え | ActorStatus | `set_status_images`・`ResolvedBalloonText` | — |
| 10.5 | 縦書きの原点 | ResolvedStatusMarks | 座標の解きに向きを使わない | — |
| 10.6 | 入力を変えない | StatusSurface | `HitTest::none()` | — |
| 10.7 | 字に数えない | StatusState | `TextLayerState` に入れない | — |
| 10.8 | 写す | DumpLayers | `layers_of` | — |
| 10.9 | `balloonmarker` を除く | DumpLayers | `is_hidden` | — |
| 10.10 | `balloonnum` を除く | DumpLayers | `is_hidden` | — |
| 10.11 | 画面を変えない | DumpLayers | 読むだけ | — |
| 11.1 | 絵の選びの記録 | StatusImages | `debug!` 1 回 | — |
| 11.2 | 出し消しの記録 | StatusPlan, ActorStatus | `StatusCause` | — |
| 11.3 | 知っている命令 | ConsumerRows | 表の 4 行 | — |
| 11.4 | 互換の対応表 | 文書の行 | `compat-architecture.md` §8 | — |
| 11.5 | 網羅台帳 | 文書の行 | `assets.toml`・`sakura-script.toml` | — |
| 11.6 | 説明書 | 文書の行 | `texts.rs`・書庫 | — |
| 11.7 | MCP の差の文書 | 文書の行 | `dump-images-diff-areka.md` | — |
| 12.1 | SSP の測り | 測って決める値 | 最初のタスク | — |
| 12.2 | 違ったときの扱い | 測って決める値 | 「外れたら直す所」 | — |
| 12.3 | 決定論のテスト | Testing Strategy | — | — |
| 12.4 | 検体の答え | Testing Strategy | `status_images_specimen_tests` | — |
| 12.5 | 実機 | Testing Strategy | 最後のタスク | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| StatusKeys | areka-parsers | 鍵の読み | 1.1〜1.8 | `marker.rs` (P0) | Service |
| PictureLoad | areka-emo-atlas | 1 枚か全コマかの読み | 4.2 | `picture.rs`・`animated::read` (P0) | Service |
| StatusImages | areka-emo-present | 絵の選びと読み・鍵の記録 | 1.6, 1.7, 2.1〜2.9, 4.3, 4.4, 11.1 | PictureLoad (P0), `prefix_chain` (P0) | Service |
| ResolvedStatusMarks | areka-emo-text 純粋 | 置き場・書体・字の組み立て | 1.1, 1.3, 1.4, 6.3〜6.7, 8.4〜8.6, 10.5 | StatusKeys (P0) | Service |
| Reel | areka-emo-text 純粋 | 経過時間から絵を選ぶ | 4.1, 4.2, 4.5〜4.8 | dola (P0) | Service |
| StatusState | areka-emo-text 純粋 | 何を出すかの状態 | 3.1, 5, 6, 7, 8, 9 | `SstpShow` (P0) | State |
| StatusPlan | areka-emo-text 純粋 | 場所ごとの今出す物 | 1.9, 2.8, 6.10, 8.2, 9.2, 11.2 | 上の 3 つ (P0) | Service |
| StatusSurface・StatusLine | areka-emo-text COM | 面と 1 行の字 | 6.6, 6.7, 8.4, 8.5, 10.1〜10.3, 10.6 | wintf (P0), `draw.rs` (P0) | Service |
| ActorStatus | areka-emo-text 結線 | 口・同期・期限 | 3.2, 4.7, 5.6, 10.4, 11.2 | 上の全部 (P0) | Service, State |
| OnlineCounter | areka-kanade | 通信の数と知らせ | 3.3, 3.4 | `delivered` (P0) | State, Event |
| SstpShow・TalkBegan | areka-talk ほか | SSTP の値の口 | 8.1 | `begin_talk` (P0) | Event |
| KanadeSstpAsk | areka-kanade | MCP の台本に値を入れる | 8.8 | `SstpAsk` (P0) | Service |
| StatusPhases | areka-runtime | 数の受け渡しと予約 | 3.6, 4.9 | OnlineCounter (P0) | Service |
| OnlineBodyDecision | areka-runtime | 本体側の開閉 | 3.5, 5.2, 7.5, 9.7 | `decide` (P0) | Service, State |
| UpdateProgressRoute | areka | 進み具合の道 | 7.1, 7.4, 7.6 | `UpdateDesk` (P0) | Event |
| ConsumerRows | areka-runtime | 知っている命令 | 11.3 | `CANONICAL_ROWS` (P0) | — |
| DumpLayers | areka | 重ねる面の列 | 10.8〜10.11 | StatusSurface (P0) | Service |

署名は形の約束で、中身は書かない。`pub(crate)` と借用の細部は実装で決めてよい。

### 読み込みの層

#### StatusKeys

| Field | Detail |
|-------|--------|
| Intent | 状態の印の鍵を、書かれた値のまま型にする |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8 |

**Responsibilities & Constraints**
- 既定値は入れない。書かれていない事実を `None` で残し、既定は `ResolvedStatusMarks` が当てる。
- 記録を出さない。読めなかった事実だけを返す。

```rust
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusKeys {
    pub online: MarkerPoint,
    pub online_filename: Option<String>,
    /// 書かれた間隔（ミリ秒・50 以上へ切り上げ済み）。
    pub online_interval_ms: Option<u32>,
    pub sstp: MarkerPoint,
    pub sstp_filename: Option<String>,
    /// `x` は `number.xr` か `number.x`、`y` は `number.y` か `number.yb`。
    pub number: MarkerPoint,
    pub number_font: Font,
    pub message: MarkerPoint,
    pub message_xr: Option<MarkerCoord>,
    pub message_yb: Option<MarkerCoord>,
    pub message_font: Font,
    pub issues: Vec<StatusKeyIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusKeyIssue {
    pub key: &'static str,
    pub value: String,
    pub reason: StatusIssueReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusIssueReason {
    /// 数として読めない・範囲の外（書かれていないものとして扱う）。
    Unusable,
    /// 間隔が 50 未満（50 として扱う）。
    BelowMinimum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StatusMark { Online, Sstp, Number, Message }

/// 座標の足りない印。`partial` は片方だけ書かれていること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingCoord { pub mark: StatusMark, pub keys: Vec<&'static str>, pub partial: bool }

impl StatusKeys {
    pub fn missing(&self) -> Vec<MissingCoord>;
}

pub(super) fn read_status_keys(merged: &BTreeMap<String, String>) -> StatusKeys;
/// 上の層が別名のどちらかを持てば、下の層から両方の名前を除く。
pub(super) fn drop_overridden_aliases(
    base: &mut BTreeMap<String, String>,
    layer: &BTreeMap<String, String>,
);
```

- Preconditions: `drop_overridden_aliases` は、層を重ねる直前に `parse` と `parse_str` の両方から呼ぶ。
- Postconditions: 同じ層に両方の名前が在れば、`number.xr` と `number.y` を先に見る。先の値が読めなければ `Unusable` を積み、もう片方の名前を見る。
- Invariants: 色は 0〜255、字の大きさは 1 以上だけを通す。鍵が 1 つも無い定義は `Default` と等しい。

#### PictureLoad

| Field | Detail |
|-------|--------|
| Intent | 絵 1 枚を、静止画か全コマかを見分けて読む |
| Requirements | 4.2 |

```rust
// 既に在る型（変えない）: Picture { frames: Vec<PictureFrame>, loop_count: LoopCount, shrunk: Vec<Shrunk> }
/// 上限を越えた動く絵と、全コマを読めない動く絵は、`frames` が 1 枚目だけになる。
pub fn load_picture_with_alpha(
    decoder: &impl ElementDecoder,
    path: &Path,
    limits: AnimationLimits,
    alpha: AlphaParams,
) -> Result<Picture, DecodeError>;
```

- `load_picture`（`menu-thumbnail-preview` が作った・透け方は `Full` か左上の色抜きに固定）の引数と答えは変えない。どちらの口も `animated::read` に、使用済みの画素 0・`PackConfig::default()` を渡す。新しい口は `premultiplied: true`（矢印が使う `decode` と同じ、色に α を掛けた読み）で読み、1 枚目と `alpha` から決めた透け方を全コマに当てる。
- 上限の判定と縮める 3 段は今の物をそのまま使う。縮めた理由は `Picture::shrunk` で返り、記録は出ない。`StatusImages` が、絵のパスと理由を `warn!` に残す。
- `max_total_pixels` は `bake` 1 回の合計なので、印では絵 1 枚ごとに 0 から数える。印の絵は小さく、絵ごとの上限で足りる。

#### StatusImages

| Field | Detail |
|-------|--------|
| Intent | 印の絵の名前を選び、乗算済み BGRA の束にする |
| Requirements | 1.6, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.9, 4.3, 4.4, 11.1 |

```rust
pub const ONLINE_FAMILY: SeriesFamily;  // base "online"・scope0 ["onlines", "online"]・scope1 ["onlinek"]
pub const SSTP_FAMILY: SeriesFamily;    // base "sstp_new"・scope0 ["sstp_news", "sstp_new", "sstp"]・scope1 ["sstp_newk"]

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusImages {
    pub online: Option<Arc<OnlineImages>>,
    pub sstp: Option<Arc<MarkerImage>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct OnlineImages {
    /// 番号順（動く絵ならコマの順）。空にならない。
    pub frames: Vec<Arc<MarkerImage>>,
    pub timing: OnlineTiming,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnlineTiming {
    /// 切り替えの間隔は `onlinemarker.interval`（1 枚なら動かない）。
    Series,
    /// 絵の中の時間割り（0 番のコマから・ファイルの値のまま）。
    Film { delays_ms: Vec<u32>, laps: Option<NonZeroU32> },
}

/// 箱 1 つの印の絵（今の矢印の束に状態の印を添える）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxMarkerImages { pub arrows: MarkerPair, pub status: StatusImages }

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeriesNames { pub prefix: String, pub explicit: bool, pub files: Vec<String> }

/// 0 番の絵がある最初の名前を採り、0 番から途切れる手前までを返す（純粋）。
pub(crate) fn select_series_names<S: AsRef<str>>(names: &[S], chain: &MarkerChain) -> Option<SeriesNames>;

/// 名前の鍵ごとに 1 回だけ呼ぶ（読み込みの時だけ）。
pub fn resolve_status_images(
    dirs: &[&Path],
    scope: u32,
    keys: &StatusKeys,
    decoder: &impl ElementDecoder,
    alpha: AlphaParams,
    asset: AssetColorSpace,
) -> StatusImages;

/// 読めない値と足りない座標を記録する。`source` はバルーンのフォルダか箱の名前。
pub fn report_status_keys<'a>(source: &str, scope: Option<u32>, models: impl Iterator<Item = &'a BalloonModel>);
```

**Implementation Notes**
- Integration: 連鎖は `marker_chain`、番号の判定は `face_digits_of`、番号の無い名前は `select_single_marker_name` を使う。1 枚の読みは矢印と同じ `Normalizer` を通す。動く絵は `load_picture_with_alpha` に同じ `AlphaParams` を渡し、返ったコマにはもう当てない。`FaceDefinition` は `status` を持ち、同じ名前の鍵の面どうしで束を共有する。
- Validation: 記録は次の水準で出す。採った名前・枚数・フォルダは `debug!` を 1 回。書かれた名前の絵が無い・途中の絵が読めない・値が読めないは `warn!`。`onlinemarker.interval` を使わない・動く絵が連番に混ざったは `info!`。座標が片方だけは `warn!`、両方無いは `debug!` とし、足りない鍵の名前を載せる。どれもスコープ（箱は箱の名前）につき 1 回にする。
- Risks: 連番の絵を起動時に全部読む。`bottle` は 16 枚を 2 スコープ分読むので、起動の時間への影響を Windows で測る。

### 文字の層（純粋）

#### ResolvedStatusMarks

| Field | Detail |
|-------|--------|
| Intent | 鍵と絵の大きさから、置き場と書体を解く |
| Requirements | 1.1, 1.3, 1.4, 6.3, 6.4, 6.5, 6.6, 6.7, 8.4, 8.5, 8.6, 10.5 |

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStatusMarks {
    pub online: Option<(i64, i64)>,
    pub online_interval: TimeSpan,
    pub sstp: Option<(i64, i64)>,
    pub number: Option<LineSpec>,
    pub message: Option<LineSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineSpec { pub font: Arc<LineFont>, pub placement: LinePlacement, pub mode: WritingMode }

#[derive(Debug, Clone, PartialEq)]
pub struct LineFont { pub names: Vec<String>, pub height: f32, pub color: (u8, u8, u8) }

/// 1 行の置き方（どれもバルーンの絵の左上を原点とする image px）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePlacement {
    /// 横書きの進み具合: 右端をそろえ、左へ伸びる。
    EndAtRight { right: i64, top: i64 },
    /// 縦書きの進み具合: 列の右端と下端をそろえ、上へ伸びる。
    EndAtBottom { column_right: i64, bottom: i64 },
    /// 横書きの送り主: 左端から書き、`clip_right` で切る。
    StartAtLeft { left: i64, top: i64, clip_right: i64 },
    /// 縦書きの送り主: 上端から書き、`clip_bottom` で切る。
    StartAtTop { column_left: i64, top: i64, clip_bottom: i64 },
}

impl ResolvedStatusMarks {
    pub fn resolve(model: &BalloonModel, extent: (u32, u32), mode: WritingMode) -> Self;
}

/// `名前 現在/最大`。3 つとも空なら `None`（消す）。
pub fn number_text(name: Option<&str>, current: Option<&str>, max: Option<&str>) -> Option<String>;
/// CRLF・LF・CR のひと続きを空白 1 つにする。
pub fn single_line(text: &str) -> String;
```

- `ResolvedBalloonText` に欄 `status: Arc<ResolvedStatusMarks>` を足す。普通のバルーンと箱が同じ `resolve_with_background` を通るので、箱は箱の大きさで解ける。面が替わると値が変わり、今の再追従が拾う。
- 座標を解く式は `scroll_marker.rs` の `coord` と同じで、`i64` で計算する。この関数を `pub(crate)` にして使う。
- 座標の足りない印は `None` になる。SSP に既定の置き場が在ると分かったら、`resolve` の `None` の枝だけを直す。
- 縦書きの `sstpmessage.x` は列の左端、`number.xr` は列の右端とする【仮定】。列の幅は字の大きさとする。

#### Reel

| Field | Detail |
|-------|--------|
| Intent | 経過時間から、出すべき絵と次の切り替えを答える |
| Requirements | 4.1, 4.2, 4.5, 4.6, 4.7, 4.8 |

```rust
pub const MIN_FRAME: TimeSpan; // 50 ミリ秒
pub const DEFAULT_INTERVAL: TimeSpan; // 500 ミリ秒

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reel { /* 絵ごとの長さと回数（非公開） */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReelView {
    pub index: usize,
    /// 次に絵が替わる経過時間。`None` は、もう替わらない。
    pub next: Option<TimeSpan>,
}

impl Reel {
    pub fn still() -> Self;
    pub fn series(count: usize, interval: TimeSpan) -> Self;
    pub fn film(delays_ms: &[u32], laps: Option<NonZeroU32>) -> Self;
    pub fn of(images: &OnlineImages, interval: TimeSpan) -> Self;
    pub fn view_at(&self, elapsed: TimeSpan) -> ReelView;
}
```

- Preconditions: `count` と `delays_ms` は 1 以上の長さ。0 なら `still` と同じに扱う。
- Postconditions: `next` は必ず `elapsed` より後になる。回数つきは、最後の周が終われば最後のコマで止まり `next` は `None` になる。
- Invariants: 答えは引数だけで決まる。各コマは `MIN_FRAME` 以上なので、待ち 0 のコマも飛ばさず 50 ミリ秒出す。バルーンの面の動く絵（待ち 0 のコマを飛ばす）とは、ここだけ違う（要件 4.2）。

#### StatusState

| Field | Detail |
|-------|--------|
| Intent | 通信・タグ・更新・SSTP から、スコープごとに出す字と印を決める |
| Requirements | 3.1, 5.1, 5.3, 5.4, 5.5, 6.1, 6.2, 6.8, 6.9, 7.2, 7.3, 7.7, 8.2, 8.3, 8.7, 8.9, 9.1, 9.3, 9.4, 9.5, 9.6, 9.7, 10.7 |

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnlineSeen { pub online: bool, pub begun: u64 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum OnlineAsk { #[default] Follow, Forced, HiddenSince(u64) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateProgress { pub file: String, pub number: usize, pub total: usize }

#[derive(Debug, Default)]
pub struct StatusState { /* 非公開 */ }

impl StatusState {
    pub fn note_online(&mut self, seen: OnlineSeen);
    /// 4 つのタグを当て、SSTP の台詞の間は合図の actor を印の対象に足す。ほかは何もしない。
    pub fn apply_cue(&mut self, cue: &TalkCue);
    pub fn begin_talk(&mut self, sstp: Option<SstpShow>);
    /// `Some` は次のファイル、`None` は更新の終わり。
    pub fn set_update_progress(&mut self, progress: Option<&UpdateProgress>);
    pub fn online_shown(&self) -> bool;
    pub fn online_forced(&self) -> bool;
    pub fn number_of(&self, actor: &ActorKey) -> Option<&str>;
    /// SSTP の印の面に出す 1 行。`Some` なら印の絵も出す。
    pub fn message_of(&self, actor: &ActorKey) -> Option<String>;
}
```

##### State Management

- **オンライン**: `online_shown` は、`Forced` なら真、`HiddenSince(n)` なら `online && begun > n`、`Follow` なら `online`。
- **進み具合の字**: スコープごとに「字と出どころ（台本か更新）」を 1 つ持つ。更新が使い始めたら全スコープの字を捨てる。終わりには、出どころが更新の字だけを消す。更新の途中に台本が出した字は、次のファイルが始まるまで勝ち、次のファイルが無ければ更新の後も残る。
- **SSTP**: 台詞の値と、対象のスコープの集合（始めはスコープ 0 だけ）を 1 つ持つ。`begin_talk` のたびに入れ替える。`Some` で始まったら、`visible` の真偽によらずタグの字を全スコープで捨てる。
- **`message_of` の順**: 対象のスコープでは次の表のとおりにする。対象でないスコープと、SSTP でない台詞では、タグの字だけを出す。渡された文字列が空なら、渡されなかったのと同じに扱う。

  | 渡された文字列 | `visible` が真 | `visible` が偽（`nodescript`） |
  | ---- | ---- | ---- |
  | 在る | 渡された文字列 | 何も出さない（要件 9.4 のとおり、タグの字も出さない） |
  | 無い | タグの字 → 無ければ `from 送り主` | タグの字 → 無ければ何も出さない |

- **並行**: UI スレッドだけが触る。時刻を持たない `begin_talk` も、列の中で合図との順を守る。
- **消さない物**: `Clear`・`ClearAll` は何も変えない。ゴーストの終了で、持ち主の `TextLayerRuntime` ごと無くなる。

#### StatusPlan

| Field | Detail |
|-------|--------|
| Intent | 見えている場所ごとに、3 枚の面へ描く物を決める |
| Requirements | 1.9, 2.8, 3.1, 6.9, 6.10, 7.5, 8.2, 8.7, 9.2, 11.2 |

```rust
/// 手前から順（窓の子の並び・`dump_balloon` は逆から重ねる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StatusKind { Sstp, Number, Online }

/// 今見えている場所 1 つ。
pub struct PlaceView<'a> {
    pub key: &'a PlaceKey,
    pub marks: &'a ResolvedStatusMarks,
    pub images: StatusImages,
    /// 印が出ていれば、始まりからの経過（出ていなければ 0）。
    pub online_elapsed: TimeSpan,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatusItem {
    Image { at: (i64, i64), image: Arc<MarkerImage> },
    Line { text: String, spec: LineSpec },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusCause { Online, OnlineMode, Script, Update, Sstp, MarkerTag, PlaceHidden, Ended }

#[derive(Debug, Default, PartialEq)]
pub struct StatusPlan {
    pub wants: BTreeMap<(PlaceKey, StatusKind), (Vec<StatusItem>, StatusCause)>,
    /// 全部の場所で最も早い、次の切り替えまでの残り。
    pub next: Option<TimeSpan>,
}

impl StatusPlan {
    pub fn build(
        state: &StatusState,
        places: &[PlaceView<'_>],
        text_place: impl Fn(&ActorKey) -> PlaceKey,
    ) -> StatusPlan;
}
```

- `places` に載せるのは見えている場所だけである。隠れた場所の印は計画に現れず、面は片付く。
- オンラインの印は `places` の全部に出す。進み具合と SSTP は `text_place` が答えた 1 つの場所に出す。
- `text_place` の答え: スコープの行き先が箱で、その箱が今出ていればその箱、そうでなければ普通のバルーン。普通のバルーンが見えていなければ、字は覚えたまま出ない。
- SSTP の台詞の途中で隠れたバルーンが、同じ台詞の間にもう 1 度出たら、印と字も出る（要件 8.2 の条件がまた成り立つ）。
- 出す項目が 1 つも無い種類は `wants` に載せない。

### 文字の層（COM と結線）

#### StatusSurface・StatusLine

| Field | Detail |
|-------|--------|
| Intent | 当たりを持たない面 1 枚へ、絵と 1 行の字を描く |
| Requirements | 6.6, 6.7, 8.4, 8.5, 10.1, 10.2, 10.3, 10.6 |

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatusGeometry {
    pub window: Entity,
    /// 直前に挿す相手（普通のバルーンは差し込み口・箱は箱の文字の面）。
    pub anchor: Entity,
    pub size: (u32, u32),
    pub offset: (f32, f32),
    pub scale: f32,
    pub compose: ComposeMode,
}

/// 描く道具（面をまたいで 1 組・装置が替わったら面と一緒に捨てる）。
pub struct StatusPainter { /* D2D の文脈・DirectWrite・FontCatalog・印の絵のビットマップ */ }
impl StatusPainter { pub fn new(core: &GraphicsCore) -> Result<Self, TextLayerError>; }

pub struct StatusSurface { /* 持ち主・寸法・節・最後に描いた項目 */ }
impl StatusSurface {
    pub fn attach(world: &mut World, geometry: StatusGeometry, child_index: usize) -> Result<Self, TextLayerError>;
    pub fn matches(&self, geometry: &StatusGeometry) -> bool;
    pub fn is_drawn(&self, items: &[StatusItem]) -> bool;
    pub fn draw(&mut self, world: &mut World, painter: &mut StatusPainter, items: &[StatusItem]) -> Result<(), TextLayerError>;
    pub fn owner(&self) -> Entity;
    pub fn size(&self) -> (u32, u32);
    /// 描いた節が 1 つ以上在るか（無い面には wintf が描画面を作らず、読み戻しは来ない）。
    pub fn has_nodes(&self) -> bool;
    pub fn begin_read_back(&self, world: &World) -> Result<Option<PendingReadBack>, TextLayerError>;
    /// 持ち主が既に居なければ（親の窓が先に消えた）何もせず、警告も出さない。
    pub fn despawn(self, world: &mut World);
}

/// 1 行を焼いた絵と、置く物理 px の左上。切られて何も残らなければ `None`。
pub(crate) fn bake_status_line(
    painter: &mut StatusPainter,
    text: &str,
    spec: &LineSpec,
    scale: &ScaleContract,
    compose: ComposeMode,
) -> Result<Option<(ID2D1Bitmap1, (f32, f32))>, TextLayerError>;

// draw.rs
impl ResolvedFont { pub(crate) fn plain(names: &[String], height: f32, color: (u8, u8, u8)) -> ResolvedFont; }
// viewbox_draw_record.rs（bake_tile の字の描きを切り出す）
pub(crate) fn draw_line_text(/* DC・工場・的・行・原点・筆・変換・合成の色空間 */) -> Result<(), TextLayerError>;
```

**Responsibilities & Constraints**
- 面の寸は `image_limit × 拡大率` で、位置は `box_origin × 拡大率`。矢印の面と同じ式なので、絵（箱なら箱とシェルの重なり）の外は切れる。
- 持ち主と節は `HitTest::none()` のままにする。
- 1 行の字は、行の長さを `GetMetrics` で測り、`LinePlacement` から始まりを求める。切り取りは、焼く絵の寸を `clip_right`・`clip_bottom` までにして行う。
- 切られて何も残らない字、絵の外に全部出る絵と字、上限を越えた絵には節を作らない。節の無い面も「描いた」と覚え、項目か寸法が替わるまで試し直さない。
- 窓の子の位置は「自分より奥に来る物のうち、最も手前の物の直前」に決める。矢印の `marker_child_index` も同じ関数を通し、状態の印の面が在れば、その手前に入る。`box_child_index` は、手前の箱が持つ状態の印の面も数える。
- `anchor` か寸法が前と違えば、面を片付けて作り直す。文字の面が作り直された箱でも、並びが崩れない。

**Implementation Notes**
- Integration: 絵のビットマップは `marker_bitmap` で作り、`Arc` の番地で覚える。絵が替わるだけのときは、節を作り直さず中身だけを差し替える。計画から消えた絵のビットマップは捨てる。
- Validation: 上限（`over_surface_limit`）を越える寸は描かず、同じ寸法と項目の間は記録を 1 回にする。
- Risks: 面は場所ごとに最大 3 枚増える。出ている間だけ持つ。

#### ActorStatus

| Field | Detail |
|-------|--------|
| Intent | `TextLayerRuntime` の口を持ち、計画を面へ写す |
| Requirements | 2.7, 3.2, 4.7, 5.6, 10.4, 11.2 |

```rust
/// 段の答え。`next` は次に絵が替わる時刻（無ければ起こさない）。
pub struct StatusPresent { pub next: Option<TimePoint>, pub result: Result<(), TextLayerError> }

pub fn present_status_marks(runtime: &mut TextLayerRuntime, world: &mut World, frame_now: TimePoint) -> StatusPresent;

impl TextLayerRuntime {
    pub fn set_status_images(&mut self, actor: ActorKey, images: StatusImages);
    pub fn note_online(&mut self, seen: OnlineSeen);
    pub fn set_update_progress(&mut self, progress: Option<&UpdateProgress>);
    pub fn online_forced(&self) -> bool;
    /// 今の面が箱を持つか（`balloon_shown_glyphs` と同じ判定）。
    pub fn surface_has_boxes(&self, surface: Option<u32>) -> bool;
    /// 前に呼んだ後で「スコープ 0 以外の箱に字が出ているか」が替わったか（答えると、今の値を覚える）。
    pub fn take_box_text_change(&mut self) -> bool;
    /// 普通のバルーンに出ている状態の印の面（奥から順・節の無い面も含む）。
    pub fn status_surfaces(&self, actor: &ActorKey) -> impl Iterator<Item = (StatusKind, &StatusSurface)>;
}
```

- 見えている場所: 普通のバルーンは差し込み口の `Visual::is_visible` が真の場所。箱は `box_still_shown` が真で、箱の文字の面が在る場所。
- 箱の絵は、箱の束 → スコープのバルーンの束の順に、種類ごとに選ぶ（`marker_images` と同じ決まり）。
- 始まりの時刻は場所ごとに持つ。捨てるのは、印が出なくなった・場所が隠れた・絵の束が替わった・actor を忘れたときだけである。面を作り直しても捨てない。
- **装置の作り直し**: 段の頭で `GraphicsCore` の変化の時刻を見て、前と違えば状態の印の面を全部片付け、`StatusPainter` と失敗の覚えを捨てる。装置が有効なら同じフレームで全部を描き直し、無効なら有効になったフレームで描く。オンラインの印は、始まりからの経過のまま続きの絵を出す。
  - 変化の時刻は `status` の自分の欄に控える。`runtime.seen_graphics` は、先に走る `present_frame` が書き換える（`actor_present.rs:180-197`）ので使わない。控え方は `drop_renders_after_device_change` と同じにする。初めての回は控えるだけで、控えるときに変化の時刻を 1 つ進める。
  - `StatusPainter::new` は、装置が有効なことを確かめてから `present::with_graphics_core`（`actor_present.rs:215-229`）を通して呼ぶ。`resource_scope` を直に使うと、道具を作っただけで変化の印が立ち、捨てて作り直すことをくり返す。
  - この作り直しは「出し始めた」「消した」の記録に数えない。捨てた枚数を `debug!` に 1 回残す。
- `forget_actor` は、その actor の状態の印の面も片付ける。親の窓が先に消えていれば、面の entity も居ないので、覚えだけを捨てる。
- 何も出さず、面も道具も持たないときは、最初の比べだけで戻る。
- 失敗した面は、寸法・項目・装置が変わるまで試し直さない。装置が無いだけの失敗は次のフレームで試し直す。1 つの面の失敗は、ほかの面と文字を止めない。
- 出し始めと消えた時だけ、スコープ・場所・種類・`StatusCause` を `debug!` に残す。

### 運行と台詞の口

#### OnlineCounter

| Field | Detail |
|-------|--------|
| Intent | 通信の数に、始まりの回数と起こしを足す |
| Requirements | 3.3, 3.4, 5.5 |

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnlineSnapshot { pub online: bool, pub begun: u64 }

impl OnlineCounter {
    pub const fn new() -> Self;
    pub fn begin(&'static self, what: &'static str) -> OnlineGuard; // 既存
    pub fn is_online(&self) -> bool;                                // 既存
    pub fn snapshot(&self) -> OnlineSnapshot;
}
```

##### Event Contract
- Published events: 数を足した後と引いた後に `areka_actor::delivered()` を 1 回ずつ呼ぶ。
- Ordering / delivery guarantees: `begin` は回数を先に、数を後に足す。読み手がその間を読んでも、次の起こしで正しい値を読む。呼ばれ口が無い（テスト）なら何も起きない。

#### SstpShow・TalkBegan

| Field | Detail |
|-------|--------|
| Intent | 台詞ごとの SSTP の表示の値を、文字の層まで運ぶ |
| Requirements | 8.1, 8.7, 9.5 |

```rust
// areka-talk
/// SSTP で届いた台詞の画面の表示。`TalkMeta::sstp` が `None` なら SSTP でない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SstpShow {
    /// 送り主の名前（`from ` を付けない）。
    pub sender: String,
    /// マーカーの文字列（省ける）。
    pub marker: Option<String>,
    /// SSTP の表示を出すか（`Option: nodescript` なら偽）。
    pub visible: bool,
}
// TalkMeta に足す欄: pub sstp: Option<SstpShow>

// areka-emo-text（sink.rs）
// TextMsg::TalkBegan(Option<SstpShow>)
#[derive(Clone)]
pub struct TextTalkLine { /* UiSender<TextMsg> */ }
impl TextTalkLine { pub fn began(&self, sstp: Option<SstpShow>); }
impl EmoTextSink { pub fn talk_line(&self) -> TextTalkLine; }

// areka-runtime（scope_cue.rs）
impl ScopeGate { pub fn for_text(sink: EmoTextSink) -> Self; }
```

- Trigger: `ScopeGate::for_text` で包んだ受け口の `begin_talk`。複製のたびに 1 回で、最初の合図より前に積まれる。
- Payload: SSTP でない台詞も `None` で送る。前の SSTP の印を消すためである。
- 並行の流れ（`parallel_sinks`）の始まりは `begin_flow` で届き、`TalkBegan` を送らない。包みは今の `ScopeGate::new` のままにするので、流れが SSTP の印を消すことは無い。
- `TextTalkLine` は `EmoTextSink` の複製でない。複製の `Drop` が送る「トークの終わり」を増やさない。
- `sstp-receive` は、SSTP の受信で `SstpAsk` を作る所で `SstpShow` を埋める。文字の層と結線は変えずに済む。

#### KanadeSstpAsk

`SstpAsk` と `Waiting` に欄 `show: Option<SstpShow>` を足し、始めるトークの `meta.sstp` へ書く（要件 8.8）。`mcp_send` は `Some(SstpShow { sender: "MCP (local)", marker: None, visible: true })` を入れる。名前は定数 `MCP_SENDER_LABEL` に置く。`mcp_notify` と `post` は `None` にする。`Waiting` を組む本番の所はほかに 2 つ在り（`host_complete.rs:103`・`other_ghost.rs:97`）、どちらも SHIORI の返事の台本なので `None` を書く。`begin_talk` へ届く値は、翻訳へ預けた後も付帯情報として変わらない。

### 結線の層

#### StatusPhases

`frame/status_marks.rs` に置く（要件 3.6・4.9）。

```rust
/// 進める相の頭で、台本の合図を当てる前に呼ぶ。
pub(super) fn feed_online(runtime: &mut TextLayerRuntime, online: &OnlineCounter);
/// 文字の相で `present_frame` の後に呼ぶ。次の切り替えの時刻に予約を置く。
pub(super) fn run_status_marks(runtime: &mut TextLayerRuntime, world: &mut World, frame_now: TimePoint);
```

- **箱の変化の起こし**: 可視性の相は提示より前に走るので、箱に字が出た・消えたことを次の tick まで知らない。文字の相は `present_frame` の後に毎回 `take_box_text_change` を呼び、答えが真で `online_forced` も真なら `TickWaker::wake` を 1 回呼ぶ。
  - 起こしが続くことは無い。起こすのは値が替わったフレームだけで、呼ぶたびに今の値を覚える。次の tick で本体側を開け閉めしても、ほかのスコープの箱の字は替わらない（`hide_reaches_boxes` の `OnlineMode` は偽）ので、値はもう動かない。
  - `forced` が偽のフレームでも値は覚える。`enter` の後に、古い値との差で余分に起こさない。
- `RuntimeWiring::online` の既定は `&online::PROCESS`。テストは自分の数へ差し替える。
- 合図より先に数を渡すので、同じフレームの `\![leave,onlinemode]` は今の始まりの回数を覚える。
- 失敗は `error!` を残し、次の画面更新を予約する（`present_frame` の失敗と同じ扱い）。

#### OnlineBodyDecision

| Field | Detail |
|-------|--------|
| Intent | `\![enter,onlinemode]` の間、字の無い本体側を開いて閉じる |
| Requirements | 3.5, 5.2, 7.5, 9.7 |

```rust
/// 本フレームの観測。文字の層を借りられなければ `None`（何も変えない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OnlineBodyObservation { pub forced: bool, pub face_has_boxes: bool }

pub(super) fn observe(runtime: Option<&TextLayerRuntime>, presenter: &EmoPresenter) -> Option<OnlineBodyObservation>;

/// `decide` の頭: 本制御の外から隠された印を立て、次のトークの始まりと `forced` の立ち直しで解く。
pub(super) fn note_online_body(state: &mut BalloonVisibilityState, obs: &VisibilityObservations);

/// 字が 0 になった本体側を、開いておくべき間は `cleared` から外す（`decide_content` の直後）。
pub(super) fn keep_online_body(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    broken: &[u32],
    content: &mut ContentDecisions,
    logs: &mut Vec<VisibilityLogEvent>,
);

/// 発行する `Show` の契機。`settle_online_body` が開けたスコープ 0 なら `OnlineMode`、ほかは `Content`。
pub(super) fn show_trigger(state: &BalloonVisibilityState, scope: u32) -> VisibilityTrigger;

/// 本フレームの発行を全部重ねた後の姿で、開くか閉じるかを決める（`decide` の最後）。
pub(super) fn settle_online_body(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    after: &dyn Fn(u32) -> ScopeAfter,
    logs: &mut Vec<VisibilityLogEvent>,
) -> Option<VisibilityAction>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScopeAfter { pub window: bool, pub boxes: bool }
```

**規則**: 「開いておく」は、次の 4 つが全部成り立つこと。

1. `forced` が真。
2. 本体側の今の面が箱を持たない。
3. スコープ 0 以外に、窓が見えているか、箱に字が出ているスコープが在る（本フレームの発行を重ねた後の姿）。
4. 本体側が、`\b[-1]` など本制御の外から隠された後でない。前のフレームで見えていた（または本制御が開けた）のに、今の観測で隠れていれば印を立てる。印は、次のトークの始まりか `forced` の立ち直しで解く。

本制御が開けた物かどうかは、状態の欄 `online_opened` で覚える。開けたときと、`\c` の隠しを止めたときに立てる。本体側の字が増えたとき、隠れたとき、バルーンを差し替えたときに下ろす。

| 場面 | 答え |
| ---- | ---- |
| 本体側の字が増えて見えている | 触らない。今の規則に任せる |
| 隠れていて、開いておく | `Show { scope: 0 }`。契機 `OnlineMode`（記録の語 `online_mode`） |
| `\c` で本体側の字が 0 になり、開いておく | 隠さない（`cleared` から外す） |
| 本制御が開けた物で、開いておかない | 隠す。`leave`・箱を持つ面への切り替え・ほかが全部閉じたときがこれに当たる |
| 時間切れ・利用者の中断 | 今の規則が、見えている全部を一緒に隠す。ほかが見えないので開き直さない |
| 表示の発行が実らない | 印 4 を立て、毎フレーム試し直さない |

- `hide_reaches_boxes` の `OnlineMode` は偽にする。窓だけを隠し、箱の字には触れない。
- 開けたら `prev_visible` を真、隠したら偽にする。今の段と同じ書き方なので、自分の発行が「外からの変化」に化けない。
- 時間切れの計測は変えない。開いた本体側は見えているスコープとして、一緒に隠される。
- 条件 3 の箱の字は、直前の提示の写し（`shown_boxes`）で読む。写しが替わったら [StatusPhases](#statusphases) が次の tick を起こすので、開け閉めは 1 tick 遅れで追い付く。
- **発行の失敗の記録**: 今の `issue_show` は、契機を `content` に固定して記録する（`balloon_visibility_phase.rs:749-778`）。`issue_show` に引数 `trigger` を足し、呼び手が `show_trigger` の答えを渡す。`online_opened` は、開けたフレームで立ち、本体側の字が増えたら下りるので、2 つの契機を取り違えない。`VisibilityAction::Show` の形は変えない。変えると、発行を組む既存のテストを全部直すことになる。
- `balloon_visibility_phase.rs`（973 行）に足すのは、観測の欄の 1 行・取り込み・`issue_show` の引数で、10 行ほどである。1,000 行を越えない。

#### UpdateProgressRoute

| Field | Detail |
|-------|--------|
| Intent | 今ダウンロードを始めたファイルを、依頼の席の本体側へ出す |
| Requirements | 7.1, 7.2, 7.4, 7.6 |

```rust
// procedure.rs
trait UpdatePorts {
    /// ファイルのダウンロードが始まった（`index` は 0 から・イベントより先に呼ぶ）。既定は何もしない。
    fn file_started(&self, _file: &str, _index: usize, _total: usize) {}
}
// worker.rs: DeskAsk::FileStarted { file: String, index: usize, total: usize }
// desk.rs: UpdateDesk に足す欄。依頼を渡せたときに `UpdateOrder::ghost_dir` を控える
// order_ghost_dir: Option<PathBuf>
// progress_show.rs
/// 席の今のゴーストが、依頼を受けたゴーストか（フォルダで比べる・`reload_folder` と同じ比べ方）。
pub(super) fn is_order_ghost(world: &World, seat: GhostSeatId, order_ghost_dir: &Path) -> bool;
pub(super) fn show(world: &mut World, seat: Option<GhostSeatId>, progress: Option<&UpdateProgress>);
```

##### Event Contract
- 送る側: `observe` の閉包が `Progress::DownloadBegin` を見たら、SHIORI へのイベントより先に `file_started` を呼ぶ。返事は待たない。
- 受ける側: `FileStarted` は、`order_seat` の席の今のゴーストのフォルダ（`GhostSeats::get(seat).ghost_dir()`）が `order_ghost_dir` と同じときだけ、文字の層へ `number = index + 1` で渡す。`OrderDone` と `WorkerPanicked` は、預かった次の依頼を始める前に `None` を渡す。
- 席が降りた・切り替わった: 違うゴーストに替わっていれば、`FileStarted` を `debug!` で捨てる。更新の途中でも台本の `\![change,ghost,…]` は受け付けられ、席の番号は変わらない（`crates/areka-session/src/ghost_switch_entry.rs:145`）ので、席だけでは見分けられない。替わった先のゴーストには何も出ず、その台本の字も捨てない。文字の層が無いときも `debug!` で捨てる。
- `None` は、フォルダを比べずに渡す。別のゴーストの層には更新の字が無いので、何も起きない。
- 同じゴーストを読み直したときはフォルダが同じなので、次のファイルから進み具合がまた出る。更新を起こしたゴーストのままだからである（要件 7.1）。
- 送る側は、イベントを送れなくなった後（`procedure.rs` の `closed`）も `file_started` を呼び続ける。`closed` は、SHIORI との往復が失敗しただけでも真になる（`worker.rs:185-192`）。そこで止めると、ゴーストが居るのに古いファイル名のまま動かず、要件 7.2 に反する。替わったゴーストへ出さないことは、上のフォルダの比べで守る。
- 1 回の依頼に対象が 3 つまで在る。対象の間では何も送らないので、前の字が残る（要件 7.4）。総数は対象ごとの数である。

#### DumpLayers

| Field | Detail |
|-------|--------|
| Intent | 背景に重ねる面を、画面と同じ順の列にする |
| Requirements | 10.8, 10.9, 10.10, 10.11 |

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LayerKind { Text, Status(StatusKind), Arrows }

/// `hide` で除く層か（純粋）。
pub(super) fn is_hidden(kind: LayerKind, hide: &[HideItem]) -> bool;

/// 積めた写しの列（奥から順）。節の無い印の面は飛ばす。
/// 節が在ってまだ合成されていない面が在るときだけ `Ok(None)`。
pub(super) fn layers_of(
    world: &World,
    runtime: &TextLayerRuntime,
    view: &TextSlotView,
    actor: &ActorKey,
    hide: &[HideItem],
) -> Result<Option<Vec<PendingLayer>>, String>;
```

- 並びは 文字 → オンライン → 進み具合 → SSTP → 矢印。`BalloonMarker` は `Status(Sstp)`、`BalloonNum` は `Status(Number)` を除く。
- 文字の面が無くても、状態の印の面が在れば重ねる。どちらも無ければ、今と同じく背景だけで答える。
- `has_nodes` が偽の面は、読み戻しを積まずに飛ばす（今の矢印の除き方と同じ・`dump_balloon.rs:102-109`）。節の無い面の読み戻しは `Ok(None)` のまま変わらず、待つ側に期限が無い（`crates/areka/src/mcp/mod.rs:152-196`）ので、飛ばさないと答えが返らず tick も止まらない。文字の面は今の扱いを変えない。
- 隠れているバルーンを撮ると、最後の絵と字だけが写り、状態の印は写らない。隠れた場所の面は片付いていて、要件 10.8 の「出ている」印に当たらない。隠れると矢印が写らないのと同じである。差の文書の行にも書く（要件 11.7）。
- 画面の面を読むだけで、状態も節も変えない。答えの文は今のままにする。

#### ConsumerRows

`CANONICAL_ROWS` に 4 行を足し、担当は `TextLayer` にする（要件 11.3）。文字の層は一致の検査で「13 の受け口の外」に数えられるので、`consumer_ledger_agreement_tests.rs` の数は変わらない。`consumer_ledger_tests.rs:412-416` の「`onlinemode` に担当が無い」は「`TextLayer` が担当する」に直す。引数の読み方は次のとおりにする。

- `\![set,balloonnum,…]` は第 2〜第 4 引数を名前・現在の数・最大数と読み、余りは捨てる。
- `\![set,balloonmarker,…]` は第 2 引数だけを読む。
- 空の引数は省かれたのと同じに扱う。

## 測って決める値

どれもこのセッションでは測っていない（未確認）。実装の最初のタスクで、開発者の許しを得て SSP で測る。仮の答えのまま骨組みを作っても、直す所は 1 か所ずつに閉じる。

| 要件 12.1 | 測る事 | 仮の答え | 外れたら直す所 |
| ---- | ---- | ---- | ---- |
| ⑴ | 座標が無いときの置き場 | 出さない | `ResolvedStatusMarks::resolve` の `None` の枝と、要件 1.6 |
| ⑵ | 進み具合の並べ方 | `名前 現在/最大` | `number_text`。名前と数が別の場所に出るなら、`LineSpec` を 2 つにする |
| ⑶ | オンラインの印の出るスコープ | 見えている全部 | `StatusPlan::build` の 1 つの条件。通信だけでバルーンが開くなら、`OnlineBodyObservation::forced` に通信中を足す |
| ⑷ | `balloonmarker` だけで絵が出るか | 出る | `StatusPlan::build` の SSTP の絵の条件 |
| ⑸ | `sstpmessage.xr` が無いときの切れる位置 | 絵の右端 | `resolve` の `clip_right`。省略記号が付くなら `bake_status_line` に足す |
| ⑹ | 縦書きの置き場 | 進み具合は列の右端と下端、送り主は列の左端と上端 | `LinePlacement` を選ぶ枝 |
| ⑺ | SSP が `.webp` の印を読むか | 不明 | 互換の対応表の書き方だけ |
| ⑻ | `sstp.png` と `sstp_new.png` | `sstp_new` | `SSTP_FAMILY` の並び |
| ⑼ | 50 未満の間隔 | 50 として扱う | `read_status_keys` の 1 行 |
| ⑽ | SSTP の印の出るスコープ | スコープ 0 と、合図の在ったスコープ | `StatusState` の対象の集合の始めの値と足し方 |

Windows でだけ確かめる物は、ほかに 3 つ在る。どれも最初の測りでなく、作った後に確かめる。

| 確かめる事 | 見込み | 外れたら直す所 |
| ---- | ---- | ---- |
| 印が動いている間の CPU と、消えた後に tick が止まること | 500 ミリ秒の間隔なら毎秒 2 回の tick | 面の寸を印の大きさに縮める（`StatusGeometry` の寸と位置） |
| `F16` の合成で字と絵の色が台詞とそろうこと | 同じ関数を通すのでそろう | `draw_line_text` の呼び方 |
| 連番の読みで起動が延びないこと | 小さい絵なので影響は小さい | スコープをまたいで束を共有する |

**骨組みが変わる値は無い**。骨組みとは、3 枚の面・純粋な 4 つのファイル・`TalkMeta` の口・始まりの回数・窓口の頼みを指す。

## Error Handling

### Error Strategy

- 定義の誤りは、読み込みの時に `warn!` を 1 回残し、その鍵や絵だけを無いものとして続ける。
- 描画の失敗は、面 1 枚に閉じる。失敗源で `error!` を残し、文字とほかの印は出し続ける。
- 線が切れた失敗（窓口や UI の取り出しが止まった後）は、今の口と同じ水準で記録して捨てる。

### Error Categories and Responses

| 失敗 | 応答 |
| ---- | ---- |
| 読めない値・片方だけの座標 | `warn!` と、その印を出さない |
| 絵が読めない・途中の番号が読めない | `warn!` と、読めた絵で続ける |
| 動く絵が上限を越えた | `StatusImages` の `warn!` と、1 枚目の静止画 |
| 面の寸が上限を越えた・節を作れない | `error!` を 1 回。寸法か装置が変わるまで試さない |
| `GraphicsCore` が無いか無効 | `error!` と、次のフレームの試し直し |
| `GraphicsCore` が作り直された | `debug!` を 1 回。面と道具を全部捨てて描き直す。時計の始まりと字は残す |
| 切られて描く物が残らない | 記録しない。節の無い面として覚え、`dump_balloon` は飛ばす |
| 更新の途中でゴーストが替わった | `debug!` と、進み具合を捨てる |
| 文字の層を借りられない（窓口の側） | `error!` と、その 1 回の進み具合を捨てる。次のファイルで追い付く |

### Monitoring

記録の語は次のとおりにする。`balloon_status: 印の絵を選んだ`（`debug!`）・`balloon_status: 印を出し始めた`／`印を消した`（`debug!`・スコープ・場所・種類・きっかけ）。絵の切り替えごとの記録は残さない。本体側の開閉は、今の遷移の記録に `trigger=online_mode` で出る。開くのに失敗した記録にも同じ語が載る。

## Testing Strategy

このセッションではどのテストも走らせていない。Windows の PC で、触った crate ごとに走らせる。

### Unit Tests

- **鍵の読み**（`status_marks_tests.rs`・parsers）: マイナス・`--数値`・面の層の `number.x` が descript.txt の `number.xr` に勝つこと・同じ層の両方・大きさ 0・色 256・間隔 49・片方だけの座標（要件 1.1〜1.9）。
- **絵の選び**（`status_images_tests.rs`）: スコープ 0・1・2 の順、書かれた名前の先頭と戻り、番号の途切れ、番号の無い絵、大小と拡張子、`sstp_new` と `sstp`（要件 2.1〜2.6）。
- **時計**（`status_clock_tests.rs`）: 連番の一周、動く絵の 300 ミリ秒 3 コマ、0・10・50 ミリ秒のコマ、回数つきの終わり、遅れて呼んだときの答え、`next` が必ず先に進むこと（要件 4.1〜4.8）。
- **状態**（`status_state_tests.rs`）: `enter`・`leave` と始まりの回数の全部の移り、`balloonnum` の省き方の表、更新と台本の字の勝ち負け、`message_of` の表の 4 つの欄、消去と次の台詞で残ること（要件 5・6・7・8・9）。
- **計画**（`status_plan_tests.rs`）: 見えない場所、箱と普通のバルーンの出し分け、絵が無いときの字、SSTP の対象のスコープ、`next` の最も早い値（要件 2.8・3.1・6.9・6.10・8.2・9.2）。

### Integration Tests

- **検体**（`status_images_specimen_tests.rs`）: 要件 12.4 の表の答えと、`areka-balloon` の面 0 で `onlinemarker.x` が 3、面 1 で 12 になること。
- **通信の数**（`online_tests.rs`）: 重なりと、始まりの回数が減らないこと。起こしは、数を変えた後に呼ばれること（要件 3.3・3.4）。
- **本体側の開閉**（`balloon_visibility_online_tests.rs`）: `show_trigger` の答え、規則の表の全部の行と、`\b[-1]` の後に開き直さないこと。通信中・進み具合・タグの字だけでは開かないこと（要件 3.5・5.2・7.5・9.7・10.7）。
- **箱の変化の起こし**（`frame/status_marks_tests.rs`）: `forced` の間に箱へ字が出たら 1 回だけ起きること、値が替わらない次のフレームでは起きないこと、`forced` が偽なら起きないこと（要件 5.2・4.9）。
- **actor を忘れる**（`actor_status_tests.rs`）: 窓が先に消えていても警告が出ず、面の覚えと時計が残らず、字は残ること。
- **先読みの空回し**（`actor_status_tests.rs`）: 先渡しに `\![enter,onlinemode]` が在っても、合図の時刻まで状態が変わらないこと。
- **トークの始まりの順**（`scope_cue_tests.rs`・`actor_status_tests.rs`）: 前の台詞の合図 → `TalkBegan` → 次の台詞の合図の順に当たること。「トークの終わり」が増えないこと。
- **MCP と post**（`sstp_tests.rs`・`sstp_post_tests.rs`）: MCP の台本だけが `SstpShow` を持つこと。待つ列を通った台本でも同じこと（要件 8.8）。
- **更新の道**（`procedure_tests.rs`・`progress_show_tests.rs`）: `file_started` がイベントより先に呼ばれること、対象の間で消えないこと、失敗・中断・スレッドの倒れで消えること。途中で別のゴーストへ替わったら、進み具合が出ず、そのゴーストの台本の字も残ること。同じゴーストの読み直しの後は次のファイルから出ること。SHIORI との往復が失敗した後も、次のファイルの字に替わること（要件 6.8・7）。
- **受け取り手の表**: 4 行の見本で、13 の受け口のどれにも届かないこと（要件 11.3）。

### GPU と画素のテスト

- `status_surface_tests.rs`・`status_line_tests.rs`: 右寄せ・下寄せ・切り取りの位置、絵の外が切れること、拡大率 1.5 での位置（要件 6.6・6.7・8.4・8.5・10.1〜10.3）。
- `actor_status_present_tests.rs`: 当たりの判定が印の有無で変わらないこと、矢印と重なっても矢印を押せること、窓の子の並びが作る順に依らないこと、字の無いバルーンに印が出ること（要件 10.1・10.4・10.6）。装置の変化の後に、中身の同じ字と静止画も同じフレームで描き直すこと、動く印が 0 番に戻らないこと、作り直しが次のフレームでくり返されないこと（要件 3.1・6.8・8.2）。
- `dump_balloon_layers_tests.rs`: 切られて何も残らない送り主の字（`sstpmessage.xr` が `x` より左）のバルーンで、待たずに答えが返ること。節が在って合成の前の面では待つこと（要件 10.8）。
- `dump_balloon_status_gpu_tests.rs`: 隠れたバルーンに状態の印が写らないこと、 `hide` の 4 通りの組で残る印と消える印、撮った後の画面の面が同じこと（要件 10.8〜10.11）。

### E2E/UI Tests（実機・要件 12.5）

- 既定のバルーンと `emo2-kakukaku` で `\![enter,onlinemode]`・`\![set,balloonnum,…]`・`\![set,balloonmarker,…]` を再生し、`dump_balloon` の絵で確かめる。
- MCP の `sakurascript` で台本を送り、`from MCP (local)` が写ることを確かめる。

### Performance

- 印が出ていない間、状態の印のための起こしが 0 であること。`StatusPresent::next` が `None` になることを決定論で固定し、実機で tick の記録を見る。
- 動いている間は、切り替えの回数より多く描き直さないこと。描き直しの数をテストの数え口で見る。

## 実装の順

1. SSP で要件 12.1 の 10 点を測り、答えを research.md と要件に反映する。
2. 純粋な部分を作る: 鍵 → 絵の選びと全コマの読み → 置き場・時計・状態・計画。
3. 口を足す: 通信の数、`SstpShow` と `TalkBegan`、`file_started`。3 つは触るファイルが重ならないので、並べて進められる。
4. 面と 1 行の字を作り、段を結線する。
5. 本体側の開閉、受け取り手の表、`dump_balloon` を足す。
6. 文書・台帳・説明書と書庫を直し、実機で確かめる。

emo-text に新しいソースファイルを足す spec なので、実装するウェーブでは 1 本だけの席を使う。

## Open Questions / Risks

**設計の討議で決めた点**（2026-12-23 に開発者が推奨案を一括で承認。2 は SSP で測って違えば直す）

1. `\C` で続ける台本も「次の台詞」と数える。MCP の台本の後に SHIORI が `\C` で続けると、前の字が残っていても `from MCP (local)` は消える。
2. 縦書きの `sstpmessage.x` は列の左端とする。正典も要件も、列のどちらの端かを書いていない。
3. 更新の進み具合の「ファイル名」は、更新の一覧に書かれた相対パスのまま出す。
4. 本体側を開く条件の「ほかのバルーン」に、字の出ている箱も数える。
5. 開いた本体側を台本が `\b[-1]` で隠したら、次のトークまで開き直さない。
6. `\p[n]` や `\1` で切り替えただけで何も続かないスコープは、合図が無いことがあり、SSTP の印の対象にならないことがある。
7. 更新の最後のファイルの後に台本が出した字は、更新が終わっても残す。
8. SSTP の表示を出さない指定（`nodescript`）の台詞にマーカーの文字列が渡されたら、その文字列も `\![set,balloonmarker]` の字も出さない。文字列が渡されていなければ、タグの字は出す。
9. 隠れたバルーンが、同じ SSTP の台詞の間にまた出たら、SSTP の印と送り主の字も出す。
10. 隠れているバルーンを `dump_balloon` で撮った絵には、状態の印を写さない。

**リスク**

- 可視性の判断に契機を足すので、時間切れと中断の既存のテストが守りになる。新しい段は `forced` が偽なら何も返さない。
- `sstp-receive`・`click-wait-tag`・`balloon-font-file` の設計が先に `main` に入ったら、口と絵の束の形をそちらに合わせる。
- 書庫を作り直す道具が Linux で動くかは未確認である。Windows で作り直せば足りる。
