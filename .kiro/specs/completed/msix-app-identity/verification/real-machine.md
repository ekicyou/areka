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

## MSIX 版（6.2）

- **日付と PC**: 2026-12-26、開発者の PC（Windows 10.0.26300・x64・PowerShell 7.7.1）。
- **測った物**: コミット `c0c5698d5` から `tools/package.ps1 -Arch x64 -Msix` で包んだ `areka-localdev-0.4.1-x64.msix`。
- **版を上げた物**: 0.4.1 の MSIX を展開し、マニフェストの版だけを `0.4.1.0` から `0.4.2.0` に替えて包み直した。中の exe は 0.4.1 と同じ。
- **入れ方**: `tools/msix-local.ps1` の `sign` と `install`。0.4.2 は、0.4.1 を外さずに上から入れた。
- **走らせ方**: 測りの台本を、開発者がスタートメニューから開いた端末で走らせた。「リセット」の後の起動とアンインストールだけは、エージェントが Claude Desktop の中の端末から走らせた。起動はどれも別名 `%LOCALAPPDATA%\Microsoft\WindowsApps\areka.exe` から行った。開発者の端末は、管理者の窓だったかもしれない（台本は記録していない）。

**止まる条件（M17・M11）には当たらなかった。** 仮の答えと違った行は無い。

### 要件 7.4 の 9 項目

| 項目 | 結果 |
|---|---|
| 別名から起こした areka と中継が identity を持つ | 持つ。どちらも `package_run` が `run="msix"` で、パッケージの名前が出た |
| `%LOCALAPPDATA%\areka` が有る PC と無い PC で同じ置き場 | 同じ。どちらも `user_data_layout` が `reason="package"` で、`…\Packages\areka.LocalDev_n827cc1x854pp\LocalState`。有るときは中身が変わらず、無いときは作られなかった。無い PC は、フォルダの名前を一時に変えて作り、戻した |
| WinUI のメニューが出て、案内が 1 つも出ない | メニューも設定の窓も出て、案内は出なかった（開発者が見た）。`reactor_runtime_check` は `outcome="skipped"` |
| Claude Desktop が別名のパスで中継を起こせる | 起こせる。Claude Desktop の記録に、0.4.2 の中継の `package_run` と、`initialize`・`tools/list` に答えた行が在る。このとき areka は動かしていない。Claude Desktop から動いている areka へつながることは測っていない。台本が別名から起こした 0.4.1 の中継は、動いている areka につながった |
| SHIORI の補助プロセスが起き、ゴーストが話す | 起きて話した。補助は入れ先の `areka-shiori-host.x86.exe` のまま動いた |
| ログに出た置き場が、エクスプローラーでも見える | 見える。`LocalState` に `ghost` と `profile` が在った（開発者が見た） |
| 版を上げた後も、記憶と Claude Desktop の設定が使える | 使える。上げる前と後で、`LocalState\ghost` のファイルの数・大きさ・いちばん新しい時刻が同じ。上げた後の起動は、ゴーストとバルーンを記憶から選び、同梱のゴーストを写し直さなかった。Claude Desktop は、0.4.1 より前に書いた設定のパスのまま、0.4.2 の中継を起こした |
| アンインストールで専用のフォルダが消える。「リセット」でも消えるか | アンインストールでは `Packages\areka.LocalDev_…` ごと消え、別名も消えた。「リセット」では `LocalState` がフォルダごと消えた |
| panic の知らせが、エクスプローラーで開いた `%TEMP%` に見える | 実際の panic は起こしていない。`%TEMP%` へ書いたファイルが外から見えることを、`measure.md` の M15 で確かめてある |

「リセット」は、「設定」の画面でなく `Reset-AppxPackage` で行った。

### 設計の表の「後」の行

| 番号 | 結果 | 仮の答えと比べて |
|---|---|---|
| M10 | マニフェストの依存だけで WinUI が起きた（`reactor_ready`）。案内は出ない | 同じ |
| M11 | 補助の exe は入れ先から起き、ゴーストが話した。写して起こす形は要らない | 同じ |
| M12 | 画面の名前は「アプリ実行エイリアス」（`measure.md` で確かめた） | 同じ |
| M14 | `--help` で入れ先の `README.txt` が開いた（開発者が見た）。終了コード 0 | 同じ |
| M16 | アンインストールでも「リセット」でも消える | 同じ |
| M17 | 版を上げた後も、記憶と 2 つの別名が使えた | 同じ |
| M18 | `emo2`（122 ファイル・約 7.6 MB）の写しは 149 ミリ秒と 172 ミリ秒。もう 1 つの同梱のゴースト `pasta-in-windows`（110 ファイル・約 6.0 MB）は測っていない | 同じ（1 秒より短い） |

