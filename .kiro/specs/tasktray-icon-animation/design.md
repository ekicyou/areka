# Design Document: tasktray-icon-animation

## Overview

**Purpose**: 通知領域のアイコンが動く画像（ANI・APNG・WebP）か連番の `.ico` を指すとき、ファイルと再生の指定（`icon.interval`・`--duration`・`--runcount`・`--interval`）のとおりに動かす。

**Users**: 動くアイコンを使いたいゴーストの作者と、アイコンの動きで知らせに気付きたい利用者。

**Impact**: 今は、reactor のスレッドの表 `TrayIcons` が席ごとに絵を 1 枚だけ持つ。この設計は、同じ表に「コマの組と再生の状態」を足し、受ける窓に 2 つ目の時計を足す。主スレッドは、指定を読んで絵と一緒に送るだけで、コマごとの仕事をしない。

語は requirements.md に従う。この文書では、次の 4 語を足す。

- **表**: reactor のスレッドが持つ `TrayIcons`。席ごとの欄を `Slot` と呼ぶ。
- **フィルム**: 1 つのアイコンのコマの取っ手の組と、再生の状態（`Film`）。動かない絵には無い。
- **段**: 1 周の中で出す 1 回ぶん。ANI では、同じ絵を 2 つ以上の段で使えるので、絵と段を別に数える。
- **再生の番号**: 主スレッドが始め直すたびに 1 増やす数（`TrayIcon.run`）。

前提: `tasktray-ghost-icon` は設計が承認済みで、コードは無い。この設計は、その design.md が決めた型が着地した後の形を直す。行番号は 2026-12-30 の作業木のもの。

### Goals
- 絵を動かす計算を、通知領域・時計・乱数・ファイルに触らない部品 1 つにし、時刻と抽選の答えを渡すだけで試せるようにする。
- 止まっている間は、再生のために起きず、通知領域を呼ばない。
- コマの差し替えでは、読み・復号・縮小・取っ手の作り直しをしない。
- `tasktray-minimize` が、`icon.minimize.interval` を同じ読み手と同じ型で結べる。

### Non-Goals
- 動く GIF を動かすこと。機能 `gif`・WIC のコマの読み手・新しい依存は足さない。
- 最小化と `icon.minimize`（`tasktray-minimize`）。
- シェル・バルーン・サムネイル・メニューの一覧の絵の動きを変えること。
- 隠れているインジケーターや画面のロックを見て止めること。
- 上限（256 コマ・67,108,864 画素）を設定で変えられるようにすること。

## Boundary Commitments

### This Spec Owns
- 再生の計算（`tray_player.rs`）と、フィルムの読み・差し替え・片付け（`tray_film.rs`）。
- ANI の開き方（`ani.rs`）。
- 再生の指定の語の読み手（`icon_playback.rs`）。台本と descript の両方が使う。
- 連番の `.ico` の 2 枚目から後を探す所。
- 始め直すかどうかの印（`TrayIcon.run`）と、それを増やす場面。
- アイコン専用の上限の 2 つの定数。

### Out of Boundary
- 差し替えのタグの引数の読み分け・ファイルの探し方・断り方・差し替えが効いている期間（`tasktray-ghost-icon`）。変えるのは、再生の指定を「記録するだけ」から「渡す」にする所だけである。
- アイコンの登録・試し直し・消去・文言（`tasktray-icon`）。試し直しの間（2 秒）と回数の数え方は変えない。
- 通知（`tasktray-balloon`）。コマの差し替えに `NIF_INFO` を付けない。
- `areka-emo-atlas` の読み手と、`icon_image::decode`・`tray_picture::read_file`。呼ぶだけで変えない。
- `icon.minimize.interval` を結ぶこと。後に着地する側が結ぶ。`tasktray-minimize` がこの spec より先に着地していたら、この spec が `icon_playback::from_interval` を呼ぶ 1 か所を足す。

### Allowed Dependencies
- `areka-reactor` は、ほかの areka のクレートの型を知らない（今の決まり）。APNG・WebP の読み手は、`TraySource` に関数で渡す。
- `areka`（本体）→ `areka-emo-atlas`（`WicDecoderArm`）・`areka-reactor`・`areka-runtime`。どれも今ある依存である。
- `areka-seriko` は使わない（決め D8・D9）。
- `Cargo.toml`・`Cargo.lock` に触らない。
- Windows の関数は `LookupIconIdFromDirectoryEx` を 1 つだけ足す（`crates/tool-bindings/src/areka-reactor.txt` から作り直す）。

### Revalidation Triggers
- `TrayIcon`・`TrayPicture`・`IconPlayback` の形か、`run` を増やす場面が変わる → `tasktray-minimize`。
- `IconShell`・`ShellOp`・`TrayInput` の形が変わる → `tasktray-balloon`（同じ代役と同じ列を使う）。
- `sync_seat` が、descript の読み直しと席の据え直しのほかからも呼ばれるようになる → 再生が意図せず始め直る。4.3・4.4 を見直す。
- `Slot.pending` の意味が変わる → 断られている間にコマを送らない決まり（6.6）を見直す。
- `probe_animation` が GIF にも答えるようになる → 1.3・7.3 が崩れる。

## Architecture

### Existing Architecture Analysis

- `TrayIcons::set`（`tray.rs:258`）は、中身が同じでも `reload = true` にし、`refresh`（`:289`）がファイルを読み直して、`apply`（`:312`）が文言・知らせの番号も付けて送り、`info` を 1 行残す。コマごとに `set_icon` を呼ぶ形では 5.9 と 8.2 を満たせない。
- 断られたアイコンは `pending` になり、番号 1 の時計（2 秒）が `round`（`:234`）を起こす。受ける窓の `receiver_proc`（`receiver.rs:207`）は、時計を番号で仕分ける。
- 拡大率の変化とエクスプローラーの立ち上げ直しは `reapply`（`tray.rs:211`）を通り、全部のファイルを読み直す。
- 台本の「同じファイルをもう一度指した」（4.1）と「文言だけ替えた」（4.4）は、どちらも同じ `image` の `TrayIcon` で届き、今の型では区別できない。
- `sync_seat` を起こすのは、`GhostSeatNames` か `GhostSeatCurrent` の入れ直しである。descript の読み直しは、名前が同じでも必ず名前を入れ直す（`reload.rs` の `reload_names` → `rewrite_seat_names`。`set_names` は実行系が在れば真を返す）。
- メニューが開いている間も、同じスレッドの `SetTimer` は届いている（`menu.rs` の `LeaveTimer` が 100 ミリ秒ごとの時計で動く）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph MainThread
        Drain[tray_script]
        Sync[seat_icons]
        Words[icon_playback]
        Files[icon_image]
        State[SeatIcon with run]
        Compose[compose]
    end
    subgraph ReactorThread
        Table[TrayIcons]
        Film[tray_film]
        Player[tray_player]
        Ani[ani]
        Shell[OsShell]
        Recv[receiver]
    end
    Drain --> Words
    Drain --> Files
    Sync --> Words
    Sync --> Files
    Drain --> State
    Sync --> State
    State --> Compose
    Compose --> Table
    Table --> Film
    Film --> Player
    Film --> Shell
    Shell --> Ani
    Shell --> Files
    Recv --> Table
