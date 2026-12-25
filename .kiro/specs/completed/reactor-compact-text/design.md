# Design Document: reactor-compact-text

## Overview

**目的**: 文章の窓（バージョン情報・説明書）の操作する所を窓の下の端の 1 行にまとめ、空いた高さを本文に回す。あわせて、文章の窓と設定の窓を拡大率の違う画面へ移しても、小さくできる限りが同じ見た目の大きさになるようにする。

**利用者**: 説明書やバージョン情報を読む人と、拡大率の違う画面を並べて使う人。

**影響**: 変えるのは `areka-reactor` の窓の枠だけである。本文の描き方、`crates/areka` が作る記述、窓の開閉の道は変えない。小さくできる限りは、上流（`windows-reactor`）へ 1 回渡す形から、Windows が窓に尋ねるたびに areka が答える形に変わる。

長さの単位は、特に書かなければ画面の拡大率 100% の画素。確かさの印は、**[ソース]** がソースで確かめたこと、**[実測]** が実機か OS の値で確かめたこと、**[見込み]** が最初のタスクで確かめること。

### Goals

- 本文の高さを、バージョン情報で 500 から 511、説明書で 496 から 511 に増やす。
- 2 つの窓の小さくできる限り（480×320 と 480×240）を、移った先の画面の拡大率で決め直す。
- 作業域に収める処理と小さくできる限りの処理を、2 つの窓で同じコードにする。

### Non-Goals

- 本文の描き方・拡大率の段・設定の窓の並べ方・メニューの変更。
- 下の端の行を、ほかの窓でも使える部品に切り出すこと。使う窓は今 1 種類だけである。
- 写すボタンと `status` を両方持つタブの並べ方（今は 0）。
- `windows-reactor` のフォークと `[patch]`、新しい依存。

## Boundary Commitments

### This Spec Owns

- 文章の窓の枠: 本文の外側の余白、下の端の行の中身・寸法・出す条件、開くときの大きさ。
- 開いた窓を作業域に収める処理と、小さくできる限りを答える処理（新しい `window/bounds.rs`）。
- `metrics.rs` に足す文章の窓の寸法と、小さくできる限りを画面の画素に直す計算。
- `api.rs` の、写すボタンの場所の説明 1 行。

### Out of Boundary

- `blocks.rs`（引用の線・記号と文の間・塊の上下・コードの内側の余白を含む）。
- 設定の窓の並べ方・寸法・記録の名前と文。変えるのは、小さくできる限りを渡す相手だけ。
- `reactor_thread/mod.rs`・`runtime_check.rs`・`app.rs`・`Cargo.lock`・`crates/areka`。
- `metrics.rs` に今ある値。

### Allowed Dependencies

- `windows-reactor` 0.101.0 の公開の口。名前を書いてよいのは `window/` の中だけで、`metrics.rs` には書かない（`lib_tests.rs` が見張る）。
- `areka-reactor` の非公開の束縛。指示書 `areka-reactor.txt` から作り直す。
- 今ある `receiver::work_area_of` と `tray_picture::monitor_dpi`。
- 依存の向き: `bindings.rs` → `metrics.rs` → `window/bounds.rs` → `window/settings.rs`・`window/text.rs`。左の物は右の物を使わない。

### Revalidation Triggers

- `windows-reactor` か Windows App Runtime の版を上げたとき: 小さくできる限りの実機の確かめ（最初の確かめの 1〜3）をやり直す。
- `scroller`・`whole_window` の形を変えたとき: 両方の窓の焦点と Esc。
- 下の端の行の寸法を変えたとき: 後の `backlog-viewer`。
- `text.rs` の `Message::Opened` と窓を開く流れ: 着地を待っている `reactor-window-reopen-growth`。

## Architecture

### 今の作りと、上流に頼る所

