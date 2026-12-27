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

## 2. 別名の `areka.exe` の標準入出力

マニフェストを変える前の MSIX（アプリケーションが 2 つの形）を入れ、別名の `areka.exe` を `--mcp-bridge` 付きで起こした。結果は**合格**である。

| 項目 | 値 |
|---|---|
| 日付 | 2026-12-27 |
| 包んだコミット | `cecff5107` |
| 包んだコマンド | `pwsh -NoProfile -File tools/package.ps1 -Arch x64 -Msix` |
| 入れた物 | `areka.LocalDev_0.4.1.0_x64__n827cc1x854pp`（`tools/msix-local.ps1` の `sign` と `install`） |
| 測ったコマンド | `pwsh -NoProfile -File .kiro/specs/msix-single-application/verification/measure.ps1 -Mode alias`（終了コード 0） |

| 見た物 | 結果 |
|---|---|
| 標準出力 | 応答の 1 行だけ。`{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"Server not available: AREKA_MCP_PORT=0 (areka does not listen)"}}` |
| 終了コード | 0 |
| 標準エラーの記録 | `event="package_run" run="msix" package="areka.LocalDev_0.4.1.0_x64__n827cc1x854pp"` の 1 件 |

番号を `0` にして areka を探さずに起こしたので、応答はエラーの形で正しい。動いている areka へつながることは、ここでは見ていない。
