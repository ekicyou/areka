# Design Document: reactor-compact-settings

## Overview

設定の窓の並べ方を、`layout.md` の形に作り替える。設定の窓を使う利用者は、題名が左、部品が右の 1 行を上から読めばよくなり、今の 2 ページはどちらもスクロールせずに全部見える。後から項目を足す開発者は、寸法を決めずに項目の記述だけを書けばよくなる。

変えるのは、描き方と、書いた値への応えを窓へ送る順（「書いた値への応え」）だけである。値は今と同じく「窓 → `SettingsNotice` → `crates/areka` → 作り直した記述 → 窓」と流れ、下書きと通し番号（`EditSerial`）の扱いも変えない。

長さの単位は、特に書かなければ画面の拡大率 100% の画素。確かさの印は、**[ソース]** がリポジトリか `windows-reactor` 0.101.0 のソースで確かめたことを表す。

### Goals

- 6 項目とゴーストの選び替えを 1 行ずつに収め、窓を中身に合った大きさで開く。
- 寸法を 1 つのファイルに集め、大きさの計算を窓を出さずに試験できる関数にする。
- 小さい部品の寸法を当てられないときも、窓を開いて操作できるようにする。

### Non-Goals

- 文章の窓の並べ方、メニューの見た目、設定の項目・値・保存の変更。
- 今の 6 項目に要らない行の部品（スライダーと値・文字の欄・日付・ボタン）と、その寸法。
- 窓を開いている間に「テキストのサイズ」が変わったときの、幅の計算し直し（決め A1）。

## Boundary Commitments

### This Spec Owns

- `areka-reactor` の寸法の表と、そこから窓の大きさ・左の欄の幅・字に合わせた幅を求める関数。
- 小さい部品の寸法 5 つと、それをアプリの資源に足す処理。
- 行・見出し・注の部品と、設定の窓の並べ方。
- 開いた設定の窓を作業域に収める処理。
- 項目の記述の補足の欄（`SettingsItem::hint`）と、読み取りだけの知らせの文。
- `crates/areka` の設定の窓口が、書いた値への応えを窓へ送る順。
- `doc/settings-map.md` の、項目の並べ方の決まり。

### Out of Boundary

- `window/text.rs` と `blocks.rs`（`reactor-compact-text` が持つ）。この spec が変えるのは、`text.rs` の `scroller` を設定の窓からも呼べるようにすることだけで、文章の窓の動きは変えない。
- メニューの行の寸法の値と、行の組み立て。置き場所だけを移す。
- `crates/areka/src/settings/apply.rs` などの、値の検査・保存・記録。
- `windows-reactor` のフォーク、`[patch]`、新しい依存、配られている `Compact.xaml` の読み込み。
- `dist/README.txt`。

### Allowed Dependencies

- `windows-reactor` 0.101.0 の公開の口。名前を書いてよいのは `reactor_thread/app.rs` と `reactor_thread/window/` の中だけ（`lib_tests.rs` が確かめる）。**`metrics.rs` には書かない**。
- `areka-reactor` の非公開の束縛（`bindings.rs`）。指示書 `areka-reactor.txt` から作り直す。
- 今ある依存の `windows-core`・`windows-collections`・`tracing`。
- 依存の向きは `api.rs`・`bindings.rs` → `metrics.rs` → `window/rows.rs` → `window/settings.rs` → `app.rs`。左の物は右の物を使わない。`menu_row.rs` は `metrics.rs` を使う。`window/settings.rs` は、`receiver.rs` の `work_area_of` と `tray_picture.rs` の `monitor_dpi` も使う。

### Revalidation Triggers

- `SettingsItem`・`SettingControl` の形が変わったとき: 項目を足す spec。
- `metrics.rs` の名前か値が変わったとき: `reactor-compact-text` と、窓を作る spec。
- 小さい部品の寸法の鍵が増えたとき: WinUI3 の画面すべて（メニューの行の送りと文章の窓を測り直す）。
- `windows-reactor` か Windows App Runtime の版が変わったとき: 下の「上流に頼る所」。

## Architecture

### Existing Architecture Analysis

- `SettingsWindow`（`window/settings.rs`・668 行）が、下書き・知らせ・並べ方を全部持つ。並べ方は `subject_view`・`section_view`・`item_view`・`view` と 3 つの小さい関数にまとまっているので、そこだけを差し替えられる。
- `whole_window`（`window/mod.rs`）は、題の帯を押した後も Esc が届くように窓の中身を包む。形を変えずに使う。
- 作業域の読み（`receiver.rs` の `work_area_at`）と画面の DPI の読み（`tray_picture.rs` の `monitor_dpi`）はもう在る。

### 上流に頼る所 [ソース]

| 頼ること | 在る所 |
|---|---|
| `Application::create` は、標準の資源を足した後、窓を 1 つも作らないうちに、reactor のスレッドで呼ばれる | `native/app/mod.rs` の `run`、`native/app/application.rs` の `ApplicationHost::new` |
| 窓を開く順は、部品の `create` と `view` → ネイティブの窓を作る → 大きさを当てる → 表示。`run_window` に渡した処理は表示の後に走る | `native/app/mod.rs` の `open_component_window`・`drain_window_requests` |
| `client_size` は、前と違う値を渡したときだけ窓の大きさを変える。`constraints` だけが変わっても、大きさは変えない | `native/winui/window/mod.rs` の `window_visual_changes`・`apply_visuals` |
| `ComboBox` の並びと位置を書いている間の選択の知らせは捨てられる | `native/winui/objects.rs`、`reconcile/feedback.rs` |

### Architecture Pattern & Boundary Map

今の構成を広げる。新しいファイルは 2 つだけで、抽象の層は足さない。

```mermaid
graph TB
    Model[settings model] --> Api[api SettingsItem]
    Api --> Metrics[metrics]
    Api --> Settings[window settings]
    Metrics --> Rows[window rows]
    Metrics --> MenuRow[menu row]
    Metrics --> App[app]
    Rows --> Settings
    Metrics --> Settings
    Settings --> App
    App --> Resources[Application Resources]
    Settings --> Win32[work area and window rect]
```

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 画面 | `windows-reactor` =0.101.0 | 窓と部品 | 版は変えない |
| 束縛 | `windows-bindgen`（`crates/tool-bindings`） | アプリの資源・テキストのサイズ・窓の中身の大きさ | 指示書に 6 行足す |
| 実行環境 | Windows App Runtime 2.6.4 以上 | WinUI3 | 変えない |