| 事実 | 在る所 | 設計への効き方 |
|---|---|---|
| 上流は最小の大きさを、渡したときの拡大率で画素に直して WinUI に渡す。同じ値なら計算し直さない [ソース] | 上流 `native/winui/window/mod.rs` の `apply_visuals` | 上流に渡すと、古い画素の数が残る。成功した窓では渡さない |
| 最小の大きさを渡さなければ、上流は WinUI の最小を「無し」にする [ソース] | 同上（`constraints` が `None` の枝） | WinUI 側に、areka の答えと食い違う値が残らない |
| `run_window` に渡した処理は、窓を表示した後に、窓と同じスレッドで 1 回呼ばれる。そのとき上流の状態は借りられていない [ソース] | 上流 `native/app/mod.rs` の `drain_window_requests` | 収める処理と差し替えを、この中で続けて行う |
| 上流は、状態を借りたまま窓の大きさを変えることがある [ソース] | 同じ所の `WindowWork::Publish` | 差し替えた処理から、上流の口も `Message` も呼ばない |
| `client_size` は、前と違う値を渡したときだけ窓の大きさを変える [ソース] | `window_visual_changes` | 同じ 720×640 を渡し続ければ、利用者が変えた大きさは戻らない |
| 窓の拡大率（`GetDpiForWindow`）は、最後の `WM_DPICHANGED` の値といつも等しい | Microsoft の文書（WM_DPICHANGED） | 移っている途中も、窓が今使っている拡大率で答えられる |

上流 `windows-reactor` のソースに、窓の処理の差し替えと `WM_GETMINMAXINFO` の扱いは無い [ソース]。WinUI の中が最小をどのメッセージで守っているかは、公開の文書に無い [見込み]。

### Architecture Pattern & Boundary Map

今の構成に、ファイルを 1 組だけ足す。

```mermaid
graph TB
    Metrics[metrics] --> Bounds[window bounds]
    Metrics --> Text[window text]
    Metrics --> Settings[window settings]
    Bounds --> Text
    Bounds --> Settings
    Bounds --> Win32[window procedure and work area]
    Text --> Reactor[windows reactor]
    Settings --> Reactor
```

`bounds.rs` を分ける理由は、2 つの窓が同じ処理を使うことと、`settings.rs` が 911 行で 1,000 行の見張りに近いことである。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 画面 | `windows-reactor` =0.101.0 | 窓と部品 | 版は変えない |
| 窓のメッセージ | Win32 `WM_GETMINMAXINFO` | 小さくできる限り | 窓の処理の差し替え。先例は `receiver.rs` |
| 束縛 | `windows-bindgen`（`crates/tool-bindings`） | 上の Win32 の名前 | 指示書に 6 行足す |

## File Structure Plan

### 新しいファイル

```
crates/areka-reactor/src/reactor_thread/window/
├── bounds.rs         # 作業域に収める処理・小さくできる限りを答える処理・窓に渡す大きさの組み立て
└── bounds_tests.rs   # 上の試験
.kiro/specs/completed/reactor-compact-text/
└── real-machine-check.md   # 実機の確かめの記録
```

### 変えるファイル

`crates/areka-reactor/src/` からの道で書く。

- `reactor_thread/metrics.rs` — 寸法を 6 つ足す。`minimum_size` の引数を変え、`minimum_track` を足す。`MIN_CLIENT` の説明を「設定の窓の」に直す（値は変えない）。ファイルの頭の説明に、文章の窓も入れる。
- `reactor_thread/metrics_tests.rs` — 2 つの窓の計算の試験。
- `reactor_thread/window/mod.rs` — `mod bounds;` の 1 行。
- `reactor_thread/window/text.rs` — 本文の外側・下の端の行・開くときの大きさ・`Opened`。`PADDING`・`CLIENT_WIDTH`・`CLIENT_HEIGHT` を消す。
- `reactor_thread/window/text_tests.rs` — 下の端の行と本文の側の試験。
- `reactor_thread/window/settings.rs` — `try_fit` を `bounds.rs` へ移す。`minimum` の持ち方を変える。
- `reactor_thread/window/settings_tests.rs` — 隠し窓の道具を `window_tests.rs` へ移す。今ある 4 本の収める試験は残す。
- `reactor_thread/window/window_tests.rs` — 隠し窓の道具（`Hidden`・`primary_work_area`）の置き場所。`bounds_tests.rs`・`settings_tests.rs` から使う。
- `bindings.rs` — 作り直す。手では直さない。
- `api.rs` — `TextTab::copy` の説明を「窓の下の端に出す写すボタン。」にする。この 1 行だけ。
- `crates/tool-bindings/src/areka-reactor.txt`（リポジトリの根から） — 6 行足す。

## System Flows

### 窓を開く（2 つの窓で同じ）

