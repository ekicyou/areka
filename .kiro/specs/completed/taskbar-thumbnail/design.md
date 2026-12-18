# 設計: taskbar-thumbnail

## Overview

**目的**: タスクバーの areka のボタンにマウスを重ねたとき、縮小図にメインキャラ（`\0`）の今の絵を出し、縮小図の題名を起動中のゴースト名にする。利用者は、どのゴーストが動いているかをタスクバーで見分けられる。

**使う人**: ゴーストを動かしている利用者。2 体以上を並べている利用者、交代モードの利用者、キャラクターがほかの窓の下に隠れた利用者を含む。

**変わること**: 着地済みの `taskbar-button` のタスクバー用の窓に、DWM へ絵を自分で渡す印（`DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP`）とプレビューを止める印（`DWMWA_DISALLOW_PEEK`）を立てる。DWM が縮小図を求めた（`WM_DWMSENDICONICTHUMBNAIL`）ときだけ、その場で GPU（D2D）で縮めて描き、`DwmSetIconicThumbnail` で渡す。表示の絵が替わった時点を presenter の表示成立点から押し出し、刻みの終わりに 1 回だけ `DwmInvalidateIconicBitmaps` を呼ぶ。題名は席の変化を受けて `SetWindowTextW` で書き直す。

### Goals

- 縮小図に、縮小図のゴーストの本体側の今の絵を、比を保って OS の上限の箱に収めて描き、上限の大きさの透けた絵の中央に置いて出す（拡大しない・透けた所は透けたまま）。
- 縮小図の絵と題名を、いつも同じ 1 体のゴーストから取る（交代モードでは表示中のゴースト）。
- 縮小図を出していない間は絵を作らない。絵が替わってから縮小図に出るまで 0.5 秒以内。
- 失敗はどれも理由つきの記録を残し、ゴーストとボタンを動かし続ける。

### Non-Goals

- プレビュー（ピーク）の絵を渡すこと。`WM_DWMSENDICONICLIVEPREVIEWBITMAP` は受けない。
- ジャンプリスト、縮小図の下の操作ボタン、左クリックでキャラクターを前に出す動き。
- 相方側・バルーン・ほかのゴーストの絵を縮小図に入れること。
- タスクバー用の窓の作り方・数・アイコン・閉じ方（`taskbar-button` の持ち物）。
- キャラクターの絵の合成のしかた（今の合成をそのまま使う）。
- 縮小図や題名を出さない設定。

## Boundary Commitments

### This Spec Owns

- タスクバー用の窓に立てる DWM の 3 つの属性と、縮小図の要求への答え（絵・空の絵・答えない場合）。
- 縮小図のゴーストの選び方（`orderless_target_seat` の結果に「本体側の窓が隠れていれば選ばない」を足したもの）。
- 縮小図の絵を作るかどうかの判断（絵を描くか、空の絵にするか、その理由）。
- 縮小図の無効化を出す時点（席の変化・窓の隠れの変化・本体側の表示の変化）と、刻みに 1 回へのまとめ。
- タスクバー用の窓の題名（窓を作った後の値）と、その決め方（名前の制御文字を除く・空なら「areka」）。
- wintf の新しい部品 `OnIconicThumbnail`（`WM_DWMSENDICONICTHUMBNAIL` を受けて関数を呼ぶ口）。
- presenter の新しい口 2 つ: 表示の絵が替わった知らせ `ShownPictureChanged` と、最後に見せた絵を上限の箱に収めて描く `compose_last_shown_within`。
- 縮小図と題名の記録の語（`taskbar_thumbnail_*`・`taskbar_title_*`・`iconic_thumbnail_world_busy`）。

### Out of Boundary

- タスクバー用の窓そのもの（作る・壊す・アイコン・「ウィンドウを閉じる」）＝`taskbar-button`。作れなかった記録も `taskbar-button` が残す。
- 交代モードの表示中のゴーストの決め方＝`resident-ghost-rotation`（`areka-session` の `ghost_swap`）。公開範囲も変えない。
- ゴースト名の決め方（`GhostSeatNames.name`）＝`areka-session`。通知領域の文言＝`tasktray-icon`。
- 絵の合成（計画を組む・葉を描く）＝`areka-emo-compose`・`areka-emo-present` の今の道。縮めは変換の行列を渡すだけで、合成の中身は変えない。
- `areka-runtime` の毎フレームの相（`frame.rs`）。この spec は相を足さない。
- プレビューの絵、Alt+Tab のための別の絵や題名。

### Allowed Dependencies

- `areka`（本体）→ `wintf`（`OnIconicThumbnail`・`WindowHandle`・`WindowHidden`・`FrameFinalize`）、`areka-emo-present`（`ShownPictureChanged`・`EmoPresenter::compose_last_shown_within`・`target_visible`）、`areka-runtime`（`RuntimeWiring`・`shell_target` を読むだけ）、`areka-placement`（`seat`・`seat_windows`・`spawn::GhostWindowMarker` を読むだけ）、`areka-session`（`orderless_target_seat`・`FirstExit` を読むだけ）。どれも今ある依存で、`Cargo.toml`・`Cargo.lock` は変えない。
- `areka-emo-present` → `bevy_ecs`（`Event`・`World::trigger`）。今ある依存。
- `wintf` は areka を知らない。新しい部品は関数を差す口だけで、DWM の関数は呼ばない。
- Windows の名前は crate ごとの非公開の束縛に足す（`crates/tool-bindings/src/areka.txt`・`wintf.txt`）。足した名前は全部コードで使う（使っていない名前の警告 0）。
- C43 の約束: `areka-session` の `ghost_session.rs`・`lib.rs`・`bindings.rs`、`areka-runtime` の `frame.rs`・`lib.rs`・`consumer_ledger.rs`、`areka-placement` のソース、`areka-kanade`、`areka-reactor`、`crates/areka/src/menu`、`crates/areka/src/reactor` は書き換えない（公開の項目を読むのはよい）。

### Revalidation Triggers

- `OnIconicThumbnail` の関数の形（引数・呼ぶ時点・World を借りたまま呼ぶこと）が変わるとき。
- `ShownPictureChanged` を出す時点（表示成立点・隠す 2 か所）が増減するとき。新しく「見え方を変える道」を presenter に足す spec は、ここで知らせを出すかを確かめる。
- `orderless_target_seat` の決まり、または交代モードで窓を隠す印（`WindowHidden`）の付け方が変わるとき。
- `GhostSeatNames` を入れ直す時点（切り替え・読み直し・代わりの起動）が変わるとき。
- タスクバー用の窓の作り方（`taskbar-button`）が変わり、窓が 1 枚でなくなる・作る時点が変わるとき。

## Architecture

### Existing Architecture Analysis

