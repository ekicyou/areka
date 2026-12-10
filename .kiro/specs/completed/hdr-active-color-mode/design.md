# 設計: hdr-active-color-mode

## Overview

**Purpose**: wintf が画面の出口の明るさを読むときの「この画面は HDR か」を、OS が返す「いまの色の出し方」（Advanced Color の情報の第 2 版の `activeColorMode`）で決める形に直す。ACM の入った SDR の画面（色の出し方 WCG）でゴーストの白に「SDR の白の明るさ ÷ 80」が掛かる誤りを無くし、白の倍率を 1.0 にする。

**Users**: ゴーストの利用者（`u8`・`f16` のどちらの合成の色空間のゴーストでも同じに効く）。白の倍率を窓に置く所（`systems/surface_tone.rs`）は、読みの返す形と失敗の仕方が変わらないので直さない。

**Impact**: `crates/wintf/src/com/display_config.rs` の `read` の中で、第 1 版のビット 1（`advancedColorEnabled`）を直に「HDR か」にしていた所を、第 2 版を先に問い、断られたときだけ第 1 版のビット 1 へ倒す形に替える。第 2 版の定義は束縛の指示書に名を足して作り直した生成物から使う。

### Goals

- 第 2 版を返す OS（Windows 11 24H2 以降）で、色の出し方が HDR のときだけ「HDR である」と読む。WCG・SDR・知らない値は「HDR でない」。
- 第 2 版を断る OS では、今と同じく第 1 版のビット 1 で読む（見え方は今のまま）。
- 判定の分かれ道を、OS を呼ばない試験で全部固定する。
- 第 2 版の構造体・型の番号・色の出し方の値を、手書きせず束縛の作り直しで得る。

### Non-Goals

- 白の倍率の式（`color.rs` の `white_scale`）と、その呼び手（`surface_tone.rs`）の変更。
- 画面を読み直すきっかけ（Advanced Color の変わりの知らせ・画面の構成の変わりの知らせ）の変更。
- HDR の内容の描画・トーンマップ・広い色域の色の直し（WCG の画面で ACM に合わせて色を直すこと）。
- 第 2 版の無い Windows 11 22H2／23H2 で ACM を入れた SDR の画面の読みを直すこと（既知の限界・2.5）。
- OS の build 番号で先に道を分けること（2.1 で採らないと決めた）。

## Boundary Commitments

### This Spec Owns

- `display_config::read` の中の「HDR か」の判定（第 2 版の色の出し方で決める・断られたら第 1 版のビット 1 へ倒す）。
- 判定を担う非公開の関数 `decide_hdr`（OS を呼ばない・倒しの記録を出す）。
- 倒したときの `info!`（プロセスで 1 回・第 2 版の返り値の番号つき）と、判定ごとの `debug!`（どちらの版で読んだか・色の出し方・「HDR か」）の 2 つの記録の形。
- 束縛の指示書 `wintf.display_config.txt` に足す 3 つの名と、作り直した生成物 `bindings_display_config.rs`。
- 判定の試験（`display_config_tests.rs`）と、ACM の SDR の画面の実機の確かめの手順（`research.md`）。

### Out of Boundary

- `MonitorOutput` の形（`hdr: bool`・`sdr_white_nits: f32`）・SDR の白の明るさの読み方と換算（1000＝80 nit）・「見つからない」の失敗（`ERROR_NOT_FOUND`）。いずれも今のまま使い、変えない。
- `white_scale`・`surface_tone.rs`・`color_effects.rs`・`display_info.rs`・`lib.rs` の `mod bindings_display_config;` と理由つきの `dead_code` の allow。
- どの `Cargo.toml`・`Cargo.lock`（依存の増減 0）。
- 第 1 版のビット 1 以外のビット（`wideColorEnforced` ほか）を判定に足すこと。

### Allowed Dependencies

- `crate::bindings_display_config`（作り直した生成物）: 第 2 版の構造体・型の番号 15・色の出し方の型と 3 値、今ある第 1 版と SDR の白の明るさの名。
- `crate::bindings`（今のまま）・`windows_core`（`Result`・`Error`・`WIN32_ERROR`）・`tracing`・`std::sync::Once`。
- 試験の側だけ: `log-capture-kit`（`wintf` の dev-dependency に既に在る）。
- 依存の向き: 束縛（生成物）→ `com/display_config.rs` → `systems/surface_tone.rs`。`display_config.rs` は `ecs` の側を参照しない（今の `MonitorHandle` の受け取りを除く）。