## File Structure Plan

### 新しいファイル

```
crates/areka-reactor/src/reactor_thread/
├── metrics.rs          # 寸法の表・小さい部品の寸法の XAML・大きさを求める純粋な関数
├── metrics_tests.rs    # 上の関数の試験
└── window/
    └── rows.rs         # 行・見出し・注の部品（見た目だけ。値と知らせを知らない）
.kiro/specs/completed/reactor-compact-settings/
└── real-machine-check.md   # 実機の確かめの記録
```

### 変えるファイル

- `crates/tool-bindings/src/areka-reactor.txt` — 束縛を 6 行足す。`crates/areka-reactor/src/bindings.rs` は `cargo run -p tool-bindings -- areka-reactor` で作り直す。
- `crates/areka-reactor/src/api.rs` — `SettingsItem` に `hint` を足す。`notes` の説明から「範囲」を外し、`presets` に「小さい順」を書く。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — `metrics` の宣言。
- `crates/areka-reactor/src/reactor_thread/app.rs` — `ReactorApp::create` の先頭で、小さい部品の寸法を足す。
- `crates/areka-reactor/src/reactor_thread/menu_row.rs` — `ROW_PADDING`・`SEPARATOR_PADDING`・`ICON_SIDE` を `metrics.rs` へ移して使う。
- `crates/areka-reactor/src/reactor_thread/receiver.rs` — `work_area_at` から、モニターの作業域を読む `work_area_of` を切り出す。
- `crates/areka-reactor/src/reactor_thread/window/mod.rs` — `rows` の宣言。
- `crates/areka-reactor/src/reactor_thread/window/settings.rs` — 並べ方・開くときの大きさ・作業域に収める処理。
- `crates/areka-reactor/src/reactor_thread/window/settings_tests.rs` — `hint` の欄、候補の並びと選んだ値の試験。
- `crates/areka/src/settings/model.rs`・`model_tests.rs` — 値の範囲を `notes` から `hint` へ移し、知らせの文を替える。
- `crates/areka/src/settings/mod.rs` — 書いた値への応えを、その値が席に入った後に送る（「書いた値への応え」）。試験は、同じフォルダの `answer_order_gpu_tests.rs`（新規）・`settings_tests.rs`・`flow_tests.rs`。
- `crates/areka/src/mcp/mod.rs`・`dump_surface_gpu_test_support.rs` — 実際の描画を通る試験の土台を、設定の試験からも使えるようにする。
- `doc/settings-map.md` — 5.7 節「項目の並べ方」と、1.2 の案内の 1 行。

`text.rs` は `scroller` の公開の範囲と引数の名前だけを変える。`apply.rs`・`whole_window`・`blocks.rs`・`crates/areka/tests/reactor_real_run.rs` は変えない。

C46 の行に載っていないファイル（`api.rs`・`receiver.rs`・`window/mod.rs`・試験）も、同じウェーブのほかの 5 本は触らない。

## System Flows

### 設定の窓を開く

```mermaid
sequenceDiagram
    participant App as ReactorApp
    participant Win as SettingsWindow
    participant Up as windows-reactor
    participant OS as Windows
    App->>App: create で小さい部品の寸法を足す
    App->>Up: show_window
    Up->>Win: create
    Win->>OS: テキストのサイズを読む
    Win->>Win: 窓の大きさを 1 回だけ求めて持つ
    Win->>Up: run_window に収める処理を渡す
    Up->>OS: 求めた大きさで窓を作って表示
    Up->>Win: 収める処理を窓の取っ手つきで呼ぶ
    Win->>OS: 窓と作業域の矩形を読む
    alt 収まらない
        Win->>OS: SetWindowPos を 1 回
    end
    Win->>Win: Opened で取っ手と最小の大きさを受ける
    Win->>Up: view で最小の大きさを渡す
```

- **収めるのは表示の直後**。表示の前は窓の取っ手が渡らず、どの画面に開くかも分からない。`initial_position` で先に位置を渡すと、収まる窓の開く位置まで変わり、5.13 に反する。
- 収まるときは `SetWindowPos` を呼ばない。位置の決め方は今のままになる。
- 収まらないときは、開いた直後に大きさが 1 回変わる。実機で 3 回測ると、窓が見えてから 67〜95 ミリ秒で直った。Windows が窓を開くときの動きの途中で、ページの中身もまだ出ていないので、目に付きにくい（`real-machine-check.md` のタスク 5.3）。
- 最小の大きさは、収めた後に渡す。先に渡すと、作業域がそれより小さいときに窓を縮められない。

### 表示倍率の選択欄で選ぶ

1. 選択の知らせで受けた位置を、**その知らせの関数が持っている並び**で値に直す。後で並びが替わっても、別の値にならない。
2. `Message::Changed`、`Message::Settled` の順に送る。どちらも同じ `LocalSender` の列に入り、順は入れ替わらない。
3. `Changed` で下書きが新しい値になり、次の `view` でスライダーと選択欄が同じ値になる。
4. `crates/areka` は、`Settled` が書き終わりより先に届いても `settle_if_answered` が待ち、`setting_changed` を 1 行だけ残す。

### 書いた値への応え

`crates/areka` は、窓から受けた表示倍率とバルーンの連携を、次の順で返す。

1. 書きの仕事が、値を席へ知らせてから、書けたと答える。
2. `Input` の段で、届いている答えを取り出す。
3. `Update` の段で、`frame_system` が、知らされた値を席に入れる。
4. 同じ `Update` の段の `frame_system` の後で、`acked` を進め、記録を残し、記述を送り直す。

`acked` の進んだ記述には、新しい値が載る。先に送ると、窓は下書きを捨てて古い値へ戻り、その間に押した矢印キーの 1 回分が消える。

