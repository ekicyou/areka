# Brief: flele-wma-decode

> サウンドのサブシステム `flele` に WMA の読み手を足す。`flele` のタスクが 1 spec の上限（30）を超えたので、決めどおり WMA の読み取りだけを切り出した。

## Problem

正典（ukadoc）の `\_v[ファイル名]` は wave・mp3・wma を再生すると書いている。`flele` の芯は wav・Ogg Vorbis・FLAC・MP3 の 4 形式で着地するので、WMA のファイルは「形式を読めない」の失敗になる。

## Current State

- `flele` は、形式ごとの読み手を呼び手の口から切り離して持つ（`flele` の要件 2.13）。形式は Cargo の機能で 1 つずつ入り切りできる（同 15.12）。
- `flele` は System32 だけを探す DLL の動的な読み込み（`dynlib.rs`）を持ち、`xaudio2_9.dll` に使っている。
- symphonia は WMA を読めない。Windows の Media Foundation（`IMFSourceReader`）は読める。N エディションは、Media Feature Pack を入れるまで Media Foundation の DLL が無い。
- 普通の束縛（`link!`）で `mfplat.dll`・`mfreadwrite.dll` を結ぶと、DLL の無い Windows で実行ファイルが起動しない。

## Desired Outcome

- WMA のファイルが、ほかの形式と同じ口で鳴る。ループの区間・シーク・フェード・終わりの知らせも同じに働く。
- Windows に WMA を読む機能が無いときは、WMA のファイルだけが「形式を読めない」の失敗になり、ほかの形式は鳴る。
- 機能 `wma` を切ると、Media Foundation を呼ぶコードが組み込まれない。

## 決め（`flele` の要件と設計の討議で承認済み・2026-12-23）

1. 読み手は Media Foundation の `IMFSourceReader`。DLL は使うときに動的に読む。
2. 機能の名前は `wma` で、既定に入れる。切った形の失敗の説明の文には、機能が切られていることを書く。
3. 呼び手の口（公開の API）は変えない。
4. WMA を読む機能が無い機械では、WMA のテストは飛ばしたことを出力に示して成功で終わる。
5. 検体は、合成した短い音を変換した小さなファイルをリポジトリに置く。外の素材は使わない。

## Approach（`flele` の設計から写した調べ）

- **足すもの**: `reader/wma.rs`、`bindings_wma.rs` と指示書 `crates/tool-bindings/src/flele.wma.txt`（`main.rs` の `INSTRUCTIONS` に 1 行）、機能 `wma`、見分けの表の 1 行（ASF の GUID `30 26 B2 75 …`）、検体、読み手の隣のテスト、README の段落。
- **動的に引く関数**: `mfplat.dll` の `MFStartup`・`MFShutdown`・`MFCreateFile`・`MFCreateMediaType`、`mfreadwrite.dll` の `MFCreateSourceReaderFromByteStream`。関数の型は手で書く。インターフェースの型（`IMFSourceReader`・`IMFMediaType`・`IMFSample`・`IMFMediaBuffer`・`IMFByteStream`）と定数は束縛から使う（型だけなので、DLL を結ばない）。
- **読み方**: 出力の形式を `MFAudioFormat_Float` に決め、`ReadSample` で取る。シークは `SetCurrentPosition` で移り、サンプルの時刻との差を読み捨てる。
- **COM**: 読み手を作るときに、そのスレッドで `CoInitializeEx`（MTA）と `MFStartup` を呼び、捨てるときに `MFShutdown` と `CoUninitialize` を呼ぶ。読み手は、作ったスレッドで捨てる。
- **読み手の約束**（`flele` の読み手の口が当てにしている）:
  - 長さが分からなくても、終わりより後ろへのシークは断る。断らないと、呼び手には「最後まで鳴った」と伝わる。
  - 長さの分かる音が、長さより前に終わったら誤りを返す。
- **確かめていない前提**:
  - 長さは「分からない」で返す。ASF のヘッダーが持つのは 100ns 単位の時間で、サンプルの数ではないためである。
  - `MFCreateFile`（読むだけ・書き込みの共有を許す）で開くので、鳴らしている間はファイルの名前の付け替えと削除ができない。
  - 検体は Media Foundation のエンコーダーか、`flele` の検体に使った道具で作れる。

## Scope

- **In**: WMA の読み手、束縛、機能 `wma`、検体とテスト、README の WMA の条件（N エディション・位置の数え方）。
- **Out**: AAC・Apple Lossless・AIFF・Opus（`flele-music-formats`）、正典のタグ（`sound-canon-tags`）、DRM つきのファイルを解くこと。

## Boundary Candidates

- Media Foundation の動的な読み込みと束縛。
- WMA の読み手（`Reader` の実装 1 つ）。

## Out of Boundary

- 読み手のスレッド・ループの折り返し・出力・エンジン・公開の API（`flele`）。

## Upstream / Downstream

- **Upstream**: `flele`。
- **Downstream**: `sound-canon-tags`（正典の wma の約束はこの spec で満たす。この spec を先に取る）。`flele-music-formats`（Media Foundation で読む案を選んだときは、この spec の読み込みの仕組みに乗る）。

## Existing Spec Touchpoints

- **Extends**: `flele`（クレート `flele` の中と `tool-bindings` の指示書だけを触る）。
- **Adjacent**: `flele-spatial-effects`・`flele-music-formats`（同じクレートを触るので、同じウェーブに置かない）。

## Constraints

- 区分 A。版はノベルゲーム基盤（v0.5.0・暫定）で、`flele` の後・`sound-canon-tags` の前。
- 規模の見立て: S（3〜4 タスク）。要件定義のモデルは Opus。
- 新しい外部クレートは足さない。`Cargo.lock` は変わらない見込み。
- 失敗の経路は記録を 1 行残す。panic しない。メッセージボックスは出さない。
- `flele` の要件で WMA から移した分: 2.1・2.8・15.12・15.13・16.5。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `flele-spatial-effects` が 12-26 に着地し、`crates/flele/src/` に `dsp/`・`effects.rs` が増えた。読み手（`reader/mod.rs` 131 行・`reader/symphonia.rs` 442 行）の口は切り離されたまま。
- 触るファイル: `crates/flele/` の `Cargo.toml`（機能 `wma`）・`src/reader/mod.rs`・新しい `src/reader/wma.rs` と `src/bindings_wma.rs`・検体・README と、`crates/tool-bindings/src/` の `main.rs`（`INSTRUCTIONS` に 1 行）・新しい `flele.wma.txt`。
- `Cargo.lock` は触らない見込み（新しい依存は無い）。要ると分かったら、`msix-notification-listener` の着地の後にする。
- 規模: 3〜4 タスク。先に要るもの: 無し（`composite-shell` との重なりは 0）。
- 優先度の区分: A。要件定義のモデル: Opus。分割の案: なし。

## C53 の進め方（2026-12-28 開発者の指示）

- 要件・設計・タスク分解は、`composite-shell` の着地を待たずに進める。
- **実装は、`composite-shell` が `main` に着地してから始める**。`origin/main` に `.kiro/specs/completed/composite-shell/` が在れば着地している。無ければ、タスク分解の承認の後で止まって待つ。
- 着地の後、`main` を取り込んでから `/kiro-impl` に入る。着地した中身が設計と違えば、`design.md` と `tasks.md` を先に直す。
- 触るファイルは `composite-shell` と重ならない。
