# 設計書: scope-currentmonitor-property

> 2026-12-18・本ブランチ（main `0bc5cd0c5` の上）のコードと、この機械（モニター 2 枚・片方は HDR）での Win32 の呼び出しの測りをもとに書いた。コードは「何の定義か」（関数名・型名＋ファイルパス）で指す。
> 要件は `requirements.md`（要件ディスカッションの 5 つの議題は推奨案で確定）。調べの記録と比べた案は `research.md` の 9 節以降。

## Overview

**Purpose**: `currentghost.scope(ID).currentmonitor.rect`・`.work`・`.primary`・`.bpp` の 4 つの名前が、読まれた時点でそのスコープのキャラクターの窓が居るモニターの値を、ukadoc の形で返すようにする。

**Users**: ゴーストの作者（台本「席替え」など、窓を画面の端へ寄せる台本）と、MCP の `get_property` で値を確かめる開発者。

**Impact**: 今は 4 つの名前が「無い名前」で答える。本 spec は、隣の `currentghost.scope(ID).rect` と同じ道（窓の印の表 → OS へ読まれた時だけ聞く読み手）に読み手を 4 つ足す。読みの道・名前の解き方・書き込みの答え・窓の置き方は変えない。

### Goals

- 4 つの名前を、MCP・台本の `\![get,property,…]`・SHIORI からの読みのどれでも、同じ値で読めるようにする（1.1〜4.2・7.1）。
- 座標を `currentghost.scope(ID).rect` と同じ系（物理の画素・仮想画面の座標・右と下は外の最初の画素）にし、同じ窓の矩形からモニターを選ぶ（1.2・1.3・5.1〜5.3）。
- 読まれた時だけ OS に聞く（プル）。毎フレームの仕事を足さない（5.4〜5.6・7.6）。
- 窓の無いスコープ・読めない書式・読めない値はすべて値なしで答える（4.2・6.1〜6.6）。
- 偽のモニターの構成を差し込む決定論のテストと、`#[ignore]` の実機テスト 1 本で確かめる（8.1〜8.4）。

### Non-Goals

- `currentmonitor.dpi` の答え方（`shell-scale-linkage` の物）。
- バルーンの窓のモニターの名前（areka 独自の名前は足さない・要件ディスカッション議題 2）。
- `OnDisplayChange`・`OnDisplayChangeEx`。
- 書き込みの答えの変更（7.8 は今の答えのまま。鍵の表に行を足さない）。
- wintf の `Monitor` の拡張（色の深さを `ecs/window/` に足さない・C43 の約束）。

## Boundary Commitments

### This Spec Owns

- 4 つの名前の読み手（`ScopeMonitorSource`）と、その登録（`ghost_session_scope_monitor::wire`）。
- 窓の矩形からモニターの値を 1 回で読む本物の OS の読み（`os_monitor_of_rect`）と、その差し替え口（`ScopeMonitorReadSeam`）。
- モニターの値の型（`MonitorReading`）と、4 つの名前の答えの文字の形。
- 窓が居るモニターの決め方（`MonitorFromRect`＋`MONITOR_DEFAULTTONEAREST` に任せる）と、`bpp` の値の意味（`DEVMODEW.dmBitsPerPel`）。
- 網羅台帳の 4 行と `currentmonitor.dpi` の行の書き込みの記述・`doc/COMPAT_ARCHITECTURE.md` 8 節の 1 行。

### Out of Boundary

- スコープ → 窓の印の表（`ScopeWindowTable`）の組み方と、その組み直しの系（`sync_scope_window_table`）。本 spec は表を読むだけで、組み方を変えない。
- 窓の矩形の読み（`os_window_rect`・`ScopeRectReadSeam`）。本 spec は同じ関数を呼ぶだけで、答え方を変えない。
- 名前の書式の読み（`scope_selector`）・数の形（`rect_text`）。呼ぶだけ。
- sylphya の読みの道・鍵の表・書き込みの断り方（`crates/areka-sylphya/`）。触らない。
- `currentghost.scope(ID).rect` の窓の無いスコープの答え（`0,0,0,0`）。変えない。
- wintf の `Monitor` の entity と `WM_DISPLAYCHANGE` の扱い。使わない。

### Allowed Dependencies

- `areka-session` の中: `ghost_session_scope_rect` の `ScopeWindowTable`・`WindowKey`・`ScreenRect`・`WindowRectFn`・`ScopeRectReadSeam`・`os_window_rect`・`scope_selector`・`ScopeSelector`・`rect_text`。
- `areka_sylphya` の `PullSource`・`PullShape`・`PropPath`・`SylphyaReader::register_pull`（既存の公開の口だけ）。
- `bevy_ecs` の `World`・`Resource`（差し替え口を World の資源から引くため）。
- `crate::bindings`（`tool-bindings` が作る非公開の束縛）の Win32 の名前: 既存の `SetThreadDpiAwarenessContext`・`DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`・`MONITOR_DEFAULTTONEAREST`・`RECT` と、足す `MonitorFromRect`・`GetMonitorInfoW`・`MONITORINFO`・`MONITORINFOEXW`・`MONITORINFOF_PRIMARY`・`EnumDisplaySettingsW`・`DEVMODEW`・`ENUM_CURRENT_SETTINGS`（ほかに実機テストだけが使う `EnumDisplayMonitors`）。
- 依存の向き: `ghost_session_scope_monitor` → `ghost_session_scope_rect`（一方向）。`ghost_session_scope_rect` から `ghost_session_scope_monitor` へは `wire_reader` の中の呼び出し 1 行だけ。クレートの依存は増やさない。

### Revalidation Triggers