### そのほか

| 見たこと | 結果 |
|---|---|
| `--install` に相対パスで `.nar` を渡す | 端末の今のフォルダから読み、`LocalState\ghost\claudia` に入った |
| `--option readonly` | 起動して終了コード 0。ログのファイルに何も書かれなかった |
| 入れ先のゴーストを直に指した起動 | `install_folder_refused` を残し、告知の道に入って終了コード 1。告知の窓は、試しのために抑えていたので見ていない |
| 同梱に無い `initial_install.nar` | `initial_install_ignored` は出ない（無いとき）。在るときは、`initial_install.nar` を入れた包みを作らなかったので測っていない。見送る判断は決定論の試験で確かめてあるが、本番の判定を渡す 1 行（`StartupInstall::new`）は、実機では確かめておらず、本文の試験（`main_package_order_tests.rs`）で固定した |
| 入れ先のフォルダ | 0.4.1 の最初の起動の前と、手で起こした最後の起動の後で、ファイルの数・大きさ・いちばん新しい時刻が同じ |
| スタートメニュー | パッケージの項目は `areka` の 1 つだけ。中継の項目は出ない。`Get-StartApps` で見た。項目からの起動は試していない |
| 切っていた中継の別名 | 入れ直した後、2 つともオンだった |

「リセット」の直後は、Windows がパッケージを登録し直す。その間の約 1 秒、`Get-AppxPackage` はパッケージを返さない。

### 片付け

手元用のパッケージは外した。証明書は `clean-cert` で今の利用者の置き場から消した。この PC の信頼（`LocalMachine\TrustedPeople`）の分は、開発者が管理者の窓で `certutil -delstore` を打って消す。

## 結果を文と設計に反映した所（6.3）

| 結果の行 | 直した所 |
|---|---|
| 6.1 `smoke_boot_loop_exit` | 直しなし |
| 6.1 `startup_install_real_run` | 直しなし |
| 6.1 `reactor_real_run` | 直しなし |
| 6.1 スタートメニューの項目 | 直しなし |
| 7.4 別名から起こした areka と中継の identity | 直しなし |
| 7.4 `%LOCALAPPDATA%\areka` の有無と置き場 | 直しなし |
| 7.4 WinUI のメニューと案内 | 直しなし |
| 7.4 Claude Desktop が中継を起こせるか | 直しなし |
| 7.4 SHIORI の補助プロセス | 直しなし |
| 7.4 ログの置き場がエクスプローラーで見えるか | 直しなし |
| 7.4 版を上げた後の記憶と設定 | 直しなし |
| 7.4 アンインストールと「リセット」 | `book/src/install.md`・`book/src/usage-folders.md`・`dist/README.txt` に「リセット」でも消えると足した。`design.md` の UserGuide の表と M16 |
| 7.4 panic の知らせ | 直しなし |
| M10 | 直しなし |
| M11 | 直しなし |
| M12 | `design.md` の BridgeCommand の節と M12。画面の名前は同じなので、help の文と試験は直しなし |
| M14 | 直しなし |
| M16 | 7.4 の「アンインストールと「リセット」」と同じ |
| M17 | `design.md` の M17 と「残るリスク」 |
| M18 | `design.md` の M18・切替の写しの節・議論で決めたことの 3。1 秒より短いので、背景に出す直しは無い |
| `--install` の相対パス | 直しなし |
| `--option readonly` | 直しなし |
| 入れ先のゴーストを直に指した起動 | 直しなし |
| 同梱に無い `initial_install.nar` | `crates/areka/src/main_package_order_tests.rs` に、判定を渡す行を固定する試験を足した |
| 入れ先のフォルダ | 直しなし |
| スタートメニュー | 直しなし |
| 切っていた中継の別名 | 直しなし |
| 「リセット」の直後の約 1 秒 | 直しなし |

`design.md` は、このほかに冒頭の Overview、測りの表の前の説明、M2・M6・M9 の行（`measure.md` の結果）も直した。本番のコードの直しは無い。
