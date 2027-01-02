# Design Document: tasktray-ghost-icon

## Overview

**Purpose**: 台本の `\![set,tasktrayicon,…]` で、そのゴーストの通知領域のアイコンの絵と文言を差し替え、取り消せるようにする。

**Users**: ゴーストの状態（知らせが在る・別のモードに入った、など）を通知領域で伝えたいゴーストの作者と、そのゴーストを使う利用者。

**Impact**: 今のアイコンは、席の部品（名前・今のゴースト）の変化だけで組まれている。この設計は、席ごとに「台本の差し替え」の値を 1 つ足し、descript から組んだ元の絵・既定の文言の上に重ねて送る。土台 `areka-reactor` には、絵が読めるかを答える関数を 1 つだけ足す。

語は requirements.md の用語に従う。この文書では、次の 3 語を足す。

- **席**: 起きているゴースト 1 体分の場所（`GhostSeatId`・`GhostSeat`）。切り替えの間も残る。
- **元の値**: 元の絵のファイルと既定の文言の組。
- **席を据え直す**: ゴーストの切り替え・読み直し・既定のゴーストへの戻しで、残した席へ新しいゴーストを入れること（`reseat_session`）。

### Goals
- 絵と文言を別々に差し替え、空のファイル名と `--reset` で戻せる。
- 断ったときは絵も文言も変えず、ゴースト・ファイル・理由を記録する。
- 席を据え直したとき、前の差し替えを 1 度も次のゴーストのアイコンに送らない。
- `tasktray-minimize` と `tasktray-icon-animation` が、この spec の部品を作り直さずに足せる。

### Non-Goals
- 絵を動かすこと（`tasktray-icon-animation`）。
- 最小化の絵と文言（`tasktray-minimize`）。
- `\![set,trayicon]` の綴り・`ValueNotify`・プロパティ `ghostlist(…).icon`。
- descript の `icon` の探し方の変更（ネットワーク上の場所の断りも、台本の側だけに入れる）。

## Boundary Commitments

### This Spec Owns
- 差し替えのタグの引数の読み分けと、受け口 `TrayIconCueSink`。
- 席ごとの差し替えの値（`ScriptIcon`）と、それを捨てる時点。
- 元の値と差し替えを重ねる決まり（`compose`）。
- 台本が指すファイルの断り方（ネットワーク上の場所・フォルダの外・連番の `.ico`）。
- `areka_reactor::probe_icon`（絵が読めるかの答え）。
- `sstp-receive` が先に着地しているときの、`EXECUTE` の `SetTrayIcon` のつなぎ（1.10）。

### Out of Boundary
- アイコンの登録・出し直し・消去・文言の切り詰め・絵の寸法合わせ（`tasktray-icon` が持つ `reactor_thread/tray.rs`・`tray_picture.rs`）。この spec は `TrayIcon` を送るだけで、これらの動きを変えない。
- 再生の指定の値の解釈。この spec は「再生の指定が在った」ことだけを読み、値は読まずに記録する。
- 最小化しているかどうかの状態と、`icon.minimize` の読み取り。
- 台本の出どころでタグを断る判定（`script_restriction.rs` に行を足さない）。
- SSTP の要求の読み・宛先とレベルの決め方・断りの順（`sstp-receive`）。1.10 では、その決まりの上で命令 1 つをつなぐだけにする。

### Allowed Dependencies
- `areka-runtime` → `areka-talk`（`TalkRunner`）。
- `areka`（本体）→ `areka-interface`（`ScriptCueSinks`）・`areka-ghost`（`BootCueSink`）・`areka-talk`（`TalkMeta`・`GhostPlace`）・`dola`・`areka-runtime`・`areka-session`・`areka-placement`（席の表）・`areka-sakura`（`talk_path`）・`areka-reactor`。
- `areka-reactor` は areka のほかのクレートの型（席・ゴースト・台本）を知らない。渡すのはパスと読み手の関数だけ。
- 依存のクレートを足さない。

### Revalidation Triggers
- `TrayIconCue` か `compose` の形が変わる → `tasktray-minimize`・`tasktray-icon-animation`。
- `GhostSeatCurrent` を、席を据える・据え直す以外の所で入れ直す変更が入る → 差し替えが意図せず消える。5.2・5.4 を見直す。
- `reseat_session` の中の順（部品の入れ直し → 起動の鍵を席に当てる）が変わる → 5.2・5.5 を見直す。
- `load_file` の読み方が変わる → `probe_icon` は同じ関数を呼ぶので追従する。別の読み方を足すときは、`probe_icon` も通ることを確かめる。

## Architecture

### Existing Architecture Analysis

- 席の部品 `GhostSeatNames` か `GhostSeatCurrent` が入れ直されると、observer が `sync_seat` を積む。`sync_seat` は descript.txt を読み、`TrayIcon { tip, label, image }` を組んで `Foundation::set_icon` へ送る（`crates/areka/src/reactor/seat_icons.rs`）。
- 絵は reactor のスレッドで読まれ、読めなければ標準のアイコンに替わる。失敗を主スレッドへ返す道は無い。そのため、送る前に読めるかを調べないと 3.3 を満たせない。
- `GhostSeatCurrent` を入れ直すのは、本番では `seat_session`（席を作る）と `reseat_session`（据え直す）の 2 か所だけである。descript の読み直し（`rewrite_seat_names`）は名前だけを入れ直す。バルーンの切り替えは中身の書き換えなので入れ直しにならず、SHIORI だけの読み直し（`rebuild_runtime_in_place`）は部品に触らない。この違いが、5.2 と 5.4 の区別とそのまま一致する。
- `reseat_session` は、部品の入れ直し → `put_session`（席を据えた知らせ `SeatBound` を送る。`seat_cues` がそれを読み、起動の鍵を席に当てる）の順に進む。差し替えを捨てるのを鍵を当てる所に置くと、先に走る `sync_seat` が前のゴーストの差し替えを次のゴーストへ送ってしまう。
- 切り替えの間は、降ろした後に更新の書き込みを待つことが在る（`ghost_switch_between.rs` の `boot_or_hold`）。この間は、前のゴーストの起動の鍵が席に残ったまま刻みが回る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph TalkThread
        Sink[TrayIconCueSink]
        Parser[parse_tray_icon]
    end
    subgraph MainThread
        Inbox[seat_cues BootInbox]
        Drain[tray_script drain]
        Resolve[icon_image resolve_script]
        Probe[probe_icon]
        State[SeatIcon]
        Discard[discard observers]
        Sync[seat_icons sync_seat]
        Compose[compose]
    end
    subgraph ReactorThread
        Tray[TrayIcons]
    end
    Sink --> Parser
    Sink --> Inbox
    Inbox --> Drain
    Drain --> Resolve
    Drain --> Probe
    Drain --> State
    Discard --> State
    Sync --> State
    State --> Compose
    Compose --> Tray