- `ScreenRect` の座標の系や、`os_window_rect` の DPI の扱いが変わったとき（4 つの名前の座標も一緒に変わる）。
- `ScopeWindowTable` の持ち方（スコープ → キャラクターの窓の印）や、`wire_reader` の呼ばれ方（席を据える・`rewire_runtime_consumers`）が変わったとき。
- 鍵の表に `currentghost.scope(*).currentmonitor.*` の行が足されたとき（読みの道で番人の後に読み手へ落ちる前提と、書き込みの答えが変わる）。
- `currentghost-property-others` などが同じ名前の形で `register_pull` するとき。

## Architecture

### Existing Architecture Analysis

- `currentghost.scope(ID).rect` は `ghost_session_scope_rect::wire_reader` が `ScopeRectSource` を `register_pull` で登録し、読まれた時に表から窓の印を引いて `os_window_rect` で 1 回だけ OS に聞く。表は窓の一式の入れ替えと窓の印の付け外しの時だけ組み直す（プッシュ）。`wire_reader` は実行系ごとに表を作り直すので、ゴーストを替えた・読み直した・起こし直した後に前の窓を引かない。
- 4 つの名前は鍵の表に行が無く、根 `currentghost` の「根」の行に当たる。読みは番人に聞いた後に `PullRegistry` の読み手へ落ちる。書き込みは「書けない正準の語彙」（`NotSettable`）で断られる。`scope.rect` と同じ。
- `currentmonitor.dpi` は別の道（`ghost_session_scope_scale` の速い住み場所・毎フレームの最後に書かれる表）で、本 spec は触らない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Callers[MCP get_property and ghost property paths]
    Reader[SylphyaReader pull registry]
    MonitorSource[ScopeMonitorSource x4]
    RectSource[ScopeRectSource existing]
    Table[ScopeWindowTable shared]
    SyncSystem[sync_scope_window_table existing]
    RectRead[window rect read seam or os_window_rect]
    MonitorRead[monitor read seam or os_monitor_of_rect]
    Win32[Win32 user32]

    Callers --> Reader
    Reader --> RectSource
    Reader --> MonitorSource
    RectSource --> Table
    MonitorSource --> Table
    SyncSystem --> Table
    RectSource --> RectRead
    MonitorSource --> RectRead
    MonitorSource --> MonitorRead
    RectRead --> Win32
    MonitorRead --> Win32
```

**Architecture Integration**:
- 採る形: 案 B（新しいファイル `ghost_session_scope_monitor.rs` に読み手を置き、`wire_reader` の中から 1 行で登録する）。既存の読み手の型・表・差し替え口をそのまま分け合う。
- 窓の矩形は `scope.rect` と同じ関数（差し替え口があればそれ、無ければ `os_window_rect`）で読む。同じ偽の構成・同じ実の窓なら、2 つの名前は同じ矩形から答える（1.2・8.3）。
- 新しい差し替え口は「矩形 → モニターの値」の 1 つだけ。窓の矩形の差し替え口は既存の `ScopeRectReadSeam` を使い回す。
- steering との整合: プル（変わった時点が分からない値）・毎フレームの仕事なし・Win32 の束縛は `tool-bindings` で作る・失敗の道は記録を残す・テストは兄弟のファイル。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 実行系 | `areka-session`（既存） | 読み手・登録・OS の読み | 新しいモジュール 1 つ |
| プロパティ | `areka-sylphya` の `PullSource`／`register_pull`（既存） | 3 つの読む道へ同じ値を出す | 変更なし |
| Win32 の束縛 | `windows-bindgen` 0.103（`tool-bindings`・既定のメタデータ `windows-default` 0.102） | `MonitorFromRect` ほか 8 つの名前を足す | 名前はメタデータに在ることを確かめた（`research.md` 9.1）。無い名前は生成器が止まる |
| ECS | `bevy_ecs`（既存） | 差し替え口を World の資源で持つ | 変更なし |

クレートの依存・`Cargo.toml`・`Cargo.lock` は変えない。

## File Structure Plan

### Directory Structure

```
crates/areka-session/src/
├── ghost_session_scope_monitor.rs        # 新: 4 つの名前の読み手・型・差し替え口・登録・OS の読み
└── ghost_session_scope_monitor_tests.rs  # 新: 兄弟のテスト（偽の構成の決定論テスト・本物の読みの失敗の道・#[ignore] の実機テスト）
```

### Modified Files

- `crates/areka-session/src/ghost_session.rs` — `#[path = "ghost_session_scope_monitor.rs"]` と `pub mod ghost_session_scope_monitor;` の宣言（隣の `ghost_session_scope_rect`・`ghost_session_scope_scale` と同じ並び）。`pub` にするのは、`crates/areka` のテストが差し替え口と型を引くため。
- `crates/areka-session/src/ghost_session_scope_rect.rs` — 2 か所だけ。⑴ `wire_reader` の `put_seat_state` の手前に `crate::ghost_session::ghost_session_scope_monitor::wire(world, reader, &table, &read_rect);` の 1 行。⑵ `ScopeWindowTable` の中身を `pub(crate)` にする（`pub(crate) struct ScopeWindowTable(pub(crate) BTreeMap<usize, ScopeWindowKeys>);`）。兄弟のモジュールが窓の印を引き、テストが表を組むため。振る舞いは変えない。
- `crates/tool-bindings/src/areka-session.txt` — `--filter` に `DEVMODEW`・`ENUM_CURRENT_SETTINGS`・`EnumDisplayMonitors`（実機テスト用）・`EnumDisplaySettingsW`・`GetMonitorInfoW`・`MONITORINFO`・`MONITORINFOEXW`・`MONITORINFOF_PRIMARY`・`MonitorFromRect` を字の順の位置へ足す。
- `crates/areka-session/src/bindings.rs` — `cargo run -p tool-bindings -- areka-session` で作り直す（生成物・手で直さない）。
- `crates/areka/src/session_tests/ghost_session_scope_rect_boot_tests.rs` — 本物の起動を通し、ゴーストを替えた後と起こし直した後に前の窓のモニターの値を答えないことを見るテストを足す。
- `crates/areka/src/mcp/get_property_tests.rs` — `mod scope_monitor` を足す（MCP とゴーストの道が同じ値・同じ値なしを答える・`reload` の後・名前の大小）。
- `doc/ukadoc-coverage/ledger/property.toml` — 4 行を `implemented` へ、`currentmonitor.dpi` の行の書き込みのログの記述を今の答えへ直す。
- `doc/ukadoc-coverage/report/property.md`・`doc/ukadoc-coverage/report/summary.md` — 台帳から機械で作り直す（`cargo run -p ukadoc-survey -- report`・`-- report-summary`）。手で直さない。
- `doc/COMPAT_ARCHITECTURE.md` — 8 節の表の末尾に 1 行。