- タスクバー用の窓は `crates/areka/src/taskbar_button.rs` が宣言する wintf の窓 1 枚（`TaskbarButtonWindow` の印・0×0・`WS_EX_NOREDIRECTIONBITMAP`）。窓の面が無いので、今の縮小図は空。
- 窓の知らせは wintf の `dispatch_window_message` の表で腕へ配られ、表に無い知らせは `DefWindowProcW` へ渡る。「窓に関数を差す部品」（`OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`）は World を借りたまま関数を呼ぶ。この spec はこの型で部品を 1 つ足す。
- presenter の `apply_show` の表示成立点（`target.last_show = Some(…)`）を、面の切り替え・着せ替え・アニメーションのコマが全部通る。隠す時点は `hub.rs` の `apply_hide` と `show.rs` の全透明の縮退の 2 か所。
- 画面の外の描き手 `OffscreenRenderer::render_plan` は `render_tree_offscreen(装置, world, root, 大きさ, 変換の行列)` を行列 `identity` で呼ぶ。行列は DIP → 物理の変換で、画面の倍率 k も同じ口で掛かる。
- 席の変化は observer で拾う型が在る（`reactor/seat_icons.rs` の `On<Insert<(GhostSeatNames, GhostSeatCurrent)>>`・`On<Remove<GhostSeat>>`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    DWM[DWM]
    subgraph Wintf
        Dispatch[dispatch window message]
        Handler[iconic thumbnail handler]
        Hook[OnIconicThumbnail]
    end
    subgraph Presenter
        Show[apply show and hide]
        Notice[ShownPictureChanged]
        Within[compose last shown within]
        Offscreen[render plan at size]
    end
    subgraph Areka
        Button[taskbar button window]
        Observers[thumbnail observers]
        Watch[ThumbnailWatch]
        Sync[sync thumbnail system]
        Answer[answer thumbnail]
        Select[thumbnail ghost selection]
        Calls[ThumbnailCalls Win32]
    end
    Session[areka session seats and swap]
    DWM --> Dispatch
    Dispatch --> Handler
    Handler --> Hook
    Hook --> Answer
    Button --> Hook
    Show --> Notice
    Notice --> Observers
    Session --> Observers
    Observers --> Watch
    Watch --> Sync
    Sync --> Select
    Answer --> Select
    Answer --> Within
    Within --> Offscreen
    Sync --> Calls
    Answer --> Calls
    Calls --> DWM
```

**組み方**:

- 型: 「変わった時点から押し出し、刻みの終わりで 1 回にまとめて OS へ知らせる」＋「OS の求めにはその場で答える」。
- wintf は知らせを関数へ渡すだけ、presenter は絵の替わりを知らせることと上限の箱に収めて描くことだけ、本体は選び方・判断・Win32 の呼び出しを持つ。
- 守る型: 窓に関数を差す部品、observer は印を立てるだけ、Win32 の呼び出しを trait にして試験で差し替える（`IconCalls` と同じ）、画面の外の描き手。
- 新しい部品が要る理由: DWM の知らせを受ける腕が wintf に無い・presenter の外へ「絵が替わった」を押し出す口が無い・縮めて描く口が無い・窓を作った後に題名を変える口が無い（4 つの差は `research.md` 1 節）。
- steering との合い方: 描画は GPU（D2D）。値の出し方は変わった時点からのプッシュで、毎フレームの比べを置かない。1 フレーム遅らせる答え方を取らない。失敗は理由つきの記録で、メッセージボックスを出さない。

### Technology Stack

| 層 | 使う物 / 版 | この spec での役目 | 備考 |
|---|---|---|---|
| 窓・知らせ | wintf（木の中）・Win32 | `WM_DWMSENDICONICTHUMBNAIL` の腕と `OnIconicThumbnail` | 束縛に `WM_DWMSENDICONICTHUMBNAIL` を足す |
| 描画 | Direct2D（`render_tree_offscreen`） | 最後に見せた絵を上限の箱の大きさで描き、乗算済み BGRA で読み戻す | 縮めは変換の行列で掛ける。CPU で縮めない |
| OS の縮小図 | DWM（`dwmapi`）・GDI | 属性・絵の受け渡し・無効化・32 ビットの DIB | 束縛に足す。新しい crate は無い |
| 状態 | bevy_ecs 0.20 | observer・`Event`・`FrameFinalize` の系 | 今の依存 |
| 記録 | tracing | `taskbar_thumbnail_*`・`taskbar_title_*` | `logging.md` の欄の決まり |

## File Structure Plan

### Directory Structure

```
crates/areka/src/
├── taskbar_button.rs              # 変更: 窓の束へ OnIconicThumbnail を足し、install から縮小図を登録する
└── taskbar_button/
    ├── thumbnail.rs               # 新規: 縮小図と題名（選び方・判断・題名の整え・observer・系・答え・Win32 の trait）
    └── thumbnail_tests.rs         # 新規: 決定論テスト（代役の ThumbnailCalls）

crates/wintf/src/ecs/
├── window/components.rs           # 変更: OnIconicThumbnail を足す
└── window_proc/
    ├── mod.rs                     # 変更: mod 宣言と WM_DWMSENDICONICTHUMBNAIL の腕
    ├── iconic_thumbnail.rs        # 新規: 腕の受け手と lParam の上限の読み
    └── iconic_thumbnail_tests.rs  # 新規: 上限の読みと配送の試験

crates/areka-emo-present/src/
├── offscreen.rs                   # 変更: render_plan_at（大きさを受けて変換の行列で縮める）
├── presenter.rs                   # 変更: mod 宣言・ShownPictureChanged の再公開・試験の mod
├── presenter/
│   ├── picture_changed.rs         # 新規: ShownPictureChanged と知らせを出す関数
│   ├── show.rs                    # 変更: 表示成立点と全透明の縮退で知らせを出す
│   ├── hub.rs                     # 変更: apply_hide で知らせを出す
│   ├── snapshot.rs                # 変更: compose_last_shown_within と fit_within
│   └── snapshot_tests.rs          # 変更: fit_within と縮めて描いた大きさの試験
└── presenter_picture_changed_tests.rs  # 新規: 知らせを出す時点の試験
```

`crates/areka/src/main.rs` は触らない（縮小図のモジュールは `taskbar_button.rs` の子として宣言する）。wintf の `ecs/window/mod.rs` と `ecs/mod.rs` も触らない（`components.rs` の項目は `pub use components::*` で既に外へ出ている）。

### Modified Files

- `crates/areka/src/taskbar_button.rs` — `window_bundle` に `OnIconicThumbnail(thumbnail::answer_thumbnail::<Win32Thumbnail>)` を足す。`install` から `thumbnail::install(world)` を呼ぶ。`mod thumbnail;` を宣言する。
- `crates/tool-bindings/src/areka.txt` と `crates/areka/src/bindings.rs`（作り直し） — `DwmSetWindowAttribute`・`DWMWINDOWATTRIBUTE` の 3 変種（`DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP`・`DWMWA_DISALLOW_PEEK`）・`DwmSetIconicThumbnail`・`DwmInvalidateIconicBitmaps`・`CreateDIBSection`・`DeleteObject`・`BITMAPINFO`・`BITMAPINFOHEADER`・`BI_RGB`・`DIB_RGB_COLORS`・`SetWindowTextW`。実際の名前と依存の型は生成器の出力で確かめ、使わない名前を残さない。
- `crates/tool-bindings/src/wintf.txt` と `crates/wintf/src/bindings.rs`（作り直し） — `WM_DWMSENDICONICTHUMBNAIL`。
- `crates/wintf/src/runtime/wndproc_bridge.rs` — World の借用中に `WM_DWMSENDICONICTHUMBNAIL` が来たとき `warn!(event = "iconic_thumbnail_world_busy")` を残す（`WM_CLOSE` の分と同じ形）。
- `crates/wintf/src/ecs/window/components.rs`・`window_proc/mod.rs` — 上の表のとおり。
- `crates/areka/src/taskbar_button_tests.rs` — 窓の束の `OnIconicThumbnail` が `answer_thumbnail::<Win32Thumbnail>` を指す試験を足す（既存の試験は書き換えない）。
- `crates/areka-emo-present/src/offscreen.rs`・`presenter.rs`・`presenter/{show,hub,snapshot}.rs`・`presenter/snapshot_tests.rs` — 上の表のとおり。

C43 の ④ の行（roadmap の「ウェーブ編成」）と比べた差: 足すのは `areka-emo-present` の `offscreen.rs`・`presenter.rs`・`presenter/{show,hub,snapshot,picture_changed}.rs`・試験と、wintf の `runtime/wndproc_bridge.rs`・`window_proc/iconic_thumbnail.rs`。外れるのは wintf の `ecs/window/mod.rs`・`ecs/mod.rs`。どれも C43 のほかの 5 本が触らないファイルで、行は `/kiro-complete` のときに実際に触ったファイルで直す。

## System Flows

### 縮小図の要求に答える（その場で答える）

```mermaid
sequenceDiagram
    participant User as 利用者
    participant DWM
    participant Wintf as wintf dispatch
    participant Answer as answer thumbnail
    participant Presenter
    participant Calls as ThumbnailCalls
    User->>DWM: ボタンにマウスを重ねる
    DWM->>Wintf: WM_DWMSENDICONICTHUMBNAIL 上限 幅と高さ
    Wintf->>Answer: OnIconicThumbnail world entity 幅 高さ
    Answer->>Answer: 縮小図のゴーストを選び 判断する
    alt 描く
        Answer->>Presenter: compose last shown within 上限
        Presenter-->>Answer: 縮めた乗算済み BGRA
    else 空
        Answer->>Answer: 上限の大きさのほぼ全部透けた絵 clear_picture
    end
    Answer->>Calls: hand over 絵
    Calls->>DWM: DwmSetIconicThumbnail 枠なし
    Wintf-->>DWM: 0 を返す