```

**Architecture Integration**:
- 形: 受け口は送るだけにし、ファイルと席に触るのは主スレッドにする。先例（`WindowOpenCueSink`・`seat_cues.rs`）と同じである。
- 依存の向き（本体の `reactor/` の中）: `icon_image`・`icon_override` → `seat_icons` → `tray_script`。左のファイルは右のファイルを引かない。
- 新しい部品の理由: 引数の読み分けは純粋な関数にしてファイルと席なしで試すため、差し替えの値は `seat_icons.rs` に「席を写す」と「台本を当てる」の 2 つの用を持たせないために分ける。
- 今の形を保つ所: 席の番号がアイコンの鍵であること、observer は送る仕事を積むだけにすること、`TrayIcon` の形。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の受け口 | `areka-runtime`・`areka`・`dola`（今の版） | タグの読み分けと送り | 依存の追加なし |
| World | `bevy_ecs` 0.20.1 | 席の部品・observer・`Input` 段の系 | 同上 |
| 絵 | `LoadImageW`・`areka-emo-atlas` の `WicDecoderArm` | 読めるかの確かめ | 今の読み方を呼ぶだけ |
| 通知領域 | `areka-reactor` の `Foundation::set_icon` | 当てる | 変更なし |

### 主な決め

| 決め | 内容 | 理由と、採らなかった案 |
|---|---|---|
| D1 受け口の置き場 | 合図の型と読み分けは `crates/areka-runtime/src/tray_icon_cue.rs`、送るだけの受け口は `crates/areka/src/reactor/tray_icon_sink.rs` | 受け口が持つ送り口 `BootSender` は本体の `seat_cues` の型なので、受け口も本体に置く（インストール・更新・窓を開く受け口と同じ）。読み分けは送り口を知らずに試せる |
| D2 受信端の道 | `seat_cues::open::<TrayIconCue>` で受け端を開き、受け口を `areka-interface` の `ScriptCueSinks` へ自分で登録する | 起動の鍵と席の対応・席の忘れが既に在り、SHIORI だけの読み直しでも結び直される。`areka-session` に新しい預かりを作る案は、ファイルを解く所が本体に在るので、本体へ渡す段が 1 つ増える |
| D3 差し替えの置き場 | 席の entity の部品 `SeatIcon`（元の値＋差し替え） | 席が消えると一緒に消える。`RuntimeWiring` に置く案は、窓の表が無い間に汲まれないので 1.7 を満たせない |
| D4 捨てる時点 | `Insert<GhostSeatCurrent>` の observer の中で、その場で捨てる | `sync_seat` は observer から積まれて後で走るので、observer どうしの順に関わらず、送るのは捨てた後になる |
| D5 読めるかの確かめ | 主スレッドで `probe_icon` を呼び、読めたときだけ差し替えの値を変える | 当てる前に決まるので、断ったときに戻す物が無い。失敗を reactor から返す案は、値を後から戻す仕組みと順番の番号が要る |
| D6 元の値を持つ | `sync_seat` が組んだ元の値を `SeatIcon` に持ち、差し替えのときは descript.txt を読み直さない | 台本が毎秒差し替えても、`icon.interval` と `icon` の記録が並ばない。descript.txt の書き換えは、今と同じく descript の読み直しで効く |
| D7 ネットワーク上の場所 | 台本の側の入り口 `resolve_script` の先頭で、書かれた字だけを見て断る | `icon_image::resolve`（descript の側）に入れると、`icon` の動きが変わる |

## File Structure Plan

### 新しいファイル
```
crates/areka-runtime/src/
├── tray_icon_cue.rs          # 差し替えの合図の型と、タグの読み分け
└── tray_icon_cue_tests.rs    # 読み分け
crates/areka/src/reactor/
├── tray_icon_sink.rs         # 差し替えのタグの受け口 TrayIconCueSink と、その登録
├── tray_icon_sink_tests.rs   # 送り・記録・トークごとの控え
├── icon_override.rs          # 席の元の値と差し替えの値・重ねる決まり・捨てる observer
├── icon_override_tests.rs    # 値の移り変わり・重ね合わせ・捨てる時点
├── tray_script.rs            # 届いた合図を汲み、解いて・確かめて・当てる系と記録
└── tray_script_tests.rs      # 代役の通知領域と代役の確かめで、差し替えの場面
crates/areka/src/reactor/probe_timing_tests.rs   # W1 の計測（環境変数が無ければすぐ戻る）
crates/areka/tests/reactor_real_run/
└── tray_script_run.rs        # 実機の確かめ（tray.rs から #[path] でつなぐ）
```

### 直すファイル（行数は 2027-01-01 の実測・`main` の `d206c1c90`）
- `crates/areka-runtime/src/lib.rs`（831） — `pub mod tray_icon_cue;`。
- `crates/areka-runtime/src/consumer_ledger.rs`（472） — 担当 `TrayIconSink`（正典の URL つき）と行 `("set", Some("tasktrayicon"), TrayIconSink)`。
- `crates/areka-runtime/src/consumer_ledger_test_support.rs`（234） — 見本 1 行。
- `crates/areka-runtime/src/strict_judges_tests.rs`（244） — `set,tasktrayicon` に担当が在り、`set,trayicon` に無いこと。
- `crates/areka-runtime/src/script_restriction_tests.rs` — 担当の種類を全部並べる分岐に、新しい担当を 1 行。
- `crates/areka/src/seat_cues.rs`（279） — 汲まずに捨てる差し替えの合図の記録。
- `crates/areka/src/seat_cues_test_support.rs`（86）・`seat_cues_tests.rs`（444） — 登録された受け口の数（3 → 4）と、足した線。
- `crates/areka/src/reactor/mod.rs`（33） — 新しい 3 つの登録。
- `crates/areka/src/reactor/seat_icons.rs`（142） — 組んだ元の値を `SeatIcon` に書き、送るのは `compose` の結果にする。断る理由の字は、今の `UnusablePicture` への変換をそのまま使う。
- `crates/areka/src/reactor/icon_image.rs`（102）・`icon_image_tests.rs`（237） — `resolve_script` と断る理由 2 つ。
- `crates/areka-reactor/src/reactor_thread/tray_picture.rs`（271）・`tray_picture_tests.rs`（327）・`reactor_thread/mod.rs`（674）・`lib.rs`（34） — `probe_icon` とその公開。
- `crates/areka/src/body_register_consumer_ledger_tests.rs` — 受け口 13 → 14。担当外を記録する受け口の数 11 → 12（新しい受け口も `debug` を残すため）。
- `crates/areka/src/body_register_order_tests.rs`・`body_register.rs` — `Input` の段の 1 つ目の組に、インストールの後の系を 1 つ足す（6 → 7）。`body_register.rs` は並びの説明だけを直す。
- `crates/areka/tests/reactor_real_run/tray.rs`（802） — `tray_script_run.rs` をつなぐ 2 行だけ。`tray_restart.rs` は、立ち上げ直しと拡大率の道具の見える範囲だけを広げてよい。
- `book/src/usage.md`・`book/src/authors.md`・`doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/sakura-script.toml` — 要件 9。`doc/ukadoc-coverage/report/` は道具（`ukadoc-survey` の `report`・`report-summary`）で作り直す。
- `sstp-receive` が先に着地しているときだけ: `crates/areka-sstp/src/execute.rs`（`Command` の値）・`crates/areka/src/sstp/execute.rs`（`match` の腕）とその兄弟のテスト。

`crates/areka/src/main.rs` は直さず、`body_register.rs` の登録の呼び出しも変えない（登録は、`register_body` が今も呼ぶ `reactor::register` の中で行うため）。`areka-session` も直さない（`runtime_sinks` は、登録された受け口を数を問わずに並べるため）。`seat_icons_tests.rs` も直さず、今の動きが変わっていないことの確かめに使う（7.1）。どのファイルも 1,000 行を超えない。

## System Flows

### 差し替え

```mermaid
sequenceDiagram
    participant T as 台本の再生
    participant K as TrayIconCueSink
    participant D as tray_script
    participant I as icon_image
    participant P as probe_icon
    participant S as SeatIcon
    participant F as Foundation
    T->>K: set tasktrayicon の合図
    K->>K: 引数を読み分ける
    K-->>D: TrayIconCue を送って刻みを起こす
    D->>D: 席にゴーストが居るかを見る
    D->>I: resolve_script
    I-->>D: パスか断る理由
    D->>P: 読めるか
    P-->>D: 読めたか理由
    D->>S: 差し替えの値を変える
    D->>F: compose の結果を送る
