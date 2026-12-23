---
inclusion: fileMatch
fileMatchPattern: '**/*.rs'
updated_at: 2026-12-23
---

# Logging Guidelines (tracing)

このプロジェクトでは `tracing` クレートを使用した構造化ロギングを採用しています。

## 依存関係

```toml
# ライブラリクレート全般（wintf, dola, areka-parsers, areka-shiori-* 等）
tracing = { workspace = true }

# アプリケーション（areka, areka-mcp-bridge, areka-impl-watch, real-run-kit の実行体, examples）
tracing-subscriber = { workspace = true }  # env-filter feature有効
```

## ログレベル選択基準

| レベル | 用途 | 例 |
| -------- | ------ | ----- |
| `error!` | 致命的エラー、回復不能な失敗 | COM API失敗、リソース作成失敗 |
| `warn!` | 回復可能なエラー、警告、非推奨の使用 | 無効なパラメーター、フォールバック発生 |
| `info!` | ライフサイクルイベント | 初期化完了、終了、ディスプレイ構成変更 |
| `debug!` | 開発者向け詳細情報 | エンティティ作成、コマンド実行、状態変更 |
| `trace!` | 高頻度イベント、詳細トレース | WMメッセージ、フレームごとの処理、描画詳細 |

## 構造化フィールドの規約

よく使用するフィールド名を統一：

```rust
// Entity識別子
debug!(entity = %entity_name, "message");
debug!(entity = ?entity, "message");  // Entity IDのDebug出力

// ウィンドウハンドル（16進数）
trace!(hwnd = format!("0x{:X}", hwnd.0), "message");

// フレーム番号
trace!(frame = frame_count.0, "message");

// エラー詳細
error!(error = ?e, "operation failed");
error!(error = %e, hresult = format!("0x{:08X}", e.code().0), "COM error");

// サイズ・座標
debug!(width = width, height = height, "size");
debug!(x = pos.x, y = pos.y, "position");
```

## 書式パターン

### スコーププレフィックス

ログメッセージには、コンポーネント名または関数名ベースのスコープ文字列を含める：

```rust
info!("[GraphicsCore] Initialization completed");
debug!(entity = %name, "[init_window_graphics] WindowGraphics created");
info!("[ClipDemo] Creating DComp clip windows");
```

- フレームワーク内部は関数名ベースのプレフィックスを優先する
- サンプルやアプリケーション層はコンポーネント名ベースのプレフィックスでもよい
- 同一モジュール内で両形式を混在させるより、ファイル単位で一貫させる

### 構造化フィールド優先

文字列補間より構造化フィールドを優先：

```rust
// Good: 構造化フィールド
debug!(
    entity = %entity_name,
    width = width,
    height = height,
    "[deferred_surface_creation] Creating Surface"
);

// Avoid: 文字列補間
debug!("[deferred_surface_creation] Creating Surface for Entity={}, size={}x{}", entity_name, width, height);
```

## Subscriber初期化（アプリケーション側）

```rust
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

fn main() {
    // RUST_LOG環境変数対応、未設定時はinfoレベル（フィルタは標準出力の層にだけ掛ける）
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        ))
        .init();
}
```

areka は `log_history::init()`（`crates/areka-session/src/log_history.rs`）がこれに履歴の層（`get_log` が読む・`RUST_LOG` と独立）を `.with(...)` で足す。
同じ `init()` がログのファイルの層（`crates/areka-session/src/log_file.rs`）も足す。

- 書く場所は `<記憶の置き場>\logs\areka-YYYY-MM-DD.log`。1 日 1 ファイルで、日付は現地の時刻で決める。
- 絞り込みは標準出力の層と同じ（`RUST_LOG`、未設定なら `info`）。
- 残す日数は App の範囲の記憶 `areka.log.keepdays`（1〜9999999999、既定 7）。期限の切れたファイルは、起動のときと日付が変わったときに消す。
- `--option readonly`・`--help`・`--offline-dump` の起動はファイルに書かない。`init_with_layer` で据えるテストも書かない。
- ファイルに書き始めるのは `main` が `log_file::start()` を呼んだ時点で、それより前の記録は溜めておいてから書く。
- 層の中と、ログのファイルの錠を持つ間は、ログを出さない（同じ層へ入り直して固まる）。

積みは全体を包む購読者 `Marked` が持ち、層の中にいる間はスレッドの印（`log_history::inside_layers()`）が立つ。本体の panic の受け手（`crates/areka/src/panic_report.rs`）は印が立っていれば `error!` を出さず知らせのファイルだけ書いて前の受け手へ進む（同じ層へ入り直して固まらないため）。全体の既定の受け手は `init()` で据え、`Marked` を通らない受け手を据えない。

## 環境変数によるフィルタリング

```powershell
# infoレベル以上
$env:RUST_LOG="info"; cargo run -p areka

# debugレベルも表示
$env:RUST_LOG="debug"; cargo run -p wintf --example clip_demo

# wintfクレートのみtrace
$env:RUST_LOG="wintf=trace"; cargo run -p wintf --example taffy_flex_demo

# 特定モジュールのみ
$env:RUST_LOG="wintf::ecs::graphics=debug"; cargo run -p wintf --example tooltip_demo
```

## ライブラリ vs アプリケーション

- **ライブラリ（wintf, dola）**: `tracing`マクロでログを発行するのみ。Subscriber初期化は行わない。
- **アプリケーション（areka, examples）**: `tracing-subscriber`を使用してSubscriberを初期化し、`RUST_LOG` で出力を制御する。

これにより、ライブラリ使用時にSubscriber未設定であればログ出力はゼロコストとなる。

- **テストでログを捕捉するときは `log-capture-kit` を通す**（`tracing::subscriber::with_default` を直に呼ぶと `crates/log-capture-kit/tests/with_default_guard_test.rs` が赤にする。捕捉窓は対照イベントを要求し、「出ていない」の主張が捕捉 0 件のまま静かに緑にならない＝structure.md の log-capture-kit 節）

Document logging patterns, not every call site.