```

- 答える時点は、要求を受けたその場（窓の手続きの中）にする。次の刻みへ回す形（1 刻み遅れる・DWM の待つ時間に間に合うかが文書に無い）は取らない。描く仕事は「最後に見せた絵 1 枚を上限の箱の大きさで描いて読み戻す」だけで、要求は縮小図を出すときにしか来ない。
- 描けない・渡せないときは、記録を残して空の絵を 1 回だけ渡し直す（要件 6.1）。

### 絵が替わったときの無効化と題名の書き直し

```mermaid
graph LR
    ShowPoint[表示成立点] --> Changed[ShownPictureChanged]
    HidePoint[隠す 2 か所] --> Changed
    Changed --> Push[changed windows に積む]
    SeatNames[席の名前の入れ直し] --> Reselect[reselect を立てる]
    SeatGone[席が降りた] --> Reselect
    Hidden[WindowHidden の付け外し] --> Reselect
    WindowsGone[席の窓が閉じた] --> Reselect
    Created[タスクバー用の窓ができた] --> Reselect
    Push --> Finalize[FrameFinalize の sync thumbnail]
    Reselect --> Finalize
    Finalize --> Invalidate[DwmInvalidateIconicBitmaps を 1 回]
    Finalize --> Title[題名が替われば SetWindowTextW]