触らないファイル（C43 の約束）: `crates/areka-session/src/lib.rs`・`ghost_seats.rs`・`ghost_session_runtime.rs`・wintf の `ecs/window/` の下・`crates/areka-sylphya/` の下。

## System Flows

1 回の読み取り（`currentghost.scope(0).currentmonitor.work` を読んだ例）:

```mermaid
sequenceDiagram
    participant Caller as Read path
    participant Src as ScopeMonitorSource
    participant Tbl as ScopeWindowTable
    participant Rect as Window rect read
    participant Mon as Monitor read
    Caller->>Src: read path
    Src->>Src: scope_selector
    Src->>Tbl: character key of scope
    Tbl-->>Src: key or none
    Src->>Rect: read rect of key
    Rect-->>Src: physical rect or none
    Src->>Mon: read monitor of rect
    Mon-->>Src: MonitorReading or none
    Src-->>Caller: text of the asked part or none
```

決めごと:
- 途中のどこかで値が無ければ、そこで値なしで答える（後の段へ進まない）。書式の誤り・負の番号・表に無い番号・窓の印が無い番号は OS に聞かない。
- 1 回の読み取りは、窓の矩形を 1 回・モニターの値を 1 回だけ読み、答える部分はその 1 つの `MonitorReading` から取る（2.3・5.3）。
- 表の読み鍵は窓の印を写す間だけ持ち、OS は鍵の外で呼ぶ（`ScopeRectSource` と同じ）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 窓が居るモニターの矩形を 4 つの整数で答える | ScopeMonitorSource・os_monitor_of_rect | `MonitorPart::Rect`・`MonitorReading.rect` | 1 回の読み取り |
| 1.2 | `scope.rect` と同じ座標の系 | os_monitor_of_rect（PMv2 で読む）・窓の矩形の読みの共用 | `ScreenRect` | 同上 |
| 1.3 | 右・下は外の最初の画素 | os_monitor_of_rect（`RECT` をそのまま写す） | `ScreenRect` | 同上 |
| 1.4 | `,` でつなぎ空白・`+`・前ゼロなし | ScopeMonitorSource | `rect_text` | 同上 |
| 1.5 | スコープ 0・1・2 以降に同じ形で答える | wire（形 `currentghost.scope(*)…`） | `PullShape` | 登録 |
| 2.1 | 作業領域を同じ系・同じ形で答える | ScopeMonitorSource・os_monitor_of_rect | `MonitorPart::Work`・`rcWork` | 1 回の読み取り |
| 2.2 | 作業領域は矩形の内側 | os_monitor_of_rect（OS の `rcWork`） | `MonitorReading.work` | 同上 |
| 2.3 | 作業領域の 4 つの数は同じ時点の 1 つのモニターから | os_monitor_of_rect（`GetMonitorInfoW` 1 回） | `MonitorReading` | 同上 |
| 3.1 | 主の画面なら `1`、それ以外 `0` | ScopeMonitorSource・os_monitor_of_rect | `MonitorPart::Primary`・`MONITORINFOF_PRIMARY` | 同上 |
| 3.2 | `1`・`0` のほかの文字を含めない | ScopeMonitorSource | `MonitorPart::Primary` の答えの文字 | 同上 |
| 4.1 | 今の表示の 1 画素のビット数を 10 進の正の整数で | os_monitor_of_rect（`dmBitsPerPel`） | `MonitorPart::Bpp`・`MonitorReading.bpp` | 同上 |
| 4.2 | 色の深さを読めなければ値なし＋記録 | os_monitor_of_rect（`None`）・ScopeMonitorSource（`warn!`） | `bpp: Option<u32>` | エラーの表 |
| 5.1 | またがる窓は重なりの最も大きいモニター | os_monitor_of_rect（`MonitorFromRect`） | `MONITOR_DEFAULTTONEAREST` | 同上 |
| 5.2 | 重ならない窓は最も近いモニター | 同上 | 同上 | 同上 |
| 5.3 | 1 回の読みは 1 つのモニターから | ScopeMonitorSource（1 回の読みで 1 つの `MonitorReading`） | `MonitorReading` | 同上 |
| 5.4 | 窓が移った後は移った先の値 | ScopeMonitorSource（毎回窓の矩形から読む） | 窓の矩形の読み | 同上 |
| 5.5 | 画面の構成が変わった後は新しい値 | os_monitor_of_rect（毎回 OS に聞く） | 同上 | 同上 |
| 5.6 | 起動の時点や前の読みの値を答えない | ScopeMonitorSource（控えを持たない） | 同上 | 同上 |
| 6.1 | 窓の無い番号・負の番号は値なし | ScopeMonitorSource | `scope_selector`・表 | 同上 |
| 6.2 | 起動の途中（窓がまだ無い）は値なし | ScopeMonitorSource（表に印が無い） | 表 | 同上 |
| 6.3 | 窓が壊れた後は値なし | ScopeMonitorSource（表から印が外れる・`GetWindowRect` が失敗する） | 窓の矩形の読み | 同上 |
| 6.4 | 読めない書式は値なし | ScopeMonitorSource | `scope_selector` | 同上 |
| 6.5 | 前ゼロの番号は前ゼロなしと同じ | ScopeMonitorSource（`scope_selector` の `ByIndex`） | `PropPath` | 同上 |
| 6.6 | 値なしは今の「無い名前」と同じ答え | ScopeMonitorSource（`None` を返すだけ） | `DottedResolution::NotFound` | 同上 |
| 7.1 | 3 つの読む道で同じ値 | wire（`register_pull`） | `SylphyaReader` | 登録 |
| 7.2 | 選んだゴーストの窓について答える | wire（席ごとの表・実行系ごとの読み口） | `wire_reader` | 登録 |
| 7.3 | 替えた・読み直した・起こし直した後は今の窓 | wire（`wire_reader` から実行系ごとに登録し直す） | 同上 | 登録 |
| 7.4 | 保存に書かない | wire（`register_pull` の読み手は保存の道に載らない） | `PullRegistry` | 登録 |
| 7.5 | 窓のスレッドを待たない | os_monitor_of_rect（窓へメッセージを送らない呼び出しだけ） | Win32 | 1 回の読み取り |
| 7.6 | 毎フレーム作り直さない | 系を足さない・読まれた時だけ | — | — |
| 7.7 | 通常の読みで警告以上を残さない | ScopeMonitorSource（成功の道は記録なし・窓が壊れた道は `debug!`） | 記録の表 | エラーの表 |
| 7.8 | 書き込みは `scope.rect` と同じ答え | 変更なし（鍵の表の「根」の行の `NotSettable`） | sylphya の書き込みの道 | — |
| 7.9 | 名前の大小は今の規則どおり | 変更なし（`PullShape` の照合が大小を畳む） | `PullShape` | — |
| 8.1 | 各場面を偽の構成の決定論テストで | ghost_session_scope_monitor_tests | `ScopeMonitorReadSeam`・`ScopeRectReadSeam` | テスト |
| 8.2 | MCP とゴーストの道で同じ値・同じ値なし | get_property_tests の `mod scope_monitor` | 同上 | テスト |
| 8.3 | `scope.rect` と `currentmonitor.rect` を同じ偽の構成で比べる | ghost_session_scope_monitor_tests の結線のテスト | 同上 | テスト |
| 8.4 | 本物の読みを実機の `#[ignore]` テストで | ghost_session_scope_monitor_tests | `os_monitor_of_rect` | テスト |
| 8.5 | 排他テストの机で MCP の短い確かめ | 実装の段の手順（Validation Hooks） | MCP `get_property` | 手順 |
| 9.1 | 台帳の 4 行と `dpi` の行の書き込みの記述 | 台帳・報告の作り直し | `property.toml` | 文書 |
| 9.2 | 8 節に 1 行 | `doc/COMPAT_ARCHITECTURE.md` | — | 文書 |
| 9.3 | 台本「席替え」を写さない | 文書の約束（テストの名前・偽の値に台本の本文を使わない） | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ScopeMonitorSource | areka-session・読み手 | 1 つの名前の形に答える読み手 | 1.1〜6.6・7.7 | ScopeWindowTable (P0)・窓の矩形の読み (P0)・モニターの読み (P0) | Service |
| wire（ghost_session_scope_monitor） | areka-session・登録 | 4 つの形を登録し、差し替え口を選ぶ | 1.5・7.1〜7.4・7.6 | SylphyaReader (P0)・World の資源 (P1) | Service |
| os_monitor_of_rect | areka-session・OS の読み | 矩形からモニターの値を 1 回で読む | 1.2・1.3・2.1〜2.3・3.1・4.1・4.2・5.1・5.2・5.5・7.5 | user32 (P0) | Service |
| ScopeMonitorReadSeam | areka-session・テストの口 | 本物の OS の読みを偽へ差し替える | 8.1〜8.3 | — | State |
| 束縛の指示書の追記 | tool-bindings | Win32 の名前 8 つを足す | 1.1〜5.2 | windows-bindgen (P0) | — |
| 台帳・報告・8 節 | doc | 実装と答え方を書き残す | 9.1〜9.3 | ukadoc-survey (P1) | — |