```

- 解けないか読めないときは、`SeatIcon` に触らずに警告を残して終わる。文言も変わらない。
- 取り消し（空のファイル名・`--reset`）は、解く段と確かめる段を通らない。
- 1 つの刻みに 2 つ以上届いたら、席を起きた順に、席の中は届いた順に 1 つずつ当てる。

### 席を据え直す

```mermaid
sequenceDiagram
    participant R as reseat_session
    participant O as discard observer
    participant S as SeatIcon
    participant Y as sync_seat
    participant B as seat_cues bind
    participant D as tray_script
    R->>O: GhostSeatCurrent の入れ直し
    O->>S: 差し替えを捨てて記録する
    R->>Y: 積まれた仕事
    Y->>S: 新しい元の値を書く
    Y->>Y: 新しい元の絵と既定の文言を送る
    R->>B: SeatBound で新しい起動の鍵を当てる
    B->>B: 前の起動の鍵の 汲んでいない合図を記録する
    D->>S: 次の刻みで 起動の台本の差し替えを当てる
```

| 出来事 | `GhostSeatCurrent` の入れ直し | 差し替え |
|---|---|---|
| ゴーストの切り替え・読み直し・既定への戻し・更新の後の読み直し | 在る | 捨てる |
| 異常で止まったゴーストの代わりに、既定のゴーストが同じ席で起きる | 在る | 捨てる（記録の理由は `ghost_replaced`） |
| 代わりを起こさずに席を降ろす | 席の entity ごと消える | 席と一緒に捨てる（`seat_closed`） |
| descript の読み直し（`ghost` を含む） | 無い（名前だけ） | 残す。差し替えていない側だけが新しい値になる |
| SHIORI だけの読み直し | 無い | 残す。起動の鍵は替わり、汲んでいない合図は `rebound` で捨てる（インストールと更新の頼みと同じ） |
| シェル・バルーンの切り替えと読み直し | 無い | 残す |
| 切り替えの最中（降ろしてから据えるまで） | 無い | 前の絵と文言を出し続ける |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 絵を替える | tray_script・icon_override | `drain`・`ScriptIcon::apply` | 差し替え |
| 1.2 | 文言を替える | tray_icon_cue・icon_override | `parse_tray_icon`・`compose` | 差し替え |
| 1.3 | テキストが無ければ変えない | tray_icon_cue・icon_override | `text: None` | 差し替え |
| 1.4 | 新しい差し替えに置き換える | icon_override | `ScriptIcon::apply` | 差し替え |
| 1.5 | ほかのゴーストを変えない | seat_cues・tray_script | 起動の鍵と席の対応 | 差し替え |
| 1.6 | 喋るゴーストへ当てる | TrayIconCueSink | ゴーストごとの受け口・出どころを見ない | 差し替え |
| 1.7 | 窓が見えない間も当てる | tray_script | `Input` 段の系・`WakingSender` | 差し替え |
| 1.8 | 長さと制御文字 | 今の `tray.rs` の `tip_units` | `TrayIcon.tip` | — |
| 1.9 | 再生を止めない | TrayIconCueSink | 送るだけ | 差し替え |
| 1.10 | SSTP の `SetTrayIcon` | tray_icon_cue・TrayIconCueSink・seat_cues・`sstp/execute.rs` | `parse_tray_icon`・`tray_icon_sender` | — |
| 2.1 | 探す順 | icon_image | `resolve_script` | 差し替え |
| 2.2 | 受け付ける絵 | tray_picture | `probe_icon`＝`load_file` | 差し替え |
| 2.3 | 1 コマ目 | 今の `load_file`・`decode` | `TrayIcon.image` | — |
| 2.4 | 寸法と余白 | 今の `load_file`・`fit` | 同上 | — |
| 2.5 | 書き換えた絵を出す | tray_script | 同じパスでも必ず送る | 差し替え |
| 3.1 | 見つからない | icon_image・tray_script | `IconUnusable::NotFound` | 差し替え |
| 3.2 | フォルダの外 | icon_image・tray_script | `IconUnusable::OutsideGhost` | 差し替え |
| 3.3 | 絵として読めない | tray_picture・tray_script | `probe_icon`・`IconUnusable::Unreadable` | 差し替え |
| 3.4 | 欄が無い | tray_icon_cue | `TagRefusal::NoFileField` | — |
| 3.5 | もう居ない・替わった | seat_cues・tray_script | `tray_icon_tag_dropped` | 据え直し |
| 3.6 | 台本を続ける | TrayIconCueSink・tray_script | 記録だけ | — |
| 3.7 | ネットワーク上の場所 | icon_image | `IconUnusable::NetworkPath` | 差し替え |
| 3.8 | ファイル名の欄に指定 | tray_icon_cue | `TagRefusal::OptionInFileField` | — |
| 3.9 | 出し直しで読めない | 今の `tray.rs` の `load` | `reapply`・`set` | — |
| 4.1 | 絵だけ戻す | tray_icon_cue・icon_override | `PictureField::Restore` | — |
| 4.2 | 絵を戻して文言を替える | 同上 | 欄ごとの読み | — |
| 4.3 | 全部戻す | 同上 | `TrayIconDirective::Reset` | — |
| 4.4 | `--reset` の後ろを使わない | tray_icon_cue | 同上 | — |
| 4.5 | 差し替えが無いときの取り消し | icon_override・tray_script | `Applied::changed` | — |
| 4.6 | 取り消した時点の名前と `icon` | seat_icons・icon_override | `SeatIcon.own` | — |
| 5.1 | 台本の後も保つ | icon_override | 席の部品 | — |
| 5.2 | 起き直しで捨てる | icon_override | `Insert<GhostSeatCurrent>`・`Remove<GhostSeat>` | 据え直し |
| 5.3 | 切り替えの間は前のまま | icon_override・tray_script | 部品が残る・居ない席の合図を捨てる | 据え直し |
| 5.4 | ほかの読み直しでは保つ | icon_override・seat_icons | 名前だけの入れ直し | 据え直し |
| 5.5 | 起動の台本の差し替え | seat_cues・tray_script | 鍵を当てた後に汲む | 据え直し |
| 5.6 | 立ち上げ直し・拡大率 | 今の `tray.rs` の `reapply` | 表が `TrayIcon` を持つ | — |
| 5.7 | 引き継がない | icon_override | 記憶に書かない | — |
| 6.1 | 再生の指定を働かせない | tray_icon_cue | `ParsedTag.playback` | — |
| 6.2 | テキストの位置の再生の指定 | tray_icon_cue | `text: None` | — |
| 6.3 | カンマで分かれた値 | tray_icon_cue | `ParsedTag.playback` | — |
| 6.4 | 連番の `.ico` | tray_icon_cue・icon_image | `numbered` | 差し替え |
| 6.5 | 読めない値でも断らない | tray_icon_cue | 値を読まない | — |
| 6.6 | テキストの欄の `--reset` など | tray_icon_cue | `ParsedTag.text_option` | — |
| 7.1 | 差し替えが無い間は同じ | seat_icons・icon_override | `compose` が元の値を返す | — |
| 7.2 | メニューとクリック | 変更なし | `IconId`＝席の番号 | — |
| 7.3 | アイコンが無いとき | 今の `Foundation::set_icon` | 送らずに終わる | — |
| 7.4 | イベントを足さない | 全体 | kanade に触らない | — |
| 7.5 | `trayicon` を受けない | TrayIconCueSink・consumer_ledger | 行を足さない | — |
| 7.6 | 何も無い間は呼ばない | tray_script | 合図が無ければ送らない | — |
| 8.1 | 当たった記録 | tray_script | `tray_icon_script_applied` | 差し替え |
| 8.2 | 捨てた記録 | icon_override | `tray_icon_script_discarded` | 据え直し |
| 8.3 | 台本の検査 | consumer_ledger | 台帳の行 | — |
| 8.4 | 決定論テスト | Testing Strategy | 代役 3 つ | — |
| 8.5 | 実機 | `tray_script_run.rs` | — | — |
| 8.6 | 今のテスト | Testing Strategy | 数の書き換えだけ | — |
| 9.1 | 説明書 | 文書 | — | — |
| 9.2 | 互換の記録 | 文書 | — | — |
| 9.3 | 網羅台帳 | 文書 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| tray_icon_cue | areka-runtime | タグを読み分ける | 1.2, 1.3, 1.10, 3.4, 3.8, 4.1–4.4, 6.1–6.6 | `TalkRunner`（P0） | Service |
| tray_icon_sink（`TrayIconCueSink`） | areka | タグを拾って送る | 1.6, 1.9, 1.10, 3.6, 7.5 | tray_icon_cue（P0）・`ScriptCueSinks`（P0）・seat_cues（P0） | Event |
| consumer_ledger | areka-runtime | 担当の表 | 7.5, 8.3 | — | State |
| seat_cues | areka | 合図を席に当てる | 1.5, 3.5, 5.5 | 席の表（P0） | State |
| icon_image | areka | 台本のファイルを解く | 2.1, 3.1, 3.2, 3.7, 6.4 | `talk_path`（P0） | Service |
| tray_picture（`probe_icon`） | areka-reactor | 読めるかを答える | 2.2, 3.3 | `load_file`（P0） | Service |
| icon_override | areka | 値・重ね合わせ・捨てる | 1.4, 4.5, 4.6, 5.1–5.4, 5.7, 7.1, 8.2 | 席の部品（P0） | State |
| seat_icons | areka | 元の値を組んで送る | 4.6, 5.4, 7.1 | icon_override（P0） | Event |
| tray_script | areka | 合図を当てる | 1.1, 1.5, 1.7, 2.5, 3.1–3.3, 3.5, 7.6, 8.1 | 上の全部（P0） | Batch |

### areka-runtime

#### tray_icon_cue

| Field | Detail |
|-------|--------|
| Intent | 差し替えのタグの引数を読み分ける |
| Requirements | 1.2, 1.3, 1.10, 3.4, 3.8, 4.1, 4.2, 4.3, 4.4, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6 |

**Contracts**: Service [x]

##### Service Interface
```rust
/// 差し替えのタグ 1 つの頼み。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconCue {
    pub directive: TrayIconDirective,
    /// 実行したゴースト（`begin_talk` で受けたもの）。
    pub runner: TalkRunner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayIconDirective {
    /// `text` の `None` は「文言を変えない」。
    Set { picture: PictureField, text: Option<String> },
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureField {
    /// 空のファイル名。
    Restore,
    /// `numbered` は `--duration` が書かれていて、連番の先頭を先に探す `.ico`。
    File { written: String, numbered: bool },
}

/// 読み分けの結果（`tasktrayicon` より後ろの引数を受ける）。
pub struct ParsedTag<'a> {
    pub directive: TrayIconDirective,
    /// 働かせなかった再生の指定（分かれた値も含む・書かれた順）。
    pub playback: Vec<&'a str>,
    /// テキストの欄に在った `--reset` か知らない指定。
    pub text_option: Option<&'a str>,
    /// どれでもない余りの引数。
    pub extra: Vec<&'a str>,
}

