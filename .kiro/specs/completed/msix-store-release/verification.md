# 検証の記録: msix-store-release

## 1. プライバシーポリシーに書いた動きと根拠

`book/src/privacy.md` に書いた areka の動きと、根拠のコードか文書を並べる。日本語の節と英語の節は同じ中身なので、行は 1 つにまとめる。`crates/` の後の名前は、ファイルの中の関数か定数である。

### 1.1 Windows の通知

根拠は、着地した `msix-notification-listener`（PR #815・コミット `14db0952b`）のコードと文書である。`crates/areka/src/os_notification/` は「`os_notification/`」と書く。「実機」は 2.9 の走り、「通知の実機」は `.kiro/specs/completed/msix-notification-listener/verification/real-machine-msix.md` を指す。

| 番号 | 書いた動き | 根拠 |
|---|---|---|
| N1 | 0.4.2 から、ほかのアプリの通知を読み、動いているゴーストに渡す。目的はゴーストの反応 | `os_notification/mod.rs` の `handle_deliveries`、`book/src/usage-menu.md`「通知を受け取る」。能力の宣言は `dist/msix/AppxManifest.template.xml` の `userNotificationListener` |
| N2 | 「通知を受け取る」を選ぶまで読まない | `os_notification/mod.rs` の `read_choice`（保存した選択が無ければ切れている）・`toggle`、`os_notification/watcher.rs` の `follow`（受け取ると選び、許可が在る間だけ拾う） |
| N3 | 選んだときに、Windows が許可を求めることがある | `os_notification/watcher.rs` の `turn_on`（まだ決まっていないときだけ尋ねる）、`book/src/usage-menu.md`「Windows の許可」。実機では初めから許可されていて、求めは出なかった |
| N4 | 読むのは、送り元のアプリの名前・題・本文。動いている全部のゴーストに渡す | `os_notification/event.rs` の `references`、`os_notification/mod.rs` の `handle_deliveries`（`send_get_to_all`）。起動・終了・切り替えの途中のゴーストと、交代モードで隠れて順番を待つゴーストには届かない（`book/src/usage-menu.md`「届かない通知」）。ポリシーは、渡す範囲を広いほうに書いている |
| N5 | ファイルに保存せず、ネットワークへ送らない | `os_notification/` に、ファイルへ書く所と通信する所は無い。保存するのは選択だけ（`os_notification/mod.rs` の `save_choice`）。`book/src/authors.md`「通知の中身の扱い」 |
| N6 | もう一度選ぶと外れる | `os_notification/mod.rs` の `toggle`、`os_notification/watcher.rs` の `stop`、通知の実機 |
| N7 | Windows の設定の「プライバシーとセキュリティ」で許可を取り消せる | `book/src/usage-menu.md`「Windows の許可」（変えると 1 分以内に止まる）、`os_notification/windows_port.rs` の `SETTINGS_URI`、通知の実機 |
| N8 | ゴーストのプログラムが保存・送信することを防げない | `book/src/authors.md`「通知の中身の扱い」の表、1.3 の E13 |
| N9 | すぐに返す台詞は記録で省かれる | `crates/areka-kanade/src/schedule/script_log.rs` の `OMITTED_SCRIPT`、`crates/areka-kanade/src/private_event.rs` の `is_private`・`loggable`。実機の記録でも、台詞は決まった文に替わっていた |
| N10 | 選択肢の文字・別のきっかけの台詞・開く URL・記録に残すよう頼む文などに使ったときと、内容を受け取った別のゴーストが話したときは、記録に残ることがある。`RUST_LOG` で詳しくすると残る物が増える | `book/src/trouble.md`「人に渡す前に」、`book/src/authors.md`「通知の中身の扱い」、通知の spec の `verification/handover.md` の A の 3 の (5) |
| N11 | AI のアプリに、バルーンの絵・利用者が選んだ選択肢・記録を通じて渡ることがある | `crates/areka/src/mcp/dump_balloon.rs` の `answer`（最後に描いたバルーンの背景と文字を絵で返す）、`crates/areka/src/mcp/wait_user_response.rs` の `handle`、`crates/areka/src/mcp/get_log.rs` の `answer`、`book/src/authors.md`「通知の中身の扱い」。記録で省く台詞も、バルーンには出る（実機の画面の写し） |

### 1.2 PC に残る情報