```

**選んだ形**: 計算と読みは新しいファイルに、表と土台の型は小さく直す（`research.md` 6 章の案 C・時計 T1・印 R1）。

- 依存の向き（reactor の中）: `tray_player`・`ani` → `tray`（子モジュール `tray_film` を含む）→ `receiver`・`mod`。左のファイルは右のファイルを引かない。`tray_film` を `tray` の子にするのは、`TrayIcons` の欄を公開せずに使うためである（`tasktray-balloon` の `tray_balloon` と同じ置き方）。`ani` は取っ手の型を `tray_picture` から引く。
- 依存の向き（本体の `reactor/` の中）: `icon_image` → `icon_playback` → `icon_override` → `seat_icons` → `tray_script`。
- 今の形を保つ所: 席の番号がアイコンの鍵であること、`IconShell` を代役に替えて表を試すこと、新しい絵を通知領域へ渡してから前の絵を壊すこと。

### 主な決め

| 決め | 内容 | 理由と、採らなかった案 |
|---|---|---|
| D1 時計の置き場 | 受ける窓に番号 2 の `WM_TIMER` を足し、一番早い「次に起きる時刻」に 1 回ずつ合わせる | 差し替えでスレッドをまたがず、ゴーストの切り替え（4.7）と拡大率の変化（4.5）を表の中で続けられる。主スレッドの刻みに乗せる案は、コマごとに World が回り、待機の負荷が増える |
| D2 始め直す印 | `TrayIcon.run` を足す。表は、`image` か `run` が違うときだけ読み直して始め直す | 1 つの値で全部の場面を表せる。文言だけを送る口を別に作る案は、descript の読み直しが絵と文言を一緒に送るので、分ける所が増える |
| D3 ANI | 自分で RIFF を開き、コマごとの `.ico` の中身を `LookupIconIdFromDirectoryEx` で 1 枚に決めて `CreateIconFromResourceEx` に渡す | Microsoft の文書は、`LoadImage` もこの関数と同じ選び方を使うと書いている。`DrawIconEx` で描かせる案は、枚数と待ち時間を得る公開の関数が無い。一時ファイルに書く案は、後始末が要る |
| D4 取っ手 | 絵 1 枚に取っ手を 1 つ、読んだときに全部作る | 差し替えのときに何も作らない。上限が 256 なので、9 体でも USER の取っ手は 2,304 個に収まる |
| D5 読む所 | reactor のスレッドで読む（今と同じ） | 絵の読みは今も同じスレッドに在る。背景へ出す案は、読み終わりを待つ状態と取り消しが増える。測り M3 で判断する |
| D6 立ち上げ直し | 寸法が同じでも、今と同じに読み直す。再生の位置は残す | 今のテストが読み直しを固定していて、6.8 も読み直す前提で書かれている |
| D7 コマの差し替えの欄 | `NIF_ICON` だけを付けた `NIM_MODIFY`（`ShellOp::Frame`） | 登録済みのアイコンなので、知らせの番号と文言は送り直さなくてよい。今の「書き直しでも番号を必ず渡す」（`tray.rs:707`）は、登録と書き直しにそのまま残す |
| D8 語の読み手 | 本体の `reactor/icon_playback.rs` に置き、答えを `areka_reactor::IconPlayback` で返す | 型が 1 つで済み、写し替えが要らない。SERIKO の `read_interval` は `runcount` と `:` の形を持たず、省いた数が 0 になる |
| D9 乱数 | 表の代役の口に `roll` を足し、本番は標準ライブラリの `RandomState` で 1 回ずつ引く | `areka-runtime` の `entropy_seed` に先例が在る。SERIKO の `seeded_rng` を渡す案は、`Clone` の付いた `TraySource` に状態を持たせることになる |
| D10 `never` | 主スレッドで「動かさない絵」（`playback: None`）に直す | 動かない絵と同じ道になり、コマを読まず、起きない。`never` の変種が要らない |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 絵（APNG・WebP） | `areka-emo-atlas` の `probe_animation`・`decode_frames` | 全部のコマ・待ち時間・回数 | 依存も機能も増えない |
| 絵（ANI・連番） | `LookupIconIdFromDirectoryEx`・`CreateIconFromResourceEx`・`LoadImageW` | 取っ手を作る | 束縛に足すのは最初の 1 つ |
| 時計 | `SetTimer`・`KillTimer`・`std::time::Instant` | 起床と経過時間 | 束縛済み |
| 通知領域 | `Shell_NotifyIconW`（`NIM_MODIFY`） | コマの差し替え | 今ある呼び口 |

## File Structure Plan

### 新しいファイル
```
crates/areka-reactor/src/reactor_thread/
├── tray_player.rs            # 再生の計算（時刻と抽選の答え → 出す段と次に起きる時刻）。OS に触らない
├── tray_player_tests.rs      # 時機の語・遅れ・短い待ち時間
├── tray_film.rs              # コマの組を持ち、差し替え、作り直しの後も続ける（tray.rs の子モジュール）
├── tray_film_tests.rs        # 代役の通知領域・時計・抽選で、表の場面を試す
├── ani.rs                    # ANI のバイト列 → 絵と段（純粋）、.ico のバイト列 → 取っ手
└── ani_tests.rs
crates/areka/src/reactor/
├── icon_playback.rs          # 台本と descript の再生の指定の読み手・送る絵の組み立て
└── icon_playback_tests.rs
crates/areka/tests/reactor_real_run/
└── tray_film_run.rs          # 実機の確かめ（tray.rs から #[path] でつなぐ）
.kiro/specs/tasktray-icon-animation/
└── measurements.md           # 測りと実機の確かめの記録（実装のとき）
```

### 直すファイル
行数は 2026-12-30 の実測。`†` は `tasktray-ghost-icon` が作るファイルである。

| ファイル | 行数 | 変えること |
|---|---|---|
| `crates/areka-reactor/src/api.rs` | 543 → 約 610 | `TrayPicture`・`IconPlayback`・`IconTiming`・`IconFrames`・`IconFrame`・上限の定数 2 つ。`TrayIcon.image` の型・`TrayIcon.run`・`TraySource.frames` |
| `crates/areka-reactor/src/lib.rs`・`lib_tests.rs` | — | 上の公開 |
| `crates/areka-reactor/src/reactor_thread/tray.rs` | 793 → 約 860（`tasktray-balloon` の後なら約 910） | `Slot` の欄 2 つ・`ShellOp::Frame`・`TrayInput::FrameDue`・`IconShell` の口 5 つと本物・`set`／`refresh`／`apply` からフィルムを呼ぶ所・断られたときの記録を `refused` へ出して共有 |
| `crates/areka-reactor/src/reactor_thread/tray_picture.rs` | 271 | `create_icon` から、資源のバイト列を取っ手にする部分を関数に分け、`ani` と共有する（`OwnedIcon` の欄は非公開のまま） |
| `crates/areka-reactor/src/reactor_thread/receiver.rs` | 234 | `FRAME_TIMER` の腕 1 つ |
| `crates/areka-reactor/src/reactor_thread/mod.rs` | 674 | モジュールの宣言（`tray_player`・`ani`） |
| `crates/areka-reactor/src/reactor_thread/tray_tests.rs` | 918 → 約 965 | 代役 `FakeShell` に口 5 つ。使い回す補助を `pub(super)` にする。新しいテストは足さない。1,000 行を越えるなら（`tasktray-balloon` の後）、代役を `tray_test_support.rs` へ移す |
| `crates/areka-reactor/src/reactor_thread/tray_shell_tests.rs`・`receiver_tests.rs`・`tray_picture_tests.rs` | 128・428・327 | `ShellOp::Frame` の中身・時計の仕分け・`ani_file` に `rate`／`seq ` を書ける形を足す |
| `crates/areka-reactor/src/{foundation_tests.rs,reactor_thread/reactor_thread_tests.rs}`・`examples/foundation_reopen.rs` | — | `TraySource`・`TrayIcon` の欄を足すだけ |
| `crates/areka-reactor/src/bindings.rs`・`crates/tool-bindings/src/areka-reactor.txt` | 生成物・195 | `LookupIconIdFromDirectoryEx` |
| `crates/areka-runtime/src/tray_icon_cue.rs`†・`tray_icon_cue_tests.rs`† | — | `TrayIconDirective::Set` に `playback: Vec<String>`。`tray_icon_tag_playback_ignored` をやめる |
| `crates/areka/src/reactor/icon_override.rs`†・`icon_override_tests.rs`† | — | 絵を `TrayPicture` で持つ・`SeatIcon.run`・`compose` に番号 |
| `crates/areka/src/reactor/tray_script.rs`†・`tray_script_tests.rs`† | — | 指定を読み、絵を組み、警告を残す |
| `crates/areka/src/reactor/icon_image.rs`・`icon_image_tests.rs` | 102・237 | `frames`・`animated_gif`・`resolve_script` の答えに連番の続きを足す |
| `crates/areka/src/reactor/seat_icons.rs`・`seat_icons_tests.rs` | 142・399 | `icon.interval` を働かせる。`tray_icon_interval_ignored` をやめる |
| `crates/areka/src/reactor/desk.rs`・`mod.rs` | 132・33 | `TraySource.frames` を渡す・モジュールの宣言 |
| `crates/areka/tests/reactor_real_run/tray.rs` | 802 | `tray_film_run.rs` をつなぐ 2 行。ANI が 1 コマ目で止まることを前提にした今の場面（切り替えの場面）と、`tasktray-ghost-icon` が足す同じ前提の場面を、動く前提に直す |
| `book/src/authors.md`・`doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/{assets,sakura-script}.toml` | — | 要件 9（「文書の直し」） |

`crates/areka-ghost/src/catalog.rs` は直さない（`tray_icon_keys` が `icon.interval` を今も返す）。`menu_picture.rs`・`areka-emo-atlas` も直さない。

## System Flows

### 絵が届いてから動くまで

```mermaid
sequenceDiagram
    participant M as 主スレッド
    participant T as TrayIcons
    participant S as IconShell
    participant P as Player
    participant W as 受ける窓の時計
    M->>T: Set 絵と指定と再生の番号
    T->>S: load_frames
    S-->>T: コマの組 か 動かない絵 か 理由
    T->>P: 今の時刻から始める
    P-->>T: 出す段と次に起きる時刻
    T->>S: Modify 文言と絵
    T->>W: 次の時刻に合わせる
    W->>T: FrameDue
    T->>P: 今の時刻と抽選
    P-->>T: 出す段と次に起きる時刻
    T->>S: Frame 絵だけ
    T->>W: 次の時刻に合わせる か 止める