pub enum TagRefusal<'a> {
    NoFileField,
    OptionInFileField(&'a str),
}

pub fn parse_tray_icon<'a>(args: &[&'a str]) -> Result<ParsedTag<'a>, TagRefusal<'a>>;
```

**読み分けの決まり**（上から順に見る）

| 欄 | 書かれたもの | 結果 |
|---|---|---|
| ファイル名 | 欄が無い | `NoFileField` |
| ファイル名 | `--reset`（ちょうどこの字） | `Reset`。後ろの引数は読まず、記録もしない |
| ファイル名 | 再生の指定・知らない指定 | `OptionInFileField` |
| ファイル名 | 空 | `Restore` |
| ファイル名 | ほか | `File` |
| テキスト | 無い・空 | `text: None` |
| テキスト | 再生の指定 | `text: None`・`playback` に入れる |
| テキスト | `--reset`・知らない指定 | `text: None`・`text_option` に入れる |
| テキスト | ほか | `text: Some` |
| 3 番目から後ろ | 再生の指定 | `playback` に入れる |
| 3 番目から後ろ | `--interval`（値の在る無しを問わない）の直後で、指定の形でないもの 1 つ | `playback` に入れる |
| 3 番目から後ろ | ほか | `extra` に入れる |

- **指定の形**は、`--` の直後が ASCII の英字のもの。`-- 値`・`--5`・`---` は指定と見ず、ファイル名か文言として扱う。
- 指定の名前は `=` より前で、小文字ちょうどで比べる。`--Duration=50` と `--reset=1` は知らない指定になる（`WindowStateCueSink` の比べ方と同じ）。
- `numbered` は、テキストの欄から後ろのどこかに `--duration` か `--duration=…` が在り、書かれたファイル名が `.ico`（大小を問わない）で終わるときに真になる。
- テキストは 2 番目の欄だけから取る。`--interval=random,5,お知らせ` の「お知らせ」は文言にならず `extra` に入る。
- 引用符は台本の字句の段で外れるので、`"--foo"` と `--foo` は区別できない。`--` に英字が続く文言は書けない。

#### consumer_ledger
- `CommandConsumer::TrayIconSink` を足し、説明に `\![set,tasktrayicon,…]` の正典の URL を書く。URL は、網羅台帳の行の鍵と同じ目録の項目を指すものにする。
- `check_script` は strict の判定（`ArekaStrictJudges`）を通してこの表を引くので、行を足すだけで 8.3 を満たす。

### areka（本体）

#### tray_icon_sink

| Field | Detail |
|-------|--------|
| Intent | 差し替えのタグを拾い、実行したゴーストの置き場を添えて送る |
| Requirements | 1.6, 1.9, 1.10, 3.6, 7.5 |

**Contracts**: Event [x]

```rust
pub(crate) struct TrayIconCueSink { /* tx: BootSender<TrayIconCue>, runner: TalkRunner */ }
impl TrayIconCueSink {
    pub(crate) fn new(tx: BootSender<TrayIconCue>) -> Self;
}
/// 受け端を開き、受け口を `ScriptCueSinks` へ登録する（プロセスに 1 回・`reactor::register` から）。
pub(super) fn register(world: &mut World);
```

**受け口の働き**
- `("set", "tasktrayicon")` の組だけを拾い、ほかは `debug` で読み飛ばす。開けない荷物の `set` に警告を出すのは今までどおり `ZOrderCueSink` で、この受け口は `debug` だけにする。
- `begin_talk` で `TalkMeta.runner` を控える。`Clone` を持たず、`clone_box` は控えを既定に戻す（`ReadmeCueSink` と同じ）。`bind_boot` は、受けた起動の鍵を送り口へ渡す（`WindowOpenCueSink` と同じ）。
- 出どころ（`ScriptOrigin`）は見ない。
- パラレルの流れ（`\![parallel]`）の中のタグは効かない。流れで当てる命令の一覧（`areka-sakura` の `APPLIED_COMMANDS`）に足さないので、組み立てが警告 `parallel_tag_discarded` を残して読み捨て、この受け口には届かない。
- ファイル・World・OS には触らない。送り口が `Unsent::Closed` を返したら警告を残して台本を続ける。

**SSTP の `SetTrayIcon`**（`sstp-receive` が先に着地しているときだけ・1.10）
- `areka-sstp` の `Command` に値を足し、501 の `Fixed` を外す。リモート不可の印は残すので、`external` は今までどおり宛先を選ぶ前に 420 になる。
- 引数の前に `tasktrayicon` を付けて `parse_tray_icon` で読み、`TagRefusal` になるものは 400 とする。読めたら `TrayIconCueSink` に合図を 1 つ渡し、当たるのを待たずに 204 とする。ファイルが見つからないなどの断りは、台本のときと同じく記録にだけ残る。
- 受け口は、宛先の席の今の起動の鍵を持つ送り口（`seat_cues` の `tray_icon_sender`。インストールの `install_sender` と同じ形）から作り、`begin_talk` で宛先のゴーストの名前と置き場を渡す。
- `sstp-receive` の申し送りは `parse_tray_icon` を `pub(crate)` にすると書くが、呼ぶ側は別のクレート（`areka`）なので届かない。台本の受け口も `areka` に在り、`parse_tray_icon` は `pub` なので、読めるかを答える別の関数は足さない。
- `sstp-receive` が後に着地するなら、この節の物は作らない。

#### seat_cues

| Field | Detail |
|-------|--------|
| Intent | 差し替えの合図を、インストール・更新の要求と同じ道で席に当てる |
| Requirements | 1.5, 3.5, 5.5 |

```rust
/// 機能の受け端を開き、鍵の無い送り口を返す（既存）。`T` に `TrayIconCue` を入れて使う。
pub(crate) fn open<T: 'static>(world: &mut World) -> BootSender<T>;
/// 届いている要求を、席を起きた順・席の中は届いた順に全件取り出す（既存）。
pub(crate) fn take<T: 'static>(world: &mut World) -> Vec<(GhostSeatId, T)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropReason { Rebound, SeatClosed, GhostGone, Exiting }
/// 起動 `boot` の、窓口へ渡していない合図を、届いた順に写して返す（新規・取り出さない）。
fn unread_cues(world: &mut World, boot: BootKey) -> Vec<TrayIconCue>;
/// 当てずに捨てた合図を記録する（`tray_script` も呼ぶ）。
pub(crate) fn record_dropped(seat: GhostSeatId, cue: &TrayIconCue, reason: DropReason);
```
- ゴーストを起こすたびに、`areka-session` の `runtime_sinks` が、登録された受け口の複製に起動の鍵を渡す。受け口は合図に鍵を添えて送り、`take` が鍵の当たっている席を答える。
- 席に別の鍵を当てるとき（`bind`）と席を忘れるとき（`forget`・鍵を消す前）に、前の鍵の、汲んでいない差し替えの合図を 1 件ずつ `record_dropped` で記録する。今の `unread` は数だけを返し、名前とファイルが要るこの記録には使えないので、合図を返す `unread_cues` を足す。合図そのものは、今と同じく、鍵が席を失った後の `take` が捨てる。ゴーストの名前は合図の `runner.name` から取る。鍵を当てる時点では席の名前が次のゴーストに替わっているためである。
- 捨てた記録はここに置き、`tray_script` から呼ぶ。`seat_cues` は `reactor/` を引かない。
- `file` の欄は、書かれたファイル名にする。取り消しの合図では、空のファイル名なら空、`--reset` なら `--reset` と書く。
- インストールと更新の記録（`seat_cue_requests_dropped`）の欄と出る条件は変えない。

#### icon_image

| Field | Detail |
|-------|--------|
| Intent | 台本が指すファイルを、ゴーストのフォルダの中の在るファイルに解く |
| Requirements | 2.1, 3.1, 3.2, 3.7, 6.4 |

```rust
pub(crate) enum IconUnusable {
    NotFound { last_tried: PathBuf },
    OutsideGhost { path: PathBuf },
    Unreadable { path: PathBuf, error: String },
    /// 台本の側だけが返す。
    NetworkPath { written: String },
    /// 合図に置き場が付いていない（台本の側だけが返す）。
    NoPlace { written: String },
}
// 記録の欄 `file` と `reason` の値は、今の `From<IconUnusable> for UnusablePicture` に 2 つの理由を足して作る。