### Revalidation Triggers

- `MonitorOutput` の形や `read` の失敗の返し方を変えるとき（呼び手 `surface_tone.rs` の確かめが要る）。
- 束縛の生成器・型の情報（`windows-bindgen` 0.103・`windows-default` 0.102）の版上げで、第 2 版の構造体や色の出し方の値が変わるとき（`--check` と判定の試験で確かめ直す）。
- 記録の行の文言・欄の名を変えるとき（`research.md` の実機の手順の「見る所」が頼る）。

## Architecture

### Existing Architecture Analysis

- 「HDR か」を決めるのは `read` の 1 か所だけ。`read` は GDI の装置名で有効な経路を探し、合った経路の対象に第 1 版（型 9）と SDR の白の明るさ（型 11）を問い、`advanced_color_enabled(bits)`（ビット 1）を `hdr` にする。どちらかの問いが失敗すれば `?` で失敗を返す。
- 呼び手 `surface_tone.rs` の `update_output_white` は、読みの値をそのまま `white_scale` に渡し、失敗なら `warn!` を残して 1.0 で描く。読むたびに `debug!`（`output white re-read`・`hdr`・`sdr_white_nits`・`white_scale`・`changed`）を出す。
- 白の倍率は `color_effects.rs` の `present_image` で、合成の色空間の枝の後に同じに掛かる（3.5 は今のコードのまま満たす）。
- 試験は兄弟のファイル（`#[path = "display_config_tests.rs"]`）で、非公開の関数を直に呼ぶ。
- 倒しの記録の前例: `display_info.rs` は古い OS で購読を作らないことを `static Once` で `info!` 1 回だけ残す。

### Architecture Pattern & Boundary Map

- **Selected pattern**: 既存の部品を広げる（研究の案 A）。`read` の中で問いを 1 つ差し替え、判定だけを純な関数へ切り出す。新しい型・新しいファイル・新しい公開の口は作らない。
- **判定の切り出し**: OS への問いは `read` に残し、判定（色の出し方の比べ・倒し・倒しの記録・判定の記録）を `decide_hdr` に置く。第 1 版を読む問いは閉包で渡し、第 2 版が答えたときは呼ばれない（1.5 を試験で固定できる）。倒しの記録の「1 回だけ」を数える `Once` は引数で渡す（本番は `read` の中の `static`、試験は試験ごとの `Once::new()`）。`log-capture-kit` の `capture` は呼んだスレッドの記録だけを拾うので、`static` を試験から直に踏むと並列の試験で数が揺れる。引数にすることでこれを避ける。
- **Steering compliance**: 束縛は crate の非公開の生成物から使い、手書きの `link!`・extern・定数を置かない（`tech.md` の「Windows の API の束縛」）。記録は `[display_config]` の前置きと構造化の欄（`logging.md`）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 束縛の生成 | `windows-bindgen` 0.103.1・型の情報 `windows-default` 0.102.1 | 第 2 版の構造体・型の番号 15・色の出し方の型と 3 値を生成する | `crates/tool-bindings` だけが引く。新しい依存は無い |
| Windows の呼び出し | `windows-core` 0.101・`DisplayConfigGetDeviceInfo`（今の束縛の名） | 第 2 版・第 1 版・SDR の白の明るさを問う | 関数の束縛は今のまま |
| 記録 | `tracing`（ワークスペースの版） | 倒しの `info!`・判定の `debug!`。文言は英語の短い頭で、同じ流れの兄弟の行（`surface_tone.rs` の `output white re-read` ほか）にそろえる | 新しい依存は無い |
| 試験 | `log-capture-kit`（dev-dependency・既存） | 倒しの記録の数と欄を固定する | `surface_tone_tests.rs` と同じ使い方 |

## File Structure Plan

### Modified Files