- 2 と 4 を分ける。4 で初めて取り出すと、`frame_system` の後に知らされた値の答えまで片づけてしまう。
- 書けなかった値は席に入らないので、`acked` の進んだ記述に古い値が載る。範囲の外の値のように書きの仕事を作らないときは、その場で返す。
- 窓が閉じたとき・出すゴーストを選び替えたとき・areka が終わるときは、取り出した答えを先に片づけてから、表示倍率の `setting_changed` を 1 行にする。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 題名が左、部品が右の 1 行 | Rows, SettingsWindow | `row`。部品に `header` を渡さない |
| 1.2 | 上下の中央・部品の左の端 | Rows | 部品の列は全部の行で同じ幅 |
| 1.3 | 行 32・間 0・見出しの間 12・余白 | Metrics, SettingsWindow | 並べ方の表 |
| 1.4 | 題名の列 240 以上・間 12・部品の列 224 | Metrics, Rows | 窓の幅の式 |
| 1.5 | 数の欄 140・単位 | SettingsWindow | 部品の表 |
| 1.6 | スイッチと入／切 | SettingsWindow | 部品の表 |
| 1.7 | 見出し 14 の太字 | Rows | `heading` |
| 1.8 | ゴーストの選び替えの行 | SettingsWindow | `subject_view` |
| 1.9 | 1 体のときは名前の字 | SettingsWindow | `subject_view` |
| 1.10 | 題名の折り返し | Rows | `row` |
| 1.11 | 題名の色を変えない | SettingsWindow | `is_enabled` は部品だけに渡す |
| 2.1 | 左の欄の幅の式 | Metrics | `pane_width` |
| 2.2 | 今は 128 | Metrics, SettingsWindow | `open_pane_length` |
| 2.3 | 左の欄の行 32 | CompactSizes | 鍵の表 |
| 3.1 | スライダー 128・選択欄 88 | SettingsWindow | 部品の表 |
| 3.2 | 今の値をいつも出す | SettingsWindow | `slider_choices` |
| 3.3 | 候補 4 つ | SettingsWindow | `slider_choices` |
| 3.4 | 候補に無い値を足す・選んだ後も残す | SettingsWindow | `slider_choices`・`extra_choice` |
| 3.5 | スライダーと選択欄をそろえる | SettingsWindow | 同じ下書きから出す |
| 3.6 | 選んだら効かせて残す | SettingsWindow | 選択欄で選ぶ流れ |
| 3.7 | 矢印キーで 1 ずつ | SettingsWindow | `Slider` の既定の動き |
| 3.8 | 範囲外と小数を作れない | SettingsWindow | `slider_value`（今のまま） |
| 3.9 | 一覧が開いている間の外からの変更 | SettingsWindow | 選択欄の作り直し |
| 4.1 | 値の範囲を行の下に出さない | Model, SettingsWindow | `hint` |
| 4.2 | ツールチップ | SettingsWindow | `TooltipExt::tooltip` |
| 4.3 | 注の字と場所 | Rows | `note` |
| 4.4 | 見出しの注 2 つ | Model | 文を変えない |
| 4.5 | 環境変数の注 | Model | `notes` に残す |
| 4.6 | 下げて描いている注 | Model | `capped_notes`（今のまま） |
| 4.7 | 注の折り返し | Rows | `note` |
| 4.8 | 読み取りだけの知らせ | Model, SettingsWindow | 知らせの置き場所 |
| 5.1 | 窓の大きさの式 | Metrics | `settings_client_size` |
| 5.2 | ページの高さの式 | Metrics | `page_height` |
| 5.3 | 240 以上 480 以下 | Metrics | `settings_client_size` |
| 5.4 | 638×288・スクロールなし | Metrics | `CONTENT_LINE` の決まり |
| 5.5 | 知らせ 51・注 20 | Metrics | `page_height` |
| 5.6 | 開いた後は変えない | SettingsWindow | `create` で 1 回だけ求める |
| 5.7 | 開き直すと求め直す | SettingsWindow | 閉じると部品が捨てられる |
| 5.8 | 最小 480×240 | SettingsWindow | `constraints` |
| 5.9 | スクロール | SettingsWindow | `scroller`（ページごとの `ScrollViewer`） |
| 5.10 | 560 で止めて左に寄せる | SettingsWindow | 並べ方の表 |
| 5.11 | 狭めると題名の列が縮む | Rows | 題名の列は `STAR` |
| 5.12 | 作業域に収める | Metrics, SettingsWindow | `fit_to_work_area`・開く流れ |
| 5.13 | 収まれば位置を変えない | Metrics, SettingsWindow | `None` なら何もしない |
| 6.1 | 名前と順 | Model | 変えない |
| 6.2 | 同じ値・同じ場所・同じ時期 | SettingsWindow | 値の流れを変えない |
| 6.3 | 断られた値を戻す | SettingsWindow | `integer_entry`・`item_shown`（今のまま） |
| 6.4 | 外からの変更 | SettingsWindow | `input_changed`・選択欄の作り直し |
| 6.5 | Esc | SettingsWindow | `whole_window` に知らせも入れる |
| 6.6 | 窓の移動ほか | SettingsWindow | `window_frame`（今のまま） |
| 6.7 | 開閉と記録 | SettingsWindow | 記録の行を変えない |
| 7.1 | キーボードだけで使える | SettingsWindow | 標準の部品だけを使う |
| 7.2 | Tab の順 | SettingsWindow | 部品を見た目の順に置く |
| 7.3 | 読み上げの名前 | SettingsWindow | 部品の表 |
| 7.4 | 見出しの段 | Rows | `AutomationHeadingLevel::Level2` |
| 7.5 | 押せる所 24 以上 | CompactSizes, Metrics | 鍵の表 |
| 7.6 | テーマとハイコントラスト | Rows, SettingsWindow | 色を渡さない |
| 7.7 | 字に合わせて高くなる | Rows | 高さは下限だけを渡す |
| 7.8 | 幅に倍率を掛ける | Metrics, SettingsWindow | `text_width_scale` |
| 7.9 | 読めないとき | SettingsWindow | Error Handling |
| 7.10 | 画面の拡大率 | SettingsWindow | 拡大率 100% の画素で渡す |
| 8.1 | 最初の窓の前に当てる | CompactSizes | `ReactorApp::create` |
| 8.2 | 選択欄と数の欄 24 | CompactSizes | 鍵の表 |
| 8.3 | 配られている物を読まない | CompactSizes | `Source` を使わない |
| 8.4 | 当てられないとき | CompactSizes | Error Handling |
| 8.5 | メニューの行の送り | CompactSizes, Metrics | メニューの鍵を持たない。確かめ 2 |
| 8.6 | 文章の窓 | CompactSizes | 字の鍵を持たない。確かめ 2 |
| 9.1 | 寸法を 1 か所に | Metrics | 寸法の表 |
| 9.2 | 記述に寸法を書かない | Model | `SettingsItem` |
| 9.3 | 項目を足すと並ぶ | Metrics, SettingsWindow | 記述だけから行と高さを求める |
| 9.4 | 補足の欄 | Api | `hint` |
| 9.5 | 地図の決まり | SettingsMap | 5.7 節 |
| 9.6 | 地図の項目を変えない | SettingsMap | 2〜4 節と 7 節を触らない |
| 10.1 | 大きさの試験 | Metrics | Testing Strategy |
| 10.2 | 候補・補足・文の試験 | SettingsWindow, Model | Testing Strategy |
| 10.3 | 倍率と作業域の試験 | Metrics | Testing Strategy |
| 10.4 | 最初の確かめ | 実機の確かめ | 最初の確かめ |
| 10.5 | 実機の値で直す | Metrics | 最初の確かめ |
| 10.6 | 完成後の記録 | 実機の確かめ | 完成後の確かめ |
| 10.7 | 当てた後の記録 | 実機の確かめ | 確かめ 2 |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Key Dependencies |
|---|---|---|---|---|
| Metrics | `metrics.rs` | 寸法の表と、大きさの計算 | 1.3, 1.4, 2.1, 5.1–5.5, 5.12, 5.13, 7.8, 9.1, 10.1, 10.3 | `api.rs`・`bindings.rs`（P0） |
| CompactSizes | `metrics.rs`（値）・`app.rs`（足す処理） | 小さい部品の寸法 | 2.3, 7.5, 8.1–8.6 | `Application`・`XamlReader`（P0） |
| Rows | `window/rows.rs` | 行・見出し・注 | 1.1, 1.2, 1.7, 1.10, 4.3, 4.7, 5.11, 7.4, 7.7 | Metrics（P0） |
| SettingsWindow | `window/settings.rs` | 並べ方・窓の大きさ・値の流れ | 1〜7 | Rows・Metrics（P0） |
| Api / Model | `api.rs`・`settings/model.rs` | 補足の欄と文 | 4.1, 4.4–4.6, 4.8, 6.1, 9.2, 9.4 | なし |
| SettingsMap | `doc/settings-map.md` | 並べ方の決まり | 9.5, 9.6 | なし |