```mermaid
sequenceDiagram
    participant Win as TextWindow or SettingsWindow
    participant Up as windows-reactor
    participant B as bounds
    participant OS as Windows
    Win->>Up: create で run_window に処理を渡す
    Up->>OS: 開くときの大きさで窓を作って表示
    Up->>Win: 処理を窓の取っ手つきで呼ぶ
    Win->>B: fit
    B->>OS: 収まらないときだけ SetWindowPos
    B-->>Win: 最小の大きさ
    Win->>B: keep_minimum
    B->>OS: 窓の処理を差し替える
    B-->>Win: 上流に渡す最小（成功なら無し）
    Win->>Win: Opened
```

- **収めてから差し替える**。先に差し替えると、開いた画面の作業域に合わせて下げた後の最小を控えられない。
- 差し替えに成功した窓では、上流に最小の大きさを 1 回も渡さない。失敗した窓だけ、今の設定の窓と同じ値を渡す。
- 窓が表示されてから差し替えるまでの間は、どちらの最小も効かない。同じスレッドで続けて行うので、利用者の操作は間に入らない。
- 収まる窓では `SetWindowPos` を呼ばないので、開く位置の決め方は変わらない（要件 3.7）。

### 拡大率の違う画面へ移す

```mermaid
sequenceDiagram
    participant OS as Windows
    participant P as minimum_proc
    participant W as WinUI の元の処理
    OS->>P: WM_DPICHANGED
    P->>W: そのまま渡す
    W->>OS: 勧められた矩形で大きさを変える
    OS->>P: WM_GETMINMAXINFO
    P->>W: そのまま渡す
    P->>OS: 窓の拡大率・枠・作業域を読む
    P-->>OS: 最小の大きさを上書きして返す
```

移った後の窓は、Windows の勧める矩形（拡大率の比で縮めた大きさ）になる。最小も新しい拡大率で答えるので、限りより大きい窓は広がらない。`WM_DPICHANGED` を areka が自分で処理する所は無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 外側の余白 16・12 | Metrics, TextWindow | `tab_content` |
| 1.2 | バージョン情報 511 | TextWindow | 高さの内訳 |
| 1.3 | 説明書 511 | TextWindow | 高さの内訳 |
| 1.4 | ライセンス 544 | TextWindow | 下の端の行を出さない |
| 1.5 | 高さの比べ方 | 実機の確かめ | 完成後の確かめ 1 |
| 1.6 | 本文の見え方 | TextWindow | `body_view` と `blocks.rs` を変えない |
| 1.7 | タブの見出し 32 | TextWindow | `TabView` を変えない |
| 2.1, 2.2 | 行を出す条件 | TextWindow | `footer` |
| 2.3 | 線 1・下限 32・左右 16 | Metrics, TextWindow | 下の端の行の形 |
| 2.4 | 写すボタンと結果の字 | TextWindow | `footer` |
| 2.5 | 選択欄とファイルの名前 | TextWindow | `footer` |
| 2.6 | 上下の中央 | TextWindow | 下の端の行の形 |
| 2.7 | 字の折り返し | TextWindow | 字の列は `STAR` |
| 2.8 | 窓の大きさを変えない | TextWindow | 行は `Auto`、本文は `STAR` |
| 3.1 | 720×640 で開く | Metrics, Bounds | `TEXT_CLIENT` |
| 3.2 | 480×320 まで | Metrics, Bounds | `keep_minimum` |
| 3.3 | 最小でも使える | TextWindow | `scroller`（今のまま） |
| 3.4 | 中身が替わっても大きさは同じ | TextWindow | `window_visuals` に同じ値を渡す |
| 3.5 | 倍率を掛けない | Metrics, TextWindow | 定数をそのまま渡す |
| 3.6 | 作業域に収める | Bounds | `fit` |
| 3.7 | 収まるなら位置は今のまま | Bounds | `fit` |
| 3.8 | 収められないとき | TextWindow | Error Handling |
| 4.1 | 今の操作 | TextWindow | 部品と `window_frame` を変えない |
| 4.2 | 写しと結果の字 | TextWindow | `CopyState`・`Message::Copy`（今のまま） |
| 4.3 | Esc | TextWindow | 下の端の行も `on_key` を持つ |
| 4.4 | 本文への焦点 | TextWindow | `focus_later`（今のまま）。実機の確かめ |
| 4.5 | Tab の順 | TextWindow | 部品を見た目の順に置く |
| 4.6 | 題が替わったとき | TextWindow | `scroller` の鍵（今のまま） |
| 4.7 | 押せる所 24 以上 | Metrics, TextWindow | `PART_HEIGHT` |
| 4.8 | 字に合わせて高くなる | TextWindow | 高さは下限だけを渡す |
| 4.9 | テーマ | TextWindow | `ThemeBrush::CardStroke` |
| 4.10 | 読み上げの名前 | TextWindow | 変えない |
| 4.11 | 部品の数 | TextWindow | `tab_content` で 1 つ以上減る |
| 4.12 | 今ある記録 | TextWindow, SettingsWindow | 記録の表 |
| 5.1 | 移った先の拡大率 | Metrics, Bounds | `minimum_track`・`minimum_proc` |
| 5.2 | 広げない | Bounds | 移す流れ |
| 5.3 | 設定の窓の決まりを保つ | Metrics, Bounds | 控えた最小を使い続ける |
| 5.4 | 作業域で止める | Metrics | `minimum_track` |
| 5.5 | 合わせられないとき | Bounds | Error Handling |
| 6.1, 6.2 | 寸法を 1 か所から | Metrics | 寸法の表 |
| 6.3 | 4 つの数を移さない | — | `blocks.rs` を触らない |
| 6.4 | 今ある値を変えない | Metrics | 名前を足すだけ |
| 6.5 | `api.rs` の説明 | Api | 1 行 |
| 7.1, 7.2 | 下の端の行の試験 | TextWindow | Testing Strategy |
| 7.3, 7.4 | 大きさの試験 | Metrics, Bounds | Testing Strategy |
| 7.5, 7.6, 7.7 | 実機の記録 | 実機の確かめ | 完成後の確かめ |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Key Dependencies |
|---|---|---|---|---|
| Metrics | `metrics.rs` | 寸法と計算 | 1.1, 2.3, 3.1, 3.2, 3.5, 4.7, 5.1, 5.3, 5.4, 6.1–6.4 | 束縛の `RECT`・`Thickness`（P0） |
| Bounds | `window/bounds.rs` | 窓の大きさと小さくできる限り | 3.1, 3.2, 3.6, 3.7, 5.1–5.5 | Metrics・Win32（P0） |
| TextWindow | `window/text.rs` | 文章の窓の枠 | 1〜4 | Metrics・Bounds（P0） |
| SettingsWindow | `window/settings.rs` | 小さくできる限りの渡し方だけ | 4.12, 5.1–5.5 | Bounds（P0） |
| Api | `api.rs` | 説明 1 行 | 6.5 | なし |