| 番号 | 書いた動き | 根拠 |
|---|---|---|
| L1 | 記憶の中身は、前回のゴースト・位置と大きさ・設定の値など。消すまで残る | `book/src/usage-folders.md`「記憶の場所」「記憶を消す」、`crates/areka-sylphya/src/keytable.rs`（`areka.last.ghost`・`areka.window.scope(*).x`・`areka.scaling.shell` など） |
| L2 | 記録の中身は、台詞・選んだ選択肢の文字・フォルダとファイルの場所・URL・メールのリンクの宛先と文・ゴーストのプログラムが頼んだ文など | `book/src/trouble.md`「人に渡す前に」、`crates/areka-kanade/src/schedule/script_log.rs` の `emit`、`crates/areka-kanade/src/schedule/steady.rs` の `choice_accepted`、`crates/areka-session/src/readme/opener.rs` の `execute`（OS へ渡す行き先を欄 `destination` に書く。メールのリンクは、`resolve` が作った `mailto:` の綴りがそのまま入る）、`crates/areka-update/src/lib.rs` の `walk` |
| L3 | 記録は、何も設定しなければ今日を含めて 7 日分。古いファイルを消すのは、起動したときと、動いている間に日付が変わったときだけ。起動しなければ残り、`--option readonly` の起動でも消さない | `crates/areka-session/src/log_file/retention.rs` の `DEFAULT_KEEP_DAYS`・`is_expired`・`prune`。`prune` を呼ぶ印を立てるのは、`crates/areka-session/src/log_file.rs` の `start_on`（起動のとき。読み取りだけの起動では、その前に戻る）と `append_with`（日付が変わった後の最初の記録）の 2 か所だけ。`book/src/trouble.md`「記録のファイル」「残す日数」 |
| L4 | 日数は「設定…」の「記録を残す日数」で変えられる。「設定…」の窓は、Windows App Runtime が入っている PC で開く | `book/src/trouble.md`「残す日数」、`doc/settings-map.md` の P29、`book/src/usage-menu.md`「設定の窓」「Windows App Runtime が無いとき」 |
| L5 | エラーの知らせは、版・日時・エラーの文などを `%TEMP%` の `areka-panic-` で始まるファイルに書く。areka は消さない | `crates/areka/src/panic_report.rs` の `install`・`format_header`・`write_report`。このファイルを消すコードは無い |
| L6 | 取り寄せたファイルは `%TEMP%\areka\download\` に置き、インストールの後に消す。消せなかった物は、7 日を過ぎた後の次の取り寄せで消す | `crates/areka/src/install/fetch_url.rs` の `download_dir`・`sweep_old`・`KEEP`、`book/src/authors.md`（`%TEMP%\areka\download\` の説明） |
| L7 | zip 版の場所は `areka.exe` のあるフォルダ。フォルダを消すと一緒に消える | `crates/areka-user-data/src/establish.rs` の `probe`・`establish`、`book/src/install.md`「zip の areka を外す」 |
| L8 | winget 版と、書き込めないフォルダの zip 版は `%LOCALAPPDATA%\areka\`。外しても残る | 同じ `probe`（winget の控えと、書けるかの確かめ）、`book/src/usage-folders.md`「利用者ごとの置き場」、`book/src/install.md`「外した後に残る物」 |
| L9 | ストア版はパッケージの `LocalState`。アンインストールか「リセット」で消える | `crates/areka-user-data/src/package.rs` の `package_data_dir`、`.kiro/specs/completed/msix-app-identity/verification/real-machine.md` の表（実機でフォルダごと消えた） |
| L10 | areka の記憶は `profile\areka\`、記録はその中の `logs\` | `crates/areka-user-data/src/lib.rs` の `app_profile_dir`、`crates/areka-session/src/log_file.rs` の `LOGS_DIR`・`open` |
| L11 | ゴースト・シェル・バルーンごとの記憶は、それぞれのフォルダの中の `profile\areka\` | `book/src/usage-folders.md`「記憶の場所」の表 |
| L12 | 足した置き場と、`AREKA_USER_ROOT`・`AREKA_PROFILE_DIR` のフォルダの中の物は、外した後も残る | `book/src/install.md`「外した後に残る物」「Microsoft Store から入れた areka を外すとき」、`crates/areka-user-data/src/lib.rs` の `USER_ROOT_ENV`・`PROFILE_DIR_ENV`。areka に外すときの処理は無く、消えるのは入れ方の仕組みが消すフォルダだけ |
| L13 | `%TEMP%` の物は、外しただけでは消えない | `%TEMP%` は L7〜L9 のフォルダの外に在る。MSIX 版でも本物の `%TEMP%` に書かれる（`.kiro/specs/completed/msix-app-identity/verification/measure.md` の M15） |
| L14 | 「すべて終了」で終わらせてから、`logs` か `profile\areka` を消す。areka の記憶のフォルダを消すと記録も消える | `book/src/usage-folders.md`「記憶を消す」。`logs` は次の起動で作り直される（`crates/areka-session/src/log_file.rs` の `open`） |
| L15 | ゴーストのプログラムが書いたファイルは、この手順では消えない。中身と場所は作者が決める | `book/src/usage-folders.md`「記憶を消す」、`book/src/options.md`「それでも書かれる物」 |
| L16 | `--option readonly` で、記憶と記録を書かない | `crates/areka-session/src/readonly.rs` の `engage`、`crates/areka-session/src/log_file.rs` の `start`、`book/src/options.md`「何も書かずに起動する」 |
| L17 | areka は暗号化しない | 書き手は `crates/areka-session/src/log_file.rs` の `open` と `crates/areka-sylphya` の SQLite で、暗号化のコードは無い |
| L18 | `%LOCALAPPDATA%` と `%TEMP%` の物は、同じアカウントの利用者と管理者が読める | 2026-12-28 に Windows 11 Pro 10.0.26300 で `Get-Acl` を読んだ。`%LOCALAPPDATA%\areka`・その中の `logs`・`%TEMP%`・別のパッケージの `LocalState` の許可は、SYSTEM・Administrators・本人（`LocalState` はほかにそのパッケージ自身）だけだった。areka は許可を付け替えない |
| L19 | zip を展開したフォルダと利用者が決めたフォルダは、場所によってはほかの利用者も読める | 同じ日の `Get-Acl` で、`C:\` の直下から引き継がれる許可に `BUILTIN\Users` の読み取りが在った。areka は許可を付け替えない |
| L20 | 同じアカウントで動くプログラムと、ゴーストのプログラムも読める | L18 の許可は利用者ごとで、プログラムごとではない。ゴーストのプログラムの権限は E13 |
| L21 | 中継の控え（areka の版などの情報とツールの一覧）は、areka の記憶の中の `mcp-bridge\` に入る。中継を `areka.exe` の無いフォルダに置いたときは `%LOCALAPPDATA%\areka\mcp-bridge\`、Microsoft Store 版の Claude Desktop では `Claude_…\LocalCache\Local\areka\` に入ることがある。この 2 つは外しても残る | `crates/areka-mcp-bridge/src/cache.rs` の `save_server_info`・`save_tools`、`crates/areka-mcp-bridge/src/config.rs` の `CACHE_DIR_NAME`、`book/src/claude-desktop.md`「控えのファイル」「Microsoft Store 版の Claude Desktop」。どちらの場所も L7〜L9 のフォルダの外に在る |
| L22 | winget で 0.0.2 から上げ直して使っていたときは、0.0.2 が書いた記憶が `WinGet\Packages` の中に残る | `book/src/install.md`「外した後に残る物」の表・「0.0.2 から上げ直す方へ」 |

### 1.3 外へ出る情報

| 番号 | 書いた動き | 根拠 |
|---|---|---|
| E1 | 記録や利用の統計を開発者へ送る働きは無い | 1.4 の調べ、`book/src/trouble.md`「人に渡す前に」、`doc/settings-map.md` の P25（利用の統計は「無い」） |
| E2 | 情報が渡る場面は 5 つ | 1.4 の調べ |
| E3 | ネットワーク更新と URL からのインストールで、URL・areka の版・接続元の IP アドレスが伝わる | `crates/areka-update/src/winhttp.rs` の `USER_AGENT`・`get`、`crates/areka-update/src/lib.rs` の `walk`（定義ファイルと、手元と違うファイルの URL を取る）、`crates/areka/src/install/fetch_url.rs` の `download`。IP アドレスは、HTTP の接続で相手に必ず伝わる |
| E4 | 利用者の名前や記録を付け足さない | 同じ `get`（GET だけで、追加のヘッダ・参照元・本文を渡さない） |
| E5 | 更新はメニューと台本から始まる。台本からは、確かめる画面なしに始まる | `crates/areka/src/update/mod.rs` の `UpdateReason`、`crates/areka/src/update/desk.rs` の `hand_over`、`doc/impact-tiers.md`「段ごとの扱い」（中と高は尋ねない） |
| E6 | 台本が指す URL からの取り寄せは、確かめる画面なしに始まる。利用条件のファイルが在るときだけ、入れる前に画面が出て、断れる | `crates/areka/src/install/install_cue.rs`、`crates/areka/src/install/desk.rs` の `queue_fetch`、`crates/areka/src/install/procedure.rs` の `terms_step` |
| E7 | `--option readonly` で、更新も URL からのインストールも始まらない | `crates/areka/src/update/readonly_refusal.rs`、`crates/areka/src/install/install_cue.rs`（読み取りだけの走りでは断る）、`book/src/options.md`「何も書かずに起動する」 |
| E8 | リンク・メール・ファイルを Windows の既定のアプリで開く。台本は、PC の中のプログラムも起動できる。台本からは確かめる画面なしに開いて起動し、止める設定は無い | `crates/areka-session/src/readme/destination.rs` の `classify`・`classify_link`（`\![open,file,…]` は `Target::Program` になる）、`crates/areka-session/src/readme/opener.rs` の `execute`・`resolve`（`Target::Program` は、環境変数を展開し、在るファイルか、名前だけなら OS のパス探索に任せて、「開く」で OS へ渡す。権限は下げない）、`crates/areka-session/src/readme/os_port.rs` の `shell_execute`、`doc/impact-tiers.md`「段ごとの扱い」。利用者が押すリンクは `book/src/usage-menu.md` の説明書の窓、案内の画面は `crates/areka/src/menu/runtime_guide.rs` の `run_guide`（「はい」のときだけ Microsoft のダウンロードのページを開く）。設定の全項目は `doc/settings-map.md` の 7.2 |
| E9 | つなぐ先の URL と台本は作者が決め、受け取った情報を URL に含められる | `crates/areka/src/update/worker.rs` の `HOMEURL`（更新先はゴーストのプログラムに尋ねる）、`crates/areka/src/install/judge.rs` の `script_request`、`crates/areka-session/src/readme/destination.rs` の `classify` の `browser`・`mailer`（書かれた文字のまま渡す） |
| E10 | `http://` の URL では、通信が暗号化されない | `crates/areka-update/src/winhttp.rs` の `get`（`http` では `WINHTTP_FLAG_SECURE` を付けない）、`crates/areka/src/install/judge.rs` の `is_http`（どちらの URL も受ける） |
| E11 | AI のアプリに、ゴーストの名前と状態・キャラクターとバルーンの絵・記録・選択肢とマウスの操作・設定の値などが渡る | `crates/areka-mcp/src/tools/` の `get_active_ghost_list`・`get_status`・`dump_surface`・`dump_balloon`・`get_log`・`wait_user_response`・`get_property`、`book/src/claude-desktop.md`「つなぐ先と控え」 |
| E12 | 待ち受けは設定なしで始まり、パスワードなどの確かめは無く、同じ PC のプログラムならつなげる。ほかの PC からはつなげない。`AREKA_MCP_PORT` の `0` か `--sstp-listen none` で受け付けない | `crates/areka/src/main.rs` の `main`（いつも `start_mcp` を呼ぶ）、`crates/areka-mcp/src/port.rs` の `DEFAULT_PORTS`・`candidates_from_env_value`、`crates/areka-mcp/src/server.rs` の `start`（`127.0.0.1` だけに束ねる）、`crates/areka-mcp/src/gate.rs` の `check`（`Origin` と `Host` だけを見る）、`crates/areka-mcp-bridge/src/http.rs` の `post_message`（「areka は無状態で認証も無い」）、`crates/areka/src/cli/listen.rs` の `ListenPlan`・`ports_to_try`（`--sstp-listen` に番号が在れば、`AREKA_MCP_PORT` の候補を使わない）、`book/src/options.md`「待ち受け先を決める」 |
| E13 | ゴーストのプログラムは、利用者のアカウントの権限で動く | `crates/areka-shiori-client/src/process_host.rs` の `spawn_command`（権限を下げずに子のプロセスを起こす）、`dist/msix/AppxManifest.template.xml` の `runFullTrust` |
| E14 | ゴーストのプログラムは、クリック・選択肢の答え・落としたファイルの場所などを受け取る。キャラクターかバルーンの窓がキーの入力先の間に押したキーも、その窓のゴーストが受け取る（キーの名前と番号・押し続けた回数・Shift と Ctrl と Alt）。日本語入力がオンの文字キーは 229 で渡り、打った字は渡らない。ほかのアプリに向けたキーは渡らない | `crates/areka-kanade/src/schedule/events_allowed.rs`（`OnMouseClick`・`OnChoiceSelectEx`・`OnDirectoryDrop`・`OnKeyPress` など）、`crates/areka/src/file_drop.rs` の `on_ghost_files_dropped`。キーは `crates/areka/src/menu/shortcut.rs` の `on_ghost_key_down`・`attach_shortcut_receivers`（キャラクターの窓とバルーンの窓に受け手を差す。全体の近道は使わない）から `crates/areka/src/key_press/mod.rs` の `on_key_down`・`send`・`references`。229 は `doc/compat-architecture.md` の「日本語入力がオンのときの文字キー」の行。キーを全体で見張る API のうち、RegisterHotKey と RegisterRawInputDevices を呼ぶ所は製品の crate に無い。フックを掛けるのは `crates/wintf-winmsg-executor/src/util/msg_filter_hook.rs` の `SetWindowsHookExW` だけで、自分のスレッドのメッセージを見る `WH_MSGFILTER` である |
| E15 | ゴーストのプログラムの通信の相手と内容は作者が決める | E13 のとおり、areka はプログラムの通信を制限しない |
| E16 | `--option dontloadmodule` で、ゴーストのプログラムを読み込まず、ゴーストは話さない | `crates/areka-ghost/src/shiori_wiring.rs`（何を聞かれても中身なしで答える SHIORI）、`book/src/options.md`「`--option dontloadmodule`」 |
| E17 | AI のアプリに渡った情報の扱いは、提供元が決める | E11 のとおり、答えは接続元に渡り、areka にその先を決める働きは無い |
| E18 | 起動オプションは `areka.exe` の後ろに付ける。winget とストアでは `areka` と打つ | `book/src/options.md`、`dist/README.txt`「起動オプション」、`dist/msix/AppxManifest.template.xml` の起動用の別名 |