### Metrics

窓も OS も呼ばない。引数だけで答えが決まる。

**寸法の表**。`layout.md` 3 節のうち、この spec が使う物だけを置く（決め A3）。

| 名前 | 値 | 使う所 |
|---|---|---|
| `ROW_HEIGHT` | 32 | 行の高さの下限 |
| `OUTER_SIDE`・`OUTER_TOP` | 16・12 | 中身の外側の余白 |
| `TITLE_WIDTH`・`COLUMN_GAP`・`PART_WIDTH` | 240・12・224 | 2 つの列と間 |
| `PART_GAP` | 8 | 部品どうしの間 |
| `NUMBER_WIDTH`・`SLIDER_WIDTH`・`CHOICE_WIDTH` | 140・128・88 | 部品の幅 |
| `TEXT_DROP` | 1 | 題名と単位の下の余白。スイッチの行の題名には付けない |
| `SWITCH_MARGIN` | 0,-4,0,-4 | スイッチの外側の余白。40 を取るスイッチを行の 32 に収める |
| `COMBO_MIN_WIDTH` | 96 | 選択欄の幅の下限。上限は `PART_WIDTH` |
| `BODY_FONT`・`NOTE_FONT` | 14・12 | 字の大きさ |
| `HEADING_LINE`・`NOTE_LINE`・`LINE_BELOW` | 20・16・4 | 見出しは 24、注は 20 になる |
| `SECTION_GAP` | 12 | 見出しの間 |
| `PANE_ROW` | 36 | 左の欄の 1 行（32 と、上下の外側の 2 ずつ） |
| `PANE_AROUND` | 13 | 左の欄の一覧の上下に取られる分 |
| `TITLE_BAR`・`BANNER` | 32・51 | 題の帯と知らせ |
| `CONTENT_LINE` | 2 | 中身の上と左の縁の線と、窓の枠に取られる分 |
| `PIXEL_ROUNDING` | 2 | 開くときの高さにだけ足す、端数の丸めの余り |
| `MIN_CLIENT`・`MAX_CONTENT` | (480, 240)・560 | 窓の最小の大きさと、中身の幅の上限 |
| `ROW_PADDING`・`SEPARATOR_PADDING`・`ICON_SIDE` | 今と同じ | メニューの行 |

**関数**

```rust
/// 大きさ 14 の字が伸びる倍率。`factor` は「テキストのサイズ」の 1.0〜2.25。
pub(super) fn text_width_scale(factor: f64) -> f64;
/// 左の欄の幅（倍率を掛ける前）。
pub(super) fn pane_width(pages: &[SettingsPage]) -> f64;
/// 設定の窓を開くときの中身の大きさ。題の帯を含み、幅には `scale` を掛け終えている。
pub(super) fn settings_client_size(window: &SettingsWindowDescription, scale: f64) -> (f64, f64);
/// 作業域に収まるなら `None`。収まらなければ、収めた矩形。単位は画面の画素。
pub(super) fn fit_to_work_area(window: RECT, work: RECT) -> Option<RECT>;
/// 窓に渡す最小の大きさ。`client` は今の中身の大きさで、単位は画面の画素。
pub(super) fn minimum_size(scale: f64, client: (i32, i32), dpi: u32) -> (f64, f64);
```

- `text_width_scale` = `(14 + max(18 − e×ln 14, 0) × (factor − 1)) ÷ 14`。100% で 1、225% で約 1.967。WinUI の字の伸びの式に 14 を入れたもの。12 の字は約 2.17 倍に伸びるが、12 の字は注だけで、折り返せるので幅を決めない。
- `pane_width` = `44 + 14 × いちばん長いページの名前の文字数`。4 の倍数に切り上げ、120〜240 に収める。
- 窓の幅 = `(pane_width + 508 + CONTENT_LINE) × scale`。`508` は `OUTER_SIDE × 2 + TITLE_WIDTH + COLUMN_GAP + PART_WIDTH` で書く。
- ページの高さ（非公開の `page_height`）= `12 + （選び替えが在れば 32 + 12） + 見出しごとの和 + 12 × (見出しの数 − 1) + 12`。見出しごとは `24 + 20 × 注の数 + 項目ごとの (32 + 20 × 注の数)`。
- 窓の高さ = `clamp(32 + max(CONTENT_LINE + いちばん長いページの高さ, 36 × ページの数 + PANE_AROUND) + PIXEL_ROUNDING, 240, 480) + （知らせが在れば 51）`。`scale` を掛けない。
- `fit_to_work_area` は、幅と高さのどちらかが作業域より大きいときだけ答えを返す。大きさは軸ごとに小さい方、位置は窓の全体が入る一番近い所にする。矩形は `GetWindowRect` の値で、見えない縁も含む。
- `minimum_size` = `(min(480 × scale, client.0 × 96 ÷ dpi), min(240, client.1 × 96 ÷ dpi))`。作業域に合わせて縮めた窓を、最小の大きさが押し戻さないため。