### Metrics

窓も OS も呼ばない。引数だけで答えが決まる。

**足す寸法**

| 名前 | 値 | 使う所 |
|---|---|---|
| `PART_HEIGHT` | 24 | 写すボタンの高さと、下の端の行の中身の高さの下限 |
| `PART_AROUND` | 4 | 下の端の行で、部品の上下に空く分。`(ROW_HEIGHT − PART_HEIGHT) ÷ 2` で書く |
| `FOOTER_LINE` | 1 | 下の端の行の上の線の太さ |
| `BUTTON_PADDING` | 11,1,11,3 | 写すボタンの中の余白。100%・200% で高さ 24、150% で 24.67 [実測] |
| `TEXT_CLIENT` | (720, 640) | 文章の窓を開くときの中身の大きさ |
| `MIN_TEXT_CLIENT` | (480, 320) | 文章の窓の小さくできる限り |

ほかは今ある名前を使う: `OUTER_SIDE`・`OUTER_TOP`・`ROW_HEIGHT`・`PART_GAP`・`COMBO_MIN_WIDTH`・`PART_WIDTH`。ボタンの余白は `COMPACT_SIZES` に足さず、ボタンに直に渡す。足すと、上流の標準のボタンすべてに効く。

**関数**

```rust
/// 窓の最小の大きさ。`base` は窓ごとの下限、`client` は今の中身の大きさで、単位は画面の画素。
pub(super) fn minimum_size(base: (f64, f64), client: (i32, i32), dpi: u32) -> (f64, f64);
/// 小さくできる限りを、枠を含む画面の画素に直す。`border` は枠 1 辺の太さ、`work` は作業域の幅と高さ。
pub(super) fn minimum_track(minimum: (f64, f64), dpi: u32, border: i32, work: (i32, i32)) -> (i32, i32);
```

- `minimum_size` は、中に書いていた `MIN_CLIENT` と `scale` を `base` に替えるだけで、計算は変えない。設定の窓は `(MIN_CLIENT.0 × scale, MIN_CLIENT.1)`、文章の窓は `MIN_TEXT_CLIENT` を渡す。
- `minimum_track` = `(min(round(幅 × dpi ÷ 96) + 2 × border, 作業域の幅), min(round(高さ × dpi ÷ 96) + border, 作業域の高さ))`。枠は左・右・下だけに在り、上は中身が題の帯まで広がるので 0 である。