「最後に直した日と当てはまる版」と「問い合わせ先」の節は、areka の動きを書いていない。3 つの入れ方で違う点は、L7〜L9 と E18 に在る。

### 1.4 情報が外へ出る道の調べ

2026-12-28 に、製品に入る crate の `src/`（テストと、開発の道具の crate を除く）を、通信・別のアプリの起動・別のプロセスの起動・クリップボードに関わる名前（`WinHttp`・`TcpListener`・`TcpStream`・`ShellExecute`・`Command::new`・`CreateProcess`・`SendMessage`・`CreateFileMapping`・`CreateNamedPipe`・`Clipboard`・`https://` など）で検索した。

| 道 | 使う所 | ポリシーの場面 |
|---|---|---|
| WinHTTP | `crates/areka/src/update/worker.rs` と `crates/areka/src/install/fetch_url.rs` の 2 つだけ | ネットワーク更新・URL からのインストール |
| `ShellExecuteExW` | `crates/areka-session/src/readme/os_port.rs` だけ。使うのは、`crates/areka/src/os_notification/windows_port.rs`（Windows の設定の通知の画面。渡すのは決まった `ms-settings:` の宛先だけ）・`crates/areka-session/src/readme/opener.rs`（リンクと台本）・`crates/areka/src/menu/runtime_guide.rs`（Windows App Runtime の案内）・`crates/areka/src/cli/help.rs`（areka の説明書） | リンクやファイルを開くことと、プログラムの起動 |
| `127.0.0.1` の待ち受け | `crates/areka-mcp/src/server.rs`。中継（`crates/areka-mcp-bridge/src/http.rs`）は、ここへつなぐだけ | AI のアプリとの接続 |
| ゴーストのプログラムを動かすプロセス | `crates/areka-shiori-client/src/process_host.rs` | ゴーストのプログラムが行う通信 |
| クリップボード | `crates/areka-reactor/src/reactor_thread/window/text.rs`。バージョン情報の窓のボタンだけが使う | 載せない。利用者が押したときに、版と CPU の種類だけを写すため（`crates/areka/src/menu/version_info.rs` の `report_line`） |

