# MSIX 版の作り方と確かめ方

MSIX は、Windows のアプリを 1 つのファイルにまとめて入れる形式（パッケージ）です。この文書は、areka の MSIX を作り、手元の PC で確かめ、片付けるまでの手順を書きます。

コマンドは PowerShell 7 で打ちます（Windows の機能を有効にする 1 つだけは別で、その項に書きます）。リポジトリが `C:\home\maz\git\areka` に在る形で書いているので、ほかの場所に置いた人はこの部分を読み替えてください。「管理者の窓」は、管理者として開いた端末のことです。そう書いていないコマンドは、普通の端末で打ちます。

各スクリプトの引数と終了コードは、`Get-Help` で読めます。

```powershell
Get-Help C:\home\maz\git\areka\tools\package.ps1 -Full
```

```powershell
Get-Help C:\home\maz\git\areka\tools\msix-local.ps1 -Full
```

この文書の操作が使う終了コードは次のとおりです。

| 終了コード | 意味 |
|---|---|
| 0 | 成功 |
| 1 | 途中で失敗した |
| 2 | 確かめた結果が不合格（`sandbox`・`wack`・`package.ps1 -Check`） |
| 3 | 引数の誤りか、前提が欠けている。何も始めていない |

## 1. 要る道具と入れ方

