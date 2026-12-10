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