次の物は、外へ出さない。

- 説明書の中の画像: 同じフォルダの中のファイルだけを読む（`crates/areka/src/markdown/images.rs`）。
- 台本の HTTP・WebSocket・ping などのタグ: 段の表（`crates/areka-runtime/src/impact_table.rs`）に名前が在るだけで、働きは無い。
- SSTP: 受ける働きも送る働きも無い（`book/src/trouble.md`「今の areka でできないこと」）。
- `SendMessage`: ゴーストのプログラムを動かすプロセスとのやり取り（`crates/areka-shiori-host-ipc`）と、areka 自身の窓への指示（`crates/wintf`・`crates/wintf-winmsg-executor`）だけに使う。
- エラーの知らせ: ファイルに書くだけで送らない（`crates/areka/src/panic_report.rs`）。
- Windows の通知: 読んだ内容はゴーストに渡すだけで、通信する所は無い（`crates/areka/src/os_notification/`）。

`main` を取り込んだ後（コミット `ecd346580`）に、取り込みで増えた行を同じ種類の名前で検索した。増えた道は、上の表に書いた Windows の設定の画面だけだった。

## 2. 着地の前に確かめた事

winget-pkgs とフォークへの書き込みと、ストアへの提出は、1 度も行っていない。外へ出したのは、2.7 の枝の push と試しの走りの起動だけである。まだ済んでいない確かめは 2.8 に、着地するまで分からない事は 3 章に書く。

### 2.1 `/release` の手順の読み取りのコマンド

2026-12-28 に、コミット `d9551eb9c` の作業木で、`.claude/skills/release/procedure.md` に新しく書いたコマンドを、文書から取り出してそのまま回した。版は 0.4.1、走りの番号は v0.4.1 の Release の走り `51870665083` を使った。どれも読むだけである。

| 所 | コマンド | 結果 |
|---|---|---|
| 1.6 | `gh pr list --state merged --base main …` | 終了コード 0。マージの新しい順に 50 行。先頭は PR 813 |
| 1.6 | `gh run list --workflow pr-check.yml …` の名前を `manual.yml` に替えた物 | 終了コード 0、28 行。PR の一覧と照らすと、走りの無い PR 813・812 を飛ばし、PR 811 の成功した走りに当たった |
| 6.1 | `gh run view {id} --json jobs --jq '[.jobs[].completedAt] \| max'` | 終了コード 0。`2026-12-26T00:44:28Z`。同じ走りの `updatedAt` はこれより 1 秒遅いので、比べる時刻には job の終わりを使う |
| 6.1 | `gh run list --workflow store-winget.yml …` の名前と題を、`release.yml` と `chore(release): v0.4.1` に替えた物 | 終了コード 0。時刻の条件を走りの始まりにすると 1 本、終わりにすると 0 本で、題と時刻の両方で絞れた |
| 6.2 | `gh run view {id} --json jobs …` | 終了コード 0。段の名前を Release の走りに在る「Release を公開」に替えると、job と段の結果が 1 行ずつ出た |
| 6.2 | `gh pr list --repo microsoft/winget-pkgs --head Areka.Areka.Portable-0.4.1 …` | 終了コード 0。`ekicyou`・`MERGED`・PR 517630 の URL |
| 6.4 | `gh run view {id} --log \| grep …` | 記録は読めた。Release の走りには当たる行が無く、0 行（正しい）。`grep` だけに作り物の 10 行を渡すと、結果と失敗の 8 行が出て、止めている回の行と、スクリプトの名前を含むだけの行は出なかった |
| 6.4 | `gh pr list --repo microsoft/winget-pkgs --author ekicyou --state open …` | 終了コード 0。`[]`（開いている PR は 0 本） |

手順と `SKILL.md` に、手元で winget のマニフェストを組む・枝を作る・コミットする・PR を出すコマンドは 0 件である（`gh pr create --repo microsoft`・`createCommitOnBranch`・`git/refs`・`api graphql`・`winget validate` の検索が、どれも 0 件）。

### 2.2 自分の検査と試験

2026-12-28 に、コミット `1bacfaafe` の作業木で回した。その後に直したのは、この spec の文書と、`doc/store/checklist.md` に足した 1 行と、2.9 に書いた通知の見直しだけである。

| 確かめ | コマンド | 結果 |
|---|---|---|
| ストアへ提出する道具の判断 | `pwsh -NoProfile -NonInteractive -File tools/store-submit.ps1 -SelfTest` | 終了コード 0、30 項目が全部 `ok` |
| winget の PR を出す道具の判断 | `pwsh -NoProfile -NonInteractive -File tools/winget-pr.ps1 -SelfTest` | 終了コード 0、9 項目が全部 `ok` |
| 公開済みの Release からのマニフェストと `winget validate` | `pwsh -NoProfile -NonInteractive -File tools/winget-pr.ps1 -DryRun`（`pr-check.yml` と同じ引数） | 終了コード 0、`winget: valid 0.4.1 (dry run)` |
| 道具とワークフローの文字 | `pwsh -NoProfile -File tools/encoding-check.ps1` | 終了コード 0、`encoding check: all passed` |
| マニュアルの組み立て | `node book/tools/build.mjs` | 終了コード 0 |
| 組み立ての道具の試験 | `node --test book/tools/build.test.mjs` | 45 件が合格 |
| `doc/README.md` の表 | `cargo test -p log-capture-kit --test doc_tree_guard_test` | 9 件が合格 |
| バージョン情報の窓と `dist/README.txt` | `cargo test -p areka -- menu::version_info menu::info_frame user_readme_does_not_mention` | 19 件が合格。窓を出す試験は無い |
| ワークフローの書式 | `actionlint`（1.7.12）を `release.yml`・`store-winget.yml`・`pr-check.yml` に掛けた | 3 つとも誤り 0 件 |
| Rust の整形 | `cargo fmt --all -- --check` | 終了コード 0 |