**CONTENT_LINE の決まり**: `NavigationView` は中身の上と左に線 1 を引き、窓の枠も中身の上から 1 画素を取る。「詳しい設定」の高さ 252 に対して、窓の高さ 284 ではページに使える高さが 250 前後しかなく、スクロールになる。最初の確かめでは、高さを 2 足すと拡大率 100%・150%・200% でスクロールせず、1 では 100% でスクロールが残った（150% の端数は下の `PIXEL_ROUNDING` で扱う）。幅にも同じ 2 を足す。幅が中身の縁に取られるのは 1 前後なので、題名の列は 240 以上になり、最大 241 まで広くなる。余白から 2 を引いて 284 を保つ形は採らない。拡大率 150% の端数の丸めで 1 画素あふれるおそれがある。

**PIXEL_ROUNDING の決まり**: レイアウトは部品を画面の整数の画素に丸める。また、拡大率の違う画面へ移した窓は、枠の分が同じ割合で変わらないため、150% へ移すと中身の高さが 1〜2 画素減る。拡大率 150% では、「詳しい設定」の 252（378 画素）に対して、ページに使える高さが 377 画素になり、スクロールの棒が出た。高さに 2（150% で 3 画素）を足す。幅はこの丸めで不足しないので足さない。`CONTENT_LINE` を増やさないのは、幅にも使う値だからである。

**PANE_AROUND の決まり**: 左の欄の一覧がスクロールせずに使える高さは、題の帯の下の高さより小さい。最大化した窓を拡大率 200% の画面で測ると、一覧の見える範囲の上に 4、下に 8 の空きがあった。WinUI の `NavigationView` の型（上流の main の `NavigationView.xaml` を 2026-12-24 に読んだ）でも、上は縁の線 1 と余白 3、下は空のフッターの余白 4 と余白 3 と縁の線 1 で、同じ 12 になる。最大化していない窓では、枠が中身の上から 1 画素を取る。1 画素は拡大率 100% で 1、200% で 0.5 なので、いちばん大きい 13 にする。高さ 286 の窓の実測（200% で 12.5、150% で 13.3）との差は、`PIXEL_ROUNDING` の 2 に収まる。ページの方が高い今の 2 ページと 7 ページでは、窓の大きさは変わらない。

### CompactSizes

`metrics.rs` に XAML の文字列 `COMPACT_SIZES` を 1 つ置く。型を名指ししない字の決まりも `Source` も書かない。

| 鍵 | 値 | 効く部品 |
|---|---|---|
| `ComboBoxMinHeight` | 24 | 選択欄 |
| `ComboBoxPadding` | 8,1,0,3 | 選択欄 |
| `TextControlThemeMinHeight` | 24 | 数の欄 |
| `TextControlThemePadding` | 8,2,6,1 | 数の欄 |
| `NavigationViewItemOnLeftMinHeight` | 32 | 左の欄の行 |

- 高さの 3 つは `Compact.xaml` と同じ値にする。余白の 2 つは areka が決める。`Compact.xaml` の余白では、数の欄の字が縁に付いて見え、幅 88 の選択欄で「100%」が欠けるため。
- 持つのは、今の画面で使う 5 つだけにする。`Compact.xaml` の残り（一覧・木・日付・字の大きさ）は、使う画面がまだ無いか、標準と同じ値である。
- `app.rs` に `fn add_compact_sizes() -> windows_core::Result<()>` を足す。`XamlReader::Load` で辞書を作り、`Application::Current()` の `Resources().MergedDictionaries()` の末尾に足す。後に足した辞書が先に引かれるので、標準の値より優先される。
- 呼ぶのは `ReactorApp::create` の先頭で 1 回だけ。`build_host` の予約（`arm`）より前なので、メニュー用の窓よりも前になる。

**指示書に足す行**（名前は生成して確かめる）:

```text
Microsoft.UI.Xaml.Application::get_Current
Microsoft.UI.Xaml.IApplication::get_Resources
Microsoft.UI.Xaml.IResourceDictionary::get_MergedDictionaries
Windows.UI.ViewManagement.UISettings::CreateInstance
Windows.UI.ViewManagement.IUISettings2::get_TextScaleFactor
GetClientRect
```

### Rows

```rust
/// 題名が左、部品が右の 1 行。`title_drop` は題名の下の余白。
pub(super) fn row(title: &str, title_drop: f64, part: View, scale: f64) -> View;
/// 行の中の字。`drop` は下の余白。
pub(super) fn text(text: &str, drop: f64) -> View;
/// 見出し。
pub(super) fn heading(text: &str) -> View;
/// 注。
pub(super) fn note(text: &str) -> View;
/// 部品の列の中で、部品を横に並べる。
pub(super) fn parts(children: Vec<View>) -> View;
```

- `row` は `Grid` 1 つ。列は `[STAR, Pixel(224 × scale)]`、列の間 12、高さの下限 32。題名は折り返し、題名も部品も上下の中央に置く。題名には下の余白 1 を付け、スイッチの行だけは付けない（`row` の引数で渡す。引数の形は 3.1 が決める）。単位の字にも下の余白 1 を付ける。部品は左に寄せる。題名の列の幅は窓の幅から決まるので、`240` を渡さない。
- `heading` と `note` は列をまたがず、`StackPanel` の子として行と並べる。`note` は字 12、折り返しあり。どちらも高さの下限と、下の外側の余白 4 を渡す。
- 色と `opacity` は渡さない。
- `row` と `parts` は、選択欄を鍵つき（`keyed_children`）で置ける形にする。鍵は「選択欄の作り直し」の回数。
- 部品の種類ごとの型や、行の設定の型は作らない。部品は `settings.rs` の `item_view` が今と同じく組む。