### areka-session

#### ScopeMonitorSource

| Field | Detail |
|-------|--------|
| Intent | `currentghost.scope(ID).currentmonitor.<部分>` の 1 つの形に、読まれた時点の値で答える |
| Requirements | 1.1・1.3・1.4・2.1・3.1・3.2・4.1・4.2・5.3・5.4・5.6・6.1〜6.6・7.7 |

**Responsibilities & Constraints**
- 名前の選択子を `scope_selector` で読み、`Index(n)` のときだけ表からスコープ n のキャラクターの窓の印を引く。`Negative`・書式の誤り・表に無い番号・印の無い番号は値なし（`ScopeRectSource::no_window` の `0,0,0,0` は使わない）。
- 窓の矩形を 1 回読み、その矩形でモニターの値を 1 回読み、聞かれた部分だけを文字にする。値を控えない（前の読みの値を答えない）。
- 答えの文字: `Rect`・`Work` は `rect_text`（`左,上,右,下`・`i32` の 10 進・空白なし）。`Primary` は `"1"` か `"0"`。`Bpp` は `u32` の 10 進。
- 表の読み鍵が毒されていても中身で続ける（`ScopeRectSource` と同じ）。
- 読めない失敗の記録は、失敗の種類（モニター・色の深さ）ごとに最初の 1 回だけ `warn!`、以後は `debug!`（Error Handling の Monitoring）。

**Dependencies**
- Inbound: `SylphyaReader` の `PullRegistry` — 名前が解けたら `read` を呼ぶ (P0)
- Outbound: `ScopeWindowTable`（共有の `Arc<RwLock<…>>`）— 窓の印 (P0)
- Outbound: 窓の矩形の読み（`WindowRectFn`）— `scope.rect` と同じ関数 (P0)
- Outbound: モニターの読み（`MonitorOfRectFn`）(P0)