- `crates/tool-bindings/src/wintf.display_config.txt` — `--filter` に 3 つの名を足す。`DISPLAYCONFIG_ADVANCED_COLOR_MODE`（型の名だけで SDR・WCG・HDR の 3 値が出る＝調べで確かめた形）、`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`（単独の行と、`DISPLAYCONFIG_DEVICE_INFO_TYPE::{…}` の括弧の中の両方＝今の書き方にそろえる）、`DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`。行は今の並び（名の辞書順）に挿す。
- `crates/wintf/src/bindings_display_config.rs` — `cargo run -p tool-bindings -- wintf.display_config` で作り直す生成物。差分は足すだけ（色の出し方の型と 3 値・型の番号 15・36 バイトの第 2 版の構造体とその共用体・ビット欄の読み書きの関数）で、今ある行は動かない。手で直さない。
- `crates/wintf/src/com/display_config.rs` — `read` の色の問いを第 2 版に替え、判定を `decide_hdr` へ渡す。`decide_hdr` を足す。今の `advanced_color_enabled`・`sdr_white_nits`・`same_device_name`・`gdi_device_name`・`active_paths`・`header`・`check` は残す。
- `crates/wintf/src/com/display_config_tests.rs` — 判定の分かれ道の試験と、主画面が第 2 版に答える実機の試験を足す。今の 5 本は残す。
- `.kiro/specs/hdr-active-color-mode/research.md` — ACM の SDR の画面の実機の確かめの手順（本設計の段で書いた §12）。実装で記録の文言を変えたときだけ合わせ直す。

新しいファイルは作らない。

## System Flows

```mermaid
flowchart TD
    Find[装置名で有効な経路を探す] --> V2[第2版を問う 型15]
    V2 -->|成功| Mode{色の出し方}
    Mode -->|HDR| Hdr[HDR である]
    Mode -->|WCG SDR 知らない値| NotHdr[HDR でない]
    V2 -->|成功以外の返り値| Note[プロセスで初めてなら info を1回]
    Note --> V1[第1版を問う 型9]
    V1 -->|成功| Bit{ビット1}
    Bit -->|立つ| Hdr
    Bit -->|立たない| NotHdr
    V1 -->|失敗| Err[読みの失敗を返す]
    Hdr --> White[SDRの白の明るさを問う 型11]
    NotHdr --> White
    White -->|成功| Out[MonitorOutput を返す]
    White -->|失敗| Err
```

