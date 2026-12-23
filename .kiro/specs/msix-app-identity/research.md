# ギャップ分析: msix-app-identity

> 2026-12-23・`/kiro-validate-gap`。入力は `requirements.md`（要件 1〜8・未承認）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）・隣の spec の brief 5 本・完了した `areka-P0-user-data-root`・`bridge-store-user-root`・`log-file-retention`。行の番号は `544489df9`（コードは `main` の `23fc674c9` と同じ）のもの。
>
> Linux で調べたので、Windows での動きは 1 つも走らせていない。確かさは次の 3 つで書き分ける。
> - **コード**: このリポジトリか上流のソースを読んで確かめた。
> - **文書**: Microsoft の文書のソース（GitHub の `MicrosoftDocs`）に書いてある。
> - **未確認**: どちらにも無く、実機で確かめる。

## 1. 要約

- 足す部品は小さい。判定 1 つ、置き場の決めに 1 段、`initial_install.nar`・ランタイムの確認・help のパスの分岐が 1 つずつで、どれも値を差し込める口が既にある。新しい外部クレートは要らない。
- 設計で最も手が掛かるのは要件 2.5。今の置き場の決めは失敗を返せず、使えないときは exe の隣へ倒れる。しかもログの開始（`main.rs:144`）が先に置き場を決めるので、告知して止まる所を起動の順に足す必要がある。
- 判定は `areka-user-data` に置くのが依存の向きに合う。areka と中継の両方が使える本番クレートは、ここと `areka-mcp` だけ。
- `initial_install.nar` は、MSIX 版では見ないことを推す。パッケージの中身の許可表に無く、利用者も置けないので、要件 3.3〜3.6 が働く場面が無い。
- 最も不確かなのは、Store 版の Claude Desktop が別名から起こした中継が package identity を持つか。持たなければ要件 1.5・2.7 が成り立たない。設計の前か最初のタスクで測る。

## 2. 今のコード

### 2.1 置き場の決め方

| 場所 | 内容 |
|---|---|
| `crates/areka-user-data/src/lib.rs:138-185` | `decide(&Signals) -> Decision`。環境変数 → winget の控え → 書けない → exe の隣。値だけで決まる |
| `crates/areka-user-data/src/lib.rs:43-49` | 入力 `Signals`（`user_root_env`・`local_app_data`・`winget_marker`・`writability`） |
| `crates/areka-user-data/src/establish.rs:84-102` | `probe`。本物の入力を読む |
| `crates/areka-user-data/src/establish.rs:106-125` | `establish`。根を作り、exe の隣の記憶を写し、`user_data_layout` を記録する |
| `crates/areka-user-data/src/establish.rs:179-218` | `locate_app_profile`。作らず写さずに決める。中継が使う |
| `crates/areka-session/src/roots/user_root.rs:19-30` | `layout()`。プロセスで 1 回だけ決めて覚える |
| `crates/areka-session/src/boot_config.rs:672-705` | `default_app_profile_dir()`。`layout()` から記憶の置き場を作る |

**exe の隣へ倒れる道は 3 つある。**

1. 場所を決められない（`establish.rs:233-243`）。`AREKA_USER_ROOT` が空か相対のときも、ここに来る。
2. 根のフォルダを作れない（`establish.rs:262-272`）。`AREKA_USER_ROOT` が絶対パスでも起きる。
3. 書けるか分からない（`lib.rs:162` の `Unknown`）。

MSIX 版でそのままにすると、どれも入れ先へ書きに行く。要件 2.1 は「使える値が無い」ときを専用のフォルダと決めているので、1 の環境変数の場合は zip 版と答えが変わる。`decide` の環境変数の腕（`lib.rs:139-156`）は、空と相対をその場で `Fallback` にして返すため、段を後ろに足すだけでは要件 2.1 を満たせない。

**書けるかの確かめには頼れない。** `Add-AppxPackage -Register` で登録したフォルダは手元のビルドのフォルダで、書けるのがふつう。MSIX の段は、winget の控えと書けるかの確かめより前に置く。

### 2.2 Win32 の呼び方と束縛

- `areka-user-data` は Win32 の束縛を持たない。依存は `tracing` だけで（`Cargo.toml:12-14`）、書けるかの確かめも `std::fs::OpenOptions` で行う（`establish.rs:23-29`）。`structure.md` の「User Data Crate」に「`std` と `tracing` だけ」と書いてあり、束縛を足すならここも直す。
- 束縛は、`crates/tool-bindings/src/<package>.txt` に名前を書き、`cargo run -p tool-bindings -- <名>` で `src/bindings.rs` を作る（`tech.md` の「Windows の API の束縛」）。手書きの宣言は禁止。新しい指示書は `crates/tool-bindings/src/main.rs` の `INSTRUCTIONS` にも足す。
- `areka-reactor.txt` には `AddPackageDependency`・`GetPackagesByPackageFamily`・`TryCreatePackageDependency` などがある。identity を調べる API はどの指示書にも無い。
- `windows-bindgen` 0.103.1 を作業用の場所で動かし、`GetCurrentPackageFamilyName`・`GetCurrentPackageFullName`・`GetCurrentPackagePath`・`APPMODEL_ERROR_NO_PACKAGE` を既定のメタデータだけから作れることを確かめた（コード）。どれも `kernel32.dll` の関数で、要る依存は、ワークスペースに既にある `windows-core` だけ。

### 2.3 入れ先（exe の隣）へ書く所