**Contracts**: Service [x]

##### Service Interface

```rust
/// 読み手が答えるモニターの部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MonitorPart {
    Rect,
    Work,
    Primary,
    Bpp,
}

/// 窓が居るモニターの今の値（物理の画素・仮想画面の座標・右と下は外の最初の画素）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorReading {
    pub rect: ScreenRect,
    pub work: ScreenRect,
    pub primary: bool,
    /// 今の表示の 1 画素のビット数。OS から読めなかったときは `None`。
    pub bpp: Option<u32>,
}

/// 窓の矩形から、その窓が居るモニターの今の値を 1 回で読む関数。`None` はモニターの値を読めなかった。
pub(crate) type MonitorOfRectFn = Arc<dyn Fn(ScreenRect) -> Option<MonitorReading> + Send + Sync>;

pub(crate) struct ScopeMonitorSource {
    part: MonitorPart,
    table: Arc<RwLock<ScopeWindowTable>>,
    read_rect: WindowRectFn,
    read_monitor: MonitorOfRectFn,
    warned_unreadable: AtomicBool,
    warned_bpp: AtomicBool,
}

impl ScopeMonitorSource {
    pub(crate) fn new(
        part: MonitorPart,
        table: Arc<RwLock<ScopeWindowTable>>,
        read_rect: WindowRectFn,
        read_monitor: MonitorOfRectFn,
    ) -> Self;
}

impl PullSource for ScopeMonitorSource {
    fn read(&self, path: &PropPath) -> Option<String>;
}
```

- Preconditions: `path` は登録した形 `currentghost.scope(*).currentmonitor.<部分>` に合った名前（大小は畳まれている）。
- Postconditions: `Some` は聞かれた部分の文字。`None` は「値なし」で、読みの道が今の「無い名前」の答えへ落とす（6.6）。
- Invariants: 1 回の `read` は窓の矩形の読みを高々 1 回・モニターの読みを高々 1 回だけ呼ぶ。答える部分はその 1 つの `MonitorReading` から取る。

#### wire（ghost_session_scope_monitor）

| Field | Detail |
|-------|--------|
| Intent | 4 つの形の読み手を、`scope.rect` と同じ表と同じ窓の矩形の読みで登録する |
| Requirements | 1.5・7.1・7.2・7.3・7.4・7.6 |

**Responsibilities & Constraints**
- World の資源 `ScopeMonitorReadSeam` があればその関数、無ければ `os_monitor_of_rect` をモニターの読みにする。
- `currentghost.scope(*).currentmonitor.rect`・`.work`・`.primary`・`.bpp` の 4 つの形を `PullShape::parse` で作り、`ScopeMonitorSource` を `reader.register_pull` で登録する。
- 呼ぶのは `ghost_session_scope_rect::wire_reader` だけ。表と窓の矩形の読みは `wire_reader` が作った物を受け取る。系を足さない（表の組み直しは既存の `sync_scope_window_table` が持つ）。
- `ukadoc:` の URL のコメント 4 行を `os_monitor_of_rect` の定義の上に置く（網羅台帳の証拠。`os_window_rect` と同じ置き方）。

**Contracts**: Service [x]

##### Service Interface

```rust
/// 4 つの名前の読み手を登録する（`ghost_session_scope_rect::wire_reader` から・同期）。
pub(crate) fn wire(
    world: &World,
    reader: &SylphyaReader,
    table: &Arc<RwLock<ScopeWindowTable>>,
    read_rect: &WindowRectFn,
);
```

- Preconditions: `table` と `read_rect` は同じ `wire_reader` の呼び出しが作った物。
- Postconditions: 4 つの形が `reader` に登録される。同じ `reader` へもう一度呼ぶと、後の登録が使われる（`register_pull` の今の決まり）。
- Invariants: 実行系ごとに新しい `SylphyaReader` へ登録されるので、前の実行系の表を引かない（7.3）。

#### os_monitor_of_rect

| Field | Detail |
|-------|--------|
| Intent | 物理の画素の窓の矩形から、その窓が居るモニターの矩形・作業領域・主の画面かどうか・色の深さを 1 回で読む |
| Requirements | 1.2・1.3・2.1・2.2・2.3・3.1・4.1・4.2・5.1・5.2・5.5・7.5 |

**Responsibilities & Constraints**
- 呼ぶ間だけスレッドの DPI の扱いを `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` にし、終わったら前の扱いへ戻す（`os_window_rect` と同じ手順。前の扱いを返せなかったときは `debug!` を 1 件）。
- `MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST)` でモニターを選ぶ。重なりの面積が最も大きいモニター、重ならなければ最も近いモニターを返す Windows の決め方を、そのまま要件 5.1・5.2 の決め方とする。
- `GetMonitorInfoW`（`MONITORINFOEXW`・`cbSize` は `MONITORINFOEXW` の大きさ）を 1 回呼び、`rcMonitor`・`rcWork`・`dwFlags & MONITORINFOF_PRIMARY`・`szDevice` を取る。選べなかった（ハンドルが空）・読めなかったときは `None`。
- `EnumDisplaySettingsW(szDevice, ENUM_CURRENT_SETTINGS, &mut DEVMODEW)`（`dmSize` は `DEVMODEW` の大きさ・`dmDriverExtra` は 0）を 1 回呼び、成功して `dmBitsPerPel > 0` なら `bpp = Some(dmBitsPerPel)`、それ以外は `bpp = None`（矩形・作業領域・主の画面かどうかは答える）。
- どの名前でも色の深さまで読む（1 回の費用は約 1.4 µs と測った・`research.md` 9.2）。名前ごとに呼ぶ API を変えない。
- 窓へメッセージを送る API を呼ばない（7.5）。