**2 つの窓の値**（作業域で止まらないとき）

| 拡大率 | 枠 1 辺 | 文章の窓（480×320） | 設定の窓（480×240） |
|---|---|---|---|
| 100% | 8 | 496×328 | 496×248 |
| 150% | 11 | 742×491 | 742×371 |
| 200% | 13 | 986×653 | 986×493 |

設定の窓の 150% と 200% は、前の spec の実測 742×371・986×493 と同じになる [実測]。

### Bounds

```rust
/// 開いた窓を、画面の作業域に収まらないときだけ 1 回直し、最小の大きさを答える。
pub(super) fn fit(hwnd: HWND, base: (f64, f64)) -> Result<(f64, f64), String>;
/// この窓の最小の大きさを areka が答えるようにする。できなければ記録を残し、上流に渡す最小を返す。
pub(super) fn keep_minimum(kind: &'static str, hwnd: HWND, minimum: (f64, f64)) -> Option<(f64, f64)>;
/// 窓に渡す大きさ。
pub(super) fn window_visuals(client: (f64, f64), minimum: Option<(f64, f64)>) -> WindowVisuals;
```

- `fit` は、`settings.rs` の `try_fit` をそのまま移し、`scale` を `base` に替えた物。失敗の記録は呼ぶ側が残すので、今の記録の名前と文が変わらない。
- `kind` は記録に載せる窓の種類で、`"text"` か `"settings"`。今ある記録の `window` は窓の番号なので、別の名前にする。

**窓ごとの控え**

| 項目 | 決めたこと |
|---|---|
| 中身 | 窓の種類、最小の大きさ（拡大率 100% の画素）、元の窓の処理、失敗を記録したか |
| 置き場所 | `bounds.rs` の `thread_local!` の表。鍵は窓の取っ手。窓の処理は、窓を作った reactor のスレッドでだけ呼ばれる |
| 足す時 | `keep_minimum` が差し替えに成功した直後。1 つの窓につき 1 回だけ呼ぶ（`create` の `run_window` から）。窓の今の処理がもう `minimum_proc` なら、控えの最小だけを替え、元の処理は替えない（自分を元の処理として呼び続けるのを防ぐ。先例は `receiver.rs` の `subclass`） |
| 外す時 | `WM_NCDESTROY`。控えを外してから、元の処理へ渡す。窓が最後に受けるメッセージなので、窓の処理は元へ戻さない。外したら `reactor_window_minimum_released`（`kind`）を `debug!` で 1 行残す。WinUI の窓でこのメッセージが届くことは、最初の確かめ 5 で見る |
| 控えが無いとき | `DefWindowProcW` に渡す。差し替えと控えの間や、スレッドの終わりに呼ばれても落ちない。表は `try_with` で引く |
| 入れ子の呼び出し | 控えを写し取り、表の借りを放してから元の処理を呼ぶ。元の処理の中で同じ窓や別の窓の処理が呼ばれても、二重に借りない |

**`minimum_proc`（差し替える処理）**

1. すべてのメッセージを、元の処理へ同じ引数で渡す。戻り値も変えない。
2. `WM_GETMINMAXINFO` だけは、元の処理の後で `ptMinTrackSize` を `minimum_track` の値に**上書きする**。元の答えと大きい方を取ると、古い画素の数が残っていたときに縮められない。ほかの欄（最大の大きさなど）は触らない。

`minimum_track` に渡す値は、毎回そのときに読む。

| 値 | 読み方 | 理由 |
|---|---|---|
| 拡大率 | `GetDpiForWindow(hwnd)` | 移っている途中も、窓が今使っている拡大率になる。画面の拡大率（`monitor_dpi`）は、窓より先に変わることがある |
| 枠 1 辺 | `GetSystemMetricsForDpi` の `SM_CXSIZEFRAME` と `SM_CXPADDEDBORDER` の和 | 下に書く |
| 作業域 | `MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)` の画面の `work_area_of` | 窓の重なる面積がいちばん大きい画面。作業域は小さくできる限りを下げるだけなので、移る瞬間に前の画面を指しても窓は広がらない |