```

### 再生の状態

```mermaid
stateDiagram-v2
    [*] --> Playing: ファイルの回数 always runonce runcount
    [*] --> Waiting: random periodic の最初
    Waiting --> Waiting: 抽選に外れた
    Waiting --> Playing: 当たった か 時刻が来た
    Playing --> Done: 決められた周が終わった
    Playing --> Waiting: random periodic の 1 回が終わった
    Done --> [*]
```

| 状態 | 出す段 | 次に起きる時刻 |
|---|---|---|
| `Playing { started }` | 始めてからの経過時間を 1 周の長さで割った余りに当たる段 | 今の段の終わり |
| `Waiting { next, played }` | `played` が偽なら最初の段、真なら最後の段 | `next` |
| `Done` | 最後の段 | 無し |

- **遅れ**: 段は経過時間から毎回求めるので、遅れは後へ持ち越さない（5.1）。待ち時間が 0 の段は選ばれない。
- **1 周より短い待ち時間**: 1 周の長さは足し算のままなので変わらず、間に合わない段は飛ぶ（5.4）。終わったときは必ず最後の段を返す。
- **抽選**: 起きるのは毎秒 1 回。当たればその時刻から再生を始める。外れたら次は 1 秒後。1 秒以上遅れて起きたときは、引くのは 1 回だけで、次は起きた時刻の 1 秒後にする（5.2）。最初の抽選は絵を出した 1 秒後、再生の後の最初の抽選は再生の終わりの 1 秒後である。
- **周期**: 次の再生は、再生の終わり（計算の上の時刻）から N 秒後。それを過ぎて起きたときは、起きた時刻から 1 回だけ始める。

### 1 回の起床（`FrameDue`）

表は、`pending` でないフィルムのうち時刻の来たものを、番号の順に 1 つずつ見る。

1. 計算に今の時刻を渡し、出す段と次の時刻を受ける。
2. その段の絵が今出ている絵と同じなら、通知領域を呼ばない（5.8）。
3. 1 回の起床で送るのは、1 つのアイコンに多くて 1 枚である。遅れて予定を過ぎたコマは、送らずに飛ばす（5.2・5.3）。
4. `ShellOp::Frame` を送る。通ったら、出ている絵と、この起床の**予定の時刻**（`due`）を控える。記録は残さない（8.2）。
5. 断られたら、今の「断られた」扱いに入れる（`pending`・1 回目だけ `warn`）。その間は時計の計算から外れ、2 秒の試し直しが今の手順（書き直し → 登録）で当てる（6.6・6.7）。時間切れで断られたら、その起床はそこで終える。残りは次の起床で見る。

最後に、`pending` でない全部のフィルムの予定の時刻の一番早いものへ時計を合わせる。1 つも無ければ時計を止める（5.7）。

**予定の時刻の決め方**（5.3・5.4）: 次の予定は、計算が返した「次に起きる時刻」と、`due` ＋ 50 ミリ秒の遅い方である。`due` は送った時刻でなく予定の時刻なので、時計の遅れは積み重ならない。再生を組んだときと試し直しが通ったときは、`due` をその時刻にする。文言だけの送り直しでは変えない。

- 送った時刻から数える案は、`WM_TIMER` の遅れが積み重なり、`--duration=50` の 8 枚の連番で 1 枚抜ける（検証の計算）。
- 時計の刻みを 15.625 ミリ秒と置いた計算では、50 ミリ秒以上の絵は全部のコマが出て、起床はコマの数と同じだった。実際の間隔の最小は約 47 ミリ秒である。長く遅れた直後の 1 回は、これより短くなりうる。どちらも実機では測っていない（M5）。

### 始め直す・続ける

| 場面 | `run` を増やすか | 表の動き | 要件 |
|---|---|---|---|
| 差し替えのタグが絵を指した（同じファイルを含む） | 増やす | 読み直して始め直す | 4.1 |
| 取り消しで、台本の絵が元の絵に戻った | 増やす | 同上 | 4.2 |
| 取り消しが来たが、台本の絵は無かった | 増やさない | 文言が替わったときだけ送る。絵は続ける | 4.3 |
| 文言だけが替わった | 増やさない | 今のコマと新しい文言を送る | 4.4 |
| `sync_seat` が走り、台本の絵が無い（descript の読み直し・据え直し） | 増やす | 読み直して始め直す | 4.8・4.9 |
| `sync_seat` が走り、台本の絵が在る | 増やさない | 続ける | 4.9 |
| 拡大率の変化・エクスプローラーの立ち上げ直し | 主スレッドは関わらない | 全部のコマを作り直し、再生の状態だけを引き継ぐ | 4.5・4.6 |
| ゴーストの切り替えの最中・窓が見えない間 | 送るものが無い | 続ける | 4.7・4.10 |

据え直しでは、`GhostSeatCurrent` の observer が台本の差し替えを先に捨てるので（`tasktray-ghost-icon` の D4）、続く `sync_seat` では台本の絵が必ず無く、番号が増える。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | descript の絵をファイルのとおりに動かす | seat_icons・tray_film・tray_player | `IconTiming::AsFile` |
| 1.2 | 台本の絵は `icon.interval` を使わない | icon_playback・icon_override | 絵ごとに `TrayPicture.playback` を持つ |
| 1.3 | 3 形式を動かし、GIF は止める | ani・icon_image | `frames` は GIF に `Ok(None)` |
| 1.4 | ANI は無限 | ani・OsShell | `Frames.laps: None` |
| 1.5 | 最後のコマで止まる | tray_player | `Done` |
| 1.6 | 寸法・余白・1 コマ目 | OsShell・ani | 今の `fit`・`create_icon`。測り M6 |
| 1.7 | アイコンどうしが関わらない | tray_film | `Slot` ごとの `Film` |
| 1.8 | 動かない絵の指定・GIF の記録 | icon_playback・tray_film | `load_frames` の `Ok(None)`・`tray_icon_playback_ignored` |
| 2.1 | `icon.interval` | seat_icons・icon_playback | `from_interval` |
| 2.2 | `--interval` | tray_script・icon_playback | `from_options` |
| 2.3 | `always` | tray_player | `Forever` |
| 2.4 | `runonce` | icon_playback | `Laps(1)` |
| 2.5 | `runcount,N` | icon_playback | `Laps(N)` |
| 2.6 | `never` | icon_playback | `playback: None`（D10） |
| 2.7 | `random`・`sometimes`・`rarely` | tray_player・IconShell | `Random`・`roll` |
| 2.8 | `periodic` | tray_player | `Periodic` |
| 2.9 | 待ちの間の絵 | tray_player | `Waiting.played` |
| 2.10 | 待ちの語の 1 回は 1 周 | icon_playback | `laps` の既定 1 |
| 2.11 | `,` と `:` | icon_playback | `read_timing` |
| 3.1 | 待ち時間の上書き | icon_playback・tray_film | `duration_ms` |
| 3.2 | 50〜10000 | icon_playback | `read_duration` |
| 3.3 | `--runcount` だけ | icon_playback | `Laps(N)` |
| 3.4 | `--interval` が優先 | icon_playback | 「指定の組み合わせ」の表 |
| 3.5 | 連番を読む | icon_image・OsShell | `ScriptFiles.rest`・`TrayPicture.rest` |
| 3.6 | 連番は無限 | OsShell | `Frames.laps: None` |
| 3.7 | `--duration` の無い `.ico` | icon_playback | `script_picture` |
| 3.8 | 連番にならない場合 | icon_playback | `script_picture` |
| 3.9 | 1 枚ずつの囲い | icon_image | `resolve_script` |
| 4.1 | 絵を指したら始め直す | icon_override | `run`（上の表） |
| 4.2 | 取り消しで始め直す | icon_override | 同上 |
| 4.3 | 絵の替わらない指定 | icon_override | 同上 |
| 4.4 | 文言だけ | icon_override・tray | 同上・`set` |
| 4.5 | 拡大率 | tray_film | `Player::resume` |
| 4.6 | 立ち上げ直し | tray_film | 同上 |
| 4.7 | 切り替えの最中 | tray | 送るものが無い間も表が動く |
| 4.8 | 切り替えの後 | seat_icons・icon_override | `run` |
| 4.9 | descript の読み直し | 同上 | `run` |
| 4.10 | 見えない間 | tray | 窓を見ない |
| 5.1 | 経過時間で決める | tray_player | `advance` |
| 5.2 | まとめて行わない | tray_player | 「再生の状態」 |
| 5.3 | 50 ミリ秒 | tray_film | `MIN_SWAP_MS` |
| 5.4 | 1 周の長さと最後のコマ | tray_player・tray_film | 起床の手順 3 |
| 5.5 | 全部 0 | tray_player・tray_film | `Player::start` の `None` |
| 5.6 | 止まっていれば呼ばない | tray_film | 時計が止まる |
| 5.7 | 起きない | tray_film | `disarm_frame` |
| 5.8 | 同じコマ | tray_film | 起床の手順 2 |
| 5.9 | 読み直さない・増やさない | tray_film | `Film.frames` |
| 5.10 | 片付ける | tray_film | `OwnedIcon` の `Drop` |
| 6.1 | 途中のコマが読めない | tray_film・tray_script | `tray_icon_playback_failed` |
| 6.2 | 1 コマ目も読めない | 今の `load`・`probe_icon` | 変更なし |
| 6.3 | 上限 | ani・icon_image | `MAX_ICON_FRAMES`・`MAX_ICON_PIXELS` |
| 6.4 | 読めない指定 | icon_playback | `Fault::Unreadable` |
| 6.5 | 余りの値 | icon_playback | `Fault::ValueUnused` |
| 6.6 | 断られた | tray_film・tray | `pending`・今の `round` |
| 6.7 | 警告を重ねない | tray | `refused` |
| 6.8 | 作り直しで読めない | tray | 今の `load`・フィルムを捨てる |
| 6.9 | メッセージボックスなし | 全体 | 記録だけ |
| 7.1 | 文言・メニュー・クリック | OsShell | `NIF_ICON` だけ（D7）。測り M4 |
| 7.2 | 台本とイベント | 全体 | reactor のスレッドで閉じる |
| 7.3 | ほかの絵 | 全体 | `read_file`・`decode`・`probe_animation` を変えない |
| 7.4 | アイコンが無いとき | 今の `Foundation::set_icon` | 表が無いので動かない |
| 7.5 | 前面・消して出し直さない | OsShell | `NIM_MODIFY` だけ |
| 8.1 | 組まれた記録 | tray_film | `tray_icon_playback_set` |
| 8.2 | コマごとに記録しない | tray_film | 起床の手順 4 |
| 8.3 | 決定論テスト | Testing Strategy | — |
| 8.4 | 実機 | `tray_film_run.rs` | — |
| 8.5 | 負荷の測り | 「Windows でしか測れない値」 | — |
| 8.6 | 今のテスト | Testing Strategy | — |
| 9.1 | 説明書 | 文書の直し | — |
| 9.2 | 互換の記録 | 文書の直し | — |
| 9.3 | 網羅台帳 | 文書の直し | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| api の型 | areka-reactor | 絵・指定・コマの受け渡し | 1.2, 3.1, 3.5, 4.1, 6.3 | — | State |
| tray_player | areka-reactor | 時刻から段を求める | 1.5, 2.3–2.9, 5.1, 5.2, 5.4, 5.5 | — | Service |
| ani | areka-reactor | ANI を開く | 1.3, 1.4, 1.6, 6.1, 6.3 | `CreateIconFromResourceEx`（P0） | Service |
| tray_film | areka-reactor | コマを持ち、差し替える | 1.7, 4.5, 4.6, 5.3–5.10, 6.1, 6.6, 8.1, 8.2 | tray_player（P0）・IconShell（P0） | State |
| tray・OsShell・receiver | areka-reactor | 表と OS の口 | 4.4, 6.6–6.8, 7.1, 7.5 | 上の全部（P0） | State |
| icon_playback | areka | 指定を読む・絵を組む | 1.8, 2.1–2.11, 3.1–3.8, 6.4, 6.5 | api の型（P0） | Service |
| icon_image | areka | 連番の続き・APNG と WebP のコマ | 1.3, 3.5, 3.9, 6.3 | `WicDecoderArm`（P0） | Service |
| icon_override・seat_icons・tray_script | areka | 番号を決めて送る | 1.2, 2.1, 2.2, 4.1–4.4, 4.8, 4.9, 6.1 | icon_playback（P0） | State |

### areka-reactor

#### api の型

```rust
/// アイコン 1 つのコマの枚数（ANI では段の数も）の上限。
pub const MAX_ICON_FRAMES: usize = 256;
/// アイコン 1 つの全コマの画素の数（枚数 × 幅 × 高さ）の上限。
pub const MAX_ICON_PIXELS: u64 = 67_108_864;