**Dependencies**
- External: user32 の `MonitorFromRect`・`GetMonitorInfoW`・`EnumDisplaySettingsW`・`SetThreadDpiAwarenessContext` (P0)

**Contracts**: Service [x]

##### Service Interface

```rust
/// 窓の矩形から、その窓が居るモニターの今の値を 1 回で読む（本物・読み手の既定の読み）。
pub(crate) fn os_monitor_of_rect(rect: ScreenRect) -> Option<MonitorReading>;
```

- Preconditions: `rect` は `os_window_rect` と同じ系（物理の画素・仮想画面の座標）。
- Postconditions: `Some` の `rect`・`work` は同じ系。`work` は `rect` の内側（OS の約束）。呼んだスレッドの DPI の扱いは呼ぶ前と同じ。
- Invariants: `unsafe` の区画には `// SAFETY:` を書く（局所の `RECT`・`MONITORINFOEXW`・`DEVMODEW` へ書かせるだけで、どれも呼ぶ間生きている・DPI の扱いは戻す）。

**Implementation Notes**
- Integration: 生成される束縛は C の型名で出る（`GetMonitorInfoW` の引数は `LPMONITORINFO` なので `&mut info.base` を渡す・wintf の `display_config.rs` の `gdi_device_name` と同じ形）。定数の型が `i32` で出るものは使う所で `as u32` に写す（既存の `SWP_*` と同じ）。
- Validation: 壊れた印（0）で `None` を返し DPI の扱いを戻すことは常時のテストで、実の窓では `#[ignore]` のテストで確かめる。
- Risks: 最小化された窓は `GetWindowRect` が `-32000` 付近を返すので、最も近いモニターが答えになる。`scope.rect` も同じ矩形を答えるので 2 つは食い違わない（areka のキャラクターの窓は最小化しない）。

#### ScopeMonitorReadSeam

| Field | Detail |
|-------|--------|
| Intent | テストで本物のモニターの読みを偽へ差し替える World の資源（本番は入れない） |
| Requirements | 8.1・8.2・8.3 |

**Contracts**: State [x]

##### State Management

```rust
/// テスト用のモニターの読みの差し替え口（本番は入れない＝本物の `os_monitor_of_rect`）。
#[derive(Resource, Clone)]
pub struct ScopeMonitorReadSeam(pub MonitorOfRectFn);
```

- 窓の矩形は既存の `ScopeRectReadSeam` で差し替える。2 つを入れたテストでは、偽の「窓の印 → 矩形」と偽の「矩形 → モニター」で 1 つの偽の画面の構成を表す。
- 偽の「矩形 → モニター」は、渡された矩形を記録し、矩形ごとに決めたモニターの値を返す固定の表にする。選び方（重なり最大・最も近い）をテストの側で計算し直さない（本番の決め方は OS が持ち、計算し直した偽は自分自身しか確かめないため）。

### tool-bindings

- 指示書 `crates/tool-bindings/src/areka-session.txt` の `--filter` に 8 つの名前と、実機テストが隣り合うモニターを探すための `EnumDisplayMonitors` を足し、`cargo run -p tool-bindings -- areka-session` で `crates/areka-session/src/bindings.rs` を作り直し、`cargo run -p tool-bindings -- --check` を通す。使わない名前は足さない。

## Data Models

### Domain Model

- `MonitorReading` は値の型で、1 回の OS の読みを 1 つにまとめる。持ち主は `ScopeMonitorSource` の 1 回の `read` の中だけで、どこにも控えない。
- 不変条件: `rect`・`work` は同じ時点・同じモニターの値。`bpp` が `None` でも `rect`・`work`・`primary` は有効。

### Data Contracts & Integration

| 名前 | 答えの例 | 値なしのとき |
|---|---|---|
| `currentghost.scope(ID).currentmonitor.rect` | `-2560,195,0,1795` | 窓の無いスコープ・負の番号・読めない書式・窓が壊れた・モニターを読めない |
| `currentghost.scope(ID).currentmonitor.work` | `0,0,2880,1704` | 同上 |
| `currentghost.scope(ID).currentmonitor.primary` | `1` | 同上 |
| `currentghost.scope(ID).currentmonitor.bpp` | `32` | 同上と、色の深さを読めない |

例の数はこの機械で PMv2 の下に読んだ値（`research.md` 9.2）。左のモニターの矩形は SSP 2.9.34 の測り（`brief.md`）と同じ数になった。

## Error Handling

### Error Strategy

読み取りは失敗を呼び手へ返さず、値なし（`None`）で答える。読みの道は値なしを今の「無い名前」の答えに変える（6.6）。失敗の道はどれも記録を 1 件残す。

### Error Categories and Responses

| 場合 | 答え | 記録 |
|---|---|---|
| 書式の誤り（`scope()`・`scope(x)`） | 値なし | なし（読みの道の既存の `debug!` "dotted resolution not found" が出る） |
| 負の番号・表に無い番号・印の無い番号（起動の途中を含む） | 値なし | 同上 |
| 窓の矩形を読めない（窓が壊れた） | 値なし | `debug!`（event `scope_monitor_window_gone`・`scope`）。窓を降ろす途中に普通に起きるので警告にしない（`scope_rect_window_gone` と同じ段） |
| モニターを選べない・`GetMonitorInfoW` が失敗 | 値なし | 読み手ごとに最初の 1 回は `warn!`、以後は `debug!`（event `scope_monitor_unreadable`・`scope`・窓の矩形）。画面の構成が変わる最中のような例外の場合だけに出る |
| 色の深さを読めない（`bpp` を聞かれたときだけ） | 値なし | 読み手ごとに最初の 1 回は `warn!`、以後は `debug!`（event `scope_monitor_bpp_unreadable`・`scope`）。`rect`・`work`・`primary` を聞かれたときは答え、記録しない（答えに使わない値のため） |
| 成功 | 値 | なし（7.7） |