| 道具 | 使う所 | 入れ方 |
|---|---|---|
| Windows 11（64 ビット版） | 全部 | |
| PowerShell 7.3 以上 | 全部 | 下のコマンド |
| git（`PATH` に在ること） | MSIX を作る（無いと終了コード 3 で止まる） | [Git のページ](https://git-scm.com/downloads/win) |
| Rust（stable）と、Visual Studio か Build Tools | MSIX を作る | [rustup](https://rustup.rs/) と Visual Studio Installer |
| Visual Studio の部品 `Microsoft.VisualStudio.Component.VC.Tools.ARM64` | MSIX を作る（x64 だけを作るときも要る） | Visual Studio Installer の「個別のコンポーネント」 |
| `cargo-about` と `cargo-deny` | MSIX を作る（ライセンスの一覧と検査） | 下のコマンド |
| Windows SDK（`makeappx.exe`・`makepri.exe`・`signtool.exe`） | 作る・署名する | [Windows SDK のページ](https://developer.microsoft.com/windows/downloads/windows-sdk/) |
| Windows App Certification Kit（WACK。ストアの検査の一部を手元で回す道具） | 6 章 | Windows SDK のインストーラーで「Windows App Certification Kit」を選ぶ |
| Visual Studio の部品「MSIX Packaging Tools」（`Microsoft.VisualStudio.ComponentGroup.MSIX.Packaging`） | 依存のファイル `VCLibs` の取り寄せ元（5 章） | Visual Studio Installer の「個別のコンポーネント」 |
| Windows Sandbox（使い捨ての Windows を窓の中で動かす機能。Home エディションには無い） | 6 章 | 3 章 |

PowerShell 7 を入れるコマンドです。

```powershell
winget install --id Microsoft.PowerShell --source winget
```

`cargo-about` を入れるコマンドです。

```powershell
cargo install cargo-about --version 0.9.2 --locked
```

`cargo-deny` を入れるコマンドです。

```powershell
cargo install cargo-deny --version 0.20.2 --locked
```

rustup のターゲット（作る CPU の種類の指定）は、`tools/package.ps1` が足します。

## 2. 作り方と、できる物

`-Msix` を付けると、配布用の zip と一緒に MSIX を作ります。どれにも署名しません。通信するのは、同梱のゴーストを取り寄せるときと、足りない rustup のターゲットなどを取るときです。

x64 と arm64 の両方を作るコマンドです。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -Arch all -Msix
```

x64 だけを作るコマンドです。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -Arch x64 -Msix
```

できる物は `C:\home\maz\git\areka\target\package\` に置かれます。下の表の `{版}` は areka の版（例 `0.4.1`）で、パッケージの中の版は後ろに `.0` を付けた `0.4.1.0` になります。`0.4.1-rc.1` のような接尾辞の付いた版からは作れません。

| ファイル | 中身 | `-Arch x64` | `-Arch all` |
|---|---|---|---|
| `areka-{版}-x64.zip` と `.sha256` | 配布用の zip と検証用の値 | 作る | 作る |
| `areka-{版}-arm64.zip` と `.sha256` | 同じ（arm64） | 作らない | 作る |
| `areka-{版}-x64.msix` | x64 の MSIX | 作る | 作る |
| `areka-{版}-arm64.msix` | arm64 の MSIX | 作らない | 作る |
| `areka-{版}.msixbundle` | 2 つの `.msix` をまとめた束 | 作らない | 作る |
| `areka-{版}.msixupload` | ストアへ提出するファイル | 作らない | 作る |

手元用の値（下の「Identity の渡し方」）で作ると、MSIX の 4 種類は名前の頭が `areka-localdev-` になります。zip の名前は変わりません。

`-Msix` を付けると、作り始める前に、前に作った同じ版の束と提出用のファイルが消えます。`-Arch x64` のように新しい束を作らないときも同じです。消えるのは、これから作る物と同じ種類（手元用かストア用）だけです。

### Identity の渡し方

Identity は、Windows がパッケージを見分ける値です。次の 3 つがあります。

| 引数 | 環境変数 | 意味 |
|---|---|---|
| `-MsixName` | `AREKA_MSIX_NAME` | パッケージの名前 |
| `-MsixPublisher` | `AREKA_MSIX_PUBLISHER` | 発行者（`CN=...` の形） |
| `-MsixPublisherDisplayName` | `AREKA_MSIX_PUBLISHER_DISPLAY_NAME` | 画面に出る発行者の名前 |

- 3 つとも渡さないと、手元で試すための値（手元用）で作ります。手元用の物はストアへ提出できません。
- ストア用の値は Partner Center（Microsoft Store の開発者向けの管理画面）に在ります。値はリポジトリに書きません。
- 引数と環境変数の両方が在る値は、引数が効きます。1 つか 2 つだけを渡すと、終了コード 3 で止まります。
- `-MsixPublisher` の値は `, ` を含むことがあるので、引用符で囲みます。囲まないと、後ろが別の引数になります。

引数で渡すコマンドの例です。値は架空の物なので、自分の値に替えます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -Arch all -Msix -MsixName 12345.example -MsixPublisher "CN=00000000-0000-0000-0000-000000000000" -MsixPublisherDisplayName "Example Publisher"
```

環境変数で渡すときは、同じ端末で次の 3 つを打ってから、`-Arch all -Msix` のコマンドを打ちます。値はその端末を閉じるまで残り、後の回もストア用になります。手元用を作るときは、新しい端末を開きます。

```powershell
$env:AREKA_MSIX_NAME = '12345.example'
```

```powershell
$env:AREKA_MSIX_PUBLISHER = 'CN=00000000-0000-0000-0000-000000000000'
```

```powershell
$env:AREKA_MSIX_PUBLISHER_DISPLAY_NAME = 'Example Publisher'
```

## 3. 開発者の手で行う作業

次の 4 つは、管理者の許可か本人の画面の操作が要るので、開発者が行います。

### 証明書の信頼

Windows は、信頼する証明書で署名した MSIX だけを入れます。手元用の証明書は、4 章の `sign` が作ります。

- [ ] `sign` を回した後、管理者の窓で次を打ち、証明書をこの PC の信頼に足す

  ```powershell
  certutil -addstore TrustedPeople "C:\home\maz\git\areka\target\msix-local\areka-localdev.cer"
  ```

  `sign` も同じコマンドを印字します。ただし、リポジトリのパスに日本語などの ASCII でない文字が在ると、印字されるパスが `\uXXXX` の形になって打てません。そのときは本当のパスを `"` で囲んで打ちます。

- [ ] 確かめが全部終わったら、信頼から消す。手順は 4 章の「証明書の片付け」

### WACK

- [ ] 6 章の「WACK」の手順を、管理者の窓で行う。回している間（約 1 分半）は areka の窓がひとりでに開いて閉じることがあるので、マウスとキーボードに触らない

### Windows Sandbox の有効化

- [ ] 有効にした後は PC の再起動が要るので、ほかのアプリの作業を保存してから始める。管理者の **Windows PowerShell**（PowerShell 7 ではない方）で次を打つ

  ```powershell
  dism.exe /online /enable-feature /featurename:Containers-DisposableClientVM /all /norestart
  ```

  このコマンドは再起動しません。PowerShell 7 の `Enable-WindowsOptionalFeature` は、ストアから入れた PowerShell 7 で失敗したことがある（エラー `0x80040154`）ので使いません。

- [ ] スタートメニューの「電源」から、PC を再起動する
- [ ] 次を打ち、`True` が出ることを確かめる

  ```powershell
  Test-Path C:\Windows\System32\WindowsSandbox.exe
  ```

### Identity の値

ストア用の MSIX を作るときだけ要ります。

- [ ] Partner Center で areka の製品を開き、製品の ID のページ（「製品管理」の「製品 ID」）で、`Package/Identity/Name`・`Package/Identity/Publisher`・`Package/Properties/PublisherDisplayName` の 3 つを確かめる
- [ ] 2 章の「Identity の渡し方」で、その 3 つを渡して作る

## 4. 署名して入れ、外すまで

`tools/msix-local.ps1` で行います。この章の操作が扱えるのは手元用の MSIX だけで、ストア用の物は断ります。下のコマンドの版（`0.4.1`）は、作った版に替えます。

手元用の MSIX とストアから入れた areka は、Windows からは別のアプリに見え、両方入ります。どちらもコマンド `areka` と `areka-mcp-bridge`（別名。パッケージが登録する起動用の名前）を持ちますが、効くのはどちらか一方だけです。

### 署名

2 章で作った束の写しに署名します。元のファイルは変わりません。束に署名すると、中の `.msix` にも効きます。初回は、証明書を今の利用者の証明書の置き場に作ります（期限 2 年）。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 sign -Path C:\home\maz\git\areka\target\package\areka-localdev-0.4.1.msixbundle
```

署名した写しは `C:\home\maz\git\areka\target\msix-local\signed\` に置かれます。続けて、3 章の「証明書の信頼」を行います。

### 入れる・入れ直す

入っている手元用の areka が動いていれば、先に終了します。**同じ版か新しい版が入っていると、外してから入れるので、MSIX 版の記憶（ゴーストの記憶・設定・ログ）が消えて戻りません。** 古い版が入っているときは更新になり、記憶は残ります。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 install -Path C:\home\maz\git\areka\target\msix-local\signed\areka-localdev-0.4.1.msixbundle -DependencyPath C:\home\maz\git\areka\target\msix-frameworks
```

`-DependencyPath` は、依存のフレームワーク（areka が使う Microsoft の部品のパッケージ）を置いたフォルダです。用意は 5 章です。この PC に全部入っていれば省けます。入ると、パッケージの名前と版が印字されます。

### 起動して確かめる

**`%LOCALAPPDATA%\areka` が在る PC（winget 版を使ったことがある PC など）では、そのまま起動しないでください。** MSIX 版もそのフォルダを使う見込みで、winget 版の本物の記憶に書き込みます。今の areka には、パッケージの中で動いていることを見分ける処理がまだ無いためです。

記憶とログの置き場は、起動のしかたで変わります。

| 起動のしかた | 置き場 | 外したとき |
|---|---|---|
| 環境変数 `AREKA_USER_ROOT` で試し用のフォルダを指す（下の手順） | そのフォルダ | 残る |
| そのまま起動する。`%LOCALAPPDATA%\areka` が無い | `%LOCALAPPDATA%\Packages\areka.LocalDev_n827cc1x854pp\LocalCache\Local\areka\` | 消える |
| そのまま起動する。`%LOCALAPPDATA%\areka` が在る | `%LOCALAPPDATA%\areka`（見込み。実機で確かめていない） | 残る（見込み） |

スタートメニューから起動すると、下の手順の環境変数は渡りません。試すときは、新しい端末を開いて、次の 3 行をまとめて打ちます。前から使っている端末に `AREKA_PROFILE_DIR` か `AREKA_ROOT` が残っていると、試し用のフォルダの外を使うことがあるためです。1 行目で試し用のフォルダを指し、2 行目で起動し、3 行目で環境変数を消します。フォルダは、無ければ作られます。`-RedirectStandardOutput` は省かないでください。付けずに起動して環境変数が渡ることは、確かめていません。

```powershell
$env:AREKA_USER_ROOT = 'C:\home\maz\git\areka\target\msix-trial'
Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\areka.exe" -RedirectStandardOutput C:\home\maz\git\areka\target\msix-trial-out.log
Remove-Item Env:AREKA_USER_ROOT
```

`areka` とだけ打つと、winget 版も入っている PC では、そちらが起動することがあります。上のように、別名の場所を全部書きます。

ゴーストが出て話し始めたら、起動しています。動いているのが MSIX 版かは、次で確かめます。`C:\Program Files\WindowsApps\areka.LocalDev_` で始まる行が在れば、MSIX 版です。

```powershell
Get-Process areka | ForEach-Object Path
```

試し用のフォルダが使われているかは、ログで確かめます。`reason="env_var"` と、`user_root=` の後に試し用のフォルダが出ます。何度か起動したときは、一番下の行を見ます。出なければ、すぐに areka を終わらせます。

```powershell
Select-String -Path C:\home\maz\git\areka\target\msix-trial\profile\areka\logs\areka-*.log -Pattern 'event="user_data_layout"'
```

終わらせるときは、ゴーストを右クリックして「すべて終了」を選びます。外す前と入れ直す前にも、こうして終わらせます。

### 中継を確かめる

中継 `areka-mcp-bridge.exe` は、Claude Desktop と areka をつなぐプログラムです。ふだんは Claude Desktop が起こし、この PC の中で待ち受けている areka を番号（9801 など）で探します。winget 版の areka が動いていれば、そちらにつながることもあります。

次は、中継が別名で起き、標準入出力で答えるかを確かめるコマンドです。`AREKA_MCP_PORT` を `0` にするので、areka を探さず、動いていなくても確かめられます。中継は areka の情報の控えを記憶の置き場に書くことがあるので、`AREKA_PROFILE_DIR` で試し用のフォルダを指します。どちらの環境変数も中継だけに渡り、端末には残りません。全部をまとめて打ちます。

```powershell
$start = [Diagnostics.ProcessStartInfo]::new("$env:LOCALAPPDATA\Microsoft\WindowsApps\areka-mcp-bridge.exe")
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.Environment['AREKA_MCP_PORT'] = '0'
$start.Environment['AREKA_PROFILE_DIR'] = 'C:\home\maz\git\areka\target\msix-trial\profile\areka'
$bridge = [Diagnostics.Process]::Start($start)
$bridge.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"trial","version":"0"}}}')
$bridge.StandardInput.Close()
$bridge.StandardOutput.ReadToEnd()
```

`[bridge]` などを含む記録の行に混じって、次の JSON が 1 行出れば、つながっています。areka を探さない設定なので、エラーの形で正しい答えです。中継はひとりでに終わります。

```json
{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"Server not available: AREKA_MCP_PORT=0 (areka does not listen)"}}
```

### 外す

**外すと、パッケージの中の記憶（上の表で「消える」と書いた置き場）も一緒に消えて戻りません。** 残したい記憶は先に写してください。手元用の areka が動いていれば、終了してから打ちます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 remove
```