pub struct TrayIcon {
    pub tip: String,
    pub label: String,
    /// `None` は標準のアイコン。
    pub image: Option<TrayPicture>,
    /// 再生の番号。絵を 1 コマ目から始め直すときに増やす。
    pub run: u32,
}

/// アイコンの絵。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayPicture {
    /// 絵のファイル（連番では 1 枚目）。
    pub file: PathBuf,
    /// 連番の 2 枚目から後（連番でなければ空）。
    pub rest: Vec<PathBuf>,
    /// `None` は、動く画像でも 1 コマ目を止めて出す。
    pub playback: Option<IconPlayback>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconPlayback {
    /// 全部のコマの待ち時間の上書き（ミリ秒）。連番では必ず在る。
    pub duration_ms: Option<u32>,
    pub timing: IconTiming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconTiming {
    /// ファイルのループ回数（連番は無限）。
    AsFile,
    Forever,
    Laps(NonZeroU32),
    /// 毎秒 1/`one_in` の確率で `laps` 周する。
    Random { one_in: NonZeroU32, laps: NonZeroU32 },
    /// 再生が終わってから `secs` 秒後に `laps` 周する。
    Periodic { secs: NonZeroU32, laps: NonZeroU32 },
}

/// ファイルから読んだ全部のコマ。
pub struct IconFrames {
    pub frames: Vec<IconFrame>,
    /// `None` は無限。
    pub laps: Option<NonZeroU32>,
}
pub struct IconFrame { pub pixels: IconPixels, pub delay_ms: u32 }

pub struct TraySource {
    pub standard_icon: u16,
    pub decode: fn(&Path) -> Result<IconPixels, String>,
    /// 動く絵の全部のコマ。動かない絵・動く GIF・動く絵として扱わない形式は `Ok(None)`。
    pub frames: fn(&Path) -> Result<Option<IconFrames>, String>,
}
```

- 不変の条件: `rest` が空でなければ、`playback` と `duration_ms` は `Some`。組み立てるのは `icon_playback::script_picture` だけである。

#### tray_player

| Field | Detail |
|-------|--------|
| Intent | 今の時刻と抽選の答えから、出す段と次に起きる時刻を求める |
| Requirements | 1.5, 2.3, 2.7, 2.8, 2.9, 5.1, 5.2, 5.4, 5.5 |

時刻は、表を作ってからのミリ秒（`u64`）で表す。`Instant` を持たないので、テストは数を渡すだけで済む。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Playing { started: u64 },
    /// `played` は 1 回でも再生した印。
    Waiting { next: u64, played: bool },
    Done,
}

pub(crate) struct Player {
    /// 1 周の頭から数えた、各段の終わりの時刻（最後が 1 周の長さ）。
    ends: Vec<u64>,
    /// `AsFile` は作るときにファイルの回数で `Forever` か `Laps` に直す。
    timing: IconTiming,
    phase: Phase,
}

pub(crate) struct Step { pub(crate) index: usize, pub(crate) wake: Option<u64> }

impl Player {
    /// 今から始める。待ち時間の合計が 0 なら `None`。
    pub(crate) fn start(delays: &[u32], laps: Option<NonZeroU32>, timing: IconTiming, now: u64) -> Option<Self>;
    /// 作り直したコマで、前の再生の状態から続ける。
    pub(crate) fn resume(self, phase: Phase) -> Self;
    pub(crate) fn phase(&self) -> Phase;
    /// `roll(n)` は 1/n の確率で真を返す。1 回の呼び出しで引くのは多くても 1 回。
    pub(crate) fn advance(&mut self, now: u64, roll: impl FnMut(NonZeroU32) -> bool) -> Step;
}
```

- `advance` が進める状態は 1 回につき 1 つだけである（`Waiting` → `Playing` のときは、続けて最初の段を求める）。同じ時刻で 2 回呼んでも、抽選のほかは同じ答えになる。
- 掛け算と足し算は `saturating_*` にする（`runcount,4294967295` と長い待ち時間の組でも落ちない）。
- `resume` の後に段の数が変わっていても、段は新しい `ends` から求めるので範囲を外れない。

#### ani

| Field | Detail |
|-------|--------|
| Intent | ANI のバイト列を、絵の `.ico` の並びと段の並びに分ける |
| Requirements | 1.3, 1.4, 1.6, 6.1, 6.3 |

```rust
pub(crate) struct Ani<'a> {
    /// `LIST fram` の `icon` の中身（`.ico` か `.cur` の形）。ファイルの順。
    pub(crate) images: Vec<&'a [u8]>,
    /// 出す順の、絵の番号と待ち時間（ミリ秒）。
    pub(crate) steps: Vec<(usize, u32)>,
}

/// ANI でなければ `Ok(None)`。壊れているか上限を超えたら `Err`。
pub(crate) fn parse(bytes: &[u8]) -> Result<Option<Ani<'_>>, String>;

/// `.ico` か `.cur` の形のバイト列から、一辺 `size` に合う 1 枚を取っ手にする。
pub(crate) fn icon_from_ico(bytes: &[u8], size: u32) -> Result<OwnedIcon, String>;
```

- **読む塊**: `RIFF`/`ACON` の中の `anih`（36 バイト以上）・`rate`・`seq `・`LIST fram`。ほかは飛ばす。塊の順は決め打ちしない。塊の長さが残りを越えたら `Err` にする。長さが奇数の塊は、後ろの詰め物 1 バイトも飛ばす。読む前にファイルの長さを見て、67,108,864 バイトを越えたら `Err` にする。
- **段**: `seq ` が在ればその順（`anih` の段の数まで）、無ければ絵の順。`seq ` が在る絵を展開し、同じ絵の取っ手は使い回す。絵の番号が範囲の外か、`seq ` が `anih` の段の数より短ければ `Err`。
- **待ち時間**: `rate` の段ごとの値、足りない段は `anih` の `iDispRate`。単位は 60 分の 1 秒なので、段の終わりの時刻をミリ秒に丸めてから引き算する（1 コマずつ丸めると、1 周の長さがずれるため）。
- **旗**: `anih` の「中身がアイコンの形」（`AF_ICON`）が立っていなければ `Err`（要件 6.1 により 1 コマ目で止まる）。
- **上限**: 絵の数と段の数のどちらかが 256 を越えたら、取っ手を作る前に `Err`。`.ico` の見出しが表せる 1 枚は 256×256 までなので、256 枚の上限の中では、見出しの上の画素は 16,777,216 までに収まる。画素の上限を別に数えない。連番（100 枚まで）は、1 枚ずつ読んで縮めては捨てるので、画素の上限を当てない（名前が `.ico` で中身が PNG のファイルは `decode` で読むため、見出しの 256×256 には収まらない）。
- **1 枚の選び方**: `.ico` の見出し（1 件 16 バイト）から、資源の形の見出し（1 件 14 バイト・番号は 1 から）を作って `LookupIconIdFromDirectoryEx` に渡し、返った番号の中身を `CreateIconFromResourceEx` に渡す。この関数は渡した中身を確かめないと文書に在るので、件数と、各件の位置と長さがバイト列の内に在ることを先に確かめる。
- **カーソルの形の中身**: 動くカーソルの `.ani` では、中身が `.cur` の形（見出しの種類が 2）のことが多い。種類は 1 と 2 を受け、ほかは `Err` にする。`.cur` の見出しでは、色の面の数と色の深さの欄に、指す点の座標が入っている（`crates/wintf/src/ecs/cursor/cur_file.rs:64`）。そのため、資源の形の見出しの種類はいつも 1 と書き、種類 2 の色の深さは中身の見出しから取る（`BITMAPINFOHEADER` の色の深さ。PNG なら 32）。`CreateIconFromResourceEx` に渡す中身は、座標を含まない絵の部分だけである。

#### tray_film

| Field | Detail |
|-------|--------|
| Intent | コマの取っ手と再生の状態を持ち、時刻の来たコマだけを通知領域へ渡す |
| Requirements | 1.7, 4.5, 4.6, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 6.1, 6.6, 8.1, 8.2 |

**Contracts**: State [x]

```rust
/// 読み込んだコマの組。
pub(crate) struct Frames<P> {
    /// 絵 1 枚に 1 つ。
    pub(crate) pictures: Vec<P>,
    /// 出す順の、`pictures` の番号と待ち時間（ミリ秒・上書きの前）。
    pub(crate) steps: Vec<(usize, u32)>,
    pub(crate) laps: Option<NonZeroU32>,
}

pub(super) struct Film<P> {
    frames: Frames<P>,
    player: Player,
    /// 最後に通知領域へ渡した絵の番号と、その差し替えの予定の時刻。
    shown: usize,
    due: u64,
    wake: Option<u64>,
}

/// 1 つのアイコンのコマを差し替える予定の時刻どうしの間隔の下限。
const MIN_SWAP_MS: u64 = 50;

impl<S: IconShell> TrayIcons<S> {
    /// 時刻の来たフィルムのコマを差し替える（`FrameDue`）。
    pub(super) fn show_due(&mut self);
    /// 一番早い時刻へ時計を合わせる。`fired` は時計で起きた印。
    pub(super) fn sync_frames(&mut self, fired: bool);
}
```

- **組み立て**: `playback` が在る絵で `load_frames` を呼ぶ。`Ok(Some)` なら待ち時間を上書きして `Player` を作る。`Ok(None)`・`Err`・`Player::start` の `None` のときは、今の `load` で 1 コマ目を読む。`Err` と `None` の警告（`tray_icon_playback_failed`）は、1 コマ目が読めたときだけ残す。読めないときは今の `tray_icon_image_unusable` だけにする（6.2）。
- **作り直し**: `image` と `run` が替わっていない読み直し（拡大率・立ち上げ直し）では、新しい `Player` に前の `Phase` を渡す。前のフィルムは、新しい絵を通知領域へ渡してから落とす（今の `previous` と同じ順）。取っ手は、その間だけ 1 体ぶん 2 倍になる。
- **絵が 1 つも作れないとき**（標準のアイコンも読めない）: 今出しているコマの取っ手だけを `Slot.picture` に残し、再生をやめる。
- **始まりの時刻**: 読み終わってから時計を読む。読む時間を 1 コマ目の待ち時間に数えない。

#### tray・OsShell・receiver（直す所だけ）

`Slot` に足す欄は、`film: Option<Film<P>>` と `restart: bool` の 2 つ。フィルムが在るときは `picture` は `None` で、`apply` はフィルムの今の絵を渡す。

- `set`: `image` か `run` が前と違うときだけ、`reload` と `restart` を立てる。同じなら読み直さず、今のコマと新しい文言を送る。`unloadable` は、今と同じに毎回偽へ戻す。
- `refresh`: `reload` が立っているか、`picture` もフィルムも無いときだけ読み（`restart` が立っていれば前の `Phase` を使わない）、フィルムが在れば `advance` で今のコマを選んでから `apply` する。試し直しも `refresh` を通るので、通ったときに出るのは今の時刻のコマになる（6.6）。
- `apply` が断られたときの記録と数えを `refused(slot, …)` へ出し、`show_due` と共有する。
- `handle` の最後で、今の `sync_timer` に続けて `sync_frames` を呼ぶ。

`IconShell` に足す口（代役も同じ 5 つを持つ）:

```rust
/// 動く絵の全部のコマを一辺 `size` で読む。動かない絵は `Ok(None)`。
fn load_frames(&mut self, picture: &TrayPicture, size: u32) -> Result<Option<Frames<Self::Picture>>, String>;
/// 表を作ってからのミリ秒。
fn now(&mut self) -> u64;
/// 1/`one_in` の確率で真。
fn roll(&mut self, one_in: NonZeroU32) -> bool;
/// `after` ミリ秒の後に `FrameDue` を起こす（置いてあれば置き直す）。
fn arm_frame(&mut self, after: u64);
fn disarm_frame(&mut self);
```

`OsShell` の本物:
- `load_frames`: ⑴ `rest` が在れば、`file` と `rest` を今の `load_file` で 1 枚ずつ読む。段の待ち時間は 0 とし（必ず上書きされる）、回数は無限。⑵ 先頭 12 バイトが `RIFF`…`ACON` なら全部を読んで `ani::parse` へ渡す。段が 2 つに満たなければ `Ok(None)`。⑶ ほかは `TraySource.frames` を呼び、返ったコマを 1 枚ずつ `fit`・`create_icon` に通す。コマが 2 枚に満たなければ `Ok(None)`。
- `now` は `Instant` の差。`roll` は `RandomState` から引いた 64 ビットの値を `one_in` で割った余りが 0 か。
- `arm_frame` は `SetTimer(FRAME_TIMER)`。`FRAME_TIMER` は 2。長さは `i32::MAX` で頭打ちにする。早く起きても、計算が同じ段と同じ時刻を返して置き直すだけになる。
- `notify_data` の `ShellOp::Frame` は `NIF_ICON` と `hIcon` だけを入れ、`allow` を呼ばない。

### areka（本体）

#### icon_playback

| Field | Detail |
|-------|--------|
| Intent | 書かれた指定を `IconPlayback` に直し、送る絵を組む |
| Requirements | 1.8, 2.1, 2.2, 2.4, 2.5, 2.6, 2.10, 2.11, 3.1, 3.2, 3.3, 3.4, 3.7, 3.8, 6.4, 6.5 |

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fault {
    /// 読めないので、書かれていないものとして扱う（warn）。
    Unreadable { option: &'static str, value: String },
    /// 数を取らない語の後ろの値（info）。
    ValueUnused { option: &'static str, value: String },
}

pub(crate) struct Reading {
    /// `None` は `never`。
    pub(crate) playback: Option<IconPlayback>,
    pub(crate) faults: Vec<Fault>,
}

/// 台本の再生の指定。`options` は `TrayIconDirective::Set.playback`（書かれた順）。
pub(crate) fn from_options(options: &[String]) -> Reading;
/// descript の `icon.interval`（`tasktray-minimize` は `icon.minimize.interval`）の値。
pub(crate) fn from_interval(option: &'static str, value: Option<&str>) -> Reading;
/// 台本が指した絵を組む。
pub(crate) fn script_picture(files: ScriptFiles, written: &str, playback: Option<IconPlayback>) -> TrayPicture;
/// 読めなかった指定・使わなかった値を記録する。
pub(crate) fn record_faults(seat: u32, ghost: &str, faults: &[Fault]);
```

**語の読み方**: 前後の空白を落とし、最初の `,` か `:` で語と値に分ける。語は小文字ちょうどで比べる。`--interval=random,5` は字句の段で 2 つに分かれるが、受け口が `--interval…` の直後の 1 つを続けて積むので、`,` でつなぎ直して読む。

| 語 | 値 | 結果 |
|---|---|---|
| `always`・`runonce`・`never`・`rarely`・`sometimes` | 在れば使わず `ValueUnused` | `Forever`・`Laps(1)`・止める・`Random 4`・`Random 2` |
| `runcount` | 1 以上の整数。無ければ読めない | `Laps(N)` |
| `random`・`periodic` | 1 以上の整数。無いか空なら 2・1 | `Random`・`Periodic` |
| ほか・空 | — | 読めない |

- `--duration` は整数として読めれば 50〜10000 に収める。0 と負の数も 50 になる（3.2）。整数でなければ読めない。
- `--runcount` は 1 以上の整数だけを受ける。
- 同じ指定が 2 つ以上在れば、最後のものを使う。
- 読めない値の警告は、絵が動かない絵でも残す（6.4）。1.8 が警告を止めるのは、読める指定が働かなかったときである。

**指定の組み合わせ**（読めなかったものは「無い」と数える）

| `--interval` | `--runcount` | `timing` |
|---|---|---|
| 無い | 無い | `AsFile` |
| 無い | N | `Laps(N)` |
| 待ちの語 | 無い / N | `laps` が 1 / N |
| 待ちでない語 | 在っても使わない | その語 |

**絵の組み立て**（`script_picture`）

| 書かれたファイル名 | `rest` | `duration_ms` | 結果 |
|---|---|---|---|
| `.ico` で終わる（大小を問わない） | 1 枚以上 | 在る | 連番として `playback` を付ける |
| `.ico` で終わる | ほかの組み合わせ | | 1 枚目を止めて出す（`rest` は空・`playback` は `None`） |
| ほか | — | — | `playback` をそのまま付ける |

動くか動かないかは、reactor がファイルの中身で決める。descript の `icon` は、名前が `.ico` でも中身が動く画像なら動かす（3.7 は差し替えのタグだけの決まりのため）。

#### icon_image（足す所だけ）

```rust
/// 台本が指した絵のファイル。
pub(crate) struct ScriptFiles {
    pub(crate) first: PathBuf,
    /// 連番の 2 枚目から後（書かれた名前の 1 枚を使うときは空）。
    pub(crate) rest: Vec<PathBuf>,
    /// 途中の番号が断られた理由。在れば `rest` は空。
    pub(crate) broken: Option<IconUnusable>,
}
/// 台本が指す絵を解く（引数は今のまま）。
pub(crate) fn resolve_script(/* 同じ */) -> Result<ScriptFiles, IconUnusable>;

/// 動く APNG・WebP の全部のコマ（`TraySource.frames`）。
pub(crate) fn frames(path: &Path) -> Result<Option<IconFrames>, String>;
/// コマが 2 枚以上の GIF か。
pub(crate) fn animated_gif(path: &Path) -> bool;
```

- `resolve_script` は、`numbered` で `ファイル名00.ico` に解けたときだけ、01 から 99 までを同じ内側の関数で 1 つずつ探す。`NotFound` で止める。ほかの理由で断られたら `broken` に入れて止める。
- `frames` は、`probe_animation` の見出しで 2 つの上限を確かめてから `decode_frames`（α を掛けた形・今の `decode` と同じ）を呼ぶ。GIF は `probe_animation` が答えないので `Ok(None)` になる。

#### icon_override・seat_icons・tray_script（直す所だけ）

- `OwnIcon.image` と `ScriptIcon.picture`・`PictureChange::Replace` は、`PathBuf` の代わりに `TrayPicture` を持つ。
- `SeatIcon` に `run: u32` を足し、`compose(own, script, run)` が `TrayIcon.run` に入れる。
- `run` を増やすのは 2 か所: `tray_script` が当てた結果の `Applied.picture` が `Kept` でないとき、`sync_seat` が元の値を書いて `script.picture` が無いとき。
- `sync_seat` は `from_interval("icon.interval", …)` を呼ぶ。`icon.interval` だけが書かれていて `icon` が無いときは、絵が無いので読めない指定の記録だけを残す。
- `tray_script` は、`resolve_script` → `probe`（1 枚目だけ・今のまま）→ `from_options` → `script_picture` の順に組む。`playback` が連番として使えたはずなのに `broken` が在るときは、`tray_icon_playback_failed` を残して 1 枚目を止めて出す。
- 動く GIF: 指定が 1 つでも書かれていて、絵が `animated_gif` なら、`tray_icon_playback_ignored`（info）を残し、`playback` を `None` にする。descript の側も同じ。
- 絵を指さない差し替えのタグ（空のファイル名）に指定が書かれているときは、働く先が無いので、同じ記録を `reason="no_picture"` で残す。

**`tasktray-minimize` との約束**: 最小化用の `OwnIcon` に、`from_interval("icon.minimize.interval", …)` の答えを入れた `TrayPicture` を渡す。最小化と復帰で元の絵が入れ替わり、台本の絵が無いときは、`run` を増やす。台本の絵が在るときは増やさないので、台本の再生は最小化をまたいで続く。

## Data Models

- 指定とコマは、記憶にもファイルにも書かない。
- 取っ手の持ち主は `Film.frames.pictures`（か `Slot.picture`）だけで、`Slot` から外れるときに `OwnedIcon` の `Drop` が壊す。
- `run` の書き手は主スレッドの 2 か所だけ。表は比べるだけで変えない。

## Error Handling

| event | 段 | 欄 | いつ |
|---|---|---|---|
| `tray_icon_playback_set` | info | seat・ghost・file・frames（段の数）・pictures・timing・duration_ms・laps（ファイルの回数） | 再生を始めから組んだ（8.1） |
| `tray_icon_playback_failed` | warn | seat・ghost・file・reason（`frame NN: …`・`over_limit: …`・`all_delays_zero`・連番の断りの理由） | 1 コマ目で止めた（5.5・6.1・6.3） |
| `tray_icon_playback_option_unreadable` | warn | seat・ghost・option・value | 読めない指定（6.4） |
| `tray_icon_playback_value_unused` | info | seat・ghost・option・value | 数を取らない語の後ろの値（6.5） |
| `tray_icon_playback_ignored` | info | seat・ghost・file・options・reason（`animated_gif`・`no_picture`） | 働かせなかった指定（1.8） |
| `tray_icon_refused`（今ある） | warn → debug | op に `frame` が増える | コマの差し替えを断られた（6.6・6.7） |

- やめる記録: `tray_icon_interval_ignored`（`seat_icons.rs:79`）と `tray_icon_tag_playback_ignored`（`tasktray-ghost-icon`）。どちらも指定が働くようになるため。
- 拡大率の変化と立ち上げ直しでは `tray_icon_playback_set` を残さない。今の `tray_icon_updated` が `why` 付きで残る。
- コマの差し替えが通ったことは、どの水準にも残さない。

## Testing Strategy

### Unit Tests
- `tray_player_tests.rs`: 語ごとに、段と次の時刻の並びを数で比べる（1.5・2.3・2.7・2.8・2.9）。`runcount,3` が 3 周の後に最後の段で `wake: None` になる。遅れて呼んでも次の段の時刻がずれない（5.1）。10 時間飛ばしても抽選が 1 回・周期の再生が 1 回だけ（5.2）。10 ミリ秒の段が並ぶ絵で 1 周の長さが変わらず、終わりに最後の段が返る（5.4）。待ち時間が全部 0 で `None`、一部が 0 ならその段が出ない（5.5）。`resume` の後に続きの段が返り、段の数が減っても落ちない（4.5）。
- `ani_tests.rs`: 座標が 0 でない `.cur` を詰めた ANI（寸法 1 つと 2 つ）の見出しが、種類 1・中身の色の深さになる。長さが奇数の塊・短い `seq `。`rate` と `seq ` の在る・無しの 4 通り、塊の順の入れ替え、`seq ` の番号の範囲外・途切れた塊・`AF_ICON` なし・257 枚・257 段が `Err`、ANI でないものが `Ok(None)`（1.3・6.1・6.3・8.3）。1 ジフィの段を 60 並べて 1 周がちょうど 1000 ミリ秒。複数の寸法の `.ico` で、`icon_from_ico` と `load_file` が同じ寸法の絵を選ぶ（1.6）。
- `icon_playback_tests.rs`: 語の表と組み合わせの表の全行、`,` と `:`（2.11）、`--interval=foo --runcount=2` が 2 周になる（6.4）、`--duration` の 49・10001・0・`abc`（3.2）、`.ico` の表の全行（3.7・3.8）。
- `icon_image_tests.rs`: 連番が 00・01・03 のとき 2 枚で止まる、99 で止まる、02 がフォルダの外を指すリンクのとき `broken`（3.5・3.9・6.1）。APNG・WebP の検体のコマ・待ち時間・回数、`two_frames.gif` が `Ok(None)`、上限を越える見出しで画素を読まずに `Err`（1.3・6.3・7.3）。

### Integration Tests
- `tray_film_tests.rs`（代役の通知領域・時計・抽選。時刻は代役の数を進める）:
  - 2 体の片方を差し替え・消去・拒否しても、もう片方の差し替えの時刻が変わらない（1.7）。
  - 文言だけの `Set` で読みが 0 回・段が続く。`run` だけが違う `Set` で読み直して 1 コマ目から始まる（4.1・4.4）。
  - 寸法の変化と立ち上げ直しで、全部のコマを読み直し、同じ段から続く。終わった再生は最後のコマのまま（4.5・4.6）。
  - 10・30・49 ミリ秒の待ち時間で、時計を頼まれた時刻（`arm_frame`）どうしの間隔が 50 以上。毎回 12 ミリ秒遅れて起こしても、50 ミリ秒の絵で全部のコマが出る。400 ミリ秒遅れて起こすと、送るのは 1 枚だけで、途中のコマを送らない（5.2・5.3）。`seq ` が同じ絵を続けるとき呼ばない（5.8）。
  - 終わった再生と動かない絵だけのとき、時計が止まり、通知領域の呼び出しが 0（5.6・5.7）。
  - 差し替えが読みを 1 回も起こさない。差し替え・消去・寸法の変化の後に、前のコマの全部が落ちている（5.9・5.10）。
  - 差し替えを断られると、2 秒の試し直しまで送らず、警告は 1 回。通ったら今の時刻のコマ（6.6・6.7）。
  - 作り直しで全部が読めないとき、標準のアイコンになり、時計が止まる（6.8）。途中のコマだけ読めないとき 1 コマ目で止まり、警告 1 件（6.1）。
  - コマの差し替えで記録が増えない（8.2）。`tray_icon_playback_set` の欄（8.1）。
- `tray_shell_tests.rs`: `ShellOp::Frame` の中身が `NIF_ICON` だけ（7.1・7.5）。
- `tray_script_tests.rs`・`icon_override_tests.rs`・`seat_icons_tests.rs`: 「始め直す・続ける」の表の、主スレッドが関わる 6 行を `run` で比べる（4.1〜4.4・4.8・4.9）。台本の絵が `icon.interval` を使わない（1.2）。動く GIF の記録が警告でない（1.8）。
- 意図を変えて直すテストは、`icon.interval` と再生の指定を「使わず記録する」とする 2 つ（`seat_icons_tests.rs` の `interval_is_ignored_and_the_icon_still_sent` と、`tasktray-ghost-icon` の 6.1 のテスト）と、`tasktray-ghost-icon` の「10 回差し替えても `tray_icon_interval_ignored` が増えない」テストである。最後のものは、`tray_icon_playback_option_unreadable` が増えないことへ替える。`receiver_tests.rs` の `only_the_retry_timer_is_taken` は、番号 2 の時計を素通しと確かめているので、番号 2 も受けると直す。ほかは欄を足すだけで通す（8.6）。

### E2E（Windows 11 の実機・`tray_film_run.rs`）
1. ANI（`.ico` を詰めたものと `.cur` を詰めたもの）・APNG・WebP・連番の `.ico` を出し、時刻をずらして撮った写しで、2 つ以上のコマが見えること。撮る間隔は 1 周の長さの約数にしない（前の spec の測りで、同じコマに当たる誤りが起きた）。
2. 動く GIF が止まっていること。
3. 動いている間に、ツールチップを出したままにし、メニューを開いて項目を選べること。
4. 拡大率の変化とエクスプローラーの立ち上げ直しの後も動くこと。利用者の机に触るので、1 回だけ行う。

## Windows でしか測れない値

最初のタスクで測る。M1・M4・M5 は、確かめの走り（`AREKA_REACTOR_TRIAL`）に、標準のアイコンと別の絵を `ShellOp::Frame` で交互に出す筋書きを一時的に足して測る。M2・M3・M3b・M6 は、環境変数が無ければすぐ戻るテストで測る。結果は `measurements.md` に残す。数の目安に、根拠になる計測は無い。

| 番号 | 測ること | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|---|
| M1 | 50 ミリ秒ごとの差し替えを 0・1・3 つで続けたときの、areka とエクスプローラーの CPU | 1 つで、areka は 1 コアの 1% 以下、エクスプローラーは 5% 以下 | `MIN_SWAP_MS`。値は要件 5.3 に書かれているので、変える前に開発者に諮る | 変わらない |
| M2 | `HICON` 1 つの USER と GDI の取っ手の数 | USER 1・GDI 2 | `MAX_ICON_FRAMES`（要件 6.3 の値なので開発者に諮る）。それでも足りなければ、縮めた画素を持って出すコマだけ取っ手にする | `Frames.pictures` の中身だけが変わる |
| M3 | 読んで取っ手にするまでの時間とメモリの山。128×128 の 60 コマ・上限いっぱいの絵（APNG・WebP）・100 枚の連番 | 128×128 の 60 コマは 100 ミリ秒以下。上限いっぱいは数秒、メモリの山は約 256 MiB | 下の「M3 の判断」 | **変わりうる** |
| M3b | `resolve_script` が 100 枚の連番を主スレッドで探す時間 | 16 ミリ秒以下 | `icon_image` の内側の関数。ゴーストのフォルダの `canonicalize` を 1 枚ごとから 1 回に減らす | 変わらない |
| M4 | 差し替えの間、ツールチップが消えるか・ちらつくか。`NIF_ICON` だけで標準のツールチップが残るか | 残る・ちらつかない | `notify_data` の `Frame` に `NIF_TIP`・`NIF_SHOWTIP` を足す（文言は `Entry` に在る） | 変わらない |
| M5 | `WM_TIMER` の実際の間隔（50 ミリ秒ごとの差し替えの、間隔の最小と平均）と、メニューを開いている間・休止の後の届き方 | 50 ミリ秒の頼みに 47〜63 ミリ秒。メニューの間も届く。休止の後は 1 回だけ届く | `OsShell::arm_frame` と `receiver` の腕（起こし方だけを替える） | 変わらない |
| M6 | ANI の 1 コマ目が、`LoadImageW` で読んだ絵と画素まで同じか。検体は `.ico` を詰めたものと `.cur` を詰めたものの 2 つ | 同じ | `ani::icon_from_ico` の選び方。直せなければ、最初の段と同じ絵だけ `load_file` の取っ手を使う | 変わらない |

**M3 の判断**: 背景へ移すのは、128×128 の 60 コマが 100 ミリ秒を越えたときだけとする。越えたら、そこで止めて開発者に報告する。移すときは、先に 1 コマ目を出し、読み終わったコマの組を `TrayInput` の新しい腕で届け、`run` と寸法が今と同じときだけフィルムにする（メニューの絵の読み手 `menu_picture.rs` が先例）。`tray_player`・`ani`・主スレッドの側は変わらない。上限いっぱいの絵で、読む間だけメニューとほかのアイコンが待つことは受け入れる。待った後は、経過時間から今のコマへ進む。

**8.5 の測り方**: CPU は 60 秒ずつ、プロセスの CPU 時間の差で測る。10 分間の再生の前後に、メモリ・カーネルの取っ手の数と、`GetGuiResources` の USER・GDI の数を読む。使い切りの PowerShell で読み、製品のコードには足さない。差し替えの実際の間隔の最小は、通った差し替えを記録に残さない（8.2）ので、測る間だけ計器を足して測り、測り終えたら消す。使ったスクリプトは `measurements.md` に貼る。

## Security Considerations

- ANI は、台本や配布されたゴーストから届く信用できないファイルである。長さの欄は全部、残りの長さと比べてから使い、枚数の欄でメモリを取らない。OS へ渡す見出しは、確かめた値から組み直す。
- 連番も 1 枚ずつ、今の囲いの判定（`canonicalize`）を通す。
- APNG・WebP は、見出しで上限を確かめてから復号する。見出しと枚数が合わないファイルは、今の `read_frames` が断る。

## 文書の直し

- **`book/src/authors.md`**「通知領域のアイコンの絵」: 表の ANI・APNG・WebP を「動きます」に、動く GIF を「1 コマ目が止まったまま出ます。APNG か WebP にしてください」に分ける。`icon.interval` の語の表・止まるコマ・連番の `.ico` を足し、「areka では動きません」の段落を消す。版の印は、着地するときに次に出す版で付ける（`book/AUTHORING.md` の 7 章）。いつも動かすより `periodic` などで間を空けることを勧める。
- **`doc/compat-architecture.md`** の `icon` の動く画像の行（577 行目）: 今の正典に合わせて書き直し、要件の「決めたこと」1〜9（動く GIF を動かさないことを含む）と、下の「設計の話し合いで決めたこと」の ★ の 4 つを載せる。
- **網羅台帳**: 実装のときに、descript の `icon` の行と `\![set,tasktrayicon,…]` の行を直す。動く GIF の違いが残るので `status` は `degraded` のままにする。備考に、目録に `icon.interval`・`icon.minimize.interval` が無いことを書く。報告は道具で作り直す。
- `.kiro/steering/tech.md` の「機能 `gif` は足さない」は、そのまま正しい。

## 設計の話し合いで決めたこと

2026-12-30 に、次の全部を推奨案で確定した。★ は互換の記録（`doc/compat-architecture.md`）にも書く。

1. **50 ミリ秒の数え方**（5.3 を改めた）: 予定の時刻どうしで数える。1 回の起床で送るのは多くて 1 枚。
2. **動かない絵の読めない指定**（1.8 を改めた）: 値が読めないことの警告は、動かない絵でも残す。
3. **ANI の上限の数え方**（6.3）: 絵の数と段の数の両方に 256 を当てる。段に上限を置かないと、壊れたファイルで段の列が大きくなる。
4. ★ **descript の `icon` が `.ico` で、中身が動く画像のとき**: 動かす。要件 3.7 は差し替えのタグだけの決まりで、1.1 と用語は中身で決めている。
5. ★ **`--duration` の 0 と負の数**: 50 に収める（3.2 の「50 より小さい」）。
6. ★ **同じ指定が 2 つ以上**: 最後のものを使う（`tasktray-balloon` の `--title` と同じ）。
7. **`never` の絵**: 2 コマ目から後を読まない。そこが壊れていても、上限を越えていても、警告は出ない。
8. ★ **休止の後の `periodic`**: 時刻を過ぎていたら、起きたときに 1 回だけ再生する。
9. **立ち上げ直しで寸法が同じとき**: 今と同じに読み直し、動きは続ける（D6）。
10. **空のファイル名と再生の指定**: 指定を使わず、info の記録だけを残す。
11. **読む所**（D5）: reactor のスレッドで始める。128×128 の 60 コマが 100 ミリ秒を越えたら、実装を止めて開発者に報告する（M3 の判断）。

## Risks

- `tasktray-balloon` と同じファイル（`api.rs`・`tray.rs`・`tray_tests.rs`・`receiver.rs`・`mod.rs`・束縛）を触る。実装は 1 本ずつ進め、後の方が行数を測り直す。コマの差し替えで出ている通知が消えないかは、`tasktray-balloon` が先に着地していれば、その測り 11 の答えを使い、後ならそちらが測る。
- `tasktray-ghost-icon` の着地の形が設計と違えば、`†` の行を合わせ直す。
- エクスプローラーが答えないとき、`Shell_NotifyIconW` の時間切れまで reactor のスレッドが止まる。今も在る危険で、動くアイコンでは当たる機会が増える。1 回の起床で待つ時間切れは 1 回に抑える。
