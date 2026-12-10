# Brief: hdr-active-color-mode

## Problem
f16 の合成（`areka.compose,f16`）を選んだゴーストの利用者。自動の色の管理（ACM）が入った SDR の画面では、OS の Advanced Color の情報が「入っている」を返しうる。wintf はそれを「HDR」と読み、描画面の白の倍率（`white_scale`）を「SDR の白の明るさ ÷ 80」にしてしまう疑いがある。SDR の白の明るさが 80 nit でない値を返す機械では、ゴーストの絵の明るさが変わって見える。

## Current State
- `crates/wintf/src/com/display_config.rs` の `read` が `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO` のビット欄のビット 1（advancedColorEnabled）を `MonitorOutput.hdr` にしている。
- `crates/wintf/src/ecs/graphics/color.rs` の `white_scale(hdr, sdr_white_nits)` は、`hdr` が真なら `sdr_white_nits / 80`、偽なら 1.0 を返す。
- Windows 11 24H2 から、`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2` の `activeColorMode`（SDR・WCG・HDR）で、画面がいま HDR で出しているかを分けて読める。advancedColorEnabled は ACM（WCG）でも立つことがあり、HDR かどうかの印としては曖昧。
- `windows` 0.62.2 にはこの構造体と型の番号が無い（`Win32::Devices::Display` を探して 0 件）。
- 開発の機械（Windows 11 build 26300）には ACM の入った SDR の画面が無い。内蔵の OLED は HDR を入り切りでき、外の 17MT70 は HDR も ACM も無い（`compose-f16-precision` の research.md §12.9・§12.10）。

## Desired Outcome
- 画面が HDR で出しているときだけ白の倍率を SDR の白の明るさに合わせ、ACM の SDR（WCG）と ふつうの SDR では 1.0 にする。
- 新しい口の無い OS では今の読み（advancedColorEnabled）に倒す。
- ACM の SDR の画面の実機で、倍率が 1.0 になることと見えを確かめる。

## Approach
`DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2` を自分の側に定義し（構造体と型の番号）、まずそれで `activeColorMode` を読む。断られたら（古い OS）今の `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO` に倒す。`hdr` は `activeColorMode == HDR` で決める。決め方は純な関数にして、決定論のテストで分かれ道を固定する。

## Scope
- **In**: `display_config.rs` の HDR かどうかの読み方・新しい口の定義・古い OS への倒し方・その決定論のテスト・ACM の SDR の実機の確かめ。
- **Out**: 白の倍率の式（`white_scale`）・通知の源（`AdvancedColorInfoChanged`・`WM_DISPLAYCHANGE`）・u8 の道・HDR の内容の表示。

## Boundary Candidates
- OS の表示の構成から読む層（`com/display_config.rs`）
- 読んだ値から白の倍率を決める層（`ecs/graphics/color.rs`・`systems/surface_tone.rs`）

## Out of Boundary
- 合成の色空間と素材の色空間の決まり（`compose-f16-precision` で決まった）
- `windows` クレートの版上げ（`windows-rs-migration`）

## Upstream / Downstream
- **Upstream**: ✅ `compose-f16-precision`（白の倍率と画面の読み直しの仕組み）
- **Downstream**: `windows-rs-migration`（束縛へ移るときに、ここで自分の側に置いた定義を束縛の物へ替える）

## Existing Spec Touchpoints
- **Extends**: なし（`compose-f16-precision` は完了済み）
- **Adjacent**: `windows-rs-migration`（`com/display_config.rs` の `windows` の型を触る＝同じウェーブに並べない）

## Constraints
- 外部クレートはフォークも `[patch]` もしない。足りない定義は自分の側に置く。
- 実機の確かめは ACM の入った SDR の画面が要る（開発者の機械に無ければ、借りるか開発者に頼む）。

## 起票の記録
- 出どころ: `compose-f16-precision` の完了の棚卸（実装の見直しで見つけた疑い・未測定）。
- その場で直さなかった訳: 新しい OS の口の定義の取り込みと、ACM の SDR の画面での実機の確かめが要る（このブランチの数時間では確かめきれない）。
- 優先度の区分: B（バグの疑い）。版の段: v0.3.0（新しく見つかった致命的でないバグは次の版）。
- 規模: S（3〜5 タスク）。要件定義のモデル: Opus。

## 申し送り（windows-rs-migration より）
- `windows` 0.62 は撤去済み。wintf は `windows-core` 0.101 と非公開の束縛（指示書 `crates/tool-bindings/src/wintf.txt`）で Windows を呼ぶ。表示の構成の API は別の束縛 `mod bindings_display_config;`（指示書 `wintf.display_config.txt`・ビットフィールドの読み手を `--filter` で外せないので理由つきの `dead_code` を許す）にある。
- 「足りない定義は自分の側に置く」は、指示書へ名を足して `cargo run -p tool-bindings -- wintf.display_config` で作り直す形に替わる（手書きの `link!`・extern は置かない）。Downstream の「束縛の物へ替える」は済んだので、この spec が直に束縛を使う。
- 参照: `.kiro/specs/completed/windows-rs-migration/design.md` の「指示書と束縛」。

## 2026-12-09 棚卸54の再測定（main 57d06c26）

- 前提の変化: `windows-rs-migration` が着地し、表示の構成の API は wintf の非公開の束縛 `crates/wintf/src/bindings_display_config.rs`（指示書 `crates/tool-bindings/src/wintf.display_config.txt`）から呼ぶ。束縛の元の型の情報（`windows-default` 0.101.0 の `Windows.Win32.winmd`）には `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`・`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`・`DISPLAYCONFIG_ADVANCED_COLOR_MODE`（`activeColorMode`）が在る＝指示書に名を足して作り直すだけで使え、自分の側の定義は要らない。
- 今の読み: `crates/wintf/src/com/display_config.rs`（167 行）の `read` が `advanced_color_enabled(bits)`（ビット 1）を `MonitorOutput.hdr` にする。白の倍率の `crates/wintf/src/ecs/graphics/color.rs` の `white_scale` と、その呼び手 `systems/surface_tone.rs` の `read_window_output` は変えない。
- 触るファイル: `crates/tool-bindings/src/wintf.display_config.txt`・`crates/wintf/src/bindings_display_config.rs`（作り直す生成物）・`crates/wintf/src/com/display_config.rs`・`crates/wintf/src/com/display_config_tests.rs`。新しいファイル・依存のクレートの増減は無い。
- 規模: S（3〜5 タスク）のまま。分割の案: 切らない。
- 先に要るもの: 働きの前提は無い（`compose-f16-precision`・`windows-rs-migration` は着地済み）。ほかの未完了の spec と触るファイルの重なりは無い（v0.3.0 のほかの 5 本・`idle-talk-growth`・`wintf-gpu-test-load-flakes` とも 0）。
- 優先度の区分: B（バグの疑い・`compose-f16-precision` の完了の棚卸で見つけた）。
- 要件定義のモデル: Opus。
- 測りの机: 静かな机・前後の全体テストの比べ・長い走りは要らない。ACM の入った SDR の画面の実機の確かめが要る（開発の機械に無い＝借りるか開発者に頼む）。
- 見つけた穴・古くなった記述: Current State の「`windows` 0.62.2 にはこの構造体と型の番号が無い」・Approach の「自分の側に定義し」・Constraints の「足りない定義は自分の側に置く」・Out of Boundary の「`windows` クレートの版上げ」・Adjacent の `windows-rs-migration` は古い（移行は着地済み・型は束縛に在る）。
