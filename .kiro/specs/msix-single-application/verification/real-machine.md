# 実機の確かめの記録

`areka.exe` が中継を兼ねる変更について、実機と実ビルドで確かめた結果を記録する。

## 1. 変える前の exe の大きさ

ソースを変える前に建てた値である。変えた後は同じコマンドで建てて、この値と比べる。

| 項目 | 値 |
|---|---|
| 日付 | 2026-12-27 |
| コミット（`git rev-parse HEAD`） | `08657329b16e6864fdc1a722a30bc0817997ef62` |
| コマンド | `cargo build --locked --release -p areka -p areka-mcp-bridge` |
| `rustc -V` | `rustc 1.101.0 (4fe83d837 2026-12-22)` |
| `target/release/areka.exe` | 21,075,968 バイト |
| `target/release/areka-mcp-bridge.exe` | 3,337,216 バイト |