### Monitoring

- 記録の target は `areka_session` の既存の決まりのまま。`warn!` は `get_log` の履歴にも載る。
- 読めない失敗の `warn!` は、`ScopeMonitorSource` ごとに 1 回だけ出す（読み手が持つ `AtomicBool` の印・失敗の種類ごとに 1 つ）。以後の同じ失敗は `debug!` で残す。台本が繰り返し読む環境で失敗が続いても、警告が `get_log` の履歴を埋めない（7.7）。印は読み手と一緒に作り直されるので、ゴーストの入れ替え・`reload`・起こし直しの後は、また最初の 1 回が `warn!` になる。

## Testing Strategy

### Unit Tests（`ghost_session_scope_monitor_tests.rs`・偽の画面の構成）

偽の構成は「窓の印 → 矩形」の表（`ScopeRectReadSeam` と同じ形の関数）と「矩形 → モニターの値」の固定の表（矩形・作業領域・主の画面かどうか・色の深さ・渡された矩形を記録する）を持つ。並びは「主の画面より左で上にずれたモニター（タスクバーなし）」と「主の画面（下にタスクバー）」の 2 枚を基本にする。

1. 主の画面より左のモニターに居る窓の `rect`・`work` が負の数を含む 4 つの数（空白なし）で、`work` が `rect` と同じ数・`primary` が `0`、主の画面の窓では `work` が `rect` より下が短く `primary` が `1`、`bpp` が `32` を答える（1.1〜1.4・2.1・2.2・3.1・3.2・4.1）。
2. 2 枚にまたがる矩形・どちらにも重ならない矩形の窓について、モニターの読みへ渡った矩形が窓の今の矩形であり、偽の表が返したモニターの値をそのまま答えることを確かめる（5.1・5.2・5.3 の配線。選び方そのものは実機テスト）。
3. 窓の矩形を動かした後・偽の並びを替えた後（解像度・並び・主の画面・作業領域・色の深さ）の読みが新しい値を答え、1 回の読みで窓の矩形とモニターをそれぞれ 1 回だけ読む（2.3・5.3〜5.6）。
4. スコープ 0・1・2 が同じ形で答え、負の番号・表に無い番号・印の無い番号・`scope(00)`（前ゼロ）・`scope()`・`scope(x)` が要件どおりに答え、窓の無い場合に OS（偽）を呼ばない（1.5・6.1・6.2・6.4・6.5）。
5. 窓の印が外れた後・偽の窓の矩形が読めない（壊れた）とき値なしで `debug!` だけ、モニターが読めないとき値なしで、同じ失敗を 3 回読んで `warn!` 1 件と `debug!` 2 件、色の深さだけ読めないとき `bpp` が値なしで同じく `warn!` 1 件と `debug!` 2 件・ほかの 3 つは値を答える。読み手を作り直すと、また最初の 1 回が `warn!` になる（4.2・6.3・7.7）。
6. 本物の `os_monitor_of_rect` は、答えが値か値なしかにかかわらず、呼んだスレッドの DPI の扱いを呼ぶ前と同じに戻す（常時のテスト・実の窓は作らない・答えの中身は見ない＝モニターの数に左右されない）。

### Integration Tests

1. 結線（`ghost_session_scope_monitor_tests.rs` の `mod wiring`）: `wire_reader` が 4 つの形を登録し、同じ偽の構成で読んだ `currentghost.scope(0).rect` と `currentghost.scope(0).currentmonitor.rect` が同じ座標の系で比べられる（窓の矩形がモニターの矩形の内側か、はみ出す量が偽の値どおり）（7.1・8.3）。
2. 結線: 窓を 40 フレーム動かしても表の組み直しが 0 回で、モニターの読みの回数は読んだ回数と同じ（フレームごとに読まない）。読みは警告以上を出さない（7.6・7.7）。
3. 結線: 4 つの名前への書き込みを sylphya の書き込みの道で試み、値が変わらず、`currentghost.scope(0).rect` への書き込みと同じ結果（同じ断りの理由）になる（7.8）。
4. 起動（`ghost_session_scope_rect_boot_tests.rs`）: 2 つの差し替え口を入れて本物の起動を通し、A の窓のモニターの値を答え、B へ替えた後と新しい World で起こし直した後に A の窓のモニターの値を答えない（7.2・7.3・7.4）。
5. 道の一致（`get_property_tests.rs` の `mod scope_monitor`）: 同じ時点に MCP の `get_property` とゴーストの道（`PropGetCueSink`）が 4 つの名前・窓の無いスコープで同じ値・同じ値なし（MCP は `NG:Cannot find such property name.`）を答え、`reload` の後も新しい読み口で答え、大小違いの名前（`CURRENTGHOST.SCOPE(0).CURRENTMONITOR.RECT`）にも同じ値を答える（6.6・7.1・7.3・7.9・8.2）。

### Real-machine Tests

1. `#[ignore = "real window"]`（`ghost_session_scope_monitor_tests.rs`）: テストのスレッドで実の窓 1 枚を作って置き、DPI 非対応のスレッドの扱いから `os_window_rect` → `os_monitor_of_rect` で読む。同じ窓について `MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)`＋`GetMonitorInfoW` を PMv2 で読んだ値と矩形・作業領域・主の画面かどうかが一致し、窓の矩形がモニターの矩形と重なり、`bpp` が `8`・`16`・`24`・`32` のどれかで、スレッドの扱いが非対応へ戻ることを見る。あわせて、仮想画面から遠く離れた矩形を `os_monitor_of_rect` に渡しても値なしにならず、どれかのモニターの値を返すこと（5.2 の「最も近いモニター」）を見る。モニターが 2 枚以上ある机では、`EnumDisplayMonitors` で得た隣り合う 2 枚の境目に、片方へ大きく載る矩形を作って渡し、重なりの大きいほうのモニターの矩形を答えること（5.1）を見る。1 枚の机ではこの確かめを飛ばし、飛ばしたことを `eprintln!` で出す（8.4）。拡大率の条件は付けない（どのモニターでも走る）。
2. 実機の MCP の確かめ（8.5）は実装の段の手順（下の Validation Hooks）。