### SettingsWindow

**持つ値**: 今の値に次の 3 つを足す。

| 値 | 決める時 |
|---|---|
| `scale: f64` | `create` で 1 回。`UISettings` の `TextScaleFactor` を `text_width_scale` に通す |
| `client_size: (f64, f64)` | `create` で 1 回。以後の `view` は同じ値を渡す |
| `minimum: Option<(f64, f64)>` | `Message::Opened` で受ける。それまでは `None` で、`constraints` を渡さない |

`Message::Opened(usize)` は `Opened { hwnd: usize, minimum: (f64, f64) }` に変える。`run_window` に渡す関数が、`fit_open_window(hwnd, scale) -> (f64, f64)` を呼んで作る。記録と知らせは今のまま。

**fit_open_window**: `MonitorFromWindow`（一番近い画面）で、窓が実際に開いた画面を選ぶ。`work_area_of`・`monitor_dpi`・`GetWindowRect` を読み、`fit_to_work_area` が矩形を返したときだけ `SetWindowPos`（`SWP_NOACTIVATE`）を呼ぶ。DPI を先に読むのは、読めないときに窓を動かさないため。最後に `GetClientRect` を読み、`minimum_size` を返す。窓が最小化されていて中身の大きさが 0 のときは、失敗として扱う。上流は、0 以下の最小の大きさを受けると止まる。

**並べ方**

| 所 | 形 |
|---|---|
| 窓 | `whole_window(window_frame(題, 中身))`。今のまま |
| 中身 | 知らせが在れば、行 `[Auto, STAR]` の `Grid` に知らせと `NavigationView`。無ければ `NavigationView` だけ |
| 左の欄 | `open_pane_length(pane_width × scale)`。`header` は使わない |
| ページ | `scroller`（`text.rs`。ページの番号を鍵にした `ScrollViewer`）→ 列 `[STAR.max(560 × scale)]` の `Grid` → 余白 16・12 の `Border`（今の `on_preview_key_down` を残す）→ 間 12 の `StackPanel`（選び替えの行と、見出しごとのまとまり） |
| 見出しのまとまり | 間 0 の `StackPanel`（見出し・見出しの注・行・項目の注） |

鍵を付けるのは、2 ページで 1 つの `ScrollViewer` を使い回すと、替えたページが前のページのスクロールの位置から出るため。同じページに居る間は鍵が変わらないので、値の変更で焦点やスクロールの位置は失われない。

ページの幅の上限を `Grid` の列に付けるのは、`Border` に `max_width` と左寄せを付けると、`STAR` の列が中身の幅まで縮むため。

**部品**

| 種類 | 部品の列 | 読み上げ |
|---|---|---|
| スイッチ | 外側の余白 `0,-4,0,-4` の `ToggleSwitch`（入／切の字は `on_content`・`off_content`） | 名前＝題名 |
| スライダー | 幅 128 の `Slider`、幅 88 の `ComboBox` | 名前＝題名、選択欄は「題名＋の候補」 |
| 整数 | 幅 140 の `NumberBox`、単位の字 | 名前＝題名 |
| ゴーストの選び替え | 2 体以上は幅 96〜224 の `ComboBox`、1 体なら名前の `TextBlock`（長い名前は折り返す） | 名前＝題名 |

- 幅はどれも `scale` を掛けて渡す。高さは渡さない。
- `hint` が在れば、部品にツールチップを付ける。`automation_help_text` には渡さない。`enabled` では分けない。選べない欄でツールチップが出ないのは、要件 4.2 が認めている。`hint` を使うのは今は整数の部品だけで、ほかの部品の `hint` は読まない（決め A4）。
- 動かし終わりを聞く `Border` は、`Slider` だけを包む。選択欄も包むと、一覧を開いたときの焦点の移りで `Settled` が余分に出る。

**選択欄の並び**

```rust
/// 選択欄に出す値の並びと、今の値の位置。`presets` は小さい順。
/// `held` は、選ぶ前の一覧に在った候補に無い値と、選んだ値。
fn slider_choices(value: u32, presets: &[u32], held: Option<(u32, u32)>) -> (Vec<u32>, usize);
```

値が候補に在れば候補のまま、無ければ小さい順の位置に足す。`preset_index` はこれに替わって無くなる。`preset_value` は、渡す並びを `slider_choices` の答えに替えて使う。`selected_index` はいつも `Some` になる。

選んだ直後に一覧の並びを変えると、キーボードの焦点が窓の最初の部品へ飛ぶ。WinUI は、一覧を閉じる動きが終わるまで焦点を選んだ項目に置いていて、並びが変わるとその項目が消えるためである。そこで、選んだときは `Message::Picked` で、そのとき一覧に在った候補に無い値（`extra_choice`）と、選んだ値の組を `held` として `Chooser` に覚える。`slider_choices` は、出している値が `held` の選んだ値と同じ間だけ、候補に無い値を並びに残す。102 から 125 を選ぶと、125 を出している間は 102 も選べる。スライダーや外からの変更で別の値になれば、並びは候補と今の値だけになる。その後で選んだ値に戻ると、覚えていた値がまた並ぶ。`Picked` は、`Changed` と `Settled` をこの順で行う。

**選択欄の作り直し**

WinUI の選択欄は、一覧を開いたときの位置を覚え、選ばずに閉じるとその位置へ戻す。一覧が開いている間に外から値が変わると、古い位置が選択の知らせとして届き、保存される。外から変わったときに選択欄を作り直して、これを防ぐ。

対象は「表示倍率」の選択欄と、ゴーストの選び替えの 2 つ。それぞれに次の 2 つを持つ。

| 値 | 決める時 |
|---|---|
| 作り直しの回数 | 外から変わったと判断したときに 1 足す。`view` は、この数を選択欄の鍵として `keyed_children` に渡す |
| 待っている値 | `update` が `Changed`・`SubjectSelected` を送るときに、その値（位置）を入れる |

`input_changed` は、出している値（`item_shown`・`subject_shown`）を、下書きを片付ける前に前の記述から、片付けた後に新しい記述から求める。出しているゴーストが替わったときは、判断より前に「表示倍率」の待っている値と `held` を消す。下書きを捨てる今の決まりに合わせるためで、消さないと、前のゴーストで待っていた値と新しいゴーストの表示倍率が同じときに、2 で利用者の操作の結果と取り違える。その後、次の順で判断する。