```

- observer は `ThumbnailWatch` に印を立てる・窓を積むだけで、OS を呼ばない。
- `sync_thumbnail` は印が無ければ何もせずに戻る。印があれば縮小図のゴーストを 1 回選び、無効化を高々 1 回、題名の書き直しを高々 1 回出して、印を下ろす。
- 積んだ窓のうち、縮小図のゴーストの本体側の窓だけが無効化の理由になる（ほかのゴーストのまばたき・バルーンでは無効化しない）。
- `FirstExit` の後は印を下ろすだけで何も呼ばない（要件 6.6）。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 縮小図に本体側の今の絵 | ThumbnailAnswer・PresenterThumbnailRender | `answer_thumbnail`・`compose_last_shown_within` | 要求に答える |
| 1.2 | 比を保って上限に収める・倍率と DPI によらない | PresenterThumbnailRender | `fit_within`（原寸の外形から求める） | 要求に答える |
| 1.3 | 小さい絵は拡大しない | PresenterThumbnailRender | `fit_within` | 要求に答える |
| 1.4 | 透けた所は透けたまま | PresenterThumbnailRender・Win32Thumbnail | 乗算済み BGRA の 32 ビット DIB・旗 0（枠なし） | 要求に答える |
| 1.5 | ほかの絵を入れない | ThumbnailAnswer | 的は `shell_target(0)` だけ | 要求に答える |
| 1.6 | 画面と同じ見た目 | PresenterThumbnailRender | `last_show`（面・着せ替え・コマ）を描く | 要求に答える |
| 2.1 | 絵と題名を同じ 1 体から | ThumbnailSelection | `thumbnail_ghost` を答えと題名の両方が使う | 両方 |
| 2.2 | 1 体ならその 1 体 | ThumbnailSelection | `orderless_target_seat` | — |
| 2.3 | 普通のモードは起きた順の先頭 | ThumbnailSelection | `orderless_target_seat` | — |
| 2.4 | 交代モードは表示中・隠れは出さない | ThumbnailSelection | `displayed_seat` 経由＋本体側の窓の `WindowHidden` | — |
| 2.5 | 縮小図のゴーストが終われば選び直す | ThumbnailWatch・ThumbnailSync | `On<Remove<GhostSeat>>` → `reselect` | 無効化と題名 |
| 2.6 | 表示中が替われば替える | ThumbnailWatch・ThumbnailSync | `On<Insert/Remove<WindowHidden>>` → `reselect` | 無効化と題名 |
| 2.7 | モードの行き来で選び直す | ThumbnailWatch・ThumbnailSync | `WindowHidden` の付け外し → `reselect` | 無効化と題名 |
| 2.8 | 切り替え・読み直し・代わりの起動の後 | ThumbnailWatch・ThumbnailSync | `On<Insert<(GhostSeatNames, GhostSeatCurrent)>>` → `reselect` | 無効化と題名 |
| 2.9 | 表示中が決まらない間は空・題名は前のまま | ThumbnailSelection・ThumbnailSync | 選んだ席の窓が隠れていれば `None`・`None` では題名を書かない | 両方 |
| 3.1 | 替わったら 0.5 秒以内 | PictureChangedNotice・ThumbnailSync | 成立点の `ShownPictureChanged` → 同じ刻みの `FrameFinalize` で無効化 | 無効化 |
| 3.2 | コマを全部は写さない | ThumbnailSync | 1 刻みに高々 1 回の無効化・要求のたびに今の絵を描く | 無効化 |
| 3.3 | 出していない間は作らない | ThumbnailSync・ThumbnailAnswer | 描くのは要求の中だけ。系は描かない | 要求に答える |
| 3.4 | 後で重ねたら今の絵 | ThumbnailAnswer | 要求のたびに `last_show` を描き直す（控えを使わない） | 要求に答える |
| 3.5 | 絵が無いときは空（透けた絵を渡す） | ThumbnailDecision・ThumbnailAnswer | `decide_picture` → `Empty(理由)` → 上限の大きさのほぼ全部透けた絵（`clear_picture`） | 要求に答える |
| 3.6 | 次に絵を出したら出す | PictureChangedNotice | 成立点の知らせ | 無効化 |
| 3.7 | 別れの台詞の間は前の絵 | ThumbnailSelection | 席と結線は台詞の間も残る（今の作り） | — |
| 4.1 | 題名は名前だけ | ThumbnailTitle | `thumbnail_title` | 題名 |
| 4.2 | 通知領域と同じ名前 | ThumbnailSelection | `GhostSeatNames.name` | 題名 |
| 4.3 | 替わったら書き直す | ThumbnailWatch・ThumbnailSync | `reselect` → `set_title` | 題名 |
| 4.4 | 切り替えの最中は前の名前 | ThumbnailSelection | 席の名前は次のゴーストが起きるまで前のまま（今の作り） | 題名 |
| 4.5 | 起動の直後は「areka」 | TaskbarButtonWindow（今のまま） | 窓を作るときの `Window.title` | — |
| 4.6 | 制御文字を除く・空なら「areka」 | ThumbnailTitle | `thumbnail_title` | 題名 |
| 4.7 | Alt+Tab と同じ題名を許す | ThumbnailSync | 窓の題名は 1 つ | — |
| 5.1 | プレビューの絵を渡さない・プレビューを止める | ThumbnailAttributes | `DWMWA_DISALLOW_PEEK` を立てる・`WM_DWMSENDICONICLIVEPREVIEWBITMAP` を受けない | — |
| 5.2 | 重ねても透ける表示を起こさない（Windows 11 は印を無視するので許す）・印はタスクバー用の窓だけ | ThumbnailAttributes | 属性はタスクバー用の窓にだけ立てる | — |
| 5.3 | 縮小図を押してもボタンの左クリックと同じ | — | 足す働きは無い（実機で確かめる） | — |
| 5.4 | Alt+Tab に同じ絵を許す | ThumbnailAnswer | 求められた上限ごとに同じ決まりで答える | 要求に答える |
| 5.5 | 窓を動かさない・SHIORI へ送らない | ThumbnailAnswer・ThumbnailSync | 読むだけ・OS へは DWM と題名の呼び出しだけ | — |
| 6.1 | 取り出し・縮め・受け渡しの失敗 | ThumbnailAnswer・Win32Thumbnail・IconicThumbnailHook | `taskbar_thumbnail_failed`（段つき）→ 空の絵・`iconic_thumbnail_world_busy` | 要求に答える |
| 6.2 | 題名の失敗 | ThumbnailSync | `taskbar_title_failed` | 題名 |
| 6.3 | 窓が無いときは何もしない | ThumbnailSync・ThumbnailAttributes | `WindowHandle` が無ければ戻る・部品が呼ばれない | — |
| 6.4 | 渡した記録 | ThumbnailAnswer | `taskbar_thumbnail_handed`（席・ゴースト・幅・高さ・上限の幅・高さ） | 要求に答える |
| 6.5 | メッセージボックスを出さない | 全部 | 記録だけ | — |
| 6.6 | 終了を遅らせない | ThumbnailSync・ThumbnailAnswer | `FirstExit` の後は呼ばない・描かない | — |
| 7.1 | 決定論テスト | 試験 3 組 | Testing Strategy | — |
| 7.2 | 実機の確かめ | 実機の手順 | Testing Strategy | — |

## Components and Interfaces

| 部品 | 層 | 役目 | 要件 | 主な依存 | 約束 |
|---|---|---|---|---|---|
| IconicThumbnailHook | wintf | `WM_DWMSENDICONICTHUMBNAIL` を受け、差された関数を呼ぶ | 1.1, 6.1, 6.3 | dispatch（P0） | Service |
| PictureChangedNotice | presenter | 表示の絵が替わった・隠れた時点で `ShownPictureChanged` を出す | 3.1, 3.5, 3.6 | `apply_show`・`apply_hide`（P0） | Event |
| PresenterThumbnailRender | presenter | 最後に見せた絵を上限の箱に収めて GPU で描く | 1.1〜1.4, 1.6, 3.4 | `render_tree_offscreen`（P0） | Service |
| ThumbnailSelection | areka | 縮小図のゴーストを選ぶ | 2.1〜2.4, 2.9, 3.7, 4.2, 4.4 | `orderless_target_seat`・`seat_windows`（P0） | Service |
| ThumbnailDecision | areka | 描くか空かと、空の理由を決める（純関数） | 2.9, 3.5, 6.6 | なし | Service |
| ThumbnailTitle | areka | 題名を整える（純関数） | 4.1, 4.5, 4.6 | なし | Service |
| ThumbnailWatch | areka | observer が立てる印と積んだ窓 | 2.5〜2.8, 3.1, 4.3 | observer（P0） | State |
| ThumbnailSync | areka | 刻みの終わりに無効化と題名を出す | 2.5〜2.9, 3.1〜3.3, 4.3, 6.2, 6.3, 6.6 | ThumbnailCalls（P0） | Batch |
| ThumbnailAttributes | areka | 窓ができた刻みに DWM の属性を立てる | 5.1, 5.2, 6.3 | ThumbnailCalls（P0） | Batch |
| ThumbnailAnswer | areka | 要求にその場で答える | 1.1, 1.5, 3.3〜3.5, 5.4, 5.5, 6.1, 6.4, 6.6 | Selection・Decision・Render・Calls（P0） | Service |
| ThumbnailCalls・Win32Thumbnail | areka | DWM・GDI・題名の Win32 の呼び出し（試験で差し替え） | 1.4, 5.1, 6.1, 6.2 | dwmapi・gdi32・user32（P0） | Service |

### wintf

#### IconicThumbnailHook

| 項目 | 中身 |
|---|---|
| 役目 | `WM_DWMSENDICONICTHUMBNAIL` を受け、窓の entity に差された `OnIconicThumbnail` の関数を上限つきで呼ぶ |
| 要件 | 1.1, 6.1, 6.3 |

**責務と制約**

- 上限は `lParam` の HIWORD を幅、LOWORD を高さとして読む（`u32`）。
- entity が在り部品を持つとき: World を借りたまま関数を呼び、`Some(0)` を返す（処理したら 0）。
- entity が無い・部品が無いとき: `None`（`DefWindowProcW` へ渡す）。部品の無い窓の動きは今と同じ。
- World の借用に失敗したとき: 腕の中では `warn!(event = "iconic_thumbnail_world_busy")` を残して `None`。窓の手続きの入口（`wndproc_bridge.rs`）で借用中と分かったときも同じ語の `warn!` を残す。
- DWM の関数は呼ばない（wintf は areka を知らない）。
- 刻みの起床の表は変えない（表に無い知らせは今どおり刻みを 1 回起こす。要求は縮小図を出すときだけなので回数は少ない）。

**約束**: Service [x]

```rust
/// DWM が縮小図の絵を求めた（`WM_DWMSENDICONICTHUMBNAIL`）とき、上限の幅と高さを渡して呼ぶ関数。
/// 付けなければ既定の手続きへ渡す。関数は World 借用中に呼ばれる。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnIconicThumbnail(pub fn(world: &mut World, entity: Entity, max_width: u32, max_height: u32));