/// 台本が指す絵を解く。`exists` は在るかどうかの問い合わせ（本番は `Path::exists`）。
pub(crate) fn resolve_script(
    place: Option<&GhostPlace>,
    written: &str,
    numbered: bool,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, IconUnusable>;
```
- 手順は、⑴ `written` の先頭 2 文字がどちらも `\` か `/` なら `NetworkPath`、⑵ `place` が無ければ `NoPlace`、⑶ `numbered` なら末尾の `.ico` の前に `00` を入れた名前を探す、⑷ 書かれた名前を探す、の順である。⑴ と ⑵ では `exists` を 1 度も呼ばない。
- ⑶ で書かれた名前へ進むのは `NotFound` のときだけにする。連番の先頭が在って使えないとき（フォルダの外・読めない）は、その理由で断る。6.4 の「無ければ」を字のとおりに読んだ。
- ⑶ と ⑷ の探し方と囲いの判定は、今の `resolve` と同じ内側の関数を使う。今の `resolve` の働きと断る理由は変えない。囲いの判定（`canonicalize`・`is_file`）は `exists` を通らないので、フォルダの外と連番のテストは本物のファイルで行う。
- ⑴ は `\\server\…`・`//server/…`・`\/server`・`\\?\…`・`\\.\…` を断る。`\` 1 つで始まる形は、`ghost/master` のドライブの根からのパスになるので、囲いの判定に任せる。
- 囲いの中のリンクがネットワーク上の場所を指しているときは、在るかの問い合わせがリンクの先へ届く。3.7 は書き方だけを断る決まりで、リンクは利用者のパソコンの中の設定なので、この形は受け入れる。

#### icon_override

| Field | Detail |
|-------|--------|
| Intent | 席の元の値と差し替えの値を持ち、重ね、捨てる |
| Requirements | 1.4, 4.5, 4.6, 5.1, 5.2, 5.3, 5.4, 5.7, 7.1, 8.2 |

**Contracts**: State [x]

```rust
/// 差し替えの下に敷く絵と文言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnIcon {
    pub(crate) label: String,
    /// 元の値を組んだときのゴーストのフォルダ。
    pub(crate) dir: PathBuf,
    pub(crate) tip: String,
    pub(crate) image: Option<PathBuf>,
}

/// 台本の差し替え（絵と文言は別々）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ScriptIcon {
    picture: Option<PathBuf>,
    text: Option<String>,
}

/// 席のアイコンの値（席の entity の部品）。
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeatIcon {
    pub(crate) own: OwnIcon,
    pub(crate) script: ScriptIcon,
}

/// 解いて確かめた後の変更。
pub(crate) enum IconChange {
    Set { picture: PictureChange, text: Option<String> },
    Reset,
}
pub(crate) enum PictureChange { Restore, Replace(PathBuf) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect { Kept, Replaced, Restored }
pub(crate) struct Applied { pub(crate) picture: Effect, pub(crate) text: Effect }
impl Applied {
    /// どちらかが `Kept` でない。
    pub(crate) fn changed(&self) -> bool;
}

impl ScriptIcon {
    pub(crate) fn apply(&mut self, change: IconChange) -> Applied;
    pub(crate) fn is_empty(&self) -> bool;
}

/// 差し替えが在ればそれを、無ければ `own` の値を、絵と文言で別々に選ぶ。
pub(crate) fn compose(own: &OwnIcon, script: &ScriptIcon) -> TrayIcon;

pub(crate) fn register(world: &mut World);
```
- `apply`: 戻す指示でも、その側に差し替えが無ければ `Kept` を返す（4.5）。`Replace` は同じパスでも `Replaced` を返すので、必ず送られる（2.5）。
- `label` は常に元の値のもの（記録に載せるゴーストの名前）で、差し替えても変わらない。
- **捨てる observer**（2 つ）
  - `Insert<GhostSeatCurrent>`: 席に `SeatIcon` が在れば、`script` をその場で空にする。空でなかったときだけ記録する。記録の名前は `own.label`（この時点では前のゴーストの名前が残っている）、理由は、`own.dir` と新しい `GhostSeatCurrent` のフォルダ名が同じなら `ghost_reloaded`、違えば `ghost_replaced`。比べるのはフォルダの名前だけにし、`areka_ghost::same_folder_name` を使う（切り替え先を写しから起こすと、同じゴーストでも置き場が変わるため）。
  - `Remove<GhostSeat>`: 空でなければ `seat_closed` を記録する。値は entity と一緒に消える。`FirstExit` が在るときは記録しない（全部を終わらせる途中のため）。
- 値は記憶に書かない。

**後の spec との約束**
- `tasktray-minimize`: 最小化の間は、`own` の代わりに `icon.minimize` の絵と最小化用の文言を入れた `OwnIcon` を `compose` に渡す。`compose` は差し替えを常に上に重ねるので、「台本の差し替えが優先」と「取り消すと `icon.minimize` に戻る」の両方が決まる。`icon.minimize` が無いときに `icon` の絵を入れるのは渡す側の役目である。
- `tasktray-icon-animation`: `parse_tray_icon` は再生の指定を `playback` に集めている。値の型を足して `TrayIconDirective::Set` に渡し、`ScriptIcon` に並べて持てばよい。取り消しと据え直しは、この spec の `Reset` と捨てる observer がそのまま使える。`resolve_script` の `numbered` は先頭の 1 枚だけを返すので、2 枚目から後ろを探す所は後の spec が足す。

#### seat_icons（直す所だけ）
- `sync_seat` は、今と同じ手順で元の値を組み、`SeatIcon` が在れば `own` だけを書き換え、無ければ差し替えが空の `SeatIcon` を足す。続けて `send_current` を呼ぶ。
```rust
/// 席の今の値を重ねて土台へ送る（`SeatIcon` の無い席・終了の後は何もしない）。
pub(crate) fn send_current(world: &mut World, seat: Entity);
```
- 差し替えが空なら、送る中身も回数も今と同じである（7.1）。

#### tray_script

| Field | Detail |
|-------|--------|
| Intent | 届いた合図を、解いて・確かめて・席の値に当てる |
| Requirements | 1.1, 1.5, 1.7, 2.5, 3.1, 3.2, 3.3, 3.5, 3.6, 7.6, 8.1 |

**Contracts**: Batch [x]

```rust
pub(crate) fn register(world: &mut World);
/// `Input` 段の系。
fn drain(world: &mut World);
/// 絵が読めるかの確かめを差し替えられる本体。
fn drain_with(world: &mut World, probe: impl FnMut(&Path) -> Result<(), String>);
```
- Trigger: `Input` 段の `InputSlot::BeforeChoiceDrain` の組で、`install::desk::drain` の後（組の最後）。本体の系は必ずどれかの組に入れ、前後を名前で決める今の決まりに従う。`WakingSender` が次の刻みを起こす。窓も窓の表も読まないので、隠れている席でも同じに動く。
- 合図が無ければ、席にも土台にも触らずに戻る（7.6）。
- 席ごとの手順: `FirstExit` が在れば `Exiting` で捨てる → 席の表 `GhostSeats` にセッションが無いか、席に `SeatIcon` が無ければ `GhostGone` で捨てる → `File` なら `resolve_script` と `probe` → `ScriptIcon::apply` → `changed` なら `send_current` と記録。
- 解く段・確かめる段・当てる段は別の関数に分ける。確かめる時間が長すぎたときに、確かめる段だけを背景のスレッドへ移せるようにするためである（「Windows でしか測れない値」の W1）。
- 確かめに失敗したら `IconUnusable::Unreadable` に入れ、解く段の失敗と同じ形で記録する。
- アイコンが出ていないとき（Windows App Runtime が無いなど）も値は変わり、送った先の `Foundation` が何もしない。

### areka-reactor

#### tray_picture の `probe_icon`

```rust
/// 通知領域へ当てるときと同じ読み方で、絵のファイルが読めるかを答える。
///
/// どのスレッドからでも呼べる。呼ぶスレッドの COM は、`decode` が要る形で初期化しておく。
pub fn probe_icon(
    file: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
) -> Result<(), String>;
```
- 中身は `load_file(file, decode, tray_icon_side())` を呼び、できた取っ手をその場で壊す。`load_file` はスレッドに結びつく物を持たない（`LoadImageW`・`CreateIconFromResourceEx`・`DestroyIcon` を同じ呼び出しの中で使い切る）。
- 寸法は当てるときと同じ関数で測る。複数の寸法を持つ `.ico` では、当てるときに選ばれる絵を読むことになる。確かめと当てる間に拡大率が変わったときは、別の寸法の絵が読めずに標準のアイコンになりうる。3.9 と同じ見え方なので受け入れる。
- `decode` には、`desk::config` が `TraySource` に渡しているのと同じ `icon_image::decode` を渡す。主スレッドの COM は `WinApp` が MTA で初期化済みで、`icon_image` の今のテストも MTA で読んでいる。
- `Foundation` のメソッドにしないのは、土台が使えないときにも答えが要り、土台の状態を使わないためである。

## Data Models

- `SeatIcon` は席 1 つに 1 つで、`own` は必ず在り、`script` は空でよい。
- 不変の条件: `script.picture` に入るのは、`resolve_script` と `probe` を通ったパスだけ。`script.text` に空の文字列は入らない。
- 書き手: `own` は `sync_seat` だけ、`script` は `tray_script`（当てる）と `icon_override` の observer（捨てる）だけ。全部が World のスレッドで動く。
- ファイルや記憶には書かない。

## Error Handling

断るときは、値に触る前に終える。台本へは何も返さず、メッセージボックスも出さない。

| event | 段 | 欄 | いつ |
|---|---|---|---|
| `tray_icon_tag_refused` | warn | ghost・reason（`no_file_field`／`option_in_file_field`）・arg | 受け口で断った（3.4・3.8） |
| `tray_icon_tag_option_as_text` | warn | ghost・arg | テキストの欄に `--reset` か知らない指定（6.6） |
| `tray_icon_tag_playback_ignored` | info | ghost・options | 再生の指定を働かせなかった（6.1） |
| `tray_icon_tag_extra_ignored` | warn | ghost・args | 余りの引数（カンマの入った文言を引用符で囲み忘れた、など） |
| `tray_icon_tag_send_failed` | warn | ghost | 受信端が無い |
| `tray_icon_script_refused` | warn | seat・ghost・file・reason（`not_found`／`outside_ghost`／`network_path`／`no_place`／`unreadable: …`） | 解けない・読めない（3.1・3.2・3.3・3.7） |
| `tray_icon_tag_dropped` | info | seat・ghost・file・reason（`rebound`／`seat_closed`／`ghost_gone`／`exiting`） | 当てる相手が居ない（3.5）。`file` は、空のファイル名なら空、`--reset` なら `--reset` |
| `tray_icon_script_applied` | info | seat・ghost・picture と text（`replaced`／`restored`／`kept`）・file | 当たった（8.1） |
| `tray_icon_script_discarded` | info | seat・ghost・reason（`ghost_reloaded`／`ghost_replaced`／`seat_closed`）・picture と text（在ったか） | 捨てた（8.2） |

- 取り消しのタグが来て何も変わらなかったときは `debug` だけを残す（4.5）。
- 当てた後の失敗（出し直しで読めない）は、今の `tray_icon_image_unusable` がそのまま残す（3.9）。

## Testing Strategy

代役は 3 つ使う。通知領域は今の `FakeTray`、絵が読めるかは `drain_with` に渡す関数、在るかどうかは `resolve_script` に渡す関数である。席の「ゴーストが居る」は、`GhostSession::for_test` を `areka-session` の `test-support` の関数（`seat_for_test`・`seat_slot_for_test`、2 体のときは `seat_session`）で席に据えて作る。

### Unit Tests
- `tray_icon_cue_tests.rs`: 読み分けの表の全行（1.3・3.4・3.8・4.1〜4.4・6.1〜6.6）。`raw_args` の形で `["tasktrayicon"]` と `["tasktrayicon",""]` が別の結果になること。`--interval=random,5` の `5` が文言にならないこと。
- `tray_icon_sink_tests.rs`: `set,trayicon` を拾わないこと（7.5）。`clone_box` の後に前のトークの `runner` が残らないこと。受信端が閉じていても落ちないこと（3.6）。
- `icon_image_tests.rs`: ネットワーク上の場所の書き方 5 つで、`exists` が 1 度も呼ばれないこと（3.7）。`ghost/master` が先であること（2.1）。連番の先頭が在る・無い・両方無い・先頭がフォルダの外（6.4）。今の `resolve` が `\\…` の `icon` を今と同じ理由で扱うこと。
- `icon_override_tests.rs`: `apply` の全部の組み合わせと `Applied`（1.4・4.5）。`compose` が絵と文言を別々に選ぶこと。`own` を最小化用の値に替えても差し替えが勝ち、取り消すと `own` の値になること（`tasktray-minimize` との約束）。
- `tray_picture_tests.rs`: `probe_icon` が `.ico`・ANI・読み手が読む PNG で `Ok`、どちらも読めないファイルで理由つきの `Err` になること（2.2・3.3）。

### Integration Tests（World を使う・`tray_script_tests.rs`）
- 絵と文言が替わり、2 体のもう片方には仕事が 0 であること（1.1・1.2・1.5）。
- 断る理由ごとに、仕事が 0 で、`SeatIcon` が変わらず、警告が 1 件であること（3.1・3.2・3.3・3.7）。
- 同じパスで 2 回差し替えると 2 回送ること（2.5）。10 回差し替えても、`tray_icon_interval_ignored` が増えないこと（D6）。
- 据え直し: 名前と `GhostSeatCurrent` を一緒に入れ直すと、送られるのが新しい元の値の 1 回だけで、前の差し替えが 1 度も送られないこと。続けて当てた鍵の合図が当たること（5.2・5.5・8.2）。違うフォルダの既定のゴーストへ同じ席で戻す形でも、同じに捨てること。捨てる observer を外すと赤になることも確かめる。
- 名前だけの入れ直しで差し替えが残り、差し替えていない側だけが新しくなること（5.4・4.6）。起動の鍵だけの当て直しで残ること（SHIORI だけの読み直し）。
- セッションの居ない席に届いた合図が `ghost_gone` で捨てられ、アイコンが変わらないこと（3.5・5.3）。
- 窓を持たない席で当たること（1.7）。合図の無い刻みで仕事が 0 であること（7.6）。
- `sstp-receive` が先に着地しているとき: `SetTrayIcon` の合図の中身・204・400・420（1.10）。
- 直しの要る今のテストは、受け口の数（登録された受け口 3 → 4・台帳のテスト 13 → 14・担当外を記録する受け口 11 → 12）・担当を並べる分岐の 1 行・`Input` の段の 1 つ目の組の並び（6 → 7）だけである（8.6）。数は 2027-01-01 のもので、先に着地した spec で変わっていれば、その数に 1 を足す。

### E2E（Windows 11 の実機・`tray_script_run.rs`）
1. `.ico` と PNG で差し替え、文言を見る。空のファイル名と `--reset` で戻す。
2. 壊れた PNG を指し、前の絵が残ることを見る。
3. ゴーストを切り替え、次のゴーストの絵と文言になることを見る。
4. エクスプローラーの立ち上げ直しと拡大率の変化は、利用者の机に触るので区切って 1 回だけ行い、差し替えが残ることを見る。

結果は、実装のときに spec のフォルダの `measurements.md` に残す。

## Windows でしか測れない値

最初のタスクは `probe_icon` を足して W1 を測ることにする。

| 番号 | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| W1 | 主スレッドで `probe_icon` を 1 回呼ぶ時間。256×256 の PNG・4096×4096 の PNG・動く WebP・`.ico` を、release で測る | 256×256 と `.ico` は 16 ms 以下、4096×4096 と動く WebP は 100 ms 以下。待つのは画面の描画だけで、台本の再生は待たない | **組み立てが変わりうる**。`tray_script` の確かめる段を背景のスレッドへ移し、席ごとに届いた順を守る列を足す（返事を待つ間に来た合図は後ろに並べ、据え直しで列を捨てる）。受け口・`ScriptIcon`・`compose`・`probe_icon` の形は変わらない |
| W2 | `reactor_real_run` で、確かめた絵がそのまま通知領域に出ること | 確かめと当てるのが同じ `load_file` なので、結果は一致する | 主スレッドだけで読めない形式が見つかったら、W1 と同じ所を直し、読むスレッドを reactor と同じ条件にする |

`LoadImageW` が ANI を読めることと、通知領域で 1 コマ目が出ることは、`tasktray-icon` の `measurements.md` で確かめてある。

W1 の 2 つの上限は、測る前に置いた目安で、根拠になる計測は無い。

**W1 の判断の決まり**（2026-12-23 の設計の話し合いで承認）: 確かめる段を背景へ移すのは、`.ico` か 256×256 の PNG が 16 ms を超えたときだけとする。超えたら、そこで止めて開発者に報告してから組み立てを変える。4096×4096 の PNG と動く WebP の時間は記録に残すだけで、組み立てを変える理由にしない。大きな絵で画面の描画と入力が待つことは受け入れる。絵の大きさに上限は付けない（descript の `icon` と受け付ける絵が食い違い、2.2 に反するため）。

## Security Considerations

- 台本は、ほかのアプリや MCP からも届く。ファイル名の欄が利用者のパソコンを知らないサーバーへ接続させないように、書き方だけで先に断る（3.7）。
- 読むのは、実行したゴーストのフォルダの中のファイルだけ（3.2）。絶対パスでは、断る前に「在るか」の問い合わせがそのパスへ届く。答えは記録の理由の違い（`not_found` か `outside_ghost`）にだけ出て、台本には返らない。
- 文言は通知領域の文字として出すだけで、実行も置き換えもしない。

## 文書の直し

- `book/src/usage.md`（「通知領域のアイコン」の節）: 絵と文言の説明に「ゴーストの台本で替わることがある」を足し、「「areka/ゴーストの名前」と出ます」を「ふだんは」と分かる書き方に直す（9.1）。
- `book/src/authors.md`（「通知領域のアイコンの絵」の節）: 台本で絵と文言を差し替える書き方・空のファイル名と `--reset` での戻し方・動く絵が動かないことを足す（9.1）。
- `doc/compat-architecture.md`: 通知領域のアイコンの文言の行の近くに、差し替えの行を足す。書くのは、テキストの省略・断ったときに何も替えないこと・効いている期間・再生の指定・`--` で始まる字の扱い・パラレルの流れの中では効かないこと（9.2）。
- 網羅台帳: 行の `status` は `degraded` にする（動くが、絵が動かない分だけ正典と違うため）。`owner` の登記は、この文書だけのウェーブでは行わず、実装のときに行う。値は、descript の `icon` の行と同じく、残りを持つ `tasktray-icon-animation` にする（9.3）。あわせて `doc/ukadoc-coverage/roadmap-draft.md` の `tasktray-icon-animation` の `owner_count` を 1 → 2 にし、`reason` の件数と中身も合わせる。

## 話し合いで決めたことと、残る危険

次は、2026-12-23 の設計の話し合いで開発者が承認した。

1. **取り消したときの `icon` の値**（4.6）: 最後に読み込んだ descript の値に戻す。descript.txt の書き換えは、今の `icon` と同じく読み直すまで効かない。
2. **連番の先頭が在って使えないとき**（6.4）: 書かれた名前のファイルへ進まずに断る。
3. **指定の大文字と小文字**（6 章）: 小文字ちょうどだけを再生の指定・`--reset` と見る。`--Reset` は知らない指定として断る。
4. **余りの引数**: 差し替えを断らず、警告だけ残す。
5. **読めるかの確かめ**: 主スレッドで始める。背景へ移すかは「W1 の判断の決まり」に従う。

次は、2027-01-01 の実装前の確かめで開発者が承認した。

6. **合図を汲む系の場所**: `Input` の段の 1 つ目の組の最後（インストールの後）に置く。ゴーストの切り替えの後に置く案は、利用者に見える結果が同じで、並びの指定だけが増えるので採らない。
7. **パラレルの流れの中のタグ**: 効かないままにし、互換の記録に書く。効かせるには、流れ専用の受け口の列も直すことになる。

ほかの危険: `consumer_ledger.rs`・`seat_cues.rs` とその数のテストは、受け口を足すほかの spec（`tasktray-balloon`・`tasktray-minimize` など）と重なる。後に着地する側が数を直す。

`keyframe-script-control` の機能は使わないので、互いに待たない。重なるのは次の所で、後から着地する側が `main` を取り込んで合わせる。同じ関数の中身を両方が書き換える所は無い。

- `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs`: 互いに別の担当・行・見本を足す。
- 担当の種類を全部並べる分岐（`crates/areka-runtime/src/script_restriction_tests.rs`・`crates/areka/src/body_register_consumer_ledger_tests.rs`）: 互いに 1 行ずつ足す。後者は受け口の数も合わせる。
- `crates/areka-runtime/src/lib.rs`: この spec は `pub mod` の 1 行だけを足す。
- `doc/compat-architecture.md` の 8 章: この spec は通知領域の行、相手は「キーフレームの動き」の節を直す。