1. まだ応えの来ていない下書きが在れば、何もしない。
2. 新しい値が待っている値と同じなら、利用者の操作の結果である。待っている値を消す。
3. `acked` が進んでいれば、利用者の操作への応えである。待っている値は残す。
4. 出している値が変わっていれば、外からの変更である。回数を 1 足し、待っている値を消す。
5. どれでもなければ、何もしない。

- 3 が要るのは、窓の拡大率が変わる途中で、席が新しい値を入れるのを待つことがあるため。その間は、`acked` の進んだ記述に古い値が載る。ふだんは「書いた値への応え」の順で、新しい値が載る。
- 判断は、`settle_drafts` の隣に置く純粋な関数で行う。`Slider` の鍵は変えない。作り直すとドラッグが途切れるため。
- 値を書けなかった後は、待っている値が残る。その後に外から来た変更がちょうど同じ値だと、1 回だけ作り直さない。

### Api / Model

- `SettingsItem` に `hint: Option<String>`（ツールチップで伝える補足。高さに数えない）を足す。
- 整数の 4 項目は `hint: Some("1〜9999999999 の整数")`、ほかの 2 項目は `None`。環境変数の注は `notes` に残す。
- `READONLY_MESSAGE` は「値は変えられません。」。題名は変えない。

### SettingsMap

5 節の末尾に「5.7 項目の並べ方」を足し、要件 9.5 の 5 つを書く。部品の選び方は `layout.md` 4 節の表を、地図だけで読める文に直して写す（spec の文書は引かない）。1.2 の表に「新しい項目の並べ方を知る → 5.7」を足す。ページ・見出し・項目の行と、7.6 の数は変えない。

## Error Handling

どの失敗でも窓は開き、操作できる。上流と OS の呼び出しに `unwrap` を使わない。

| 失敗 | 動き | 記録 |
|---|---|---|
| 小さい部品の寸法を足せない | 標準の寸法で続ける | `warn!`・`event = "reactor_compact_sizes_failed"`・`error` |
| テキストのサイズを読めない | `scale` を 1 にする | `warn!`・`event = "reactor_settings_window_failed"`・`step = "text_scale"` |
| 作業域・窓の矩形・DPI を読めない、窓を動かせない | 上流が開いた大きさと位置のまま。中身の大きさだけを読めない（または 0 の）ときは、収めた後の大きさのまま。どちらも最小の大きさは `480 × scale`・240 | 同じ event・`step = "fit"` |

辞書を足せないときに標準の寸法の部品で開いた窓は、計算より中身が高くなる。足りない分はスクロールで補う（5.9）。

## Testing Strategy

### 決定論のテスト

`metrics_tests.rs`:

1. `settings_client_size`: 今の 2 ページで 638×288。知らせと「詳しい設定」の項目の注 1 つで 638×359。`doc/settings-map.md` の段 3 の 7 ページ・33 行の記述で 682×424（10.1・9.3）。期待値には `CONTENT_LINE` の 2 と `PIXEL_ROUNDING` の 2 が入っている。
2. 高さの上限と下限: 項目の無い 1 ページで 240、長いページで 480、知らせつきで 531。ページの一覧の方が高い記述では、一覧の高さと `PANE_AROUND`（5.1・5.3）。
3. `pane_width`: 6 文字で 128、9 文字で 172、1 文字で 120、20 文字で 240（10.1）。
4. `text_width_scale`: 100% で 1、225% で 1.967（誤差 0.001）。225% の窓の幅は約 1,255 で、高さは 100% と同じ（10.3）。
5. `fit_to_work_area`: 収まる窓は、一部が作業域の外に在っても `None`。幅だけ・高さだけ・両方が大きい窓は、全体が作業域に入る。左上が負の作業域も見る（10.3）。
6. `minimum_size`: 大きい窓では 480×240、作業域に合わせて縮めた窓ではその大きさ（5.12）。

`settings_tests.rs`: `slider_choices`（在る・無い・最小より下・最大より上）と、選んだ位置から値への対応（10.2）。`held` は、続けて選んでも並びが変わらないこと、ほかの値になると外れること、ゴーストが替わると消えること、残っている間も位置と値が合うこと。今の下書き・`slider_value`・`integer_entry` の試験は残す。選択欄の作り直しの判断は、次の 7 つを固定する（3.9・6.4）。

1. 利用者のドラッグでは、下書きが在る間も、「受け取った＋古い値」の記述が来たときも、新しい値の記述が来たときも、作り直さない。
2. 選択欄で選んだときも、1 と同じ順の記述で作り直さない。
3. 外から 137 に変わると 1 回だけ作り直す。同じ記述がもう 1 度来ても作り直さない。
4. 利用者が 100 にした後、外から 137、続けて 100 に変わると、2 回作り直す。
5. 断られた値が古い値に戻るときは、作り直さない。
6. ゴーストの選び替えは、出しているゴーストの位置が外からずれると作り直し、自分で選んだときは作り直さない。
7. 「表示倍率」の待っている値が残ったまま表示倍率の違うゴーストに替わり、新しい表示倍率がその値と同じでも、表示倍率の選択欄を作り直す。

`fit_open_window` は、画面に出さない窓で確かめる。収まる窓は一部が作業域の外に在っても動かず、大きい窓は作業域に入り、読めない窓と中身の大きさが 0 の窓では `step = "fit"` の `warn!` が 1 行出て標準の最小の大きさを返す（5.12・5.13）。

`crates/areka/src/settings` の試験: `Input` と `Update` の段を本物の `frame_system` ごと回し、表示倍率とバルーンの連携のどちらでも、`acked` の進んだ最初の記述に新しい値が載ること。書けなかった値では古い値が載ること。答えを取り出した後に、窓が閉じる・ゴーストを選び替える・areka が終わるのどれが来ても、`setting_changed` がその場で 1 行だけ残ること。

`model_tests.rs`: 4 項目の `hint`、`notes` に範囲が無いこと、環境変数の注、知らせの文（10.2）。

今のままで通ること: `lib_tests.rs`（`windows_reactor` を書く場所）、`menu_row_tests.rs`、`cargo run -p tool-bindings -- --check`。

### 最初の確かめ（10.4・10.5）

