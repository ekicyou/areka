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

## 3. 2 つの中継の比べ

`areka.exe --mcp-bridge` と `areka-mcp-bridge.exe` を、1 と同じコマンドで建て直して比べた。時間とメモリはどれも線の**内**なので、設定例と MSIX の直しへ進む。

| 項目 | 値 |
|---|---|
| 日付 | 2026-12-27 |
| 建てたコミット | `cecff5107` |
| 測ったコマンド | `pwsh -NoProfile -File .kiro/specs/msix-single-application/verification/measure.ps1 -Mode compare`（終了コード 0） |
| 測った場面 | ほかのセッションを止めた机で、2 つを交互に 8 回ずつ起こした。areka には、つながない |

大きさ（バイト）:

| exe | 変える前 | 変えた後 | 差 |
|---|---|---|---|
| `areka.exe` | 21,075,968 | 22,561,280 | +1,485,312（約 1.4 MB・7.0 %） |
| `areka-mcp-bridge.exe` | 3,337,216 | 3,285,504 | -51,712 |

時間とメモリ（1 MB = 1024 × 1024 バイト。中央値は、初回を除く 7 回の値。差は、丸める前の値から出した）:

| 測った物 | `areka.exe` 初回 | 中継 初回 | `areka.exe` 中央値 | 中継 中央値 | 中央値の差 | 線 |
|---|---|---|---|---|---|---|
| 起動から最初の応答まで（ミリ秒） | 352.57 | 332.49 | 318.32 | 311.33 | 6.99 | 1000 以上 |
| 専用メモリ（MB） | 2.48 | 1.23 | 2.44 | 1.18 | 1.27 | 30 以上 |
| 使用中のメモリ（MB） | 12.87 | 6.54 | 11.96 | 6.04 | 5.92 | 30 以上 |

表の「中継」は `areka-mcp-bridge.exe` を指す。時間には、areka を探す接続の待ち（300 ミリ秒）が 2 つとも同じだけ入る。

## 4. 入れ直した MSIX（Claude Desktop なしで見られる項目）

設定例と MSIX を直した後の作業木から包み直し、入れ替えて確かめた。4 項目とも、期待どおりだった。

| 項目 | 値 |
|---|---|
| 日付 | 2026-12-27 |
| 包んだコミット | `bbd5065fe` |
| 包んだコマンド | `pwsh -NoProfile -File tools/package.ps1 -Arch x64 -Msix` |
| 入れた物 | `areka.LocalDev_0.4.1.0_x64__n827cc1x854pp`（`tools/msix-local.ps1` の `sign` と `install`） |
| 画面を出す確かめ | 排他テストの机を取り、`tools/real-run.ps1` の帯を出して走らせた |

| 見た物 | 結果 |
|---|---|
| スタートメニュー | パッケージの項目は `areka` の 1 つだけ（`Get-StartApps`）。マニフェストのアプリケーションも、別名も、`areka.exe` の 1 つだけ。入れ先に `areka-mcp-bridge.exe` は無い |
| 登録のページの設定例 | `command` が別名 `…\Microsoft\WindowsApps\areka.exe` の絶対パス、`args` が `["--mcp-bridge"]` |
| 別名を切ったとき | 「設定」の「アプリ実行エイリアス」で `areka` を切ると、別名のファイルが消えた。ページの設定例は変わらず、「Windows の「設定」で「アプリ実行エイリアス」を開き、`areka.exe` を有効にしてください。」の 1 文だけが増えた。areka のログには `WARN` の `event="bridge_alias_missing"` が残った。オンに戻すと、ページは切る前と同じになった |
| 標準入出力をつながない起動 | 同じコミットのリリース版の `areka.exe`（22,691,840 バイト）を `Start-Process -ArgumentList '--mcp-bridge'` で起こした。窓は出ず、終了コード 0 で終わった |

ほかに分かったこと:

- 入れ直した後も、`measure.ps1 -Mode alias` は `PASS`。
- 別名で起こした中継は、動いている MSIX 版の areka につながり、`get_active_ghost_list` に「えも？？」と答えた。中継がもう 1 つ動いていても同じだった。
- 中継から `\-` を送って areka を終わらせても、中継は動き続けた。標準入力を閉じると、終了コード 0 で終わった。
- 中継の控えの置き場は `…\Packages\areka.LocalDev_n827cc1x854pp\LocalState\profile\areka\mcp-bridge`。

## 5. WACK

署名した x64 の MSIX（4 と同じ物）を、開発者が管理者の窓で掛けた。全体は `PASS` で、24 項目のうち `PASS` でないのは 1 つ。