### 2.3 ワークフローの段の本文と、道具の動き

同じ作業木で、ワークフローから段の本文を取り出し、GitHub と同じ包み方で回した。秘密の値は作り物で、`package.ps1`・`msstore`・書き込みに使う `gh` は、呼ばれ方を記録する偽物に替えた。確かめるための台本は、リポジトリに入れていない。

| 相手 | 確かめた事 | 結果 |
|---|---|---|
| `release.yml` の「zip を作る」 | タグの走りと試しの走りごとに、Identity の値が 0〜3 個のときの動き。足りない名前が出て、値は出ない。終了コードがそのまま返る | 38 項目が合格 |
| `release.yml` の「提出用のファイルの確かめ」「提出用のファイルを残す」 | ファイルが在るとき・無いとき・手元用の名前のときの動きと、段の並び・残す日数 | 17 項目が合格 |
| `store-winget.yml` の `resolve` | 起きる条件・版の形・タグとコミットと走りの照らし合わせ。`v0.4.1` と、無いタグ・合わない走りは、本物の GitHub を読んだ | 88 項目が合格 |
| `store-winget.yml` の `store` と `winget` | 提出の変数が `on` のときだけ進む。秘密の値は 6 つがそれぞれ 1 つの段だけに現れる。本物の `msstore` v0.4.5 を取り寄せて `--help` が動き、ハッシュが違うと開かずに止まる | 79 項目が合格 |
| `pr-check.yml` | 設計のきっかけ・外すパスと同じで、Rust と道具の版が `release.yml` と同じ。`secrets.` の参照が 0 件 | 合格 |
| `release.yml` の変えていない所 | `main` との差分は、`runs-on` の名札（`windows-2025`）と、段「zip を作る」と、足した 2 つの段だけ。「リリースノートを作る」「5 つの確かめ」「Release を公開」は `main` と同じなので、Release の添付 5 つと本文の作り方は変わらない | 差分を読んで確かめた |
| 失敗がほかを止めないこと | `store` と `winget` は `resolve` だけを待ち、互いを待たない。`store-winget.yml` の `GITHUB_TOKEN` は `contents: read` と `actions: read` だけで、Release を消せない。`crates-io.yml` は `main` のままで、`store-winget` を読まない | ワークフローを読んで確かめた |
| `tools/store-submit.ps1` | 偽の `msstore` で、提出する・しない・失敗の道。提出しないと決めた道では、提出の呼び出しが 0 回。どの道でも、出力に資格情報・製品 ID・URL の `?` より後ろが出ない | 30 項目が合格 |
| `tools/winget-pr.ps1` | 偽の `gh`・`git`・`winget` で、PR が在る・新しく出す・途中で切れた枝から続ける・トークンが無い・途中の失敗。呼んだ順と終了コードが設計と合う | 26 項目が合格 |

### 2.4 できた物どうしの照らし合わせ

同じ作業木で、ワークフロー・道具・`/release` の手順・文書・steering から名前と文を取り出して比べた。

| 比べた物 | 結果 |
|---|---|
| Secrets の 8 つと変数の 2 つの名前 | ワークフローが読む名前と、道具・手順・文書・設計の名前が同じ。ワークフローに無い名前は 0 件。`doc/release-flow.md`・`doc/store/checklist.md`・設計には 10 個が全部在る |
| 成果物の名前 `msixupload` と残す日数 90 日 | 残す側・受け取る側・手順・文書で同じ |
| 走りの題 `store-winget v{版}`、仕事と段の名前 | 手順と文書が指す名前が、ワークフローに在る |
| 印字の形 | 手順・文書・設計に書いた、結果の行と失敗の文の元が、全部ワークフローか道具に在る |
| 道具の引数 | ワークフローと文書の呼び出しに、道具に無い引数は 0 件 |
| Rust と道具の版・Action のコミット・ランナーの名札 | `release.yml` と `pr-check.yml` で同じ。名札は `store-winget.yml` も同じ |
| 全体テストの新しい 2 段 | `tools/test-all.ps1`・`tech.md`・`/kiro-complete` の一覧で、名前と順が同じ |
| 文書の中のリンク | 66 本の先のファイルと見出しが全部在る |
| `/release` の `SKILL.md` と `procedure.md` | 概要・失敗のときの表・再開の表・許可の設定の文・見直すきっかけを読み比べた。食い違いは無い |
| 入れ方の数 | `README.md`・`dist/README.txt`・`book/` を「2 通り」「zip と winget」「zip か winget」「どちら」で検索し、当たりを読んだ。入れ方を 2 通りとして書いたままの文は 0 件 |
| 日本語と英語のポリシー | 見出し 5 つ・表の 18 行・箇条書き 27 行の数が同じ。組み立てた `target/book/privacy.html` に、両方の見出しが在る |
| マージの条件 | `main` に枝の保護もルールセットも無い（2026-12-28 に `gh api` で読んだ）。`pr-check.yml` は必須の条件ではない |
| ポリシーの URL と、winget 版・ストア版のコマンド | 窓・`dist/README.txt`・掲載情報の URL が同じ。`README.md` と `install.md` のコマンドが同じ |

ワークフロー・道具・`/release` の手順・利用者向けの文書に、直しの要る食い違いは無かった。Identity の値と winget のトークンが登録されたのに、設計のチェックリストの表・確かめの表・着地の順と、タスク 8.2 の合格の条件が登録の前の書き方だったので、合わせた。`doc/store/checklist.md` の 4 には、公開されたポリシーのページを開いて確かめる行を足した。

### 2.5 値が書かれていないことの検索

`main` との分かれ目から `1bacfaafe` までの差分で、足した 4,633 行を大文字と小文字を区別せずに検索し、当たりを読んだ。1 行が複数の語に当たることがある。

| 語 | 行 | 中身 |
|---|---|---|
| `Identity` | 78 | 設定の名前・説明・変数と関数の名前と、道具の自分の検査が使う作り物の値 |
| `CN=` | 5 | この語で検索するという説明の 2 行と、自分の検査が使う作り物の `CN=Fake` の 3 行 |
| `9N` | 2 | どちらも、この語で検索するという説明 |
| `secret` | 108 | 設定の名前・`secrets.` の参照・変数の名前・画面の名前・説明 |

秘密の値・パッケージの名前・発行者・製品 ID は 0 件である。製品 ID・GitHub のトークン・GUID の形の文字列も 0 件だった。枝の途中のコミットの差分でも、`CN=` の値は作り物だけで、製品 ID とトークンの形は 0 件だった。`1bacfaafe` の後に直した 4 つの文書（この spec の 3 つと `doc/store/checklist.md`）の行も同じように検索し、値は 0 件だった。