**実装の最初のタスク**にする。束縛と `add_compact_sizes` を作り、設定の窓の `view` を、4 種類の行と注を 1 つずつ並べた形へ一時的に差し替えて測る。別の exe や検体は作らない。差し替えはコミットせず、束縛と `add_compact_sizes` は残す。結果は `real-machine-check.md` に書く。矩形は UI オートメーション、見え方は画面の写しで取る。

番号は `layout.md` 10 節と同じ。

| 確かめ | 見込みと違ったとき |
|---|---|
| 1 選択欄・数の欄 24、左の欄の行 32 | 効かない鍵が選択欄のものなら、その部品に `min_height(24)` を渡す。それでも要件 8.2 か 2.3 を満たせなければ、止めて要件に戻す |
| 2 メニューの行の送り・文章の窓の字の大きさ | 5 つの鍵を 1 つずつ外して原因を探し、その鍵を持たない。要件 8.2 か 2.3 に当たるなら要件に戻す |
| 3 題の帯の高さ・中身の縁の線と余白・ページに使える高さ・見出しと注と行の実際の高さ（拡大率 100% と 150%） | `ScrollViewer` の見える高さを測り、「窓の中身の高さ − 32」に足りない分の全部を `CONTENT_LINE` に入れる（線のほかに、上流が枠に取られると書いている 1 画素も入る）。見出し 24・注 20・行 32 が違えば、その寸法も直す。要件・`layout.md`・試験の数も同じ値に直す（`CONTENT_LINE` は 2。見出し・注・行は見込みどおり） |
| 4 左の欄の項目の余白 | `pane_width` の 44 と、同じ 3 か所を直す |
| 5 題名・欄の字・単位の下端 | 1 画素を超えてずれたら、題名と単位の下に余白 1 を足す（足す。スイッチの行の題名には要らない） |
| 6 数の欄の左の余白 2 と、10 桁の入力の途中 | 詰まって見えたら余白を `8,2,6,1` にする。10 桁と消すボタンが 128 に入らなくなるので、`NUMBER_WIDTH` を 140 にし、要件 1.5 と「小さい部品の寸法」の説明も直す（この形にする） |
| 7 動かしている間の選択欄のちらつきと、一覧が閉じること | 動かしている間のちらつきは無い。一覧が開いている間の外からの変更は、「選択欄の作り直し」で扱う |
| 8 ボタンの余白で高さ 24 になるか | 記録だけ。この spec はボタンを使わない |
| 9 入／切の字がスイッチの右に出るか | `on_content`・`off_content` をやめ、スイッチの右に字を並べる |

今の値を字で出し、選択欄に候補の 4 つだけを持たせる形は採らない。一覧は開いたまま残るが、選ばずに閉じると古い値が保存されるのは同じで、部品の列も 36 広く要る。

### 完成後の確かめ（10.6・10.7）

`real-machine-check.md` に、2 ページの写しと次の結果を残す。

- 利用者が変えた大きさが、値を変えた後も戻らないこと。
- 選択欄で選んだとき、`setting_changed` がちょうど 1 行出ること。
- 知らせを出したときの Esc と Tab の順。
- 明るいテーマ・暗いテーマ・ハイコントラストの 4 つのテーマ。
- 「テキストのサイズ」225% と、画面の拡大率 100%・150%・200%。スクロールの棒が出ないかは 125% も見る。
- 作業域に収まらない組み合わせ（225% の字と、高い拡大率）で、窓の全体が作業域に入ること。大きさの変わり方が目に付くか。
- 拡大率の違う画面へ移した後の、窓の最小の大きさ。
- メニューの行の送りと、文章の窓の字の大きさを、寸法を当てる前と後で測った値。

## 実装の順

1. 束縛・小さい部品の寸法・最初の確かめ。ここで `metrics.rs` の数が決まる。
2. `metrics.rs`（メニューの行の寸法の移しを含む）と `hint` の欄。互いに待たない。
3. `rows.rs` と、設定の窓の並べ方。
4. 開くときの大きさと、作業域に収める処理。
5. 地図と、完成後の確かめ。

## 細かい決めと残る危険

要件に書かれていない所は、次のとおり決まっている。

- **A1**: 「テキストのサイズ」は、窓を開くときに 1 回だけ読む。開いている間に変わったら、字と高さはすぐ変わり、幅は開き直すまで変わらない。
- **A2**: 中身の幅の上限 560 は、外側の余白を含めて数える。窓の幅の 508 と同じ数え方で、題名の列は最大 292 になる。
- **A3**: 寸法の表には、使う寸法だけを置く。文字の欄の幅や下の端の行は、使う spec が名前を足す。
- **A4**: `hint` は整数の部品だけが読む。ほかの部品で要るようになった項目の spec が広げる。
- **A5**: 選択欄の作り直しは、値を書けなかった後と、書いた値への応えと外からの変更が 1 つの記述で届いたときに、1 回だけ見落とすことがある。後の場合に、その記述が届くまでに利用者が一覧を開き直していて、選ばずに閉じると、古い値が保存される。記述は 1 フレームごとに届くので、起こりにくいと見て受け入れる。この場合を作り直しに含めると、断られた値が元に戻るときと見分けられず、焦点を失う。見落としても、次に外から別の値に変わったときは作り直す。
- **A6**: 作業域に収まるかは、見えない縁を含む窓の矩形で判断する。見える部分だけがぎりぎり収まる窓も、縁の分だけ小さく開く。

残る危険:

- 新しく開いた窓の最初のドラッグで、選択欄の描き直しが 1.0〜2.2 秒止まることがある（最初の確かめで 16 回中 4 回）。スライダーも写した 2 回では、スライダーも同時に止まっていた。値は届き続ける。表示倍率の行を作る前と後のビルドを 150% の画面で比べたとき（新しい窓 8 つずつ、ドラッグ 16 回ずつ）は、どちらも止まらなかった。原因は分かっておらず、行の作りが関わるかも分からない。
- 拡大率の違う画面へ移すと、最小の大きさは 480×240 でなくなる。上流が、最小の大きさを、窓を開いた画面の画素の数で持ち続けるためである。200% で開いて 150% へ移すと最小は約 643×321 になり、638×288 で開いた窓は、移しただけでこの大きさまで広がる（高さは 33 増える）。150% で開いて 200% へ移すと、358×179 まで小さくできる。数は実機で測った値で、拡大率 100% の画素で書いた。移した後の最小の大きさは、要件 5.8 が範囲から外している。