/// `lParam` から上限（幅, 高さ）を読む。
pub(crate) fn iconic_thumbnail_limit(lparam: LPARAM) -> (u32, u32);
```

- 前提: 窓に DWM の属性が立っている（立てるのは本体）。
- 後: 部品を持つ窓では必ず `Some(0)` を返す（関数が絵を渡したかどうかによらない）。

### areka-emo-present

#### PictureChangedNotice

| 項目 | 中身 |
|---|---|
| 役目 | 的の表示の絵が替わった・隠れた時点で、窓の entity つきの知らせを World へ出す |
| 要件 | 3.1, 3.5, 3.6 |

**責務と制約**

- 出す所は 3 か所に限る: `apply_show` の表示成立点（`last_show` を書いた直後・コマ送りだけの適用を含む）、`apply_show` の全透明・外形の上限越えの縮退（隠す）、`apply_hide`。
- 失敗の腕（解決できない ID・装置の失敗）では出さない。
- 知らせは同期の `World::trigger`。observer が無ければ何も起きない。presenter は受け手を知らない。
- 表示の道の確保を増やさない（`show_alloc_tests` を緑に保つ）。

**約束**: Event [x]

```rust
/// 的の表示の絵が替わった（成立・コマ送り・隠した）ことの知らせ。`window` は的の窓の entity。
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownPictureChanged {
    pub window: Entity,
}
```

- 出す: 上の 3 か所。順序は表示の適用の順。1 適用に高々 1 件。
- 受け手の責務: 印を立てるだけにし、OS を呼ばない・presenter を借りない（適用の最中に呼ばれるため）。
- 公開の道: `areka_emo_present::presenter::ShownPictureChanged`（`lib.rs` は触らない）。

#### PresenterThumbnailRender

| 項目 | 中身 |
|---|---|
| 役目 | 最後に見せた絵（面・着せ替え・コマ）を、上限の箱に比を保って収まる大きさで、画面の外で GPU で描く |
| 要件 | 1.1, 1.2, 1.3, 1.4, 1.6, 3.4 |

**責務と制約**

- 大きさは `fit_within(原寸の外形, 上限)` で求める。原寸は倍率 k を含まないので、表示倍率と DPI によらず同じ決まりになる。
  - 原寸が上限の中に入る → 原寸のまま（拡大しない）。
  - 入らない → 整数の比べで制限の側を決める: `w × max_h ≥ h × max_w` なら幅で制限（幅＝`max_w`・高さ＝`h × max_w ÷ w` の切り捨て）、そうでなければ高さで制限（高さ＝`max_h`・幅＝`w × max_h ÷ h` の切り捨て）。どちらの辺も 1 以上。
  - 上限か原寸のどちらかの辺が 0 → `None`。
- 描くときは軸ごとの係数（出す幅 ÷ 原寸の幅、出す高さ ÷ 原寸の高さ）の変換の行列を `render_tree_offscreen` に渡す。外形の全部が出す大きさにちょうど入るので、絵の端を切り落とさない（縦横の比の誤差は 1 画素未満）。
- 計画は毎回 `last_show` から新しく組み、合成メモにも書き出しの控えにも入れない（大きさが要求ごとに違うため）。
- 画素は乗算済み BGRA（`ComposedSurface`）。透明に塗った的に描くので、キャラクターの後ろに地は付かない。
- 描く装置は書き出しの控えと同じ（`PresentTarget.gpu`・無ければ hardware の装置で作る）。

**約束**: Service [x]

```rust
impl EmoPresenter {
    /// 最後に見せた絵を、上限 `max`（幅, 高さ）に比を保って収まる大きさで描き直す（拡大しない）。
    /// 未登録・未表示は None。描けなければ ComposeError::Render。合成メモには入れない。
    pub fn compose_last_shown_within(
        &self,
        target: TargetId,
        max: (u32, u32),
    ) -> Option<Result<ComposedSurface, ComposeError>>;
}

/// 原寸 `extent` を上限 `max` に比を保って収める大きさ（拡大しない）。どちらかの辺が 0 なら None。
pub(crate) fn fit_within(extent: (u32, u32), max: (u32, u32)) -> Option<(u32, u32)>;

impl OffscreenRenderer {
    /// 計画を `size` の大きさに縮めて描く（`render_plan` は `size`＝原寸でこれを呼ぶ）。
    pub(crate) fn render_plan_at(
        gpu: &mut GpuAtlas,
        plan: &DrawPlan,
        compose: ComposeMode,
        asset: AssetColorSpace,
        size: (u32, u32),
    ) -> Result<ComposedSurface, PresentError>;
}
```

- 前: 的が装着済み。`max` の両辺が 1 以上（0 なら `Some(Err)` で理由を返す）。
- 後: 返す絵の幅 ≤ `max.0`・高さ ≤ `max.1`、`bytes.len() == 幅 × 4 × 高さ`。
- 不変: 表示の状態・World・合成メモを変えない（`&self`）。

### areka（`crates/areka/src/taskbar_button/thumbnail.rs`）

#### ThumbnailSelection

| 項目 | 中身 |
|---|---|
| 役目 | 縮小図の絵と題名を取るゴーストを 1 体選ぶ |
| 要件 | 2.1, 2.2, 2.3, 2.4, 2.9, 3.7, 4.2, 4.4 |

**責務と制約**

- 席は `orderless_target_seat(world)`（交代モードの表示中の席 → 起きた順の先頭）。
- 選んだ席の本体側の窓（`seat_windows(world, seat)?.char_window(0)`）に `WindowHidden` が付いていれば、選ばない（`None`）。交代モードで表示中の席が決まらず、先頭へ落ちた席が隠れている隙間（2.9）をここで塞ぐ。
- 席が在り窓が無い（ゴーストの居ない間）ときは、`main_window: None` で選ぶ（題名は前の名前のまま・絵は空）。
- 名前は席の `GhostSeatNames.name`（通知領域の文言と同じ値）。
- 答え（ThumbnailAnswer）と題名（ThumbnailSync）の両方がこの関数だけを使う。

**約束**: Service [x]

```rust
/// 縮小図のゴースト（席・名前・本体側の窓）。
pub(crate) struct ThumbnailGhost {
    pub seat: GhostSeatId,
    pub name: String,
    pub main_window: Option<Entity>,
}

/// 縮小図のゴーストを選ぶ。席が無い・選んだ席の本体側の窓が隠れているときは None。
pub(crate) fn thumbnail_ghost(world: &World) -> Option<ThumbnailGhost>;
```

#### ThumbnailDecision

| 項目 | 中身 |
|---|---|
| 役目 | 要求の時点で、絵を描くか、空の絵にするかと、その理由を決める（純関数） |
| 要件 | 2.9, 3.5, 6.6 |

**約束**: Service [x]

```rust
/// 判断の材料（World から読んだ事実）。
pub(crate) struct PictureFacts {
    pub exiting: bool,              // FirstExit が在る
    pub ghost: bool,                // thumbnail_ghost が Some
    pub main_window: bool,          // 本体側の窓が在る
    pub wiring: WiringFacts,
}
pub(crate) enum WiringFacts { Missing, NotAttached, Attached { target_visible: Option<bool> } }

pub(crate) enum PictureDecision { Draw, Empty(EmptyReason) }

/// 空の理由。記録の `reason` 欄に `as_str` で載る。
pub(crate) enum EmptyReason { Exiting, NoGhost, NoWindow, NoWiring, NotAttached, Hidden, NotShownYet }