### 2.6 認定の手順と、申請の文と画像

2026-12-28 に、`doc/store/certification-notes.md` の手順を、デバッグ版の `areka.exe` と空の記憶で 2 回行った。どちらも終了コード 0 で終わった。

| 手順 | 結果 | 根拠 |
|---|---|---|
| 1 起動と会話 | 書いたとおり | 2 回目の画面の写し、1 回目の記録 |
| 2 ダブルクリックと「閉じる」 | 書いたとおり | 同じ |
| 3 右クリックメニューと「バージョン情報」 | 書いたとおり | 同じ |
| 4 通知 | この 2 回では行っていない | 働きが `main` に入った後に、2.9 で行った |
| 5 「すべて終了」 | areka が終わった。別れの台詞は 1 回目の記録に在るが、写しは撮れなかった（写す前に窓が閉じた） | 1 回目の記録 |

手順 2 の、選択肢が約 30 秒で消えることは、画面では見ていない。期限が 30 秒後に置かれたことは記録に在る。スタートメニューからの起動・MSIX 版・新しい PC では行っていない。

手順 3 の写しでは、バージョン情報の窓の 3 行目に、プライバシーポリシーの URL が出ている。

申請の文と画像は、次のことを確かめた。

- `doc/store/images/pasta-desktop.png` は 1600×900 の PNG である。写っているのは「窓際のぱすたさん」とバルーンと無地の背景だけで、「えも？？」のシェル・ほかの窓・利用者の名前は写っていない。PNG の中に、文字の情報（`tEXt`・`iTXt`・`zTXt`・`eXIf`）は無い。
- `doc/store/listing.md` の欄の字数と個数は、同じ文書の上限の表に全部収まる。`doc/store/certification-notes.md` の英語の 2 つの欄は 1,219 字と 1,999 字で、文書の表と同じである。
- 追加のライセンス条項の MIT の文は、日本語用も英語用も `LICENSE-MIT` と同じである。
- 掲載情報の機能は、`main` を取り込んだ後のマニュアルの `usage-ghosts.md`・`usage-menu.md`・`usage-multiple.md`・`claude-desktop.md` に使い方が在る。
- 注意書きの WACK の段落は、手元用の x64 のパッケージ（版 0.4.1）を 2026-12-27 に掛けた結果を元にしている。根拠は `certification-notes.md` の「WACK について書いたことの根拠」に在る。

### 2.7 GitHub での試しの走り

2026-12-28 に、開発者の許しを得て枝を push し、`release.yml` を手で起動した。

- 走り: https://github.com/ekicyou/areka/actions/runs/52262882540（コミット `8dd8e28ea1b910e0c3ec644727793e78cfe02ac0`・約 14 分・成功）
- 本物の `package.ps1 -Arch all -Msix` が動き、`msix checks M1-M3 and F1-F7 all passed` が 2 回、`msix checks B1-B3 all passed` が 1 回出た。
- x64 と arm64 の zip と `.sha256`、`areka-0.4.1.msixupload` ができた。成果物 `msixupload` が残り、期限は 2027-03-28 である。
- 段「Release を公開」と「後始末」は飛ばされた。走りの後も、最新の Release とタグは v0.4.1 のまま、`ekicyou` の winget の PR も 0.4.1 が最新のままだった。
- 記録に `CN=` は 0 件だった。
- `runs-on` は `windows-2025` だが、割り当てられたイメージは `windows-2025-vs2026`（版 20261213.340.1）だった。Visual Studio 2027 のイメージでのビルドは確かめていない（3.2）。
- 成果物の中の x64 と arm64 の版は、どちらも `0.4.1.0` だった。
- 開発者がサインインした Partner Center の「製品 ID」の欄と、成果物の中の 3 つの値（名前・発行者・発行者の表示名）を、2026-12-28 に SHA-256 で比べた。x64 も arm64 も、3 つとも同じだった。値は表示も記録もしていない。

### 2.8 着地の前に残っている確かめ

| 事 | 今の状態 | 確かめる時と方法 |
|---|---|---|
| `pr-check.yml` の 3 つの仕事が GitHub で成功すること | 走りがまだ無い | この spec の PR を開いたとき。3 つとも成功するまでマージしない。同じ PR で動く `manual.yml` の `check` も、成功を見る |
| 全体テスト（新しい 2 段を含む） | 回していない | `/kiro-complete` の 1 回 |
| ストアから入れた areka と、`/release` で組む版での認定の手順 | 2.9 は、手元用の Identity の 0.4.1 で行った | 提出する物ができたとき。同梱の `emo2.nar` は `/release` が公開の最新に入れ替える |
| この spec を、`msix-notification-listener` より先に着地させないこと | 満たした。`msix-notification-listener` は PR #815 で `main` に入り、この枝に取り込んだ | 残っていない |

Identity の値が 1 つも無い試しの走り（要件 1.9）は、GitHub では回さない。値を登録してあるので、試しの走りは「3 つ在る」の道を通るからである。代わりに、次の 3 つで確かめる。

- 値が 1 つも無いとき、`package.ps1` に Identity の引数を渡さずに進むことと、手元用の物だけができたとき、提出用のファイルを作っていないことを走りの結果に書いて成功で終わること: 2.3 の `release.yml` の 2 行。
- 本物の `package.ps1` が、値を渡さなくても GitHub の上で手元用の物を作れること: この spec の PR を開いたときの `pr-check.yml`（x64 と arm64 を別々に作る）。
- x64 と arm64 を 1 回で作り、束までできること: 2026-12-25 に手元で通した結果（`.kiro/specs/completed/msix-package-build/research.md` の 11.7）。

### 2.9 通知の文の見直しと、認定の手順の実機

2026-12-28 に `main` を取り込み（コミット `ecd346580`）、設計の「通知の spec に合わせて書く所」を、着地したコードと文書に 1 か所ずつ照らした。