| 書く所 | 場所 | MSIX 版で |
|---|---|---|
| areka の記憶とログ | `boot_config.rs:672-705`・`log_file.rs:112-136` | 専用のフォルダへ移る。2.1 の 3 つの道だけが残る |
| `initial_install.nar` を消す | `crates/areka/src/install/startup.rs:206-208`・`320-338` | 消せずに warn が出て、次の起動でまた入る。要件 3 の対象 |
| ゴーストの記憶と SHIORI の保存 | ゴーストのフォルダの中 | 起こす前に写す（`roots/user_root.rs:113-162`）。写しに失敗すると元のフォルダを返す（150-160 行） |
| 入れる・更新する | `crates/areka/src/install/destination.rs:104-113`・`crates/areka/src/update/worker.rs:290-309` | 先に写し、写し先へ書く。写しに失敗すると元の根へ書く |
| exe の隣の記憶の引き継ぎ | `establish.rs:278-313` | 隣は読むだけ。パッケージに `profile\` は無いので何も起きない |
| 中継の控え | `crates/areka-mcp-bridge/src/config.rs:93-142` | areka と同じ決めに従う。控えの場所の見立て（`redirect.rs`）は `%LOCALAPPDATA%` の下なら働き、`LocalState` でも変えずに使える |

- 写しに失敗しても、起動のときは `write_failure::check_boot_dirs`（`write_failure.rs:160-181`）がゴーストの記憶の置き場を確かめ、告知して止まる。動かした後のゴーストの切替にはこの確かめが無く、記憶を書けなかった時点で終わる。どちらも OS が書き込みを断るので入れ先は変わらないが、`-Register` のフォルダでは本当に書ける。
- `AREKA_ROOT` を設定すると、利用者ごとの置き場を並びに足さず、写しもしない（`roots/user_root.rs:33-46`）。入れ先を `AREKA_ROOT` に書いた利用者は、写さないまま同梱のゴーストを起こす。
- 同梱のバルーンは、表示するだけなら写さず、入れ直すか更新する前に写す（`dist/README.txt` の「利用者ごとの置き場」）。バルーンの記憶を書く操作は今の版に無い（同「記憶のファイル」）。
- 並びの記憶は、exe のフォルダを `<exe>` と書く（`roots/resolve.rs` の `encode_memory`）。版が入ってパスが変わっても、読み直すと今の入れ先になる。最後に使ったゴーストはフォルダ名で覚える。要件 2.6 のための手当ては要らない。

### 2.4 `initial_install.nar`

- `StartupInstall::new`（`startup.rs:83-85`）が exe のフォルダを受け取り、`run_before_boot`（123-170 行）が、根の決まった後・ゴーストを選ぶ前に入れる。
- 置くのは利用者か、areka を配り直す人。`tools/package.ps1` の許可表（最上位の並び）にこの名前は無く、入れると検査で落ちる。MSIX の中身は zip と同じにする約束なので、この spec の範囲では MSIX 版の入れ先に現れない。
- `exe_dir` が `None` なら見ない決まりが、既に型の説明にある（`startup.rs:36-37`）。

### 2.5 Windows App Runtime の確認

- `check_os()`（`runtime_check.rs:126-189`）の呼び手は `check`（37-39 行）だけ。`OsPorts::check_runtime`（`reactor_thread/mod.rs:324-326`）→ `drive`（143-167 行）と続き、`Present` のときだけ先へ進む。
- 省くと返せる値が無い。`Present { found }` は見つけた版を要るため、`RuntimeReport` に「省いた」を足し、`drive` と `record_check`（214-250 行）で分ける。
- 指定の口は既にある。`RuntimeCheck`（`crates/areka-reactor/src/api.rs:161-165`）は `Os` と `PretendAbsent` の 2 つで、`crates/areka/src/reactor/env.rs:45-87` が環境変数から選ぶ。ここに 1 つ足せば、`areka-reactor` は identity を知らずに済む。
- 上流の `windows-reactor` 0.101.0 は、`bootstrap_runtime`（`src/native/app/mod.rs`）の頭で `GetCurrentPackageFullName` を呼び、identity があれば何もせずに成功を返す（コード）。上流の `AddPackageDependency` が無害かを確かめる調べは要らない。
- 上流は、identity がどのパッケージの物でも省く。要件 1.4 で zip 版として扱うプロセスでは、areka の `check_os()` が先に `AddPackageDependency` を呼んでいて、依存の寿命はプロセスの終わりまで（`PackageDependencyLifetimeKind_Process`）。上流が省いても WinUI は起きる見込み（未確認）。
- 起動に失敗したときは、今のコードで要件 4.3 を満たす。`StartFailed` では案内を出さず（`crates/areka/src/menu/runtime_guide.rs` の `guide_wanted`・`info_frame.rs` の `decide`）、簡易表示のメニューへ移る。
- 案内が出るのは `RuntimeMissing` と `RuntimeTooOld` のときだけで、口はメニューの先頭の項目・「設定…」（`settings/mod.rs:151-154`）・「バージョン情報」の 3 つ。確認を省けば、どれも出ない。

### 2.6 help のページと別名

- 中継のパスは `main.rs:185-189` が exe の本当の場所の隣として作り、`start_mcp` → `areka_mcp::start` → `help_html(port, bridge_exe)`（`crates/areka-mcp/src/help.rs:26`）へ値で渡る。起動のときに 1 回だけ決まる。
- 別名のパスを渡すだけなら `areka-mcp` は変えない。要件 5.3 の「有効にする方法」を書くには、引数を 1 つ増やす。
- 要件 5.3 を「ページを開いたとき」に満たすには、別名の有無を開くたびに見る。起動のときに 1 回だけ見ると、後から有効にしてもページが変わらない。
- 別名のパスは `%LOCALAPPDATA%\Microsoft\WindowsApps\areka-mcp-bridge.exe`。環境変数 `LOCALAPPDATA` から組める。この置き場を定めた文書は見つからなかった（未確認）。
- 別名のファイルは大きさ 0 の再解析ポイント（`IO_REPARSE_TAG_APPEXECLINK`）で、読み書きのために開くと断られるという報告がある。在るかは、リンクを辿らない `std::fs::symlink_metadata` で見るのが無難。
- 同じ名前の別名を 2 つのパッケージが登録すると、後から登録した方が呼ばれる（文書）。自己署名の版とストアの版を両方入れた開発機で起こりうる。

### 2.7 起動の順

`main.rs` の並び（コード）:

1. `panic_report::install()`（124 行）
2. `log_history::init()`（127 行）。ここから記録を溜める
3. `cli::read()`、`--help`、`--offline-dump`（131-139 行）。早く戻る道は置き場を決めない
4. `StartupInstall::new`（141 行）。exe のフォルダを読む
5. `readonly::engage`（143 行）
6. `log_file::start()`（144 行）。**ここで初めて置き場が決まり、根を作って書き始める**
7. `resolve_boot`（168 行）→ `check_boot`（176 行）→ MCP（185 行）→ WinUI（278 行）

- 判定は 2 の後ならどこでもよい。2 より前だと記録が残らない。4 が使うなら 4 より前に置く。
- `log-file-retention` の design.md の「Revalidation Triggers」に当たるのは、「`log_history::init()` から `readonly::engage` までの順番」と「`default_app_profile_dir()` が記憶の写しをする時点」。判定を間に挟むだけなら、置き場の決まる時点は動かない。
- 要件 2.5 では、置き場が決まらないとログのファイルも作れない。error は標準出力とプロセスの中の履歴に残るだけで、配布版は窓だけのアプリなので利用者の手元に残らない。利用者に理由を伝えるのは告知だけになる。

### 2.8 レジストリ・スタートメニュー・自動起動・起動し直し

- レジストリへの書き込みは 0 件。読むのはテーマの 1 か所（`reactor_thread/host.rs:137`）で、`HKCU` の書き込みが専用の場所へ回されても影響は無い。
- スタートメニューと自動起動を作るコードは無い。`start-menu-entry` は未着地で、メニューにも項目が無い。
- areka が自分を起こし直すコードは無い。`current_exe` は場所を知るためだけに使う。
- 一時ファイルは 3 つで、どれも `std::env::temp_dir()` の下: panic の知らせ（`panic_report.rs:19`）・取り寄せた書庫（`install/fetch_url.rs:71-73`）・通知領域の絵（`reactor/desk.rs:110`）。

### 2.9 行の数（目安は 1 ファイル 1,000 行）

| ファイル | 行 | 見込み |
|---|---|---|
| `crates/areka-session/src/boot_config.rs` | 811 | 足すのは少しに留める |
| `crates/areka/src/install/startup_tests.rs` | 793 | 印を持つ案なら、テストを別のファイルに分ける |
| `crates/areka/src/main.rs` | 726 | 数行。`double-boot-guard` も触る |
| `crates/areka-reactor/src/reactor_thread/mod.rs` | 595 | 十数行 |
| `crates/areka/src/install/startup.rs` | 488 | 見ない案なら数行 |
| `crates/areka-user-data/src/establish.rs`・`lib.rs` | 373・240 | 余裕がある |
| `crates/areka-mcp/src/help.rs`・`crates/areka-mcp-bridge/src/config.rs` | 125・192 | 余裕がある |

## 3. Windows の動き

### 3.1 identity と、自分のパッケージかどうか

- `GetCurrentPackageFullName` を長さ 0 で呼ぶと、identity があれば `ERROR_INSUFFICIENT_BUFFER`、無ければ `APPMODEL_ERROR_NO_PACKAGE` を返す。ほかの値は失敗として扱うよう、文書が求めている（文書）。要件 1.1〜1.3 の分け方と合う。
- identity があっても、アプリのファイルがパッケージの中にあるとは限らない（文書。外の場所を使うパッケージがある）。
- 要件 1.4 の「別のアプリの物」を見分ける手:

| 手 | 良い点 | 悪い点 |
|---|---|---|
| exe のフォルダが `GetCurrentPackagePath` の下にあるか | 名前を埋め込まない。自己署名の版・ストアの版・`-Register` のどれでも同じ | パスの綴りの違い（短い名前・リンク）を揃えて比べる必要がある |
| パッケージの名前を定数と比べる | 比べ方が簡単 | Identity の値はビルドのときに差し替える決まり（`msix-package-build`）で、値はリポジトリに書かない。同じ exe で両方を動かす要件 7.2 とも合わない |
| 見分けない | 部品が減る | zip 版が別のアプリの専用のフォルダに記憶を書く |

### 3.2 専用のフォルダの場所

| 手 | identity が無いとき | 良い点 | 悪い点 |
|---|---|---|---|
| A. `GetCurrentPackageFamilyName` と `%LOCALAPPDATA%\Packages\<ファミリー名>\LocalState` | `APPMODEL_ERROR_NO_PACKAGE` を返すだけ | Win32 の関数 1 つ。組み立ては値だけでテストできる | フォルダの形を約束した文書が見つからない。`LOCALAPPDATA` を書き換えた環境では外れる |
| B. WinRT の `ApplicationData.Current.LocalFolder.Path` | 失敗を返す（文書に値の記載は見つからない） | LocalFolder そのもの。brief の書き方と同じ | 束縛が増える。`main` が画面用の COM を初期化する前に WinRT を呼ぶことになり、`windows-core` がプロセスに MTA を作る（`src/mta.rs`）。中継にも同じ物が要る |
| C. `SHGetKnownFolderPath` に `KF_FLAG_FORCE_APP_DATA_REDIRECTION` を付ける | ふつうの `%LOCALAPPDATA%` が返ると読める（未確認） | LocalFolder と同じ場所を返すと文書にある | 同じ文書に「アプリから直に使うための物ではない」とある。identity の判定を誤ると zip 版の置き場を指す |

A を推す。`LocalState` は OS が登録のときに作るとされるので（未確認）、組んだパスがフォルダとして無ければ「場所を取れない」とし、要件 2.5 へ進む。形が外れていても、別の場所へ黙って書くことにはならない。実機で、identity を持つ試しの exe から B の答えを読み、同じかを 1 回確かめる。

- LocalFolder は更新の後も残り、機器のバックアップでクラウドへ写される対象になる（文書）。ログとゴーストの写しも対象に入る。
- 記憶の置き場は `LocalState\profile\areka`、ゴーストの写しは `LocalState\ghost\…`。`LocalState` の直下を使うか、`LocalState\areka` のように 1 段置くかは設計で決める。

### 3.3 AppData への書き込みの回され方

- Windows 10 1903 以降、包まれたアプリが `AppData` に**新しく作る**物は専用の場所へ書かれ、本物の場所にあるように見せられる。既にあるファイルは本物が開かれる（文書）。
- 完了 `bridge-store-user-root` の実測（同 research.md の 3.2・11.3）では、親のフォルダが本物の場所にあると、新しいファイルも本物の場所へ書かれた。「人によって置き場が変わる」という brief の心配を裏づける。
- 文書の表では、対象のフォルダに `Local` が入り、`LocalState` を除くとは書いていない。自分の `LocalState` への書き込みは回されない見込みだが、未確認。要件 7.4 の「同じ置き場になること」を、ログに出たパスとエクスプローラーで見えるパスを比べる形で確かめる。
- `%TEMP%` は `AppData\Local\Temp` の下にある。回されないという第三者の実験があるが、Microsoft の文書では裏づけを取れなかった（未確認）。要件 7.4 に確かめの項目がある。

### 3.4 子のプロセスと、2 つの exe

- 1 つのパッケージに exe を 2 つ入れてよく、`LocalFolder` はパッケージごとなので共有する。
- 別名の数は文書が食い違う。拡張の説明は「1 つの Application に別名は 1 つだけ」と書き、マニフェストの書式の表は `ExecutionAlias` を 0〜1000 個と書く。前者なら中継には別の `Application` の項目が要り、スタートメニューに出さない指定も要る（要件 6 の「1 つだけ」に関わる）。`msix-package-build` へ申し送る。
- 包まれたアプリの子は、方針を何も決めなければ「デスクトップ アプリの実行環境」の外で起きるのが既定と、文書にある（`UpdateProcThreadAttribute` の `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY`）。一方、Windows の版で動きが変わったという利用者の報告がある。子が identity を持つかは未確認。
- 実測では、Store 版の Claude Desktop が起こした中継は identity を**持たないのに**、書き込みは Claude の専用の場所へ回された（`bridge-store-user-root` の 11.3）。identity の有無と、書き込みが回されるかは別の話になる。

**SHIORI の補助プロセスへの影響**（`process_host.rs:304-333` が `std::process::Command` で起こす）:

- ゴーストの写しは `LocalState` の下の本当のパスで渡すので、補助が identity を持っても持たなくても、同じファイルを読み書きする見込み。
- SHIORI や SAORI が自分で `%APPDATA%` などへ書く物は、補助が実行環境の中か外かで行き先が変わる。areka からは決められない。
- 補助と areka は `WM_COPYDATA` で話し、どちらも同じ利用者の同じ権限で動くので、identity の有無では切れない見込み（未確認）。
- 要件 7.4 に、補助が起きてゴーストが話すことを確かめる項目が無い。

### 3.5 中継が identity を持つか

別名を起こすと、OS はパッケージのアプリとして起動する（検索で見た Microsoft のブログの要約。本文は開けなかった）。Store 版の Claude Desktop の中から起こしたときも同じかは、どの資料にも無かった。

持たなかったときの今のコードの動き:

1. 中継の exe は入れ先にあり、隣に `areka.exe` がある（`config.rs:62-68`）。
2. 入れ先に書けないので、置き場は `%LOCALAPPDATA%\areka` と決まる。
3. そのフォルダが無ければ控えなしで動く。**zip 版の置き場があれば、そこへ控えを書く。**

3 は、要件 2.3 が areka に禁じている「zip 版の置き場に書く」と同じことを中継がする形になる。要件の言葉では「MSIX 版の起動でない」ので違反に数えられず、見落としやすい。

手は 3 つある。

- a. 実機の結果を見てから決める。要件 7.5 に沿う。
- b. identity が無くても、exe が `WindowsApps` の下にあれば、フォルダの名前からファミリー名を作って同じ置き場を決める。`-Register` のフォルダでは働かない。
- c. そのときは控えを持たない。控えは、areka が起きる前に道具の一覧を答えるためだけの物で、無くても中継は組み込みの一覧で答える。

a を先に行い、持たなければ c を推す。

## 4. 要件とコードの対応

印: **無い**＝作る・**制約**＝今の作りが縛る・**未確認**＝実機で決まる・**足りる**＝今のコードで満たす。

| 要件 | 使える物 | 差 | 印 |
|---|---|---|---|
| 1.1・1.2・1.3 | `OnceLock` で 1 回だけ決める型（`exe_location`・`layout`） | 判定の部品・束縛・記録 | 無い |
| 1.4 | `exe_location`（`boot_config.rs:140`） | パッケージのパスとの比べ | 無い |
| 1.5 | 中継は `areka_user_data::probe` を呼ぶ | 判定を `probe` に入れれば中継にも届く | 無い・未確認 |
| 2.1・2.2・2.4 | `decide` と `Signals` | 段を 1 つ足す。空・相対の環境変数の扱いが zip 版と分かれる | 無い・制約 |
| 2.3 | 引き継ぎの元は exe の隣だけ | zip 版の置き場を読む道は無い | 足りる |
| 2.5 | `write_failure::stop_boot`・`PersistFailureCause::NoRoot` | `Layout` が失敗を持てない。ログの開始が先に走る | 無い・制約 |
| 2.6 | `<exe>` の印・フォルダ名での記憶 | 無し | 足りる・未確認 |
| 2.7 | `locate_app_profile` | 1.5 と同じ | 未確認 |
| 2.8 | `log_layout`（`establish.rs:315-340`） | `Reason` に 1 つ足す | 無い |
| 3.1 | 写してから使う今の道 | 写しの失敗・`AREKA_ROOT` の扱い | 制約 |
| 3.2 | `copy_for_write` | 無し | 足りる |
| 3.3〜3.6 | `StartupInstall` | 印の置き場・内容の比べ・失敗の扱い | 無い |
| 4.1・4.4 | `RuntimeCheck`・`env.rs` | 「省く」の値と記録 | 無い |
| 4.2・4.3 | `guide_wanted`・`decide` | 無し | 足りる |
| 5.1・5.2・5.3 | `start_mcp` の引数・`help_html` | 別名のパス・有無の確かめ・説明の文 | 無い |
| 5.4 | 起動の引数は argv だけを読む | 無し | 足りる・未確認 |
| 6.1・6.2 | — | 項目がまだ無い。`start-menu-entry` へ申し送る | 制約 |
| 7.1〜7.3 | 値を渡すテストの型（`Signals`・`resolve_roots_from`・`check_with`・`env::resolve`） | MSIX 版の値を足す | 無い |
| 7.4 | — | 実機の手順。`msix-package-build` が無い間は `-Register` | 未確認 |
| 8.1〜8.6 | `dist/README.txt`（663 行）の「記憶の置き場」「記録のファイル」「利用者ごとの置き場」 | MSIX 版の行 | 無い |

`Signals` に欄を足すと、`Signals { … }` を直に組むテスト（`areka-user-data`・`areka-mcp-bridge`・`areka` の `session_tests/readonly_run_tests.rs`）が組み立てに失敗するので直す。

## 5. 作り方の案

### 5.1 判定をどこに置くか

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| A. 今のクレートに足す | `areka-user-data` に `package.rs` と束縛を足し、`Signals` に判定の結果を入れる | 中継にも同じ判定が届く（1.5）。置き場の決めと同じ値を見る | 「`std` と `tracing` だけ」の決まりを直す。置き場の名前のクレートに identity が入る |
| B. 新しい葉のクレート | `areka-package-identity` を作り、areka・中継・後の `msix-notification-listener` が引く | 名前と役目が合う。`areka-user-data` は値を受けるだけ | クレート・指示書・`structure.md` の節が増える。中身は関数が 2〜3 個 |
| C. 混ぜる | 判定は A のとおりに置き、使う側（ランタイムの確認・help・`initial_install.nar`）へは areka が値で渡す | `areka-reactor`・`areka-mcp` は identity を知らないまま。テストは値で済む | 渡す所が 3 か所になる。`areka` は `areka-user-data` を試験でしか引いていない（`crates/areka/Cargo.toml` の `[dev-dependencies]`）ので、`areka-session` を通すか依存を移す |

brief は `areka-session` も候補に挙げているが、中継は `areka-session` を引けないので外れる。`areka-reactor` に置くと、中継が WinUI の束縛を引くことになる。

**C を推す。** 判定が 100 行を大きく超えるか、`msix-notification-listener` が `areka-user-data` を引きにくいと分かったら、B へ分ける。

### 5.2 置き場が使えないときに止める（要件 2.5）

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| 1 | `Layout` に「使えない」を持たせ、`main` が `readonly::engage` の後・`log_file::start()` の前に見て告知し、終了コード 1 で終わる | 入れ先へ 1 度も書きに行かない | `main.rs` に確かめが 1 つ増える |
| 2 | 使えないときも専用のフォルダの下のパスを答えにし、`check_boot`（`main.rs:176`）に失敗させる | 今の告知の道をそのまま使える | 場所そのものを取れないときは答えるパスが無い。先にログが書けない warn が出る |

**1 を推す。** 告知は `AlertScene::MemoryWrite` と `PersistFailureCause` を使い回せる。今の題は「記憶を書けないので、ゴーストを起こさずに起動を止めました。」（`alert.rs:219`）で、要件の「今の告知」に合う。

### 5.3 `initial_install.nar`

| 案 | 作る物 | 見積もり |
|---|---|---|
| 見ない | MSIX 版では `StartupInstall` に `exe_dir` を渡さない。ファイルがあれば info を 1 件 | 本番 10 行前後・テスト 2 件 |
| 印を持つ | 内容の比べ・印の読み書き・失敗したときの 2 通りの扱い（3.5・3.6）・更新の後の比べ直し | 本番 100 行前後・テスト 6 件以上・`startup_tests.rs`（793 行）の分割 |

印を持つ案には、次の決め事も付いてくる。

- 印は areka の記憶に置ける。入れるのは World を作る前だが、記憶のアクターが居ない間に書く口 `save_scope`（`crates/areka-sylphya/src/persist/mod.rs:333`）がある。鍵を 1 つ足し、記憶を消した利用者にはもう一度入る。
- 「同じ内容」を比べる値を決める。リポジトリにある要約の計算は `areka-update` の非公開の MD5 だけ。
- 利用条件を拒んだときは「入れるのに失敗した」に当たり、起動のたびに尋ねる。
- 利用者が入った物を自分で消しても、印があるので戻らない。

**見ない案を推す。** 選ぶと、要件 3.3〜3.6 は「MSIX 版の起動では `initial_install.nar` を見ない」の 1 行になり、要件 8.4 の文も変わる。areka を MSIX で配り直す人のために残したいなら、印を持つ案になる。

### 5.4 ランタイムの確認と help

- 確認: `RuntimeCheck` に「包まれているので省く」を足し、`crates/areka/src/reactor/env.rs` の `resolve` へ判定の結果を渡す。`AREKA_REACTOR_RUNTIME=absent` を先に見れば要件 4.4 を満たす。
- help: `Option<&Path>` を、「隣の exe」「別名（有る・無い）」「分からない」を分ける型に替える。別名の有無を開くたびに見るなら、値ではなく関数を渡す。

## 6. 要件の直しの候補

| 番号 | 要件 | 問題 | 直しの案 |
|---|---|---|---|
| R1 | 4.2 と 4.4 | 食い違う。「無いときの動き」には案内の表示が含まれる（2.5）が、4.2 は案内を出さないと決めている | 4.2 に「4.4 の指定が有効なときを除く」を足す |
| R2 | 2.5 | `AREKA_USER_ROOT` が絶対パスでも作れない場合が抜けている。今は exe の隣へ倒れ（2.1 の 2）、3.1 に反する | 2.5 の条件を「MSIX 版の起動で、決めた利用者ごとの置き場を使えないとき」に広げる |
| R3 | 3.1 | 写しに失敗したとき、今は入れ先のゴーストで続ける。`AREKA_ROOT` で入れ先を指した場合も写さない | 写しに失敗したら起こさない、と書くか、「OS が断る書き込みを試みること」は違反に数えない、と書く。利用者が自分で入れ先を指した場合は対象外と書く |
| R4 | 3.3〜3.6・8.4 | 働く場面が無い（2.4） | 未決事項 4 の「ほかの案」を採り、1 行にする |
| R5 | 1.5・2.7 | 中継が identity を持たないと両方が空振りし、zip 版の置き場に控えを書くことがある（3.5） | 「中継は zip 版の置き場に控えを書かない」を足すか、7.5 の対象にこの場面を名指しで書く |
| R6 | 2.3 | 主語が areka だけで、中継を含まない | 主語に中継を足す（R5 と一緒に直せる） |
| R7 | 7.4 | SHIORI の補助が起きてゴーストが話すこと・ログに出た置き場がエクスプローラーで同じ場所に見えることが無い | 2 項目を足す |
| R8 | 8.2 | Windows の「設定」のアプリの「リセット」でも、アプリのデータが消える（未確認）。アンインストールだけでは説明が足りない | 実機で確かめ、消えるなら「リセット」も書く |
| R9 | 5.3 | 「見つからない」をいつ見るかが無い | 「help のページを開くとき」と書く。5.1 の書き方に揃う |
| R10 | 末尾の「確かめていない Windows の動き」 | 自分の `LocalState` への書き込みが回されないことが前提に入っていない | 1 行足す |

## 7. 規模とリスク

- **規模: M（3〜7 日）**。見ない案なら本番のコードは 300 行前後の見込みで、ほとんどが既にある口への分岐。残りの手間は実機の確かめと説明書。印を持つ案を採ると 1〜2 日増える。
- **リスク: 中**。コードの直しは今の型に沿うので低い。実機でしか決まらない前提が 4 つあり（中継の identity・別名の置き場と名前・`LocalState` が回されないこと・補助プロセス）、うち中継の identity は要件を変えうる。

## 8. 設計へ持ち越す調べ

実機で確かめる物（優先の順）:

1. Store 版の Claude Desktop が別名から起こした中継が、identity を持つか。
2. 組んだ `LocalState` のパスが `ApplicationData.Current.LocalFolder` と同じで、書いた物がエクスプローラーで同じ場所に見えるか。
3. 別名の本当のパス。`%LOCALAPPDATA%\Microsoft\WindowsApps\` の直下のほかに、ファミリー名のフォルダの下にもできるか。できるなら、名前がほかのパッケージとぶつからない方を help に載せられる。
4. 補助の exe 3 種が入れ先から起き、ゴーストが話すか。
5. 別名から起こした areka の作業フォルダ。`--install` の相対パスは今のフォルダから読む（`startup.rs:87-105`）。包まれたアプリはショートカットの作業フォルダを受け継がないと文書にあり、別名の場合は書いていない。
6. 入れ先の `README.txt` を `--help` で関連付けのアプリが開けるか（`crates/areka/src/cli/help.rs`）。
7. `%TEMP%` に書いた物の行き先。
8. 「リセット」とアンインストールで `LocalState` が消えるか。

1〜3 は、小さな試しの exe を `-Register` で登録すれば、この spec の実装より前に測れる。

机の上で決める物: 判定の公開の型・`Signals` への入れ方・`Reason` の名前・記録の項目・help の型・説明書の文。

`msix-package-build` への申し送り:

- 別名の数の食い違い（3.4）と、中継の `Application` をスタートメニューに出さない指定。
- 中継は標準入出力で話すので、別名の宣言の `desktop4:Subsystem`（`console`）が要るかを確かめる。
- 許可表に `initial_install.nar` を足さない。

## 9. 決め事

### 9.1 開発者が決める（2026-12-23 に全件を推奨案で承認。ただし 8 は「設計は仮の答えで進め、測りは実装の最初のタスク」に決めた）

1. `initial_install.nar` を MSIX 版で見るか（未決事項 4・R4）。推し: 見ない。
2. 置き場を使えないときに告知して止めるか（未決事項 3・R2）。推し: 止める。`AREKA_USER_ROOT` を使えないときも同じ。
3. MSIX 版でも `AREKA_USER_ROOT`・`AREKA_PROFILE_DIR` を効かせるか（未決事項 2）。推し: 効かせる。今の `decide` の頭の段をそのまま使える。
4. identity が別のアプリの物なら zip 版として扱うか（未決事項 1）。推し: 扱う。関数 1 つと比べ 1 つで済む。
5. 別名が無いときの help のページ（未決事項 5・R9）。推し: 別名のパスと、有効にする方法を書く。
6. 中継が identity を持たなかったときの扱い（R5・R6）。推し: 実機で測り、持たなければ控えなしで動かす。
7. 写しに失敗したときにゴーストを起こすか（R3）。推し: 起動は今の確かめのまま止まり、切替は切替の失敗として扱う。
8. 実機の測り（8 の 1〜3）を設計の前に行うか。推し: 行う。開発者の PC での作業が要る。
9. 要件の直し R1・R7・R8・R10。推し: どれも入れる。

未決事項 6（`areka` と打ったときにどちらが立つか）は、コードに関わらない。仮の答えのままでよい。

### 9.2 設計で決められる（2026-12-23 に決めた。答えは 11.1）

1. 判定の置き場。推し: `areka-user-data`（5.1 の C）。
2. 専用のフォルダの場所の取り方。推し: ファミリー名から組む（3.2 の A）。
3. 自分のパッケージかの見分け。推し: `GetCurrentPackagePath` と比べる（3.1）。
4. 止める所。推し: `log_file::start()` の前（5.2 の 1）。
5. `LocalState` の直下を使うか、1 段置くか。
6. 段の順。推し: 使える環境変数 → MSIX → winget の控え → 書けるか。
7. 確認を省いたことの表し方。推し: `RuntimeCheck` と `RuntimeReport` に 1 つずつ足す（5.4）。
8. help へ渡す型と、別名の有無を見る時点（2.6）。
9. 要件 1.2 の記録を置き場の記録（2.8）と分けるか。中継の記録は ASCII だけにする決まりがある。
10. テストで判定を差し替える形。推し: 値を渡す。環境変数の口は作らない（利用者の環境で働くと、置き場が変わる）。

## 10. 出どころ

リポジトリの外で読んだ物（2026-12-23）。`learn.microsoft.com` と `devblogs.microsoft.com` は開けなかったので、GitHub にある文書のソースを読んだ。

- 包まれたアプリの動き: `MicrosoftDocs/msix-docs` の `msix-src/desktop/desktop-to-uwp-behind-the-scenes.md`・`desktop-to-uwp-prepare.md`
- identity の調べ方: 同 `msix-src/detect-package-identity.md`、`MicrosoftDocs/sdk-api` の `appmodel/nf-appmodel-getcurrentpackagefamilyname.md`・`nf-appmodel-getcurrentpackagepath.md`
- 子のプロセスの方針: `MicrosoftDocs/sdk-api` の `processthreadsapi/nf-processthreadsapi-updateprocthreadattribute.md`
- 既知のフォルダの旗: 同 `shlobj_core/ne-shlobj_core-known_folder_flag.md`
- LocalFolder: `MicrosoftDocs/winrt-api` の `windows.storage/applicationdata.md`・`applicationdata_localfolder.md`
- 別名: `MicrosoftDocs/windows-dev-docs` の `hub/apps/desktop/modernize/desktop-to-uwp-extensions.md`、`MicrosoftDocs/winrt-related` の `element-uap3-appexecutionalias.md`
- 上流のソース: crates.io の `windows-reactor` 0.101.0・`windows-core` 0.101.0・`windows-bindgen` 0.103.1
- 別名のファイルの形・子のプロセスの報告・`%TEMP%` の実験: 検索結果の要約だけを読んだ（[Inside MSIX](https://devblogs.microsoft.com/insidemsix/activation-via-command-line/)・[Cygwin のメーリングリスト](https://sourceware.org/pipermail/cygwin-patches/2021q1/011255.html)・[MSIX のフォーラム](https://techcommunity.microsoft.com/t5/msix/are-child-processes-quot-break-away-quot-or-not-by-default/m-p/1671578)・[Advanced Installer](https://www.advancedinstaller.com/msix-temp-folder-access.html)）。二次の資料なので、根拠にはしていない

## 11. 設計で決めたこと（2026-12-23・`/kiro-design`）

- **調べの種類**: 今の仕組みを広げる形なので、結び目だけを読む軽い調べ。Windows の文書は 3 節の結果を使い、新しくは調べていない。
- **使ったスキル**: `japanese-writing`（文の書き方）。`.kiro/steering/logging.md`（記録のレベルと欄）。
- **番号の読み替え**: この文書の 1〜8 節は、直す前の要件の番号で書いてある。今の要件では、3.3 が「`initial_install.nar` を見ない」、3.4 が「写せないとき」、2.9 が「identity の無い中継」、7.5 が「先に測る」、7.6 が「違えば設計を直す」。

### 11.1 9.2 の答え

| 9.2 の番号 | 決めたこと |
|---|---|
| 1 | `areka-user-data` の `package.rs`。areka へは `areka-session` の `package.rs` を通して配る |
| 2 | ファミリー名から組む。親の `Packages\<ファミリー名>` が無ければ「取れない」。親が在って `LocalState` だけが無ければ作る（検証で直した） |
| 3 | `GetCurrentPackagePath` と比べる。比べ方は `within.rs` の `is_same_or_below`（在るいちばん深い親を `canonicalize` し、部品ごとに比べる）で、入れ先の守りと分け合う |
| 4 | `readonly::engage` の後、`log_file::start()` の前（`write_failure::check_user_root`） |
| 5 | `LocalState` の直下。1 段置くとパスが長くなる |
| 6 | 使える環境変数 → `LocalState` → 使えない。MSIX 版では winget の控えと書けるかを見ない |
| 7 | `RuntimeCheck::SkipPackaged` と `RuntimeReport::Skipped`。「無いふり」を先に見る |
| 8 | `Option<BridgeCommand>`（隣・別名。分からないときは今と同じ `None`）。別名の在否はページを開くたびに見る |
| 9 | 分ける。判定は `package_run`、置き場は今の `user_data_layout` |
| 10 | 値を渡す。環境変数の口は作らない |

### 11.2 コードを読んで足した発見

- **切替の写しの失敗は、今の順番では「今のゴーストを続ける」にできない**。`accept_switch`（`ghost_switch_entry.rs`）は kanade へ切替を送ってから `switch_copy::start` を呼ぶ。失敗が分かるころには前のゴーストが止まっている。落ちた切替先が既定のゴーストなら致命になる（`ghost_switch_boot.rs`）。→ MSIX 版では送る前に写す。
- **2 体目以降は `boot_extra_seat_with` を必ず通る**（`ghost_seat_extra.rs`）。呼び出し・復元・引数の 3 つとも、起こす直前の 1 か所で断れる。`switch_copy.rs`（冒頭の説明を除く）と `ghost_call.rs` は変えなくてよい。
- **入れる先は、先頭の根が消えていると次の根になる**（`CatalogDestinations` の `head_skipped`）。写しの失敗とは別に、入れ先へ書く道がもう 1 つある。→ 答えの出口で断る。空のパスを返せば `areka-nar` が「根が実在しない」で断る（`areka-nar/src/install.rs` の `create_at`）。シェルに同じ前例がある。
- **更新には「対象を断る」道が既にある**（`refuse_alias`・語は `readonly`）。写しに失敗した対象も同じ道で断る。印は分け、記録の理由を事実に合わせる。
- **位置の引数と `--ghost` の絶対パスは写さない**（`boot_config.rs` の `resolve_boot_with`）。入れ先の中を直に指されると入れ先で動くので、起動の口で断る。
- **並びに利用者ごとの置き場の印が無いのは `AREKA_ROOT` を設定したときだけ**（`listed_from`）。要件 3.1 の対象外を、環境変数を読み直さずに見分けられる。
- **`main.rs` の本文を見る試験の前例**がある（`readonly_body_tests.rs`・`main_winapp_log_tests.rs`）。起動の順をこの形で固定する。
- **中継は Claude の identity を受け継ぐかもしれない**。その場合も「別のアプリの物」になり、`AppxManifest.xml` の印で控えなしになる。

### 11.3 比べた案

| 決め事 | 採らなかった案 | 理由 |
|---|---|---|
| 入れ先を守る方法 | `copy_for_write` の答えを `Result` に変える | 今の呼び手と試験が全部変わり、zip 版の道にも触る。被せる 1 段なら zip 版は今の関数のまま |
| 同 | 写しに失敗したら、まだ無い写し先のパスを返す | 後の段で「ゴーストが無い」という別の告知になり、理由が伝わらない |
| 使えない置き場の表し方 | `Layout` を列挙に変える | 読み手と試験が多い。欄 1 つなら、読むのは起動の口だけで済む |
| 入れ先に居る印 | `WindowsApps` のパス | `-Register` のフォルダと、別のドライブの入れ先を取りこぼす |
| 切替の写し | 背景で写し、終わったら要求を出し直す | 待つ間の新しい状態が増える。写しは 1 回だけなので、測って長ければ替える |
| help へ渡す物 | 関数を渡す | 値と、試験で差し替えられる確かめに分ける方が読みやすい |

### 11.4 まとめ直し

- **同じ問題としてまとめた物**: 写しの失敗・並びの順・根の消失・直の指定は、どれも「書く先が入れ先になる」という 1 つの問題なので、`refuses_install_folder` 1 つで見る。環境変数で決めた置き場が入れ先の中のときだけは、その前に起動を止める（11.7）。
- **既にある物を使った所**: 告知（`AlertScene::MemoryWrite`）・控えなしの道・更新の断り・`exe_dir` が `None` なら `initial_install.nar` を見ない決まり。
- **作らなかった物**: 新しいクレート・identity を読む trait・新しい告知の文面・WinRT の束縛・判定を替える環境変数。

### 11.5 残るリスク

外れると骨組みが変わる前提は、design.md の「実機の測り」の表の M1・M2・M5・M6・M17。M17 のほかは最初のタスクで測る。

### 11.6 検証の指摘を受けて直したこと（2026-12-23・design-validation.md）

- 重大 1 のうち比べ方: `is_same_or_below` を足した。`copy.rs` の `is_within` は綴りだけを比べるので、土台として使い、前段でパスを揃える。写しの検査は今のまま。
- 重大 1 のうち環境変数: 要件の追記になるので決めず、開発者の判断に回した。答えは 11.7。
- 重大 2: `LocalState` を作る条件を、親の在否にした。
- 小さな誤り 10 件: すべて反映した。6 は、エイリアスの印を使い回すと記録で区別できないので、`TargetSpec` に印を 1 つ足し、エイリアスの記録はそのままにした。

### 11.7 設計の議論で決めたこと（2026-12-23・開発者が 3 件とも推奨案で承認）

| 議題 | 決めたこと | 採らなかった案 | 直した所 |
|---|---|---|---|
| 環境変数が MSIX 版の入れ先の中を指す | 何かを作る前に、告知して終了コード 1 で止める。読み取りだけの起動は止めない。中継は控えなし | 絶対パスなので使う・無いものとして専用のフォルダで続ける | 要件 2.4・2.5・2.7、design.md の UserRootDecision・BootGate・図・試験 |
| 入れ先から直に起こした `areka.exe` に identity が無い | zip 版の起動として動かし、warn を残す | 告知して止める | 無し（設計のまま） |
| 切替の前の写し | 同期で行い、M18 で 1 秒を超えたら背景に出す | 初めから背景で写す | 無し（設計のまま） |

- 止める判断は `decide` に入れず、`env_inside_install` に分けた。`decide` は綴りだけで決める純粋な関数で、入れ先かどうかはフォルダの実体を見ないと分からないため。`AREKA_PROFILE_DIR` も `Signals` には入っていない。
- 無いものとして続ける案を採らないのは、利用者が決めた場所と違う所へ黙って記憶を書くことになるため。