pub(crate) fn decide_picture(facts: &PictureFacts) -> PictureDecision;
```

- 判断の順: 終了中 → ゴーストが無い → 窓が無い → 結線が無い → 装着の前 → 本体側が隠れている（`target_visible` が `Some(true)` でない）→ 描く。
- `NotShownYet` は描く口が `None`（一度も表示していない）を返したときに ThumbnailAnswer が使う。

#### ThumbnailTitle

| 項目 | 中身 |
|---|---|
| 役目 | ゴースト名から題名を作る（純関数） |
| 要件 | 4.1, 4.5, 4.6 |

```rust
/// 制御文字（`char::is_control`）を除いた名前。除いた結果が空なら "areka"。前置きは付けない。
pub(crate) fn thumbnail_title(name: &str) -> String;
```

#### ThumbnailWatch と observer

| 項目 | 中身 |
|---|---|
| 役目 | 変わった時点で印を立て、刻みの終わりの系へ渡す |
| 要件 | 2.5, 2.6, 2.7, 2.8, 3.1, 4.3 |

**約束**: State [x]

```rust
#[derive(Resource, Default)]
pub(crate) struct ThumbnailWatch {
    /// 縮小図のゴーストを選び直す（無効化と題名の書き直しの候補）。
    pub reselect: bool,
    /// この刻みに絵が替わった窓（積んだ順・刻みの終わりに空にする・容量は使い回す）。
    pub changed_windows: Vec<Entity>,
    /// 前に無効化した後、DWM が縮小図の絵を求めてきたか（最初は真）。
    /// 偽の間は DWM が絵の控えを捨てたままなので、もう無効化しない（次に縮小図を出すとき必ず求めてくる）。
    pub requested_since_invalidate: bool,
    /// 最後に OS へ書いた題名（同じ題名を書き直さない）。
    pub title: Option<String>,
}
```

- 登録する observer（どれも `ThumbnailWatch` に書くだけ）:
  - `On<ShownPictureChanged>` → `changed_windows` に窓を積む。
  - `On<Insert<(GhostSeatNames, GhostSeatCurrent)>>`（起動・切り替え・読み直し・代わりの起動・ネットワーク更新）→ `reselect`。
  - `On<Remove<GhostSeat>>`（席が降りた）→ `reselect`。
  - `On<Insert<WindowHidden>>`・`On<Remove<WindowHidden>>`（交代モードの表示の替わり・モードの行き来）→ `reselect`。
  - `On<Remove<GhostWindowMarker>>`（席の窓が閉じた＝ゴーストの居ない間に入った）→ `reselect`。
- 毎フレームの比べを置かない。印が立たない刻みでは、系は印を読んで戻るだけ。

#### ThumbnailSync

| 項目 | 中身 |
|---|---|
| 役目 | `FrameFinalize` で、印に応じて無効化を高々 1 回・題名の書き直しを高々 1 回出す |
| 要件 | 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 4.3, 6.2, 6.3, 6.6 |

**約束**: Batch [x]

- 起点: `FrameFinalize` の排他の系 `sync_thumbnail::<C: ThumbnailCalls>(world: &mut World)`。`ThumbnailAttributes` の後に走る。
- 中身:
  1. `reselect` が偽で `changed_windows` が空なら戻る。
  2. `reselect` を取り出して偽に戻す。`changed_windows` は 5 の判断の後に空にする（どの道で戻るときも空にする）。
  3. `FirstExit` が在れば戻る。タスクバー用の窓の `WindowHandle` が無ければ戻る（作れたときに `ThumbnailAttributes` が `reselect` を立て直す）。
  4. `thumbnail_ghost(world)` を 1 回求める。
  5. `reselect`、または積んだ窓に縮小図のゴーストの本体側の窓が在り、かつ `requested_since_invalidate` が真なら、`invalidate` を 1 回呼び、成功したら `requested_since_invalidate` を偽にする。偽の間は呼ばない（縮小図を見ていない間の無効化は 1 回で止まる）。失敗は `warn!(event = "taskbar_thumbnail_invalidate_failed")` で、印は真のまま（次の変化でもう 1 度呼ぶ）。
  6. `reselect` で縮小図のゴーストが在れば `thumbnail_title(name)` を求め、`ThumbnailWatch.title` と違えば `set_title`。成功は `info!(event = "taskbar_title_set")` と控えの更新、失敗は `warn!(event = "taskbar_title_failed")`（控えは更新しない＝次の選び直しで書き直す）。縮小図のゴーストが無いときは題名を書かない（2.9）。
- 冪等: 同じ刻みに何件積まれても無効化は 1 回。同じ題名は書かない。
- 絵は描かない（要件 3.3）。

#### ThumbnailAttributes

| 項目 | 中身 |
|---|---|
| 役目 | タスクバー用の窓ができた刻みに DWM の 3 つの属性を立て、選び直しの印を立てる |
| 要件 | 5.1, 5.2, 6.3 |

**約束**: Batch [x]

- 起点: `FrameFinalize` の系 `on_thumbnail_window_created::<C>`（`Query<&WindowHandle, (With<TaskbarButtonWindow>, Added<WindowHandle>)>`）。
- 立てる属性（どれも `TRUE`・窓の寿命の間変えない）: `DWMWA_FORCE_ICONIC_REPRESENTATION`・`DWMWA_HAS_ICONIC_BITMAP`・`DWMWA_DISALLOW_PEEK`。立てるのはタスクバー用の窓だけ（ゴーストの窓・ほかのアプリの窓の見え方は変えない）。
- 1 つでも失敗したら `warn!(event = "taskbar_thumbnail_attribute_failed", attribute, error)` を残し、残りの属性も試す。
- 最後に `ThumbnailWatch.reselect = true`（窓より先に席ができていた場合に題名を書くため）。

#### ThumbnailAnswer

| 項目 | 中身 |
|---|---|
| 役目 | `OnIconicThumbnail` から呼ばれ、その場で絵か空の絵を DWM へ渡す |
| 要件 | 1.1, 1.5, 3.3, 3.4, 3.5, 5.4, 5.5, 6.1, 6.4, 6.6 |

**約束**: Service [x]

```rust
/// 縮小図の要求に答える（`OnIconicThumbnail` に差す関数・World 借用中に呼ばれる）。
pub(crate) fn answer_thumbnail<C: ThumbnailCalls>(
    world: &mut World,
    entity: Entity,
    max_width: u32,
    max_height: u32,
);
```

- 中身:
  1. 窓の `WindowHandle` を読む。無ければ `warn!(event = "taskbar_thumbnail_failed", stage = "window")` で戻る。
  2. 上限のどちらかが 0 なら `warn!(event = "taskbar_thumbnail_failed", stage = "limit")` で戻る（渡せる絵が無い）。
  3. `ThumbnailWatch.requested_since_invalidate` を真にする（DWM が絵を求めてきた印・渡せたかどうかによらない）。`thumbnail_ghost` と事実を読んで `decide_picture`。
  4. `Draw` なら `in_seat_map::<RuntimeWiring>` の presenter の `compose_last_shown_within(shell_target(0), 上限)` を呼ぶ。
     - `Some(Ok(絵))` → その絵を上限の大きさの透けた絵の中央に置いて（`centered_picture`）渡す。渡す絵の大きさはいつも上限と同じにする。上限より小さい絵を渡すと、DWM が描き直すうちに縮小図の箱を上限の大きさへ広げ、絵をその箱へ引き伸ばすことが実機で分かったため（`real-machine-check.md` の「完了時の直し」）。置いた結果の α が全部 0 なら、空の絵と同じく先頭の 1 画素の α を 1 にする。
     - `Some(Err(e))` → `warn!(event = "taskbar_thumbnail_failed", stage = "render", seat, ghost, error)` を残し、空の絵を渡す。
     - `None` → 空（`NotShownYet`）。
  5. `Empty(理由)` なら、求められた上限の大きさのほぼ全部透けた絵（`clear_picture`）を渡す。DWM が絵の縦横の比で縮小図の箱を作っても、箱の形が描いた絵のときと変わらないようにするため。作るのは空のときだけ（上限の箱 1 枚ぶん・100 KB 前後）。バイトは全部 0 にせず、先頭の 1 画素だけを乗算済みの (B,G,R,A)=(0,0,0,1) にする。実機の先の確かめで、α が全部 0 の絵は DWM が α の無い絵として読み、黒い四角で出たため（`real-machine-check.md`）。α 1 の 1 画素は目では見えない。
  6. 渡せたら `debug!(event = "taskbar_thumbnail_handed", seat, ghost, width, height, max_width, max_height, empty, reason)`。
  7. 渡せなければ `warn!(event = "taskbar_thumbnail_failed", stage = "bitmap" | "hand_over", seat, ghost, error)` を残す。渡せなかったのが描いた絵なら、空の絵を 1 回だけ渡し直す（渡し直しの失敗も同じ語で記録し、それ以上は試さない）。
- 終了中（`FirstExit`）は GPU を使わず空の絵を渡す（`Exiting`）。
- 読むだけで、キャラクターとバルーンの窓・SHIORI へは何もしない（5.5）。

#### ThumbnailCalls・Win32Thumbnail

**約束**: Service [x]

```rust
/// 縮小図へ渡す絵（乗算済み BGRA・1 行＝幅×4 バイト・上から下）。
pub(crate) struct ThumbnailPicture<'a> { pub width: u32, pub height: u32, pub bytes: &'a [u8] }