外すのは手元用のパッケージだけで、ストアから入れた areka・zip 版・依存のフレームワークは残ります。

### 証明書の片付け

6 章の Sandbox と WACK まで終わってから行います。先に片付けると、Sandbox の確かめの前に署名からやり直しになります。

`sign` が作った証明書を消します。この PC の信頼に同じ証明書が残っていれば、それを消すコマンドを印字します。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 clean-cert
```

印字されたコマンドを、管理者の窓で打ちます。`<拇印>` は印字された英数字（証明書を見分ける値）です。

```powershell
certutil -delstore TrustedPeople <拇印>
```

拇印を控え忘れたときや、前に作った証明書が信頼に残っていないかを見るときは、次を打ちます。

```powershell
Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Subject -eq 'CN=areka-localdev' | Format-List Thumbprint, NotAfter
```

## 5. 依存のフレームワークの取り寄せ

areka の MSIX は、次の 2 つに依存します。入れる先の PC に無ければ、`.msix` か `.appx` のファイルを `install` と `sandbox` に渡します。下のコマンドは、`C:\home\maz\git\areka\target\msix-frameworks\` に 2 つをそろえます。スクリプトは下の階層まで探し、CPU の種類と版が合う物を選びます。

### Windows App Runtime

NuGet（.NET の部品の配布サイト）のパッケージ `Microsoft.WindowsAppSDK.Runtime` の中に在ります。版は、areka が要る版（`crates/areka-reactor/src/api.rs` の `REQUIRED_RUNTIME`。今は `2.6.4.0`）以上にします。約 170 MB です。このパッケージには Microsoft の使用許諾があるので、[NuGet のページ](https://www.nuget.org/packages/Microsoft.WindowsAppSDK.Runtime/2.6.4)で読んで同意できるときに取り寄せます。

置き場を作ります。

```powershell
New-Item -ItemType Directory -Force C:\home\maz\git\areka\target\msix-frameworks
```

取り寄せます。

```powershell
Invoke-WebRequest -Uri https://api.nuget.org/v3-flatcontainer/microsoft.windowsappsdk.runtime/2.6.4/microsoft.windowsappsdk.runtime.2.6.4.nupkg -OutFile C:\home\maz\git\areka\target\msix-frameworks\windowsappsdk-runtime.zip
```

展開します。要るファイルは、展開先の `tools\MSIX\win10-x64\` などに在る `Microsoft.WindowsAppRuntime.2.msix` です。

```powershell
Expand-Archive -Path C:\home\maz\git\areka\target\msix-frameworks\windowsappsdk-runtime.zip -DestinationPath C:\home\maz\git\areka\target\msix-frameworks\windowsappsdk-runtime -Force
```

### VCLibs

1 章の「MSIX Packaging Tools」を入れると、x64 用のファイルが Visual Studio のフォルダの外に置かれます。それを写します。arm64 の PC では、`Microsoft.VisualStudio.Component.UWP.VC.ARM64` も入れ、コマンドの 2 か所の `x64` を `arm64` に替えます。

```powershell
Copy-Item -LiteralPath "${env:ProgramFiles(x86)}\Microsoft SDKs\Windows Kits\10\ExtensionSDKs\Microsoft.VCLibs.Desktop\14.0\Appx\Retail\x64\Microsoft.VCLibs.x64.14.00.Desktop.appx" -Destination C:\home\maz\git\areka\target\msix-frameworks
```

## 6. Sandbox と WACK の回し方と読み方

### Windows Sandbox

何も入っていない Windows で areka が起動するかを確かめます。この PC には何も入れないので、証明書を信頼に足していなくても回せます。ただし、4 章の `sign` で署名した物が要ります。3 章の「Windows Sandbox の有効化」を先に済ませ、ほかの Sandbox は閉じておきます。

打つと Sandbox の窓が開き、中で操作しなくても結果が出て、窓はひとりでに閉じます（約 3 分）。その間は窓を閉じないでください。`-DependencyPath` は省けません。この PC に入っている部品は数えないので、5 章の 2 つをフォルダにそろえます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 sandbox -Path C:\home\maz\git\areka\target\msix-local\signed\areka-localdev-0.4.1.msixbundle -DependencyPath C:\home\maz\git\areka\target\msix-frameworks
```