枠は、上流のように「窓の矩形と中身の矩形の差」では求めない。拡大率が変わる瞬間は矩形がまだ前の拡大率のもので、枠を最大 10 画素多く数え、限りに近い窓を広げる。最小化した窓から戻すときは、中身の矩形が 0 になり、差が枠の大きさにならない。OS の値は 100%・150%・200% で 8・11・13 画素で [実測]、前の spec の窓の実測とも合う。

**指示書に足す行**: `WM_GETMINMAXINFO`・`MINMAXINFO`・`WM_NCDESTROY`・`GetDpiForWindow`・`SM_CXSIZEFRAME`・`SM_CXPADDEDBORDER`。6 つとも生成器のメタデータに在る [ソース]。足した後に `cargo run -p tool-bindings -- areka-reactor` で作り直す。

### TextWindow

**高さの内訳**（720×640・タブの本文の区画）

| タブ | 計算 | 本文の高さ |
|---|---|---|
| 下の端の行が在る | 640 − 題の帯 32 − タブ 40 − 外側 24 − (線 1 + 行 32) | 511 |
| 下の端の行が無い | 640 − 32 − 40 − 24 | 544 |

480×320 のとき、下の端の行が在るタブの本文は 191 になる。

**関数の形**

```rust
/// タブの本文と外側の余白。
fn tab_content(tab: &TextTab, drawing: Drawing<'_>) -> Border;
/// 窓の下の端の行。選ばれたタブに、写すボタンも下の端の文も無ければ出さない。
fn footer(
    tabs: &[TextTab],
    selected: Option<usize>,
    zoom: usize,
    copy: CopyState,
    on_zoom: impl Fn(usize) + 'static,
    message: &dyn Fn(Message) -> Callback<()>,
) -> Option<Border>;
```

- `tab_content` は、`Border` の中に `body_view` の答えを直に置く。余白は `Thickness::xy(OUTER_SIDE, OUTER_TOP)`。今の外側の `StackPanel` は、子が 1 つになるので外す。タブ 1 つあたりの部品は、どのタブも 1 つ減り、写すボタンのタブはボタンの行の 3 つも減る。
- 焦点・読み上げの名前・Esc の処理は、今と同じく `view` が `tab_content` の `Border` に付ける。
- `footer` は選ばれたタブを見て、左の部品と右の字を決める。写すボタンが在ればボタンと結果の字、`status` が在れば拡大率の選択欄と `status`、どちらも無ければ `None`。`view` は返った `Border` に Esc の処理と `grid_row(1)` を付ける。
- 両方を持つタブでは写すボタンの側を出す。今そのタブは 0 で、並べ方は決めない（要件の Out of scope）。
- `message` は、`view` が本文に渡している物と同じ閉包を使う。

**下の端の行の形**

| 部品 | 値 |
|---|---|
| `Border` | 上だけに `FOOTER_LINE` の線（`ThemeBrush::CardStroke`）。余白は左右 `OUTER_SIDE`・上下 `PART_AROUND` |
| 中の `Grid` | 列は `[Auto, STAR]`、列の間は `PART_GAP`、高さの下限は `PART_HEIGHT` |
| 写すボタン | 余白 `BUTTON_PADDING`、高さの下限 `PART_HEIGHT`、上下の中央 |
| 選択欄 | 幅は `COMBO_MIN_WIDTH` 以上 `PART_WIDTH` 以下、上下の中央。高さ 24 は `COMPACT_SIZES` がもう効かせている |
| 字 | 折り返しあり、上下の中央、列 1 |

題の帯の下の全体（タブと下の端の行を並べる `Grid`、`tabs_over_footer`）に、透明の塗りを付ける。塗りの無い `Grid` は押したことを受け取らず、空いた所を押した後に Esc が効かなくなるため（4.3）。

行の高さは `4 + 24 + 4 = 32`、線を足して 33 になる。高さはどれも下限なので、「テキストのサイズ」や折り返しで高くなる。上下の 4 を `Border` の余白で持つので、字が 2 行に折り返しても、線と窓の端に付かない。

**`Message::Opened`**: `Opened(usize)` を `Opened { hwnd: usize, minimum: Option<(f64, f64)> }` に変える。`TextWindow` に `minimum: Option<(f64, f64)>`（初めは `None`）を足し、`view` は `window_visuals(TEXT_CLIENT, self.minimum)` を渡す。`run_window` の処理は、`fit(hwnd, MIN_TEXT_CLIENT)` と `keep_minimum("text", …)` を続けて呼ぶ。`fit` が失敗したら記録を残し、`MIN_TEXT_CLIENT` を使う。この部分は `settings.rs` の `fit_open_window` と同じ形の、窓の番号を取る関数にする。