- 倒す条件は「第 2 版の返り値が成功以外」のすべて（87 以外も倒す）。build 番号では分けない。
- 第 2 版が成功したら第 1 版は問わない（24H2 以降で問いの数は今と同じ 3 回）。
- 色の出し方も「第 2 版が使えない」ことも覚えておかない。読むたびに問い直すので、HDR や ACM の入り切りの後の読み直しはその時点の値で決まる（3.4）。`Once` が抑えるのは記録だけで、問いは抑えない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 色の出し方 HDR → HDR である | decide_hdr | `decide_hdr(Ok(HDR), …)` | 第2版 成功 → HDR |
| 1.2 | WCG → HDR でない（倍率 1.0） | decide_hdr | `decide_hdr(Ok(WCG), …)` | 第2版 成功 → HDR でない |
| 1.3 | SDR → HDR でない | decide_hdr | `decide_hdr(Ok(SDR), …)` | 同上 |
| 1.4 | 知らない値 → HDR でない・倒さない | decide_hdr | `decide_hdr(Ok(other), …)`・閉包は呼ばない | 同上 |
| 1.5 | 第 2 版があれば第 1 版を使わない | decide_hdr・read | 閉包を呼ばない | 第2版 成功の枝に第1版の問いが無い |
| 2.1 | 成功以外は全部倒す・build で分けない | read・decide_hdr | `decide_hdr(Err(status), …)` | 成功以外の返り値 → 第1版 |
| 2.2 | 倒した先も失敗なら今の失敗 | decide_hdr | 閉包の `Err` をそのまま返す | 第1版 失敗 → 読みの失敗 |
| 2.3 | 初めて倒したとき info を 1 回・返り値の番号つき | decide_hdr | `fallback_noted: &Once`・倒しの記録 | 初めてなら info |
| 2.4 | SDR の白の明るさの読み方を変えない | read | 型 11 の問いと `sdr_white_nits` は今のまま | SDRの白の明るさを問う |
| 2.5 | 倒した先はビット 1 だけ | decide_hdr | `advanced_color_enabled`（今のまま） | ビット1 |
| 3.1 | 返す形を変えない | MonitorOutput・read | `read(MonitorHandle) -> Result<MonitorOutput>` | — |
| 3.2 | 1000＝80 nit の換算 | read | `sdr_white_nits`（今のまま） | — |
| 3.3 | 経路が無ければ「見つからない」 | read | `ERROR_NOT_FOUND`（今のまま） | — |
| 3.4 | 読み直しの時点の色の出し方で決め直す | read | 結果も対応の有無も覚えない | 毎回問う |
| 3.5 | 合成の色空間で分けない | read | 引数に合成の色空間が無い | — |
| 4.1 | 第 2 版の定義は作り直した生成物から | 束縛の指示書・生成物 | 3 つの名 | — |
| 4.2 | 作り直しがバイトで同じ | 束縛の指示書・生成物 | `cargo run -p tool-bindings -- --check` | — |
| 4.3 | Cargo の書き物に触らない | 全体 | — | — |
| 5.1 | 分かれ道を OS を呼ばずに固定 | 判定の試験 | `decide_hdr` を直に呼ぶ | 図の全枝 |
| 5.2 | WCG＋ビット 1 の組を HDR でないと固定 | 判定の試験 | 閉包はビット 1 を返すが呼ばれない | — |
| 5.3 | 今の実機の試験が通る | 実機の試験 | `read` | — |
| 5.4 | wintf の試験が全部通る | 全体 | `cargo test -p wintf` | — |
| 6.1 | ACM の実機の手順を research.md に | 手順 | `research.md` §12 | — |
| 6.2 | HDR の入り切りの任意の段・80 nit の注記 | 手順 | `research.md` §12 | — |
| 6.3 | 実機の未済を完了の妨げにしない | 手順・試験の方針 | 束縛の作り直しと決定論の試験で確かめる | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| 束縛の指示書と生成物 | 束縛（生成） | 第 2 版の名を生成物に出す | 4.1, 4.2, 4.3 | `windows-bindgen`（P0） | — |
| `read` | com（OS の表示の構成） | 経路を探して問い、`MonitorOutput` を返す | 1.5, 2.1, 2.4, 3.1–3.5 | 束縛（P0）・`decide_hdr`（P0） | Service |
| `decide_hdr` | com（非公開） | 第 2 版の答えと第 1 版の読みから「HDR か」を決め、記録を出す | 1.1–1.5, 2.1–2.3, 2.5 | `tracing`（P1） | Service |
| 判定の試験・実機の試験 | 試験（兄弟のファイル） | 分かれ道と実機の配線を固定する | 5.1–5.4 | `log-capture-kit`（P1） | — |
| 実機の手順 | spec の文書 | ACM の SDR の画面で直しを確かめる段取り | 6.1–6.3 | 記録の行（P1） | — |

### com（OS の表示の構成）

#### `read`

| Field | Detail |
|-------|--------|
| Intent | 画面の HDR の状態と SDR の白の明るさを読む（公開の口は今のまま） |
| Requirements | 1.5, 2.1, 2.4, 3.1, 3.2, 3.3, 3.4, 3.5 |

**Responsibilities & Constraints**
- 経路探し・SDR の白の明るさの問い・「見つからない」の失敗は今のまま。
- 合った経路の対象に、第 2 版（`DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`・`size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2>()`）を問う。返り値が 0 なら `Ok(activeColorMode)`、それ以外なら `Err(返り値)` を `decide_hdr` へ渡す。第 1 版の問い（今の型 9 の問いと `check`・共用体の `value` の読み）は閉包に入れて渡す。
- 倒しの記録の `Once` は `read` の中の `static` 1 つ（プロセスで 1 回）。
- 結果も「第 2 版が使えない」ことも覚えない。

**Dependencies**
- Inbound: `systems/surface_tone.rs` の `read_window_output` — 白の倍率のための読み（P0・変えない）
- Outbound: `decide_hdr` — 判定（P0）
- External: `DisplayConfigGetDeviceInfo`（束縛）— 第 2 版・第 1 版・SDR の白の問い（P0）

**Contracts**: Service [x]

##### Service Interface

```rust
/// 画面の HDR の状態と SDR の白の明るさ（nit）を読む。
pub fn read(monitor: MonitorHandle) -> windows_core::Result<MonitorOutput>; // 形は変えない
```