## Performance & Scalability

- 1 回の読み: `GetWindowRect` 1 回・`MonitorFromRect` 1 回・`GetMonitorInfoW` 1 回（約 0.5 µs）・`EnumDisplaySettingsW` 1 回（約 1.4 µs）と、DPI の扱いの切り替え 2 往復。UI のスレッドで呼ばれてもフレームを止めない長さ（測りは `research.md` 9.2）。
- フレームごとの仕事は 0（系を足さない）。

## Integration & Validation Hooks

- 束縛: `cargo run -p tool-bindings -- areka-session` の後に `cargo run -p tool-bindings -- --check`。名前がメタデータに無ければ生成器が `type or namespace not found` で止まる。
- 台帳: 4 行を `status = "implemented"` にし、`note` を `currentmonitor.dpi`・`scope.rect` の行と同じ形（壊れ方・ログ・書き込み・値の源・実装・テスト）で書く。ログの欄の書き込みの警告は今の `NotSettable` の文のまま（鍵の表の「根」の行）。`currentmonitor.dpi` の行のログの欄は、鍵の表の `fast` の行が出す `FixedWriterOnly` の警告の文（`"SET on a name only fixed writers may write: warn and drop (call still Ok, no write)"`）と、その行の場所（`crates/areka-sylphya/src/actor.rs` の `warn_refused`）に直す。行番号は実装の時点の物を書く。証拠は `os_monitor_of_rect` の定義の上の `// ukadoc:` の URL 4 行（`https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.currentmonitor.<部分>:1`）。その後に `cargo run -p ukadoc-survey -- report`・`-- report-summary` で報告 2 本を作り直し、`cargo test -p ukadoc-survey` を通す。
- 8 節の 1 行（9.2）: 項目＝`currentghost.scope(ID).currentmonitor.rect`・`.work`・`.primary`・`.bpp` の正典が黙っている点。裁量＝窓がまたがるときは重なりが最も大きいモニター・重ならなければ最も近いモニター（`MonitorFromRect` の `MONITOR_DEFAULTTONEAREST`）・座標は `currentghost.scope(ID).rect` と同じ（物理の画素・主の画面の左上が原点の仮想画面の座標・右と下は外の最初の画素）・窓の無いスコープ（無い番号・負の番号・起動の途中・窓が壊れた後）は 4 つとも値なし・`bpp` は OS がそのモニターの今の表示の形として持つ 1 画素のビット数（`dmBitsPerPel`・HDR の画面でも 1 色あたりのビット数ではない）・読めなければ値なし。根拠＝要件ディスカッション（2026-12-18）の議題 1・3・4 と SSP 2.9.34 の測り。出典 spec＝`scope-currentmonitor-property`。
- 実機の MCP の確かめ（8.5）: 排他テストの机を持ってから areka を起こし、MCP の `get_property` で 4 つの名前を読み、Windows の画面の設定（モニターの位置と大きさ・タスクバーの位置・主の画面）と一致することを確かめ、終わったらすぐ机を返す。モニターが 2 枚あれば、窓を主の画面より左のモニターへ動かして負の数を確かめる。
- 9.3: テストの名前・偽の値・文書に台本「席替え」の本文を書かない。
- 着地の前の食い違いの解き方（C43 のほかの spec と同時に走るため）: `origin/main` を取り込んでから着地する。`doc/COMPAT_ARCHITECTURE.md` 8 節の表の末尾は `other-ghost-talk` も 1 行足すので、食い違ったら両方の行を残す。`doc/ukadoc-coverage/report/summary.md` は手で直さず `cargo run -p ukadoc-survey -- report-summary` で作り直す。`get_property_tests.rs` の新しいテストは `mod scope_rect` の `boot_with_windows`・`placement` の手伝いを使い回し、`ScopePlacement` の新しい字面を増やさない（`window-snap` が型に欄を足しても直す所が増えないように）。

## Open Questions / Risks

- **決めた（モニターの選び方の持ち主と要件 8.1）**: 選び方は OS（`MonitorFromRect`）に任せる。決定論のテストは配線（窓の今の矩形が渡り、返った値をそのまま答える）を確かめ、選び方そのものは `#[ignore]` の実機テスト（2 枚以上の机でまたがる矩形・遠く離れた矩形）と、この機械で測った OS の答え（`research.md` 9.2）で確かめる。要件 8.1・8.4 の文もこれに合わせた。純粋な選び方の関数を本番に持つ案は、同点と距離の測り方が OS とずれる危険があるので採らない。
- **決めた（読めない失敗の記録の段・設計ディスカッション 2026-12-18）**: モニター・色の深さを読めない失敗は、読み手ごと・失敗の種類ごとに最初の 1 回だけ `warn!`、以後は `debug!`。実行系を作り直したらまた 1 回 `warn!`。
- **決めた（C43 の一覧に無いファイル）**: `ghost_session_scope_rect.rs`（呼び出し 1 行と表の中身の `pub(crate)`）・兄弟のテストのファイル・網羅台帳の報告 2 本（機械で作り直す）を触る。C43 のほかの spec はこれらのコードのファイルを触らない。文書の食い違いの解き方は Integration & Validation Hooks の「着地の前の食い違いの解き方」。
- Risk: 最小化された窓は `-32000` 付近の矩形からモニターを選ぶ（`scope.rect` と食い違わないので要件には反しない）。
- Risk: 画面の構成が変わる最中は `GetMonitorInfoW` が失敗しうる。値なし（読み手の最初の 1 回は `warn!`・以後 `debug!`）で、次の読みで新しい値を答える。