/// 渡せなかった段。記録の `stage` 欄に `as_str` で載る。
pub(crate) enum HandOverStage { Bitmap, HandOver }
pub(crate) struct HandOverError { pub stage: HandOverStage, pub error: windows_core::Error }

/// 縮小図と題名の Win32 の呼び出し（試験で差し替える）。
pub(crate) trait ThumbnailCalls: Resource {
    fn set_attribute(&mut self, hwnd: WindowHandle, attribute: ThumbnailAttribute) -> windows_core::Result<()>;
    fn hand_over(&mut self, hwnd: WindowHandle, picture: ThumbnailPicture<'_>) -> Result<(), HandOverError>;
    fn invalidate(&mut self, hwnd: WindowHandle) -> windows_core::Result<()>;
    fn set_title(&mut self, hwnd: WindowHandle, title: &str) -> windows_core::Result<()>;
}
pub(crate) enum ThumbnailAttribute { ForceIconicRepresentation, HasIconicBitmap, DisallowPeek }

/// 本物の Win32 の呼び出し。
#[derive(Resource)]
pub(crate) struct Win32Thumbnail;
```

- `hand_over`: `CreateDIBSection`（32 ビット・`BI_RGB`・高さを負の値にして上から下）→ 画素を写す → `DwmSetIconicThumbnail(hwnd, 絵, 0)`（枠なし）→ `DeleteObject`（DWM は写しを持つので、呼んだ後に捨ててよい）。どの段で失敗しても作った絵は捨てる。乗算済みのバイトの並び（B,G,R,A）は 32 ビットの DIB と同じで、並べ替えない。
- `set_title`: `SetWindowTextW`。刻みの最中に呼ぶので、自分の窓への `WM_SETTEXT` は World の借用中の道で既定の手続きへ渡り、題名は付く。wintf の `Window.title` は窓を作るときの値として残し、書き換えない（読む所は窓を作る 1 か所だけ）。
- `unsafe` の呼び出しには、それぞれ `// SAFETY:` の注釈を付ける。

## Data Models

### Domain Model

- **縮小図のゴースト**（`ThumbnailGhost`）: 要求のたびと選び直しのたびに World から求める値で、どこにも控えない。
- **選び直しの印と積んだ窓**（`ThumbnailWatch`）: observer が書き、`sync_thumbnail` が読んで下ろす。持ち主はこの spec。
- **最後に書いた題名**（`ThumbnailWatch.title`）: OS の題名の写し。書けたときだけ更新する。
- **縮小図の絵**: DWM が持つ。areka は控えない（要求ごとに描く・渡した後に捨てる）。

不変の決まり:

- 縮小図の絵と題名は、同じ `thumbnail_ghost` から取る。
- 絵を描くのは `answer_thumbnail` の中だけ。
- 無効化は 1 刻みに高々 1 回。

## Error Handling

### Error Strategy

失敗はどれも「記録を残して空にする・続ける」。panic とメッセージボックスは使わない。

| 失敗 | 記録 | その後 |
|---|---|---|
| World の借用中に要求が来た | `warn!` `iconic_thumbnail_world_busy`（wintf） | 既定の手続きへ渡す（その回は DWM の既定の絵）。絵を受け取っていない DWM は、次に縮小図を出すとき求め直す |
| 窓の取っ手が無い・上限が 0 | `warn!` `taskbar_thumbnail_failed`（`stage` = `window`／`limit`） | 渡さない |
| 描けない | `warn!` `taskbar_thumbnail_failed`（`stage` = `render`・席・ゴースト・理由） | 空の絵を渡す |
| DIB を作れない・渡せない | `warn!` `taskbar_thumbnail_failed`（`stage` = `bitmap`／`hand_over`） | 描いた絵なら空の絵を 1 回渡し直す |
| 属性を立てられない | `warn!` `taskbar_thumbnail_attribute_failed`（属性・理由） | 残りの属性も試す。縮小図が出ないことがある |
| 無効化できない | `warn!` `taskbar_thumbnail_invalidate_failed` | 次の変化でもう 1 度呼ぶ |
| 題名を書けない | `warn!` `taskbar_title_failed`（題名・理由） | 控えを更新しない。次の選び直しで書き直す |
| タスクバー用の窓が無い | なし（`taskbar_button_create_failed` は `taskbar-button` が残す） | 何もしない |

`warn!` にする理由: どれも縮小図か題名だけの失敗で、ゴーストとボタンは動き続ける（回復できる失敗）。描く口の中の失敗は、presenter が自分の `error!` も残す（今の作り）。

### Monitoring

- 記録の欄: `event`・`seat`・`ghost`・`stage`・`reason`・`width`・`height`・`empty`・`error`（`logging.md` の欄の決まり）。前置きは `[taskbar_thumbnail]`。
- 渡した記録（`taskbar_thumbnail_handed`）は `debug!`。縮小図を出している間はアニメーションのコマごとに出うるため。実機の確かめでは記録の的を絞って `debug` で読む。
- 題名を書いた記録（`taskbar_title_set`）は `info!`。ゴーストが替わるときだけ出る。

## Testing Strategy

### 単体テスト（決定論）

- `thumbnail_title`（4.1, 4.5, 4.6）: 名前はそのまま・前置きを付けない・改行やタブを除く・制御文字だけなら「areka」・空なら「areka」。
- `fit_within`（1.2, 1.3）: 原寸が上限の中なら原寸のまま／横長は幅で、縦長は高さで制限／結果はどの組でも上限を超えず、両辺 1 以上／比の誤差は 1 画素未満／辺 0 は `None`。表で固定する。
- `decide_picture`（2.9, 3.5, 6.6）: 判断の順の 7 通りを 1 件ずつ（終了中は他の材料によらず `Exiting`）。
- `iconic_thumbnail_limit`（wintf）: HIWORD が幅・LOWORD が高さ。

### 結合テスト（World と代役の `ThumbnailCalls`）

- 選び方（2.2, 2.3, 2.4, 2.5, 2.9）: 席 1 つ → その席／席 2 つ → 起きた順の先頭／先頭の席の本体側の窓に `WindowHidden` → `None`・題名を書かない／先頭の席を外す → 次の席の名前で題名を書き直す。
- 無効化のまとめ（3.1, 3.2, 3.3）: 同じ刻みに縮小図のゴーストの本体側の窓の知らせを 3 件 → `invalidate` 1 回・`hand_over` 0 回／ほかの席の窓の知らせだけ → 0 回／印の無い刻み → 呼び出し 0。
- 求められるまで無効化しない（3.1, 3.3）: 無効化した後、`answer_thumbnail` が呼ばれないまま次の刻みにまた絵が替わる → `invalidate` 0 回／`answer_thumbnail` が呼ばれた後に絵が替わる → `invalidate` 1 回／`invalidate` の失敗の後は、次の変化でもう 1 度呼ぶ。
- 題名（4.3, 6.2）: 名前の入れ直し → `set_title` 1 回／同じ名前でもう 1 度 → 書かない／`set_title` の失敗 → 控えを更新せず、次の選び直しで書き直す。
- 窓と終了（6.3, 6.6）: タスクバー用の窓が無い → 呼び出し 0／`FirstExit` の後 → 呼び出し 0、`answer_thumbnail` は空の絵を渡し描かない。
- 属性（5.1, 5.2）: 窓ができた刻みに 3 つの属性を 1 回ずつ、タスクバー用の窓へだけ立てる・ほかの窓には立てない／1 つ失敗しても残りを試す。
- 答え（1.2, 1.3, 3.5, 6.1）: 縮小図のゴーストが無い → 上限の大きさのほぼ全部透けた絵（`clear_picture`）を渡す／描いた絵 → 上限の大きさで中央に置いた絵を渡す（全部透けた絵なら 1 画素の α を 1 にする）／`hand_over` が描いた絵で失敗 → 空の絵を 1 回だけ渡し直す／上限 0 → 渡さない。
- 部品の結線: タスクバー用の窓の束の `OnIconicThumbnail` の関数が `answer_thumbnail::<Win32Thumbnail>` であること（`taskbar_button_tests.rs` の閉じる部品の試験と同じ形）。
- wintf の配送: 部品を持つ窓 → 関数が上限つきで 1 回呼ばれ `Some(0)`／部品の無い窓 → `None`。
- 知らせ（3.1, 3.5, 3.6）: presenter の試験の World に observer を置き、表示成立・コマ送り・`Hide`・全透明の縮退でそれぞれ 1 件、的の窓の entity つきで届く／解決できない ID の失敗では届かない。
- 縮めて描く（1.2, 1.3, 1.4, 1.6）: WARP の装置で、上限より大きい面を描くと `fit_within` の大きさになり上限を超えない／上限より小さい面は原寸と同じバイト列（`compose_last_shown` と一致）／角の透けた画素は α 0 のまま／未表示の的は `None`。
- 表示の道の確保: 既存の `show_alloc_tests` が緑のまま（知らせを足しても確保が増えない）。

### DWM の振る舞いの先の確かめ（タスクの先頭・排他テストの机）

0×0・`WS_EX_NOREDIRECTIONBITMAP` の窓に DWM がどう答えるかは文書に無い。最後の実機の確かめまで待つと、外れたときに作り直しになる。そこでタスクの先頭に、記録を読むだけの小さな確かめを置く（属性を立て、要求に答える最小の道を先に通す）。

- 確かめること: ⑴ `WM_DWMSENDICONICTHUMBNAIL` の上限の幅と高さ（0 にならないか）、⑵ 乗算済みの絵を渡したときの半透明の縁の見え方、⑶ `DWMWA_DISALLOW_PEEK` で縮小図に重ねてもプレビューが出ないか。
- 上限が 0 で届いたら、この spec の中で `taskbar_button.rs` のタスクバー用の窓の大きさを直す（窓は見えないまま・ボタンが 1 つであることは変えない）。
- α がずれていたら、渡す前の形の変え方をその場で決め、設計に書き足す。
- 結果は spec の記録に残し、後のタスクはそれを前提に進める。

### 実機の確かめ（7.2・排他テストの机・各 1 回・結果を spec の記録に残す）

1. ボタンにマウスを重ねる → 縮小図にメインキャラの絵と、ゴースト名だけの題名が出る。キャラクターの後ろに四角い地が無い。半透明の縁が暗くも明るくもならない（DWM が乗算済みの α として読むかの確かめ）。
2. MCP の `sakurascript` で `\s[番号]` を送る → 縮小図の絵が 0.5 秒以内に替わる。記録の `taskbar_thumbnail_handed` の幅と高さが上限を超えていない。
3. ゴーストを切り替える → 縮小図の絵と題名が切り替え先のものになる。別れの台詞の間は前の絵と前の名前。
4. 縮小図にマウスを重ね、押す → ゴーストの窓が透けて消える表示が起きない。窓の見え方と前後の並びが変わらない。
5. Alt+Tab の一覧の areka の項目 → 出る絵と題名を記録する（縮小図と同じ絵・ゴースト名が出ることを許す）。

### 性能

- 描くのは要求のときだけ。1 回の仕事は計画 1 つと、上限の箱（縮小図の大きさ）の GPU の描画と読み戻し 1 回。
- 無効化は 1 刻みに高々 1 回。縮小図を出していない間の無効化は DWM の控えを捨てるだけで、絵を作る仕事は起きない。
- 印の立たない刻みでの系の仕事は、資源の bool を 1 つ読んで戻るだけ。

## Open Questions / Risks

- **DWM の α の読み方**: 乗算済みのまま渡す。先の確かめ（`real-machine-check.md`）で、描いた絵は縁が暗くも明るくもならず、キャラクターの後ろに地も出なかった。乗算済みのまま読まれているので、描いた絵の形は変えない。ただし α が全部 0 の絵は α の無い絵として読まれて黒い四角になったので、空の絵だけは 1 画素の α を 1 にする（答えの手順 5）。
- **プレビュー（Peek）**: Windows 11 は `DWMWA_DISALLOW_PEEK` を無視する（Microsoft Q&A 935382 で Microsoft の担当が再現・Windows 7 と 10 では効く）。実機（10.0.26300）でも、属性の失敗 0 件のまま、縮小図に重ねるとほかの窓とゴーストの窓が消えてデスクトップが見えた。要件 5.2 はこれを OS の制約として許す。ゴーストの窓に `DWMWA_EXCLUDED_FROM_PEEK` を立てる手は、ほかのアプリのプレビューでのゴーストの見え方まで変えるので取らない。
- **DWM の引き伸ばし**: 上限より小さい絵を渡すと、DWM は縮小図の箱を絵の比で作るが、描き直しが続くうちに箱を上限の大きさ（400×237）へ広げ、絵をその箱へ引き伸ばすことがある。実機（`real-machine-check.md` の run7）で、絶えず動く窓際のぱすたさんの球の面を 191×237 で 60 秒に 300 回渡すうちに、縮小図の箱が横に広がって球が横長に伸びた。渡した大きさと上限は最後まで変わらなかった。そこで渡す絵をいつも上限の大きさにし、描いた絵はその中央に置く（答えの手順 4）。箱が上限と同じになるので、絵の縦横の比は保たれる。
- **縮めの画質**: 変換の行列で縮めるので、葉の補間は画面で倍率 k を掛けるときと同じ。大きく縮めたときのギザギザは実機の確かめ 1 で見る。
- **World の借用中の要求**: その回は DWM の既定の絵になり、次の無効化まで求め直されない。刻みの中で窓の知らせを汲む所は少なく、起きたら `iconic_thumbnail_world_busy` で分かる。
- **無効化の頻度**: 設計の議論で決めた。無効化は「前の無効化の後に DWM が絵を求めてきた」ときだけ出す。見ていない間は 1 回で止まり、見ている間は絵の替わりの回数（アニメーションのコマの間隔）までしか出ない。時刻で間引くタイマーは置かない。
- **0×0・`WS_EX_NOREDIRECTIONBITMAP` の窓での Windows 11 の見え方**（Alt+Tab・縮小図を押したときの動き）: 実機の確かめ 4・5 で確かめる。
