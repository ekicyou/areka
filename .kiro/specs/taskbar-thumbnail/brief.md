# Brief: taskbar-thumbnail

> 2026-12-10 `/kiro-discovery` で `taskbar-button` と一緒に起票した。開発者の言葉: 「マウスホバーではキャラクターが表示される。キャラクターはいつかは出てほしいけど、いまではない」。承認は「その案で書いて」。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

`taskbar-button` の後は、タスクバーにボタンが出る。ただ、マウスを重ねたときに出る縮小図は空で、題名も「areka」に固定される。SSP では、縮小図の中にキャラクターが出て、題名はゴースト名になる。利用者は、どのゴーストが動いているかを縮小図で見分けられない。

## Current State

- `taskbar-button` のタスクバー用の窓は目に見えない。だから、OS が作る縮小図は空になる。
- 今表示している絵を合成して取り出す口がある（`areka-emo-present` の `EmoPresenter::compose_last_shown`）。MCP の `dump_surface`（`crates/areka/src/mcp/dump_surface.rs`）が使っている。判断と絵の写しは UI スレッドで行い、乗算の戻しと PNG にする処理は別のスレッドで行う。
- Windows には、アプリが自分で絵を渡して縮小図に出してもらう仕組みがある。窓に `DWMWA_FORCE_ICONIC_REPRESENTATION` と `DWMWA_HAS_ICONIC_BITMAP` を立てる。`WM_DWMSENDICONICTHUMBNAIL`（求める最大の大きさつき）が来たら、`DwmSetIconicThumbnail` で 32 ビットの絵を渡す。絵が変わったら `DwmInvalidateIconicBitmaps` で知らせる。プレビュー（ボタンに重ねたときに画面全体を見せる表示）用には `DwmSetIconicLivePreviewBitmap` がある。

## Desired Outcome

- タスクバーのボタンにマウスを重ねると、縮小図の中に、今表示しているメインキャラ（`\0`）の絵が出る。
- 縮小図の上の題名が、起動中のゴースト名になる。ゴーストを切り替えると、題名も変わる。

## Approach

- タスクバー用の窓（`taskbar-button` が作る）に、絵を自分で渡す印を立てる。
- `WM_DWMSENDICONICTHUMBNAIL` が来たときだけ、`compose_last_shown` で絵を取り出す。それを求められた大きさに収まるよう縮め、`DwmSetIconicThumbnail` で渡す。毎フレーム絵を作ることはしない。
- 表示の絵が変わったら（見えているサーフェスの切替）、`DwmInvalidateIconicBitmaps` で知らせる。知らせる時点は、変わった時点が分かる所から押し出す。
- 題名は、ゴーストの切替が終わった時点で窓の題名を書き換える。

## Scope

- **In**:
  - 縮小図の絵（メインキャラ 1 体）と、絵が変わったときの知らせ。
  - 題名をゴースト名にすること。
  - 絵を縮める処理。どこで縮めるか（D2D か CPU か）は設計の段で決める。描画の決まりは「絵は GPU（D2D）が前提」である。
- **Out**:
  - プレビューの絵（`DwmSetIconicLivePreviewBitmap`）。入れるかどうかは要件の段で決める。
  - ジャンプリストの「タスク」。
  - ボタンの左クリックでキャラクターを前に出す動き。

## Boundary Candidates

- 縮小図の絵を作る所（取り出す・縮める・OS の形にする）。
- 絵が変わったことの知らせと、題名の書き換えの結線。

## Out of Boundary

- タスクバー用の窓そのもの（`taskbar-button`）。
- 絵の合成（`compose_last_shown` を使う側にとどまる）。

## Upstream / Downstream

- **Upstream**: `taskbar-button`（タスクバー用の窓）。`areka-emo-present` の `compose_last_shown`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `tasktray-icon`（通知領域の文言も「areka/[ゴースト名]」の形で、ゴーストの切替を受ける所が近い）。