- Preconditions: なし（無効な `MonitorHandle` は失敗を返す・今のまま）。
- Postconditions: 成功時の `hdr` は `decide_hdr` の決めた値、`sdr_white_nits` は今の換算。第 2 版を断られ第 1 版も失敗、または SDR の白の問いが失敗なら `Err`。経路が無ければ `ERROR_NOT_FOUND`。

#### `decide_hdr`

| Field | Detail |
|-------|--------|
| Intent | 第 2 版の答えと第 1 版の読みから「HDR か」を決める（OS を呼ばない） |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.5 |

**Responsibilities & Constraints**
- `Ok(mode)`: `mode == DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR` だけを「HDR である」とする。WCG・SDR・知らない値は「HDR でない」。閉包は呼ばない。
- `Err(status)`: `fallback_noted.call_once` の中で倒しの `info!` を出し、閉包で第 1 版のビット欄を読み、`advanced_color_enabled`（ビット 1 だけ）で決める。閉包の `Err` はそのまま返す。
- どちらの道でも、決めた後に判定の `debug!` を 1 行出す。tracing は呼び所ごとに欄の組が決まるので、呼び所は第 2 版の枝と第 1 版の枝の 2 つに分ける（第 2 版の枝は `color_info = "v2"`・`active_color_mode`〔生の数のまま〕・`hdr`、第 1 版の枝は `color_info = "v1"`・`hdr`）。`Option` で 1 つの呼び所にまとめると `Some(0)` と出て手順の字面 `active_color_mode=0` と合わない。

**Contracts**: Service [x]

##### Service Interface

```rust
fn decide_hdr(
    color_mode: core::result::Result<DISPLAYCONFIG_ADVANCED_COLOR_MODE, i32>,
    read_enabled_bits: impl FnOnce() -> windows_core::Result<u32>,
    fallback_noted: &std::sync::Once,
) -> windows_core::Result<bool>;
```

- `color_mode`: 第 2 版が答えたら色の出し方、断られたら `DisplayConfigGetDeviceInfo` の返り値（生の番号）。
- `read_enabled_bits`: 第 1 版を問い、ビット欄（共用体の `value`）を返す。第 2 版が答えたときは呼ばれない。
- Invariants: 返り値が `Ok(true)` になるのは「第 2 版が HDR」か「第 2 版を断られ、第 1 版のビット 1 が立つ」のときだけ。

##### 記録の形

| 段 | いつ | 文言の頭（試験と手順が引く） | 欄 |
|----|------|------------------------------|----|
| `info!` | プロセスで初めて第 1 版へ倒したとき 1 回 | `[display_config] advanced color info 2 refused` | `status`（第 2 版の返り値の番号） |
| `debug!` | 判定のたび（窓ができたとき・読み直しのたび。毎フレームではない）。呼び所は第 2 版の枝と第 1 版の枝の 2 つ | `[display_config] hdr decided` | 第 2 版の枝: `color_info = "v2"`・`active_color_mode`（生の数）・`hdr`／第 1 版の枝: `color_info = "v1"`・`hdr` |

- 倒しを `warn!` にしないのは、古い OS では倒すのがふつうの道で読み直しのたびに起きるため（`display_info.rs` の前例と同じ `info!` 1 回）。
- 判定の `debug!` は、ACM の画面の実機の確かめで「その画面が本当に WCG と答えたか」を見分けるために置く（`surface_tone.rs` の `output white re-read` は「HDR か」と倍率しか出さないので、ACM が入らず SDR と答えた場合と区別できない）。

**Implementation Notes**
- Integration: 第 2 版の構造体の初期化は今の第 1 版と同じ形（`header(…)` と `..Default::default()`）。`unsafe` の呼び出しには今の形の `// SAFETY:` を付ける。
- Validation: 判定の試験（下記）と、主画面が第 2 版に答える実機の試験。
- Risks: 第 2 版の問いの型の番号と大きさの組を取り違えると、24H2 以降でも毎回 87 で倒れ、判定の試験は緑のまま直しが効かない。実機の試験 `primary_monitor_answers_color_info_2` がこれを赤にする。

## Error Handling

### Error Strategy