| 所 | 結果 | 根拠 |
|---|---|---|
| `book/src/privacy.md` の「Windows の通知」の日英 | 記録に残る道に、開く URL・記録に残すよう頼む文・別のゴーストが話す場合・`RUST_LOG` を足した。AI のアプリに渡る道に、選んだ選択肢を足した。ほかの文は合っている。最後に直した日は、日英とも 2026-12-28 | 1.1 の N1〜N11 |
| `doc/store/listing.md` の説明と主な機能 | 合っている。文は変えていない | N1・N2・N4。反応が違うことは、返事をするかをゴーストが決めるため（`book/src/usage-menu.md`「届かない通知」） |
| 同じ文書の年齢の区分の表 | 通知を渡すことの行は合っている。同梱のゴーストの事実を、公開中の 2 つの書庫の台詞に合わせて直し、読んだ書庫の sha256 を書いた | N4・N8・N11、2 つの書庫の辞書 |
| `doc/store/certification-notes.md` の `userNotificationListener` の理由 | 合っている | N1・N2・N5 |
| 同じ文書の手順の 4 と「NOTIFICATIONS」 | 2 人が通知について話すことと、題と本文が出ないことを書いた。渡す相手を「動いているゴースト」にした。字数を収めるため、手順の 2 と 5 の言い方も縮めた | 下の実機、N4 |
| `README.md` の違いの表と、その下の文 | 合っている。変えていない | `os_notification/watcher.rs` の `POLL_INTERVAL`（5 秒）・`Method`、N2 |
| `book/src/install.md` の違いの表と、その下の文 | 合っている。変えていない | 同じ。間に消えた通知は、`book/src/usage-menu.md`「届かない通知」 |
| `doc/store/checklist.md` | 下書きの印に頼る行を、機能の説明と年齢の区分の表を提出する版に照らす行に替えた | — |
| この記録の 1.1・1.4・2.6・2.8 | 着地した物に合わせた | — |

手順の 3 の「情報」がメニューの下から 3 番目、「すべて終了」が一番下であることは、取り込んだ後の `crates/areka/src/menu/layout.rs` と実機で合っている。

**実機の条件**

- PC は 1 台（Windows 11 Pro 10.0.26300・x64）。記憶は空で、記録の細かさは既定。
- 物は、コミット `ecd346580` から `tools/package.ps1 -Arch x64 -Msix` で作った 0.4.1 の MSIX。手元用の Identity（`areka.LocalDev`）で、署名の前の sha256 は `f0a1b5c81a1c038c0efe1ea25b994121bf48855b5b87ecdb300cea84c4fbd622`。
- 同梱のゴーストは、どちらも公開中の書庫。`emo2.nar` は `83cb575de16e00cc65740a2109321054cd070168a6e1e170141829c787e79ead`、`pasta-in-windows.nar` は `ccca83c3e1d6ef054bd7e87d575c60554d9c85d41c3f81c8ba13dadddd3cfc67`。`emo2.nar` は、作る間だけ `vendors/sample_ghost/` に置き、元に戻した。
- `tools/msix-local.ps1` で署名して入れ、終わった後に外した。起動は、スタートメニューの項目と同じ `shell:AppsFolder` の宛先を使った。
- 通知は、「Windows PowerShell」の名前で本物のトーストを 5 回出した。題と本文は、探しやすい作り物の語にした。

**結果**

| 手順 | 結果 |
|---|---|
| 1 起動と会話 | 「えも？？」の 2 人（むらさき・エモ）が出て話した。「窓際のぱすたさん」は、手順のとおりでは出ない |
| 2 ダブルクリックと「閉じる」 | 選択肢が出て、「閉じる」に返事をした |
| 3 「バージョン情報」 | 窓が開き、プライバシーポリシーの URL が見えた |
| 4 通知 | 印が付いた。許可の求めは出なかった（初めから許可されていた）。5 回とも「えも？？」が通知について話し、バルーンの写しで台詞を確かめた。アプリの名前を言う台詞と、言わない台詞が在った。見た写しに、題と本文の語は無い |
| 5 「すべて終了」 | 別れの台詞が見え、終了コード 0 で終わった。残ったプロセスは無い |

手順には無いが、4 回目の通知の前に「他のゴーストを呼ぶ」で「窓際のぱすたさん」を呼んだ。2 回とも通知について話し、写しで台詞を確かめた。

次のことは確かめていない: 許可の求めの窓、許可を断ったとき、スタートメニューの項目を押すこと、ストアから入れた物、0.4.2 の物、arm64、ほかの PC。

**検査のやり直し**

文を直した後に、2.2 のうち文書に関わる物と、2.4・2.5 の検索を回し直した。

- `node book/tools/build.mjs`・`node --test book/tools/build.test.mjs`・`doc_tree_guard_test`・`tools/encoding-check.ps1`・`git diff --check` は、全部通った。`target/book/privacy.html` に日英の見出しが在り、`trouble.html` の「人に渡す前に」へのリンク先も在る。
- 名前・段・リンクの照らし合わせに、新しい食い違いは無い。入れ方を 2 通りとして書いた文も 0 件である。`main` から入った「zip と winget」の文は、5 秒ごとに読む入れ方を指している。
- `main` との差分で足した行に、秘密の値・ストアのパッケージの名前・発行者・製品 ID は 0 件である。
- `tasks.md` の `/kiro-complete` への申し送りの「3 つの仕事（x64・arm64・winget）」は、`pr-check.yml` の `package`（x64 と arm64 の 2 本）と `winget` に合う。

### 2.10 PR の確かめで見つかった、winget の版の違い

この spec の PR（#816）の最初の走りで、`package` の x64 と arm64 は成功し、`winget` が失敗した。ランナーの `winget` が、4 つのファイルの先頭の行について「The schema header URL does not match the expected pattern」と警告し、警告つきの合格（`0x8A150028`）で終わったためである。

- 原因: `winget` は、先頭の行の URL を、自分が知っている版のスキーマの URL と比べる。ランナーの `winget` は 1.28.0 を知らないほど古いとみられる（ランナーの版の番号は記録に出ていない）。手元の 1.30.320 では警告が出ず、同じ形の 0.4.1 のマニフェストは `winget-pkgs` に入っている。
- 直し: `tools/winget-pr.ps1` が、この警告だけのときは通し、警告の文を記録に出す。ほかの警告や誤りが 1 つでも在れば、今までどおり失敗する。自分の検査に `validate-result` を足した。
- 残る弱さ: ランナーの検査は、新しい項目を古いスキーマで見る。新しい版での検査は、`winget-pkgs` の側が PR で行う。

## 3. 着地・最初のタグ・初回の提出まで確かめられない事

### 3.1 `/release` の手順

| 事 | 理由 | 確かめる時 |
|---|---|---|
| 1.6 の `gh run list --workflow pr-check.yml …` | `pr-check.yml` がまだ `main` に無く、2026-12-28 は HTTP 404（終了コード 1）で終わる | 着地の後、`main` への PR の走りが 1 本終わってから |
| 6.1 の `gh run list --workflow store-winget.yml …` | 同じく `store-winget.yml` が `main` に無く、HTTP 404（終了コード 1） | 着地の後の手での起動（`gh workflow run store-winget.yml -f version=0.4.1`）で題を確かめる。タグの走りから起きる分は、最初の `/release` |
| 6.2 の job `store`・`winget` と段「ストアへ提出する」、6.4 の結果の行 | 走りがまだ 1 本も無い | 同じ手での起動。提出した回の行は、`STORE_SUBMIT` を `on` にした後の最初の版 |
| 1〜7 の段を通して打ち、4 つの公開先の結果と最後の報告がそろうこと | リリースはこの spec の外で、開発者が打つ | 最初の `/release`。最後の報告に、ストアへの提出を止めていること・`msixupload` の在る走りの URL・`doc/store/checklist.md`・winget の PR の URL と、前の版の PR に付いた直しを求める印（無ければ無いこと）が在るかを見る |
| 途中で切れた後の打ち直しで、済んだ公開・提出・PR を繰り返さないこと | リリースが途中で切れていない | 途中で切れた最初の回。再開の表と、CI の `already`・`exists` の行で見る |
| 6.3 の A（`gh run rerun {id} --failed`）と B（`gh workflow run`） | 外に書き込む操作なので回していない | 失敗したときと、着地の後の手での起動 |