`create`・`input_changed`・焦点の頼み直し・写しの処理は変えない。

### SettingsWindow

- `fit_open_window(hwnd, scale) -> (f64, f64)` は名前・場所・記録を変えずに残し、中で `bounds::fit` を呼ぶ。
- `run_window` の処理は `minimum: keep_minimum("settings", hwnd, fit_open_window(hwnd, scale))` にする。`Message::Opened` の `minimum` は `Option<(f64, f64)>` になり、`self.minimum` にそのまま入る。
- `view` は `window_visuals(self.client_size, self.minimum)` を渡す。
- 「テキストのサイズ」の倍率と、作業域に合わせて下げた大きさは、`fit` が答えた最小に入っている。控えはその値を持ち続けるので、移った先でも保たれる（要件 5.3）。

## Error Handling

どの失敗でも窓は開いたまま使える。利用者への知らせは出さず、記録だけを残す。

| 起きること | その後の動き | 記録 |
|---|---|---|
| 文章の窓を作業域に収められない | 720×640 のまま。小さくできる限りは 480×320 | 新: `reactor_text_window_failed`・`step = "fit"`・`window`・`error` |
| 設定の窓を作業域に収められない | 今と同じ | 今のまま: `reactor_settings_window_failed`・`step = "fit"` |
| 窓の処理を差し替えられない | 上流に最小を渡す。開いた画面では限りが効き、移った先では前の画素の数が残る | 新: `reactor_window_minimum_failed`・`kind`・`step = "install"`・`error` |
| 答えるときに拡大率か作業域を読めない | 元の処理の答えのまま。窓は限りより小さくできるが、広がらない | 新: 同じ名前・`step = "answer"`。1 つの窓につき 1 回だけ |

失敗の水準はどれも `warn!`。今ある記録の名前・欄・文は 1 つも変えない。`reactor_text_window_failed` は今ある名前で、`step` の値を 1 つ足す。

`minimum_proc` は `extern "system"` なので、中で panic すると areka ごと落ちる。`unwrap`・`expect`・添字を使わない。

## Testing Strategy

### 決定論のテスト

`metrics_tests.rs`:

1. `minimum_track` が、100%・150%・200% × 2 つの窓で「2 つの窓の値」の表どおりになる（7.4）。
2. `minimum_track` が作業域で止まる。幅だけ・高さだけ・両方。例は、最小の幅 944・300%・作業域の幅 2560 で 2560（5.4、7.4）。
3. `minimum_size` が、文章の窓の 480×320 と、作業域に合わせて縮んだ中身の大きさを答える（3.6、7.3）。今ある設定の窓の 4 行の期待値は変えない。
4. `TEXT_CLIENT` が 720×640、`MIN_TEXT_CLIENT` が 480×320（7.3）。
5. 720×640 の窓が 1366×768・125% の作業域で収まる位置と大きさ（7.3）。今の `fit_to_work_area` に、文章の窓の画素の値を渡す。

`bounds_tests.rs`（画面に出さない窓を使う）:

6. `keep_minimum` の後に `WM_GETMINMAXINFO` を `minimum_proc` へ渡すと、`ptMinTrackSize` が、その窓の拡大率と作業域から計算した値になる。ほかの欄は元の処理の答えのまま（5.1）。
7. 2 つの窓に別々の最小を付けると、それぞれの値を答える。片方を壊すと、その控えだけが消える。同じ窓に 2 回付けても、元の処理が残り、後の最小を答える。
8. 壊れた窓に `keep_minimum` を呼ぶと、渡した最小が返り、`step = "install"` の記録が 1 行出る（5.5）。
9. 答える値を読めないとき、元の答えが残り、2 回続けても `step = "answer"` の記録は 1 行だけ（5.5）。壊れた窓の取っ手に控えだけを付けて起こす。
10. `window_visuals` は、最小が `None` なら `constraints` を持たず、`Some` なら持つ。

`text_tests.rs`:

11. `footer` の 4 つの場合: 写すボタンだけ・`status` だけ・どちらも無い・選ばれたタブが無い。出る中身（ボタンの字・結果の字 3 通り・選択欄・`status`）も見る（7.1）。
12. `tab_content` に、写すボタンの字と `Button` が無く、余白が 16・12 である（7.2、1.1）。
13. `footer` に、線 1・余白 16 と 4・高さの下限 24・選択欄の幅 96 と 224 が在る（2.3〜2.5）。
14. 読めない窓を開いたとき、文章の窓の最小が 480×320 で、`reactor_text_window_failed` の `step = "fit"` が 1 行出る（3.8）。

設定の窓の今ある 4 本の収める試験は、期待値を変えずに通す。記録と位置が変わっていないことの確かめになる。Win32 の呼び出しの順は、固定する試験を作らず実機で見る。

### 最初の確かめ（最初のタスク）

最初のタスクは、`metrics.rs` の計算・`bounds.rs`・束縛・2 つの窓からの呼び出しと、試験の 1〜10 と 14 までを作り、その場で次を実機で確かめる。下の端の行には、この確かめが通ってから取りかかる。

画面は 200% と 150% の 2 枚。100% は 2 枚目の設定を変えて測り、終わったら戻して読み戻す。窓は説明書（`AREKA_REACTOR_TRIAL=readme:0,0`）と設定（`settings:0,0`）を使う。

| 番号 | 見ること | 通る条件 |
|---|---|---|
| 1 | 200% → 100%、200% → 150% へ、開いたままの大きさで移す | 中身の大きさの増えが、幅も高さも 4 以内 |
| 2 | 1 の後に、右下の角を左上へ引く。100% → 200% でも同じ | 中身が 480×320・480×240 の前後 2 以内で止まる |
| 3 | 移し方 3 つ（題の帯を引く・Win＋Shift＋矢印・開いたまま Windows の拡大率を変える） | どれも 1 と 2 を満たす |
| 4 | 最小にした窓を最小化して戻す・最大化して戻す | 前の大きさに戻る |
| 5 | 2 つの窓を開いて閉じる、を 5 回ずつ。Esc と閉じるボタンの両方 | areka が落ちず、終了コード 0。`reactor_window_minimum_failed` が 0 行。`reactor_window_minimum_released` が、閉じた数と同じ 10 行 |
| 6 | 普段の 200% の画面で開く | 開く大きさは 720×640 と 638×288 のまま。`SetWindowPos` で動かない |

4 以内と 2 以内は、枠の分が拡大率の比どおりに変わらないことと、端数の丸めの分である。前の spec では、最小の大きさが効かない移動でも 638×288 が 641×289.5 になった [実測]。

**止まる条件**: 1〜5 のどれかを満たさず、原因が `bounds.rs` の誤りでないとき（WinUI が別の所で最小を守っている、`WM_GETMINMAXINFO` か `WM_NCDESTROY` が届かない、など）。次のタスクへ進まず、測った数と届いたメッセージの記録を添えて開発者に相談する。別の案（最小の値をわずかに変えて上流に渡し直す案など）へ、自分の判断で替えない。

### 完成後の確かめ

結果は `real-machine-check.md` に書く。

1. 2 つの窓の写し。`ScrollViewer` の高さから 24 を引いた本文の高さ（511・511・544、差は 2 以内）。短い本文では `ScrollViewer` が中身の高さまで縮むので、`ScrollViewer` の上端から下の端の行の線（行が無ければ窓の下端）までを測り、24 を引く。下の端の行とボタンと選択欄の高さ（7.5）。
2. 開いた直後の焦点が本文に在り、↓ と Page Down が効く。Tab の順。題の帯・空いた所・下の端の行を押した後と、ボタンを選んでいる間の Esc。一覧が開いている間の Esc（7.5）。
3. タブを替えて行が出るか消えるときと、中身が替わったときに、窓の大きさが変わらない。結果の字が、タブを替えて戻っても残る（2.8、3.4、4.2）。
4. 作業域に収まらない画面で開いたときの大きさと位置（7.5）。2 枚目の画面の拡大率を上げて作る。
5. 480×320 で、本文を最後まで読める（3.3）。
6. 150% と 200%・「テキストのサイズ」225%・暗いテーマ・ハイコントラストの写し（7.6）。225% では、ボタンの字・折り返した字の上下が切れないことを見る。「テキストのサイズ」は設定画面の「適用」で 100% に戻す。
7. 完成した窓で、200% → 100%・200% → 150%・100% → 200% の前後の大きさと、小さくできる限り（7.7）。
8. 設定の窓の並べ方・Esc・開閉の記録が変わっていない。
