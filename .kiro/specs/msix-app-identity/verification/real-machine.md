# 実機の確かめ

## zip 版が変わらないこと（6.1）

2026-12-26 に、開発者の PC（Windows 10.0.26300・x64）で、コミット `91e70cb60` の `areka.exe`（dev ビルド・identity なし）を使って走らせた。期待する値は 1 つも変えていない。

| 試験 | 走らせ方 | 走った本数 | 結果 | 所要 |
|---|---|---|---|---|
| `smoke_boot_loop_exit` | `cargo test -p areka --test smoke_boot_loop_exit -- --ignored gui_ --test-threads=1` | 5 | 5 本とも通過 | 7 秒 |
| `startup_install_real_run` | `cargo test -p areka --test startup_install_real_run -- --ignored gui_ --test-threads=1` | 2 | 2 本とも通過 | 52 秒 |
| `reactor_real_run` | 環境変数 `AREKA_REACTOR_REAL_RUN=1` を置いて `cargo test -p areka --test reactor_real_run -- present_ absent_cycle --test-threads=1 --nocapture` | 10 | 10 本とも通過 | 352 秒 |

排他テストの机を取り、`tools/real-run.ps1` の帯を出して走らせた。`reactor_real_run` は、10 本とも子の areka の記録が出力に在り、本体が走っている。

### スタートメニューの項目

「スタートメニューに登録」の項目（`start-menu-entry`）は、まだ着地していない場合として扱った。`crates/` にスタートメニューの項目やショートカットを作るコードは無い。コードは足していない。

`design.md` の申し送りに書いた口 `areka_session::package::is_msix()` は、今のコードの名前（`crates/areka-session/src/package.rs`）と合っている。項目を足すときに、`start-menu-entry` がこの口を見て、MSIX 版では項目を出さない。