| 起きたこと | 振る舞い | 記録 |
|------------|----------|------|
| 第 2 版が成功以外を返す（87・50・5 ほか何でも） | 第 1 版へ倒す | プロセスで初めてのときだけ `info!`（`status`） |
| 第 2 版が成功し、色の出し方が知らない値 | 「HDR でない」（倒さない） | 判定の `debug!`（`active_color_mode` に生の値） |
| 倒した先の第 1 版も失敗 | 読みの失敗を返す（今のまま） | 呼び手が `warn!`（`output white level unreadable`）を残し倍率 1.0（今のまま） |
| SDR の白の問いの失敗・経路が無い | 今のまま失敗を返す | 呼び手の `warn!`（今のまま） |

`panic` の道は足さない。

## Testing Strategy

試験の名は振る舞いで付け、spec や要件の番号を入れない。

### Unit Tests（`display_config_tests.rs`・OS を呼ばない）

- `color_mode_hdr_is_hdr` — `Ok(HDR)` で `true`。閉包は呼ばれない（呼ばれたら旗が立つ閉包で確かめる）。1.1, 1.5
- `color_mode_wcg_is_not_hdr_even_if_enabled_bit_is_set` — `Ok(WCG)` と、ビット 1 を返す閉包で `false`・閉包は呼ばれない（ACM の SDR の画面で起きうる組）。1.2, 1.5, 5.2
- `color_mode_sdr_is_not_hdr` — `Ok(SDR)` で `false`。1.3
- `unknown_color_mode_is_not_hdr_without_fallback` — `Ok(3)`・`Ok(-1)` で `false`・閉包は呼ばれない。1.4
- `refused_color_info_2_falls_back_to_enabled_bit` — 返り値 87・50・5・31 のどれでも閉包が呼ばれ、ビット欄 `0b10`・`0b11` で `true`、`0`・`0b01`・`0b101`（`wideColorEnforced` だけ立つ）で `false`。2.1, 2.5
- `refused_color_info_2_and_failed_v1_is_err` — 閉包が `Err` を返すと `Err`。2.2
- `first_fallback_is_noted_once_with_status` — 同じ `Once` で倒しを 2 回呼ぶと、`capture` の中の `advanced color info 2 refused` の `info!` は 1 件で `status` が `87`。第 2 版が答えた呼びでは 0 件。2.3
- 今ある `sdr_white_level_1000_is_80_nits`（3.2・2.4）・`advanced_color_enabled_is_bit_1`（2.5）・`device_names_compare_up_to_nul` は残す。

### 実機の試験（`display_config_tests.rs`・この機械の画面を読む）

- 今ある `primary_monitor_reads_positive_white`・`invalid_monitor_is_err` を残す。5.3, 3.3
- `primary_monitor_answers_color_info_2` — `capture` の中で主画面を `read` し、`hdr decided` の `debug!` の `color_info` を確かめる（第 2 版の問いの配線が正しいことの赤）。期待は試験の中で `crate::bindings::RtlGetVersion` で読んだ build で決める: 26100（24H2）以上なら `v2`、それより下なら `v1`。古い build でも飛ばさず、何かを確かめて緑か赤を出す。build を読むのは試験の中だけで、本番の `read` は build で分けない（`display_info::os_build` は非公開で境界の外なので使わない）。

### 束縛と全体

- `cargo run -p tool-bindings -- wintf.display_config` で作り直した後、`cargo run -p tool-bindings -- --check` が `no drift`。生成物の差分が足すだけであること。4.1, 4.2
- `git diff --stat` に `Cargo.toml`・`Cargo.lock` が無いこと。4.3
- `cargo check -p wintf --lib --tests` の警告が増えないこと（生成物の module は理由つきの `dead_code` の allow の中）。
- `cargo test -p wintf` が全部通る。5.4

### 実機の確かめ（ACM の SDR の画面）

- 開発の機械に ACM の入った SDR の画面が無いので、完了の判定には使わない（6.3）。手順は `research.md` §12。

## Performance & Scalability

- 24H2 以降: 問いの数は今と同じ（第 1 版の問いが第 2 版に替わるだけ）。
- 24H2 より前: 読むたびに断られる問いが 1 回増える。読みは窓ができたときと読み直しの印が立ったときだけで、毎フレームではない。

## Supporting References

- 束縛の差分（作り直しで出る物）・測りの値・Microsoft の文書と第三者の実装の調べは `research.md` §3。
- 設計の段の決めと合成の記録は `research.md` §11、実機の手順は §12。