次の 3 つを 1 行ずつ `PASS` か `FAIL` で印字し、最後に `result:` の行を出します。

| 項目 | 意味 |
|---|---|
| `ghost window opened` | ゴーストの窓が開いた |
| `talk started` | トークが始まった |
| `no SHIORI connection failure` | SHIORI（ゴーストの会話を作る部品）につながらない失敗が無い |

判定は areka のログだけで行うので、絵が正しく描かれたことまでは分かりません。結果（`verdict.txt`）とログ（`out\logs\`）は `C:\home\maz\git\areka\target\msix-local\sandbox-<日時>\` に残ります。このフォルダは自動では消えません。600 秒待っても結果が無いと不合格にして最後に進んだ段を印字し、Sandbox は調べられるように開いたままにします。次に回す前に閉じてください。

`tools/msix-sandbox-guest.ps1` は、`sandbox` が Sandbox の中で回すスクリプトです。**手で回さないでください。** 証明書と areka を入れた後、回した機械を停止します。

### WACK

WACK は手元の目安です。合否を決めるのはストアの認定（提出した物を Microsoft が審査すること）です。

WACK には x64 の `.msix` を渡します。手元用の物は、先に普通の端末で署名します。4 章で束に署名していても、`.msix` の署名済みの写しは別に要ります。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 sign -Path C:\home\maz\git\areka\target\package\areka-localdev-0.4.1-x64.msix
```

