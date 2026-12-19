# Brief: fururu-spatial-effects

> サウンドのサブシステム fururu の定位とエフェクト。芯（`fururu`）の上に、X3DAudio の定位・場面ごとのリバーブ・EQ・こもらせる声のフィルタ・口パク用の音量計を足す。名前の作法は `fururu` の brief の「名前」の節に従う。

## Problem

- **開発者**（2026-12-19 `/kiro-discovery`）: 「ボイスと効果音は、画面上の位置（左右・距離）で定位できること」。参考の技術に X3DAudio（定位）と XAPOFX（場面ごとのリバーブと EQ・サブミックスに挿す）を挙げた。第一の目的は「サウンドノベルゲームを実現するのに十分な表現力があること」。
- **ゲームの作者**: 立ち絵の位置から声が聞こえる、洞窟や広間で響く、壁の向こう・水の中・電話の声がこもる、といった演出を書きたい。正典の `--eq=`（イコライザ）を書いたゴーストも鳴らしたい。

## Current State

- `fururu`（芯）は未着手。この spec はその上に積む。
- 調べた事実（2026-12-19）:
  - `windows-bindgen` 0.101 のメタデータに X3DAudio・XAPOFX・`xaudio2fx.h` の定義は入っていない（`xaudio2.h` だけ）。足りないのは次のとおり。
    - 関数: `X3DAudioInitialize`・`X3DAudioCalculate`・`CreateFX`・`CreateAudioReverb`・`CreateAudioVolumeMeter`
    - 構造体: `X3DAUDIO_*`・`XAUDIO2FX_REVERB_PARAMETERS`・`FX*_PARAMETERS`
    - CLSID: `FXEQ`・`FXReverb`・`FXMasteringLimiter`・`FXEcho`
    - インターフェース: `IXAPO`
  - 上の関数はどれも `xaudio2_9.dll` が書き出している（x64 と WOW64 の書き出し表で確かめた・arm64 は未確認）。
  - 関数の宣言と `#pragma pack(push, 1)` の構造体は手で書くことになり、大きさとオフセットをヘッダーと突き合わせるテストが要る。`ReverbConvertI3DL2ToNative`（I3DL2 のプリセットを内部の値へ変える約 40 行の計算）はヘッダーの中の関数なので、Rust で書き直す。
  - XAudio2 の voice には、ローパス・ハイパス・バンドパスのフィルタが標準で付いている（`SetFilterParameters`）。
  - 正典（ukadoc）には `--eq=`・`--eq-preamp=` のオプションがある（2.9.29 で `--spectrum` の解析の前に掛かると書かれている）。

## Desired Outcome

- ボイスと効果音を、画面の上の位置（左右・距離）で定位できる。X3DAudio がリスナーと音源の位置から左右の音量・距離による減衰・ローパスを計算し、XAudio2 へ渡す。
- 系統のサブミックスに場面ごとのリバーブを挿し、切り替えられる。プリセット（I3DL2）から選べる。
- EQ を掛けられ、正典の `--eq=` を受ける器になる。系統ごとに掛けるか、音 1 つごとに掛けるかは要件の段で決める。
- 音 1 つごとに、こもらせる声のフィルタ（ローパス・バンドパス）を掛けられる。
- ボイスの音量を時刻つきで出せる（口パクの `voice-lip-sync` が読む）。
- 手で書いた宣言と構造体のレイアウトを、テストで確かめてある。

## Approach

- XAPOFX のエフェクトは、`CreateFX` で作ってサブミックスの effect chain に挿す。フィルタは voice の標準のフィルタを使う（エフェクトを足さない）。
- 音量計は `CreateAudioVolumeMeter` で作り、ボイスの系統か声 1 つごとに挿す（どちらに挿すかは設計の段）。
- 画面の座標から X3DAudio の座標への写し方（左右の幅・距離の尺度・複数のモニター）は要件の段で決める。

## Scope

- **In**: X3DAudio の定位・リバーブとプリセット・EQ・voice のフィルタ・音量計・手書きの宣言と構造体とレイアウトのテスト・決定論のテスト（計算の結果を偽物の XAudio2 で受ける）。
- **Out**:
  - 芯の働き（`fururu`）
  - 正典のオプション（`--eq` など）の読み取り（`sound-canon-tags`）
  - 話し手の窓の位置から声の位置を自動で決めること（`talk-linked-voice` の要件の段で決める）
  - 口のサーフェスの切り替え（`voice-lip-sync`）
  - スペクトラム（ロードマップの覚え書き）
  - HRTF（`CreateHrtfApo`）

## Boundary Candidates

- 手書きの束縛（X3DAudio・XAPOFX・音量計）とレイアウトのテスト。
- 定位の計算（座標の写し方と X3DAudio の呼び出し）。
- エフェクトの挿し方（リバーブ・EQ・フィルタ・音量計）。

## Out of Boundary

- 系統とサブミックスの組み方そのもの（`fururu`）。

## Upstream / Downstream

- **Upstream**: `fururu`。
- **Downstream**: `voice-lip-sync`（音量計）・`sound-canon-tags`（`--eq`・`--balance` を受ける）・`talk-linked-voice`（話し手の位置から定位する場合）。

## Existing Spec Touchpoints

- **Extends**: なし（`fururu` の上に積む）。
- **Adjacent**: `fururu`・`sound-canon-tags`。

## Constraints

- 区分 A。版はノベルゲーム基盤（v0.5.0・暫定）で、`fururu` の後。
- 規模の見立て: M（12〜16 タスク）。Opus。
- Windows 11 だけ。x64 と arm64。arm64 で `xaudio2_9.dll` が同じ関数を書き出しているかは、実装の前に確かめる。
- エフェクトのパラメーターはコールバックの中で変えない。音声のスレッドで重い計算をしない。
- 失敗の経路は記録を 1 行残す。エフェクトを作れなければ、エフェクト無しで鳴らし続ける。