## Constraints

- 版は **v0.4.0**。開発者は「いまではない」と言った。
- 新しい依存は要らない見込み。DWM の関数は、今の bindgen の束（`*bindings*`）に足す。
- 規模の見立ては S〜M（5〜10 タスク）。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）
- 前提の変化: `tasktray-icon`（PR#643）が、ゴーストごとの通知領域のアイコンを `crates/areka/src/reactor/seat_icons.rs` に作った。席の名前（`GhostSeatNames`・`GhostSeatCurrent`）が差し込まれたときに observer で受けて仕事を積む形＝題名をゴースト名に書き換える所の先例になる。窓を手前へ出す口 `raise_seat_windows`（`reactor/icon_actions.rs`）も在る（ボタンの左クリックは Out のまま）。`tasktray-icon` は `crates/tool-bindings/src/areka.txt` と `crates/areka/src/bindings.rs` に 1 行ずつ足しただけで、タスクバー用の窓（`taskbar_button.rs`）は触っていない。`resident-ghost-rotation`（PR#623）の交代モードでは画面に出るゴーストは 1 体だけで、ほかは `WindowHidden` で隠れる。
- 触るファイル（必ず・行数は今）: `crates/areka/src/taskbar_button.rs`(227)＋縮小図の新しいファイルと試験・`crates/tool-bindings/src/areka.txt`(97) と `crates/areka/src/bindings.rs`(736)・wintf の `ecs/window_proc/mod.rs`(393)＋新しい受け手のファイル・`ecs/window/components.rs`(383)・`ecs/window/mod.rs`(44)・`ecs/mod.rs`(63)・`crates/tool-bindings/src/wintf.txt`(608) と `crates/wintf/src/bindings.rs`。決め次第: `crates/areka-emo-present/src/presenter/show.rs`(505) か `snapshot.rs`(171)。`crates/areka/src/main.rs` は触らない見込み。クレートの依存は増えない。
- 規模: S〜M（7〜10 タスク）。優先度の区分: A（12-10 開発者が起票を頼んだ）。要件定義のモデル: Opus（窓に関数を差す部品と `dump_surface` の絵の取り出しと `seat_icons.rs` の observer が先例）。分割の案: なし。まとめ: なし。先に要るもの: 無し（先頭）。
- 重なり: `window-snap-other-windows`（wintf の `window/mod.rs` と束縛）とは同じウェーブに置かない。brief によると `window_proc/mod.rs` は `menu-thumbnail-preview`・`popup-menu-shell-look` が、`areka.txt`・`bindings.rs` は `double-boot-guard`・`start-menu-entry` も触る。`window-snap`・`scope-currentmonitor-property`・`other-ghost-talk`・`shell-hover-animation`・`window-timed-directives`（絵が変わった知らせを `show.rs`・`snapshot.rs` に置くかぎり）・`version-info-menu`・`tasktray-ghost-icon`・`end-task-helper-tree` とは 0。
- 見つけた穴: ⑴ ボタンは areka 全体で 1 つ。題名と `\0` の絵をどのゴーストから取るか（推し: 起きた順の先頭）と、そのゴーストが先に終わったときの切り替えを要件で決める。交代モードでは今画面に出ているゴーストを取るのが自然で、隠れたゴーストの絵は出さない。
  ⑵ wintf の `Window.title` は窓を作るときに 1 度読むだけ＝後から題名を変える口は自分で足す（`SetWindowTextW` は wintf の束縛に在る）。
  ⑶ 表示の絵はまばたきなどでも変わり続ける。見えている間だけ作り直し、毎フレーム取り出さない。`last_shown` の絵が在ればそれを使い、無いときだけ `compose_last_shown` で描き直す（`dump_surface` と同じ順）。
- 静かな机・長い走りは要らない。実機の確かめはタスクバーへマウスを重ねる画面の操作＝排他テストの机で順を取る。