ストア用の物は署名せず、`C:\home\maz\git\areka\target\package\areka-0.4.1-x64.msix` を渡します。署名の無い手元用の物を掛けると、署名した物と同じ結果でした（2026-12-25）。ストア用の値で作った物と束（`.msixbundle`）を WACK に掛けたことは、まだありません。提出用の `.msixupload` は受け付けません。

**回している間（約 1 分半）は、areka の窓がひとりでに開いて閉じることがあります。マウスとキーボードに触らないでください。** 管理者の窓（PowerShell 7）で打ちます。測った回では、WACK はパッケージを入れずに調べ、`%LOCALAPPDATA%\areka` に新しい記録は増えませんでした。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 wack -Path C:\home\maz\git\areka\target\msix-local\signed\areka-localdev-0.4.1-x64.msix
```

全体の結果と、`PASS` でない項目とその文を印字します。画面では日本語が `\uXXXX` になるので、`C:\home\maz\git\areka\target\msix-local\wack-<日時>.txt` を読みます。同じ名前の `.xml` が WACK の報告書です。

終了コードは全体の結果だけで決まり、`PASS` と `WARNING` は 0 です。0 でも、任意の検査（落ちても全体を不合格にしない検査）の `FAIL` が印字されることがあります。2026-12-25 に版 0.4.0 の x64 の `.msix` を掛けると、全体は `WARNING` で、次の 3 つが出ました。

| 項目の名前 | 結果 | 中身 |
|---|---|---|
| アプリケーション数 | `FAIL`（任意） | パッケージにアプリが 2 つ在る（areka と、Claude Desktop と areka をつなぐ中継 `areka-mcp-bridge.exe`）。ストアがこれで断るかは分からない |
| ブロック済みの実行可能ファイル | `FAIL`（任意） | プロセスを起こす機能や `cmd.exe` などの文字を含むファイルが在る |
| DPIAwarenessValidation | `WARNING` | 中継の exe を調べられず、パッケージが画面の拡大率（DPI）に対応していないと出る |

## 7. ストアが版を断ったとき

パッケージの版は areka の版の後ろに `.0` を付けた物なので、版 0.4.1 は `0.4.1.0` になります。ストアが先頭の `0` を理由に断ったら、`tools/msix-common.ps1` の関数 `ConvertTo-MsixVersion` の次の行を変えます。

変える前:

```powershell
    Join-MsixVersion @($x, $y, $z, 0) $what
```

変えた後:

```powershell
    Join-MsixVersion @(($x + 1), $y, $z, 0) $what
```

変えた後は、版 0.4.1 が `1.4.1.0` になります。自動テストは 2 つの項目が落ちるので、次の 4 か所も直します。

| ファイルと項目 | 変える前 | 変えた後 |
|---|---|---|
| `tools/msix.selftest.ps1` の `msix version` | `@('0.4.1', '0.4.1.0')` | `@('0.4.1', '1.4.1.0')` |
| 同じ項目 | `@('0.0.0', '0.0.0.0')` | `@('0.0.0', '1.0.0.0')` |
| 同じ項目（渡す版の方を変える。先頭の 65535 に 1 を足すと上限を超えるため） | `@('65535.65535.65535', '65535.65535.65535.0')` | `@('65534.65535.65535', '65535.65535.65535.0')` |
| `tools/package.selftest.ps1` の `msix preflight` | `1.2.3.0` | `2.2.3.0` |

次で、`FAIL` の行が出ず、終了コードが 0 になることを確かめます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -SelfTest
```