| 項目 | 値 |
|---|---|
| 日付 | 2026-12-27 |
| 掛けたコマンド | `pwsh -NoProfile -File tools/msix-local.ps1 wack -Path target/msix-local/signed/areka-localdev-0.4.1-x64.msix`（実際は絶対パス） |
| WACK の版 | 10.0.28000.3231 |

2026-12-25 に `PASS` でなかった 3 項目との比べ:

| 項目の名前 | 2026-12-25（版 0.4.0） | 今回 |
|---|---|---|
| アプリケーション数 | `FAIL`（任意） | `PASS` |
| ブロック済みの実行可能ファイル | `FAIL`（任意） | `FAIL`（任意）。`areka.exe`・`pasta.dll` にプロセスを起こす機能や `cmd.exe` などの文字が在り、同梱のゴーストの台本に `REG` の文字が在る |
| DPIAwarenessValidation | `WARNING` | `PASS` |

新しく `PASS` でなくなった項目は 0。

## 6. Claude Desktop からの利用

`claude_desktop_config.json` の `areka` の項目を、登録のページの設定例と同じ値（別名の絶対パスと `["--mcp-bridge"]`）に替え、開発者が Claude Desktop を起動し直して確かめた。確かめの後、元の値に戻した。4 と同じ MSIX で、どれも期待どおりだった。

| 見た物 | 結果 |
|---|---|
| ツールの利用（2026-12-27） | Claude Desktop が入れ先の `areka.exe --mcp-bridge` を起こした。areka が居ない間の `get_active_ghost_list` は「見つからない」のエラー。areka を起動すると、Claude Desktop を起動し直さなくても、`get_active_ghost_list` に「えも？？」が返り、`sakurascript` に `OK` が返った |
| areka の起動と終了 | 中継が 2 つ動いている間に areka を起動でき、ゴーストが出た。「窓際のぱすたさん」に切り替え、開発者がメニューの「すべて終了」を選ぶと、areka だけが終わり、中継は 2 つともプロセス ID が変わらず残った。もう一度起動すると、前回と同じ「窓際のぱすたさん」が出て、名前を取れた（この呼び出しに答えたのは、Claude が起こし直した中継。表の下の段落を参照） |
| 同じ中継がつながり直すか | つながり直す。ツールを使った後で areka を終わらせて起動し、また呼ぶと、プロセス ID が同じ中継から新しい areka のゴーストの名前を取れた |
| タスク マネージャーでの見分け | マニュアルの手順どおりに「プロセス」の画面で「コマンド ライン」を出すと、`areka` の下に、何も付かない `areka.exe`（ゴーストの居る areka）、`areka-shiori-host.x86.exe`、`"--mcp-bridge"` の付いた `areka.exe` 2 行（中継）が並び、見分けられた |
| 控えの場所 | `…\Packages\areka.LocalDev_n827cc1x854pp\LocalState\profile\areka\mcp-bridge` に `server-info.json` と `tools.json` ができた |

Claude Code のセッションでは、ツールがエラーを返した後、次の呼び出しに答えるまでの間に、Claude の側が中継を閉じて起こし直した（2 回とも。1 回目はエラーの約 1 秒後、2 回目は次の呼び出しのとき）。中継の記録は `finished quit=Closed` で、標準入力が閉じて正しく終わっている。areka の居ない間に 1 度呼ぶと中継のプロセス ID が変わるのは、このためである。

## 7. 片付け

2026-12-27 に、Claude Desktop の設定を戻して起動し直し、中継が元の `areka-mcp-bridge.exe` に戻ったのを確かめてから片付けた。

| 物 | 結果 |
|---|---|
| 手元用のパッケージ | `tools/msix-local.ps1 remove` で外した。`Get-AppxPackage *areka*` は 0 個。別名の `areka.exe` も、パッケージのデータのフォルダも残っていない |
| 証明書 | `tools/msix-local.ps1 clean-cert` で個人のストアから消した。`LocalMachine\TrustedPeople` の信頼は、開発者が管理者の窓で `certutil -delstore` を打って外した。どのストアにも `areka-localdev` は残っていない |

## 着地の知らせの下書き

`/kiro-complete` でマージした後、着地したコミットを書き入れて、Claude Code のセッション「areka MSIX化・ストア公開・リリース自動化」へ送る。

> `msix-single-application` が `main` に着地しました。
>
> - 着地したコミット: （着地の後に書き入れる）
> - areka の版: 0.4.1（次に出す版は 0.4.2）
> - WACK の「アプリケーション数」: `PASS`（2026-12-27・x64 の手元用の MSIX・全体も `PASS`）