### 3.2 CI

| 事 | 理由 | 確かめる時と方法 |
|---|---|---|
| 本物のタグの走りで、zip 版と提出用のファイルが同じコミットからそろうこと | タグを打つまで動かせない | 最初の `/release`。タグの走りが成功し、段「zip を作る」が本物の `package.ps1 -Arch all -Msix` を回している。成果物 `msixupload` に `areka-{版}.msixupload` が在る。Release の添付は、今までと同じ 5 つ（zip 2 つ・`.sha256` 2 つ・`release-notes-v{版}.md`）だけで、`.msixupload` は無い。本文は見どころのファイルで始まる（`procedure.md` 6.2 の GitHub Release の行） |
| `store-winget.yml` が手での起動で動くこと | `main` に在るワークフローだけが起きる | 着地の後。`gh workflow run store-winget.yml -f version=0.4.1` で、`winget: exists` の行が出て、ストアは止めていると出る。新しい PR は出ない |
| `release.yml` の終わりで `store-winget.yml` が起きること | 同じ | 着地の後の最初の `release.yml` の走り。試しの走りの後は、仕事が全部飛ばされた走りが載る。提出と PR まで進むのは、最初の `/release` |
| winget のトークンが受け付けられること | 値を読めない。名前が在ることだけを確かめた | 着地の後の、上の手での起動 |
| フォークへの枝・コミットと、`winget-pkgs` への PR | 本物の PR になる | 最初の `/release`。`winget: created` の行と、PR の 4 つのファイルを見る |
| 本物の秘密の値と Identity の値が、どの走りの記録にも出ないこと | Identity の値は、2.7 の試しの走りで `CN=` が 0 件だった。`store-winget.yml` の走りはまだ無く、資格情報とトークンは作り物の値でだけ確かめた | 着地の後の手での起動と、最初の `/release` の 2 つの走り（`release.yml`・`store-winget.yml`）。記録を `CN=`・`ghp_` で検索して 0 件。資格情報と製品 ID は、`STORE_SUBMIT` を `on` にした後の最初の走りで、「ストアへ提出する」の段の記録を読む |
| 文書だけの PR で `pr-check.yml` が動かないこと | この spec の PR はワークフローも変えるので、必ず動く | 着地の後の、文書だけの最初の PR。`pr-check` の走りが無い |
| 新しいコミットで、前の確かめが取りやめになること・失敗した処理の名前が記録に残ること | GitHub の上でだけ起きる。設定と終了コードの渡し方は 2.3 で確かめた | 走りの間にコミットを足した最初の PR（前の走りが `cancelled`）と、最初に失敗した走り（記録に `FAIL {段の名前}`） |
| Visual Studio 2027 のイメージでのビルド | 2.7 の走りでは、`windows-2025` にまだ Visual Studio 2026 のイメージが割り当てられた | GitHub が割り当てを切り替えた後の最初の走り。走りの記録の「Set up job」の `Image:` で分かる |

### 3.3 ストア

| 事 | 理由 | 確かめる時と方法 |
|---|---|---|
| 本物の提出用のファイルが WACK に通ること | 2.7 で作ったファイルは、まだ WACK に掛けていない。提出する版のファイルはまだ無い | 初回の提出の前。チェックリストの 3 と 5 |
| 手元に入れて起動すること・Windows Sandbox での起動 | この spec では行っていない | 初回の提出の前。チェックリストの 3 |
| arm64 の実機で入れて起動すること | arm64 の PC が無い | 初回の提出の前に用意できたとき。用意できなければ、確かめないまま出すかを開発者が決める（チェックリストの 3） |
| 掲載の画像を使ってよいか | 開発者が決める | 初回の提出の前（チェックリストの 5） |
| 分類・価格・市場・年齢の区分の答え | `listing.md` に在るのは案で、質問の全文は申請の画面でだけ読める | 初回の提出。開発者が決める（チェックリストの 5） |
| 欄に文の終わりまで入ること・認定に通ること | 申請の画面に入れていない | 初回の提出（チェックリストの 5 と 6） |
| 個人のアカウントで Entra ID のアプリを足せること | 公式の説明からは分からない | 初回の公開の後（チェックリストの 7） |
| `msstore` での提出・ストアが返す申請の JSON・`--replacePackages` の結果 | `msstore` は、公開済みのアプリの更新だけを出せる。偽の `msstore` でだけ確かめた | 資格情報と読み取りは、`STORE_SUBMIT` を `on` にした後、公開済みの版での手での起動。提出は、その次の版の `/release` |
| 無料のアプリの価格を `msstore` が受け付けること | 同じ | 同じ。`on` にする前に、チェックリストの 7 で価格の画面を見る |
| 認定の注意書きと掲載情報が、次の申請に引き継がれること | 同じ | CI が提出した最初の版の申請を、Partner Center で見る |

### 3.4 公開されるページと、ストア版の入れ方

| 事 | 理由 | 確かめる時と方法 |
|---|---|---|
| <https://ekicyou.github.io/areka/privacy.html> を、サインインせずに開けること | `manual.yml` は `main` からだけ公開する。2026-12-28 は HTTP 404 | 着地の後、`main` の `manual.yml` の走りが成功してから、`/release` の前。GitHub にサインインしていないブラウザーの窓で開き、日本語の節と英語の節の両方を見る（チェックリストの 4）。バージョン情報の窓・`dist/README.txt`・掲載情報・認定の注意書きが、この URL を案内している |
| `README.md` の表の、ポリシーの「Windows の通知」へのリンク | 同じ | 同じ時に、`README.md` から開く |
| `winget install -e --name areka -s msstore` で areka が見つかること | ストアにまだ無い | ストアでの公開の後。`winget search -e --name areka -s msstore` で見る（チェックリストの 8）。「【ストアでの公開の後】」の印も、そのときに外す |
| ストア版が自動で上がり、記憶と後から入れたゴーストが残ること | ストアに 2 つ目の版が出るまで起きない | ストアで 2 つ目の版が公開された後に、ストアから入れた areka で見る |

開発者の手で行う作業のうち、値の見比べは 2.7 で済んだ。ほか（トークンの管理・初回の提出・資格情報の登録・`STORE_SUBMIT`）には、この spec の作業では手を付けていない。
