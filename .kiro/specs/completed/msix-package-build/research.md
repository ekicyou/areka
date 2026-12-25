# ギャップ分析: msix-package-build

- 調べた日: 2026-12-23（`/kiro-validate-gap`・要件の段の後）
- 要件の状態: 生成済み・未承認。この文書は要件の討議と設計の材料で、決めは書かない（「推し」は分析者の見立て）。
- 調べ方: リポジトリを読む。外の事実は、Microsoft が GitHub に置く文書の元ファイル、NuGet のパッケージの中身、公開のソースを直接読む。`learn.microsoft.com` と `devblogs.microsoft.com` はこの環境から開けず、検索の抜粋で読んだ所は【抜粋】と書く。
- **Linux の環境なので、ビルド・`makeappx`・`makepri`・署名・導入・Sandbox・WACK は 1 つも回していない**。Windows で測る物は 7 節に仮の答えと一緒に並べた。
- 印: 【確】＝元の文書・ソース・パッケージの中身で確かめた／【抜粋】＝検索の抜粋だけ／【推】＝記憶か推測。

## 1. 要約

- **土台は揃っている**。`tools/package.ps1` の `stage-{arch}`・zip の判定の関数・`-SelfTest` をそのまま使える。無いのは、マニフェスト・版の変換・`REQUIRED_RUNTIME` を読む口・MSIX 用の絵・包む段・手元の確かめのスクリプトの全部。
- **要件とぶつかる発見が 1 つある**。WACK の必須の検査「Platform appropriate files」は、x64 のパッケージに Arm のバイナリがあると不合格にすると文書に書かれている。今の要件 6.1（zip のファイルを全部入れる）どおりなら、x64 の `.msix` に `areka-shiori-host.arm64.exe` が入る（4.5 節）。実機の報告書では、この検査に任意の印が付いていた（11.6）。
- **ストアの版 `0.4.1.0` は断られる見込みが高い**。「1 つ目は 0 にできない」という決まりは、今は MSIX アプリ用のページに載っている（4.4 節）。
- **中継の別名は、隠した 2 つ目の Application で出すのが文書と前例に合う**。ただしストアの受け付けで免除（`HeadlessAppBypass`）を求められた前例がある（4.1 節）。
- 推しは案 C（`package.ps1` に段を足し、MSIX の関数は別ファイル、手元の確かめは別スクリプト）。規模 L（1〜2 週）・危うさは中（ストアと Sandbox の分は、Windows でしか確かめられない）。

## 2. 今の資産

| 資産 | 今の形 | この spec での使い道・制約 |
|---|---|---|
| `tools/package.ps1`（801 行・PowerShell 7） | 段は `Step` で直列。`stage-{arch}` を組む → zip → `Test-ZipContent` → 仮の名前 → 最後に改名。後始末は `finally` の `Invoke-Cleanup` の 1 か所。終了コード 0／1／2／3 | `stage-{arch}` の exe を MSIX にも使えば、要件 1.4（バイトの同じ exe）は自然に満たせる。仮の名前は `.zip.tmp` のように末尾へ足す形なので、MSIX では使えない見込み（`makeappx` は束の中の名前に拡張子を求める。4.8 節） |
| `Test-ZipContent`・`Read-PeInfo`・`Get-DeniedImports`・`Get-ZipEntryMap` | 判定 1〜8。許可の並びは関数の中に直接書いてある | `.msix` も zip なので `Get-ZipEntryMap` で開ける。**項目名は % 符号化される**（4.8 節）ので復号が要る。最上位の許可の並びに MSIX の管理ファイルを足す口が無い |
| `tools/package.selftest.ps1`（258 行） | 小さい PE と zip をその場で作って判定する。「`Step` は `Invoke-Cleanup` を持つ `try` の中だけ」「その `try` は 1 つ」を構文木で見張る | 足す段もこの `try` の中に置く。偽の `.msix`（zip）を作れば、Windows SDK なしで要件 6.7 を満たせる |
| `tools/tool-common.ps1` | `Get-ArekaVersion`・`Show-Ascii`・`Get-MsvcLinkPath` | 版の変換と `REQUIRED_RUNTIME` を読む関数の置き場の候補。`release.yml` は既にこれを読み込んでいる |
| `tools/test-all.ps1` | `-ChecksOnly` の組に段 `package check`（`package.ps1 -SelfTest`） | 今の段に混ぜるか、段を 1 つ足す |
| `tools/encoding-check.ps1` | `tools/*.ps1` の直下だけを検査する。端末へ出す文は ASCII、`cargo metadata` は `Invoke-Utf8Child` 経由 | 新しいスクリプトは `tools/` の直下に置くと見張りに入る。`dist/msix/` に `.ps1` を置くと見張りから外れる |
| `crates/areka-reactor/src/api.rs`・`runtime_check.rs` | `REQUIRED_RUNTIME` は `RuntimeVersion([2, 6, 4, 0])`、`FRAMEWORK_FAMILY` は `w!("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe")`。上流 `windows-reactor` の定数との一致は `lib_tests.rs` の `upstream_constants_match_ours` が見張る | どちらも Rust の定数で、PowerShell から読む口が無い。`FRAMEWORK_FAMILY` は `pub(crate)` |
| `crates/areka/icon/`・`tools/app-icon.ps1` | `app-{16,20,24,32,40,48,64,256}.png` と原画 `app.png`（1024×1024・約 70 KB）。`-Seed` に GDI+ で縮める関数がある | MSIX が要る 44・50・150 ピクセルの絵が無い |
| 補助 exe（`helper_select.rs`） | `can_run` では、arm64 の補助 exe を起こすのは arm64 の Windows だけ | **x64 の `.msix` に arm64 の補助 exe が無くても、動きは変わらない** |
| 記録のファイル | 記憶の置き場の `logs\` に日付ごとに書く（`log_file.rs`） | Sandbox の判定で使える。標準出力の取り込みに頼らずに済む |
| GPU の装置 | `D3D_DRIVER_TYPE_HARDWARE` だけで作る（`crates/wintf/src/ecs/graphics/core.rs` 169 行）。WARP へ落とす道は製品に無い | vGPU の無い Sandbox で動くかを左右する（4.9 節） |
| `.github/workflows/release.yml` | `windows-2025-vs2026` で `package.ps1 -Arch all` を呼び、zip と `.sha256` の名前を名指しで拾う | MSIX の指定を付けない呼び方の結果を変えなければ影響なし |

## 3. 要件ごとのギャップ

印: M＝無い／U＝実機か設計で確かめる／C＝今の形からの制約。

| 要件 | 使える物 | ギャップ |
|---|---|---|
| 1 一式を作る | `package.ps1` の段と後始末 | M: 指定の引数・包む段・束・upload。C: 仮の名前の付け方。C: 今の後始末は、失敗すると zip も消す（完成品が在る ⇔ 終了コード 0）。MSIX の段で落ちたときに zip も消えてよいかは要件に書かれていない |
| 2 マニフェスト | なし | M: 雛形。形は手元で組んで検証済み（4.2 節）。U: 2.2 と 2.3 の実機の動き |
| 3 Identity | なし | M: 引数・環境変数・形の検査。検査の決まりは SDK のスキーマにある（4.2 節） |
| 4 版 | `Get-ArekaVersion` | M: 変換の関数。U: 4.1 の `0.4.1.0` をストアが受け付けるか |
| 5 `REQUIRED_RUNTIME` | 定数と上流との一致のテスト | M: 読む口（5.2 節に案 4 つ） |
| 6 中身と検査 | `Test-ZipContent` | **C: 6.1 が WACK の必須の検査とぶつかる**（4.5 節）。M: 絵・PRI・読み戻し |
| 7 署名・入れる・外す | なし | M: 全部。U: 7.5 の同じ版の入れ直し（4.7 節） |
| 8 Sandbox | `Test-RunLog` の目印の文言 | M: 全部。C: Sandbox の中は Windows PowerShell 5.1 の見込み。U: GPU・記録の持ち出し |
| 9 WACK | なし | M: 全部。U: 報告書の XML の形 |
| 10 文書 | `doc/` の置き場 | M: 新しい文書 1 つ |

## 4. 外の事実

### 4.1 2 つの exe の別名（要件 2.2・2.3）

- 別名の拡張（`windows.appExecutionAlias`）には `Executable` を書ける。**本体と違う exe を指す前例がある**: Windows Terminal は、本体が `WindowsTerminal.exe` の Application の拡張に `Executable="wt.exe"` と書く。【確】[terminal の Package.appxmanifest](https://raw.githubusercontent.com/microsoft/terminal/main/src/cascadia/CascadiaPackage/Package.appxmanifest)
- 一方、Microsoft の文書は「You can only specify a single app execution alias for each application in the package」と書く。【確】[desktop-to-uwp-extensions](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/desktop-to-uwp-extensions)。スキーマはもっと緩く、`uap5` の `ExecutionAlias` は 1000 個まで並べられる（この場合はどれも同じ exe を起こす）。【確】`UapManifestSchema_v5.xsd`
- **Application を分ける前例は多い**。winget の CLI は、本体・COM サーバー・**MCP サーバー**の 3 つの Application を持ち、それぞれ自分の別名と `AppListEntry="none"` を書く。【確】[winget-cli の Package.appxmanifest](https://raw.githubusercontent.com/microsoft/winget-cli/master/src/AppInstallerCLIPackage/Package.appxmanifest)。CPython も、見える Application と隠した Application を混ぜる。【確】[appxmanifest.py](https://raw.githubusercontent.com/python/cpython/v3.13.5/PC/layout/support/appxmanifest.py)
- **ストアの受け付けの危険**: CPython の手順書は「When submitting a new app, the HeadlessAppBypass waiver will be needed」と書き、上げる前に Microsoft へメールで免除を頼む（2019-11 時点）。【確】[store_info.txt](https://raw.githubusercontent.com/python/cpython/v3.13.5/PC/store_info.txt)。2021 年の NanaZip の記録と、`AppListEntry="none"` で断られた問い合わせもある。【抜粋】[Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/53716/headless-app-bypass-package-violation-error-app-st)・[NanaZip の作者の記事](https://mourinaruto.github.io/en/2021/12/27/The-way-to-submit-a-headless-app-to-the-Microsoft-Store/)。今も要るか、見える Application が 1 つあれば要らないかを書いた公式の文書は見つからない。

| 形 | 良い点 | 悪い点 |
|---|---|---|
| ア. Application を 2 つ（中継は `AppListEntry="none"`） | 文書と winget の前例に合う | ストアの免除が要るかもしれない |
| イ. Application 1 つに、`Executable` の違う別名の拡張を 2 つ | 隠した Application が無い＝免除の話が起きない | 文書の「1 つだけ」に反する。スキーマは通る（4.2 節）が、導入のときに断られるか片方が効かない恐れがある |

**標準入出力**（中継は stdio の MCP サーバー）:

- winget の文書は、MCP クライアントの設定に**別名のパス**（`…\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\WindowsPackageManagerMCPServer.exe`）を書かせている。【確】[mcp-server-setup](https://learn.microsoft.com/en-us/windows/package-manager/winget/mcp-server-setup)。別名を通した stdio は公式に使われている形である。そのマニフェストに `Subsystem` の属性は無い。
- `Subsystem`（`desktop4`・`uap10`）は `console` か `windows` を取る。CPython は exe の作りに合わせて書き分ける。中継のリリース版は窓の作り（`windows_subsystem = "windows"`・zip の判定 5 も subsystem 2 を求める）なので、**`console` は要らない見込み**。`console` にすると、起動のたびに端末の窓が出る恐れがある。【推】
- 窓の作りの exe が、別名を通しても標準入出力の取っ手を受け継ぐことは確かめていない。【U】

### 4.2 マニフェストの形（要件 2・3）

Windows SDK の NuGet（`Microsoft.Windows.SDK.CPP` 10.0.28000.3231）に入っている `.xsd` で、試しのマニフェストを検証した。`rescap` のスキーマなどは同梱されないので、`runFullTrust` の行を外し、読めない参照とこの spec に関わらない COM の型を落として回した。`makeappx` の意味の検査は別である。

| 試した形 | 結果 |
|---|---|
| Application 2 つ（形ア） | 通る |
| Application 1 つに別名の拡張 2 つ（形イ） | 通る |
| `uap10:RuntimeBehavior="packagedClassicApp"`＋`uap10:TrustLevel="mediumIL"` | 通る（`EntryPoint="Windows.FullTrustApplication"` でも通る） |
| `uap3:Capability Name="userNotificationListener"` | 通る |
| 同じ名前を `uap:Capability` で書く | 落ちる |
| 別名を `.exe` なしで書く | 落ちる |

- `userNotificationListener` は `uap3` の一般の権限で、制限付きの一覧には無い。【確】[app-capability-declarations](https://learn.microsoft.com/en-us/windows/uwp/packaging/app-capability-declarations)・`AppxManifestTypes.xsd` の `ST_Capability_Uap_3`
- 要る名前空間: 既定（foundation）・`uap`・`uap3`（権限）・`uap5`（別名）・`rescap`（`runFullTrust`）。`uap10` は使うときだけ。`IgnorableNamespaces` にも並べる。
- Identity の検査に使える決まり: `Name` は 3〜50 字の ASCII の識別子、`Publisher` は `CN=…, O=…` の形で 8192 字まで、版は 0〜65535 の 4 つ組、表示名は 256 字まで。【確】`AppxManifestTypes.xsd`。`PublisherDisplayName` は XML として逃がす文字に注意する。
- 要件 2.4 の「2 つだけ」は満たせる。中継と本体は HTTP で通信するが、完全信頼のアプリなので `internetClient` は要らない見込み。【推】
- `MaxVersionTested` は必須の属性だが、要件に値が無い。

### 4.3 依存のフレームワーク（要件 2.5・5・7.4）

- NuGet の `Microsoft.WindowsAppSDK.Runtime` 2.6.4 の中の `.msix` を開いて確かめた。【確】
  - `Name="Microsoft.WindowsAppRuntime.2"`・`Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"`・`Version="2.6.4.0"`。**`REQUIRED_RUNTIME`（`2.6.4.0`）をそのまま `MinVersion` に書ける**。
  - 依存の名前は、`FRAMEWORK_FAMILY` から末尾の `_8wekyb3d8bbwe` を外した物と一致する（要件 5.4 の突き合わせに使える）。
  - **フレームワークの `.msix` の取り寄せ元になる**: `tools/MSIX/win10-{x64,arm64,x86}/Microsoft.WindowsAppRuntime.2.msix`（x64・arm64 とも約 50 MB）。版を `REQUIRED_RUNTIME` から組める。使用許諾の同意が要るパッケージである。
- **包まれた完全信頼のアプリは、マニフェストの `PackageDependency` をもとに、プロセスの開始時からパッケージグラフにフレームワークを持つ**。【確】[framework-packages-overview](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/framework-packages/framework-packages-overview)。Bootstrapper は要らない。
- **訂正（2026-12-23）**: 次の項は誤りの見込み。`msix-app-identity` の要件は、上流の `src/native/app/mod.rs` の `bootstrap_runtime` を読み、identity があると呼ばないと書く。
- 上流の `windows-reactor` は、包まれていても起動時に必ず `TryCreatePackageDependency`／`AddPackageDependency` を呼ぶ（`src/native/bootstrap.rs`）。【確】包まれた状態で害が無いかは `msix-app-identity` が実機で確かめる。害があると、この spec のマニフェストが正しくても、包んだ areka で WinUI の部品が動かない。
- `Microsoft.VCLibs.140.00.UWPDesktop` の `Publisher` は上と同じ。`MinVersion` の例は文書によって違う: [C++ Runtime の文書](https://learn.microsoft.com/en-us/troubleshoot/developer/visualstudio/cpp/libraries/c-runtime-packages-desktop-bridge)は `14.0.24217.0`、[MSIX の準備の文書](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-prepare)は `14.0.27323.0`。【確】低い方が、入っている版で足りやすい。
- **VCLibs は、文書では必須だが、中身からは使う所が見つからない**。x64 のフレームワーク 2.6.4 の DLL と exe の取り込み表（遅延読み込みを含む）に、`vcruntime*`・`msvcp*`・`concrt*` は 0 件だった。フレームワーク自身のマニフェストも VCLibs に依存しない。areka の exe は `+crt-static`、emo2 の `pasta.dll` も取り込まない。【確】宣言をやめる案は `brief.md` の決めに反するので採らないが、**手元の導入と Sandbox で VCLibs を用意する手間が、この宣言だけのために増える**。
- VCLibs の取り寄せ元: Visual Studio の UWP の部品が `%ProgramFiles(x86)%\Microsoft SDKs\Windows Kits\10\ExtensionSDKs\Microsoft.VCLibs.Desktop\14.0` に置く。【確】（上の C++ Runtime の文書）。`aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx` もあるが、winget-pkgs の `SandboxTest.ps1` は「VCLibs no longer publishes to the public URL」と書き、winget-cli のリリースの zip から取る。【確】[SandboxTest.ps1](https://raw.githubusercontent.com/microsoft/winget-pkgs/master/Tools/SandboxTest.ps1)

### 4.4 版・束・`.msixupload`（要件 1.2・4）

- 「the last (fourth) section … must be left as 0」「The other sections must be set to an integer between 0 and 65535 (**except for the first section, which cannot be 0**)」。【確】[App package requirements for MSIX app](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements)（2026-07-27 更新）。文の主語は「Windows 10 or Windows 11 (UWP) packages」だが、ページは MSIX アプリ用で、デスクトップの MSIX を除くとは書かれていない。同じ決まりが束にも当たる。
- **`0.4.1.0` は断られる見込みが高い**。はじめから `(X+1).Y.Z.0` にする案も討議に載せる値打ちがある。一度 `1.4.1.0` で公開すると、後から `.0` を足すだけの形へは戻せない（版が下がる）。areka が 1.0.0 になれば `2.0.0.0` で、順番は保たれる。
- `makeappx bundle` は `/bv` を付けないと**今の日時**を束の版にする。【確】[create-app-package-with-makeappx-tool](https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool)。要件 4.2 のために `/bv` が必ず要る。
- 束の中の各パッケージのマニフェストは、`ProcessorArchitecture` 以外を同じにする。【確】（上の要件のページ）。要件 2.8 と一致する。
- `.msixupload` は、**束（または `.msix`）と、省ける `.appxsym` を zip にして名前を変えた物**で、束を直接入れる。【確】[packaging-uwp-apps](https://learn.microsoft.com/en-us/windows/msix/package/packaging-uwp-apps)。`.appxsym` を省くと Partner Center に落ちたときの解析が出ない。ストアは `.msixbundle` をそのまま上げることも受け付ける。
- 同じページに「Be sure that all your filenames use ANSI」とある。emo2 には `shell/master/CityPop/頬差分.pdn` が入っている。「ANSI」が ASCII だけを指すのか、ストアが実際に断るのかは分からない。【U】`ghost/pasta-in-windows` のファイル名は、この環境から取り寄せられず確かめていない。

### 4.5 ほかの CPU 種別の exe（要件 1.4・6.1）

- WACK の**必須の検査**「Platform appropriate files test」の決まり: 「If the Target Processor Architecture for your app is x64 … the package can also include x86 files … **If the package contains Arm binary or image type files … it will fail the test**」。【確】[windows-desktop-bridge-app-tests](https://learn.microsoft.com/en-us/windows/uwp/debug-test-perf/windows-desktop-bridge-app-tests)。必須の検査はストアの合否に使うとも書かれている。ただし、実機の報告書はこの検査を任意（`OPTIONAL="TRUE"`）としていて、文書と食い違う（11.6）。

| パッケージ | 中の exe／dll | 文書の決まりでの見込み |
|---|---|---|
| x64 | x64＋x86（補助 exe・`pasta.dll`） | 合格（x86 は許す） |
| x64 | 上＋`areka-shiori-host.arm64.exe` | **不合格** |
| arm64 | arm64＋x86＋x64 | 不明。「Arm」の行は x86・x64 を許さないが、ARM64 の行が無い |

- arm64 版は x86 の補助 exe が無いと同梱の `pasta.dll`（x86）を読めないので、外せない。
- 導入そのものは、パッケージの中の exe の CPU 種別を見ない見込み。【推】
- 選べる形: ⑴ 両方とも 3 つのまま入れる（要件どおり。ストアで落ちる恐れ）／⑵ **x64 からだけ arm64 の補助 exe を外す**（2 節のとおり動きは変わらない。要件 6.1 の言い直しが要る）／⑶ zip からも外す（「zip の中身は変えない」に反する）。推しは ⑵。

### 4.6 アイコンと PRI（要件 2.7・6.2）

- `Square44x44Logo`・`Square150x150Logo`（スキーマで必須）と `Properties/Logo` に、修飾の無い PNG を 1 枚ずつ置くだけなら、`resources.pri` なしで包める見込み。【推】
- 寸法ごとの絵（`targetsize-*`・`scale-*`・`altform-unplated`）を使うなら PRI を作る。文書は「If you create target-based assets … you'll have to generate a new PRI file」と書く。【確】[desktop-to-uwp-manual-conversion](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-manual-conversion)。CPython も `makepri` → `makeappx` の順で包む。
- `altform-unplated` の絵が無いと「your icon will scale to a smaller size and will get an undesirable backplate behind the icon on Taskbar and Start」。明るい配色用の `altform-lightunplated` も要る。【確】[app-icon-construction](https://learn.microsoft.com/en-us/windows/apps/design/iconography/app-icon-construction)
- 最低の寸法は 16・24・32・48・256 で、**今の `app-*.png` に全部ある**。30・36・60・72・80・96 は無い（無い寸法は大きい方から縮めて表示される）。
- ストアの公開には 150×150 の絵が要る。1 枚は 204,800 バイト未満。どちらも原画から縮めれば満たせる。
- `Resource Language="ja-JP"` だけで、文字列をマニフェストに直接書くなら、言語のための PRI は要らない見込み。WACK は「If you have localizable content in your app manifest」のときに `resources.pri` を求める。【確】（4.5 節の WACK の検査のページ）。PRI を作るなら既定の言語を `/dq ja-JP` に合わせ、マップの名前を Identity の `Name` に合わせる＝**手元用とストア用で PRI を作り直す**。

### 4.7 同じ版の入れ直しと記憶（要件 7.5・7.7）

- 版が同じで中身が違う物を入れると `0x80073CFB`。文書の直し方は「版を上げる」か「外してから入れる」の 2 つ。署名し直しただけでも「違う物」になる。【確】[troubleshooting](https://learn.microsoft.com/en-us/windows/win32/appxpkg/troubleshooting)
- `-ForceUpdateFromAnyVersion` の説明は「高い版が入っていても、その版を入れる」で、**同じ版に効くとはどこにも書かれていない**。【確】[managing-your-msix-deployment-update](https://learn.microsoft.com/en-us/windows/msix/desktop/managing-your-msix-deployment-update)
- `Remove-AppxPackage -PreserveApplicationData` は**資料が食い違う**。リファレンスには「開発中のアプリ＝ばらのファイルで登録した物だけ」という注記がある（どの引数の注記かは抜粋では読み切れない）。2026-12-01 の Microsoft の MSIX チームの記事は、その制限に触れずに「記憶を残して外せる」と説明する。【抜粋】[Remove-AppxPackage](https://learn.microsoft.com/en-us/powershell/module/appx/remove-appxpackage)・[Inside MSIX](https://devblogs.microsoft.com/insidemsix/preserveapplicationdata-msix-package-removal/)
- `-PreserveRoamableApplicationData` が残すのは「roamable」の分だけで、`-PreserveApplicationData` とは一緒に使えない。【抜粋】MSIX 版の記憶は LocalFolder（`msix-app-identity`）なので、**役に立たない**見込み。
- 入れ直しの手の候補: ⑴ 外して入れる（記憶が消える。確実）／⑵ 記憶を残す指定で外して入れる（要実測）／⑶ 手元用だけ版の 4 つ目を毎回上げる（記憶が残る。要件 4.1・4.2 の「`X.Y.Z.0`」から外れる）。要件 7.5 は ⑴ と ⑵ なら今の文のまま満たせる。

### 4.8 包む道具の決まり（要件 1.7・1.8・6.3〜6.5）

- `makeappx pack` は `/o` も `/no` も付けないと、上書きの**問いかけで止まる**。要件 1.9 のために `/o` が要る。`/nv` は意味の検査を飛ばすので付けない。【確】（4.4 節の makeappx の文書）
- 束の対応表では、中のパッケージの名前に拡張子が要る。【確】[MakeAppx](https://learn.microsoft.com/en-us/windows/win32/appxpkg/make-appx-package--makeappx-exe-)。仮の名前は、末尾に `.tmp` を足す形でなく、**仮のフォルダに完成品と同じ名前で作って最後に移す**形が合う。
- **`.msix` の中の項目名は % 符号化される**。空白・`[`・`]`・`(` や ASCII の外の字が対象。【確】[msix-packaging の Encoding.cpp](https://raw.githubusercontent.com/microsoft/msix-packaging/master/src/msix/common/Encoding.cpp)。`頬差分.pdn` は符号化された名前で入るので、zip との突き合わせの前に復号する。
- 署名の無い `.msix` に道具が足すのは `AppxManifest.xml`・`AppxBlockMap.xml`・`[Content_Types].xml`（PRI を作れば `resources.pri`）。署名すると `AppxSignature.p7x` と `AppxMetadata/CodeIntegrity.cat` が足される見込み。【推】
- 道具の場所: `Windows Kits\10\bin\<版>\<arch>\` に `makeappx`・`makepri`・`signtool`。`App Certification Kit\` にも `makeappx` がある。NuGet の `Microsoft.Windows.SDK.BuildTools`（約 22 MB）にも 3 つとも入っている。【確】
- GitHub の `windows-2025-vs2026` には Windows SDK 10.1.26100 が入っている。【確】[runner-images の一覧](https://raw.githubusercontent.com/actions/runner-images/main/images/windows/Windows2025-VS2026-Readme.md)。一覧に exe の名前は無いが、SDK に含まれるので在る見込み。
- 参考: Microsoft の `winapp` CLI は、Rust のアプリを包む手順（`winapp pack`・`cert generate`・`sign`）を持つ。【確】[winapp CLI の Rust の手引き](https://learn.microsoft.com/en-us/windows/apps/dev-tools/winapp-cli/guides/rust)。道具が 1 つ増え、中で `makeappx`・`makepri` を呼ぶ形なので、直接呼ぶ案より得る物は少ない。

### 4.9 署名と Windows Sandbox（要件 7・8）

- 証明書は `New-SelfSignedCertificate`（`-Subject` は Publisher と同じ・`CurrentUser\My`）で作る。入れる前に `LocalMachine\TrustedPeople` へ入れる（管理者）。【確】[create-certificate-package-signing](https://learn.microsoft.com/en-us/windows/msix/package/create-certificate-package-signing)。`CurrentUser\My` に置いたまま、`signtool /sha1 <拇印>` で署名すれば、秘密の鍵をファイルに書き出さずに済む（要件 7.9）。
- 束に署名すると、中のパッケージにも署名される。【確】[sign-app-package-using-signtool](https://learn.microsoft.com/en-us/windows/msix/package/sign-app-package-using-signtool)。署名は元の物を書き換えるので、ストア用の物を触らないように**写しに署名する**（要件 1.10）。
- 署名なしで入れる道（`-AllowUnsigned`）もあるが、管理者が要り、Publisher に決まった OID を足すので Identity が変わる。【確】[unsigned-package](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package)
- Sandbox の設定（`.wsb`）: `MappedFolder`（`ReadOnly`）・`LogonCommand`・`vGPU`・`Networking`。vGPU の既定は「Arm64 でない機械では有効」、切ると WARP になる。【抜粋】[Windows Sandbox configuration](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-configure-using-wsb-file)
- 結果の受け渡しには前例がある: winget-pkgs の `SandboxTest.ps1` は、割り当てたフォルダへ結果を書き、中で `Add-AppxPackage` により `.appx` と `.msixbundle` を入れる。【確】中にストアは無いので、フレームワークは自分で入れる。
- 24H2 以降は `wsb` の CLI（`start`・`exec`・`stop`）があり、外から終わらせられる。【抜粋】[windows-sandbox-cli](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-cli)。前の版には無いので、中のスクリプトが最後に `shutdown` する形も要る。
- 終了コードは外へ返らない。割り当てたフォルダに**段ごとの記録と、最後に結果のファイル**を書き、外のスクリプトが時間を区切って待つ形になる（要件 8.5）。
- 中のスクリプトは Windows PowerShell 5.1 で動く見込み（Sandbox に PowerShell 7 は無い）。【推】`tool-common.ps1` と `package.ps1` の構文（`?:` など）は使えない。5.1 は BOM の無い UTF-8 を化けさせるので、中のスクリプトは ASCII だけで書く。目印の日本語は、**記録を外へ写してから外の PowerShell 7 が `Test-RunLog` で判定する**と、中に持ち込まずに済む。
- `Test-RunLog` は 7 行を判定する。要件 8.2 の 3 つに加え、有界の自動終了（`AREKA_APP_SMOKE_EXIT_MS`）と終了コード 0 も見る。別名か AUMID で起こすと、環境変数と標準出力が areka に届くかが分からない。【U】届かなければ `logs\` のファイルで判定する。

### 4.10 WACK（要件 9）

- 入れていない物を調べる形: `appcert.exe reset` → `appcert.exe test -appxpackagepath <パス> -reportoutputpath <報告書>`。管理者の窓で、利用者のセッションの中で回す（Session 0 は不可）。XML と HTML の報告書ができる。【確】[windows-app-certification-kit](https://learn.microsoft.com/en-us/windows/uwp/debug-test-perf/windows-app-certification-kit)
- 報告書の XML の形は文書に無い。根の要素の `OVERALL_RESULT` 属性に `PASS`／`FAIL`／`WARNING` が入り、`TEST` の要素の下に結果と文が並ぶ、という形は記憶だけ。【推】実機で見た形は 11.6 に書いた。終了コードは「実行できたか」を表し、合否ではない見込み。【抜粋】
- PE に署名が無いことは「任意の検査」の警告になる。毎回出る見込みだったが、実機では出なかった（11.6）。
- 束のまま渡すと、この機械の CPU 種別の分だけが調べられる見込み。arm64 の分は arm64 の機械が要る。【推】
- `brief.md` は WACK を「非推奨・保守終了」と書くが、今の文書には見当たらず、ストアの手引きは今も提出前の実行を勧めている。要件 9.5 の「目安」という扱いは変えなくてよい。

### 4.11 winget の Portable 版との名前の重なり（要件 2.3）

- Portable 版は、自分の入れ先を利用者の PATH の**末尾**に足す（`areka-P0-winget-manifest-submission` の `winget-local-check.md` の実測。`WinGet\Links` には何も置かない）。MSIX の別名は `%LOCALAPPDATA%\Microsoft\WindowsApps` に置かれ、ここは既定で利用者の PATH に在る。
- 両方を入れた人が `areka` と打つと、**MSIX 版が起きる**見込み（PATH の前の方が勝つ）。【推】壊れはしないが、Portable 版が起きなくなったように見える。利用者向けの説明は `msix-store-release` の README の分担。
- 手元用とストア用を同時に入れると、同じ別名がぶつかる。どちらが勝つかは資料が食い違う（文書は「最後に登録した物」、2026-11-17 の MSIX チームの記事は「最初の物」）。【確】（4.1 節の desktop-to-uwp-extensions）・【抜粋】[Inside MSIX](https://devblogs.microsoft.com/insidemsix/activation-via-command-line/)。手順の文書（要件 10.4）で触れる。

## 5. 作り方の案

### 5.1 スクリプトの分け方

| 案 | 形 | 良い点 | 悪い点 |
|---|---|---|---|
| A. 今のスクリプトを広げる | `package.ps1` に MSIX の段・関数・手元の確かめまで全部入れる | 新しいファイルが少ない。段と後始末をそのまま使える | 801 行が 1,300 行を超える見込み。CI で回す段と、管理者や窓が要る手元の作業が 1 本に混ざる |
| B. 別のスクリプトにする | `tools/msix.ps1` が、できあがった `stage-{arch}` を読んで包む | `package.ps1` をほぼ変えない。包みだけをやり直せる | 「スクリプト 1 つ・1 回の実行」（要件 1.2）を満たすには呼び出し役が要る。古い `stage` を包む事故の見張りが要る。後始末を 2 つ持つ |
| **C. 混ぜる**（推し） | `package.ps1` に指定（例 `-Msix`）と段だけを足す。マニフェスト・版・検査の関数は `tools/msix-common.ps1`、手元の確かめは `tools/msix-local.ps1`（署名・入れる・外す・Sandbox・WACK）に分ける | 1 回の実行・同じ exe・後始末の 1 か所を保てる。CI が使う分と人が使う分が分かれる。関数を単体で検査できる | ファイルが 3〜5 つ増える。`encoding check` と `Get-Help` の決まりをそれぞれが守る |

案 C での進め方の例: ⑴ 純関数と自動テスト（Linux でも書ける）→ ⑵ 包む段（Windows）→ ⑶ 署名・入れる・外す → ⑷ Sandbox・WACK → ⑸ 文書。⑴ と ⑵ が済めば `msix-store-release` は始められる。

### 5.2 `REQUIRED_RUNTIME` を読む口

| 案 | 良い点 | 悪い点 |
|---|---|---|
| **ア. `api.rs` と `runtime_check.rs` を正規表現で読む**（推し） | Rust を変えない。ビルドが要らないので CI・自動テスト・要件 5.3 に合う | 書き方が変わると読めない。「ちょうど 1 件当たること」を求め、外れたら止める（要件 5.5）。自動テストで実物のファイルを読む |
| イ. `Cargo.toml` の `[package.metadata]` に置き、`cargo metadata` で読む | 形が決まっている | 値が 2 か所になるか、`build.rs` で定数を作ることになる |
| ウ. テキストのファイルに置き、Rust は `include_str!` で読む | どちらからも読みやすい | 定数の作り方が変わり、`reactor-foundation` の設計に手が入る |
| エ. 値を印字する小さな bin | 値の写しが無い | ビルドが要るので、要件 6.7（ビルドなし）と合わない |

### 5.3 絵の用意

| 案 | 良い点 | 悪い点 |
|---|---|---|
| ア. `app-icon.ps1` で縮めた PNG をコミットする | 絵を目で見て直せる。包む段は写すだけ | 絵が増える。原画を直したときに作り忘れる（見張りのテストが要る） |
| イ. 包む段で毎回 `app.png` から縮める | コミットする物が無い | GDI+ の版で結果が変わり得る |
| **ウ. 今の `app-*.png` を `targetsize` にそのまま使い、足りない 44・50・150 だけを用意する**（推し。用意は ア の形） | 手で整えた小さい絵がタスクバーに出る | `makepri` の段が要る |

## 6. 規模と危うさ

- **規模 L（1〜2 週）**: 包む側だけなら M。署名・Sandbox・WACK・文書と、Windows での実測のやり直しを足すと L。台帳の見積もり（14〜20）と大きくは違わない。
- **危うさ 中**: 包む手順は文書と前例がそろう。ストアの受け付け（版・隠した Application・ほかの CPU 種別の exe）と、Sandbox の描画は、出してみるか実機で回すまで分からない。

## 7. Windows で測る物と仮の答え

「骨組みに効く」は、答えが仮と違うと設計の形が変わる物。

| # | 測る物 | 仮の答え | 骨組みに効くか |
|---|---|---|---|
| W1 | x64 に arm64 の補助 exe、arm64 に x86・x64 の exe が入った `.msix` を WACK に掛けた結果 | x64 は不合格、arm64 は不明 | **効く**（中身の並びが zip と分かれ、要件 6.1 が変わる） |
| W2 | 形アの束を Partner Center に上げたとき、`HeadlessAppBypass` を求められるか | 求められるかもしれない | **効く**（形イへ移るか、免除を頼む作業が増える） |
| W3 | 形イ（拡張 2 つ）が `makeappx` と導入を通り、両方の別名が正しい exe を起こすか | 分からない | **効く**（W2 の逃げ道になるか） |
| W4 | 窓の作りの中継を別名で起こし、標準入出力がつながるか | つながる | **効く**（`Subsystem` か、中継の作りを変える） |
| W5 | 環境変数と標準出力の取り込みが、別名で起こした areka に届くか | 環境変数は届く・標準出力は不明 | 効く（Sandbox の判定が `logs\` を読む形に変わる） |
| W6 | Sandbox（vGPU の有無の両方）でゴーストの窓が出るか | vGPU ありなら出る | 効く（出なければ要件 8.2 の合格の条件を見直す） |
| W7 | 上流の `AddPackageDependency` が包まれた状態で成功するか（`msix-app-identity` の最初のタスク） | 成功する | 効く（ただしアプリ側） |
| W8 | ストアが `0.4.1.0` を受け付けるか | 断られる | 効かない（関数 1 つ） |
| W9 | `-PreserveApplicationData` が、署名済みの `.msix` で入れた物に効くか／`-ForceUpdateFromAnyVersion` で同じ版を入れ直せるか | 前者は効くかもしれない・後者は不可 | 効かない（入れ直しの関数の中） |
| W10 | `頬差分.pdn` を含む束が、`makeappx`・WACK・ストアを通るか | 通る | 小（断られたら MSIX からだけ外す＝要件 6.1 に効く） |
| W11 | `resources.pri` と `altform-unplated` で、タスクバーの地の板が消えるか | 消える | 効かない |
| W12 | WACK の報告書の XML の形 | 4.10 節のとおり | 効かない |
| W13 | `makeappx` が ja-JP だけ・PRI なしの配置を断らないか | 断らない | 効かない |
| W14 | GitHub の runner で `makeappx`・`makepri` が見つかるか | 見つかる | 効かない（NuGet の BuildTools が逃げ道） |

W2 と W8 は初回の提出（`msix-store-release` の開発者の作業）でしか分からない。W1・W3・W4 は、設計を固める前か最初のタスクで測る値打ちがある。

## 8. 要件の文とぶつかる点・要件に無い点

| 条項 | 発見 | 直し方の候補 |
|---|---|---|
| 6.1（1.4 も関わる） | x64 に arm64 の補助 exe を入れると、WACK の必須の検査で不合格になる見込み（必須は文書の区分。実機の報告書では任意。11.6） | 「その CPU 種別の Windows で起こせない補助 exe（x64 の `.msix` の arm64 用）を除く」を足す。1.4 は「入れる exe はバイトが同じ」と読めば今の文のまま通る |
| 9.3 | 上の結果、WACK は毎回不合格になり、手元の目安として使えなくなる | 6.1 を直せば x64 は解ける。arm64 は W1 しだい |
| 4.1・4.3 | `0.4.1.0` は文書の決まりに反する | 今のまま（断られたら替える）か、はじめから `(X+1).Y.Z.0` にする |
| 2.2・2.3 | 満たせるが、隠した Application はストアの免除が要るかもしれない | 要件は変えず、`msix-store-release` の開発者の作業に「免除の要否を確かめる」を申し送る |
| 7.5 | 満たせる。記憶を残せるかは W9 しだい | 変えない |
| 1.8 | MSIX の段で落ちたとき、同じ実行の zip も消してよいかが書かれていない | 今の決まり（完成品が在る ⇔ 終了コード 0）に合わせるなら「zip も残さない」と書く |
| 2.6 | `MaxVersionTested` の値が無い | 設計で決める（例: 手元で確かめた Windows の版） |
| 「仮置き」⑻ | `Test-RunLog` は 3 つに加えて有界の終了と終了コードも見る | 設計で決める |

討議で開発者に聞きたいこと（要件の議題 ⑴〜⑼ に足す分）:

1. x64 の `.msix` から arm64 の補助 exe を外してよいか（zip は変えない）。
2. ストアの版を、はじめから `1.4.1.0` の形にするか。それとも `0.4.1.0` を一度試すか。
3. 隠した Application の免除を、初回の提出の前に Microsoft へ問い合わせるか。それとも断られてから動くか。
4. 議題 ⑺ の補足: フレームワークは NuGet から版を指定して取れるが、VCLibs の公開の URL は更新が止まっている。取り寄せの手順は文書だけでよいか、取り寄せのスクリプトも作るか。

## 9. 設計で決めること

1. 別名の形（形ア・形イ）と `Subsystem` を書くか。
2. MSIX の中身の並び（zip と同じか、x64 だけ arm64 の補助 exe を外すか）と、その並びを `Test-ZipContent` と共有する形。
3. スクリプトの分け方（案 A・B・C）と、指定の引数の名前。
4. `REQUIRED_RUNTIME` と `FRAMEWORK_FAMILY` を読む口（5.2 節）。
5. 版の変換の初めの形と、その置き場。
6. 絵の用意と PRI（寸法の一覧・`unplated`・`lightunplated`・背景色）。
7. 仮の置き場から完成品へ移す手順と、zip の完成品との順番。
8. 完成品のファイル名（版・CPU 種別・手元用の印）。
9. 手元用の Identity の値（`Name`・`Publisher`）と、証明書を見分ける方法（要件 7.8 の「自分が作った物だけ」）。
10. `VCLibs` の `MinVersion` と `MaxVersionTested` の値。
11. 同じ版の入れ直しの手（4.7 節の ⑴〜⑶）。
12. Sandbox の中のスクリプトの置き場・起こし方・記録の持ち出し・終わらせ方、判定を外で行うか。
13. Windows SDK の道具の探し方（入っている物の最新か、NuGet で版を固定するか）。
14. 自動テストを `package check` の段に混ぜるか、段を足すか。

設計へ持ち越す調べ物: W1〜W7、`ghost/pasta-in-windows` のファイル名、`makepri` の設定ファイルの形、`appcert.exe` の報告書の見本。

## 10. 設計の記録（2026-12-23・`/kiro-spec-design`）

### 10.1 Summary

- **Discovery Scope**: Extension（`tools/package.ps1` への追加）。ギャップ分析が外の事実を調べ終えていたので、軽い調べ（light）で足りない所だけを足した。
- **Key Findings**:
  - `.msix` の中身は、`Test-ZipContent` を広げなくても、判定済みの zip との突き合わせだけで判定できる。
  - Sandbox の判定は、環境変数も標準出力も使わず、ログのファイルだけでできる。W5 の答えに左右されない。
  - `package.ps1` は読み込むとビルドが始まるので、手元の確かめと共有する関数を別のファイルへ移す必要がある。

### 10.2 足した調べ

| 調べた事 | 分かった事 | 確かさ |
|---|---|---|
| 設計の雛形が SDK のスキーマを通るか | 印に値を入れ `rescap` の行を外した形が通った。`.exe` の無い別名・`uap:Capability` の `userNotificationListener`・`ar_eka` の Name・`CN=` の無い Publisher は落ちた。読めない参照と、Python の検証器が読めない正規表現を落として回した | 【確】 |
| Identity の形の決まり | `ST_PackageName`・`ST_Publisher_2010` の正規表現を読み、`CN=a, O="b, inc"` が当たり、`CN=a,O=b`（空白なし）が外れることを確かめた | 【確】 |
| 束のマニフェストの形 | `BundleManifestSchema2013.xsd` に `Bundle/Identity@Version` と `Packages/Package@Architecture`・`@FileName`・`@Type` がある | 【確】 |
| PRI の設定ファイルの形 | [CPython の `RESOURCES_XML_TEMPLATE`](https://raw.githubusercontent.com/python/cpython/v3.13.5/PC/layout/support/appxmanifest.py)。`<packaging>` に分ける指定がある。省けるかは確かめていない | 【確】／省けるかは【推】 |
| Sandbox が在るかの見方 | winget-pkgs の `SandboxTest.ps1` は `Get-Command 'WindowsSandbox'` で見て、終わりの印に `done` のファイルを置く | 【確】 |
| PowerShell 7 の `Appx` | 直に読むと失敗する報告があり、`-UseWindowsPowerShell` が定番の逃げ道。Windows 11 ではそれも失敗したという報告が 1 件ある（W15 に足した） | 【抜粋】 |
| WACK の報告書の形 | 書いた文書は見つからない。W12 のまま | 【推】 |
| `Remove-AppxPackage -PreserveApplicationData` の注記 | 元の文書を開けず、食い違いは解けなかった。W9 のまま | 【抜粋】 |
| ログの既定の細かさと共有 | `log_history.rs` の `env_filter` は未設定なら info。`log_file.rs` は読み書きの共有で開く。名前は `areka-YYYY-MM-DD.log` | 【確】（コード） |
| 同梱の `.nar` のファイル名 | `emo2`・`StayseeBalloon`・`areka-balloon` に空のフォルダと 0 バイトのファイルは無い。ASCII の外の名前は `頬差分.pdn` の 1 つ。`pasta-in-windows` は手元に無く、確かめていない | 【確】 |
| 隣の spec の設計 | `origin/main` に `msix-app-identity`・`msix-store-release` の `design.md` は無い | 【確】 |

### 10.3 Synthesis

- **Generalization**: 「依存のフレームワークのファイルを選ぶ」は、入れるとき（要件 7.4・7.6）と Sandbox（8.3）で同じ仕事なので、`Find-FrameworkFiles`・`Get-MissingFrameworks` にまとめた。違いは、入っている物を数えるかだけ。
- **Build vs. Adopt**: 包む・署名・検査は Windows SDK の道具を直に呼ぶ。`winapp` CLI は中で同じ道具を呼ぶだけで、道具が 1 つ増えるので採らない。マニフェストの組み立てに外部ライブラリは使わない。
- **Simplification**:
  - `Test-ZipContent` に MSIX の引数を足す案をやめ、突き合わせの判定にした。
  - 44・50・150 の絵のコミットと、その見張りのテストをやめ、包むたびに縮める。
  - `tools/test-all.ps1` に段を足さない。
  - Sandbox の `wsb` CLI は使わない。中から終わらせる形なら、どの版の Windows でも動く。

### 10.4 Design Decisions

#### Decision: `.msix` の判定を zip との突き合わせにする
- **Context**: 要件 6.1・6.3。zip の判定の許可の並びは `Test-ZipContent` の中に直接書いてある。
- **Alternatives Considered**: ⑴ `Test-ZipContent` に外す一覧と管理用のファイルの引数を足す／⑵ 判定済みの zip と、項目の並びとバイトを比べる。
- **Selected Approach**: ⑵。
- **Rationale**: zip だけの道を触らない（要件 1.1）。バイトが同じことは要件 1.4 の証拠にもなる。同梱物が増えても MSIX の側を直さずに済む。
- **Trade-offs**: zip の判定に漏れがあれば MSIX にも漏れる。機械種別と取り込み表は、`.msix` から読み直さずにバイトの一致で示す。x64 に Arm の物が無いことだけは直に見る（M3）。

#### Decision: 絵を包むたびに縮める（5.3 節の推し「ウ＋コミット」から変えた）
- **Context**: 要件 6.2 は、今のアイコンから作ることを求める。
- **Selected Approach**: `targetsize` は今の PNG を写し、44・50・150 は `app.png` から縮める。
- **Rationale**: 作り忘れの見張りが要らない。ストアも WACK も、回ごとに絵のバイトが同じことを求めない。
- **Trade-offs**: GDI+ の版で絵がわずかに変わり得る。

#### Decision: Sandbox の判定をログのファイルだけでする
- **Context**: 別名で起こした areka に環境変数と標準出力が届くかは分からない（W5）。
- **Selected Approach**: 中では起こして 90 秒待ち、ログを写すだけ。判定は外の `Test-RunLog` がして、要件の 3 つの行だけを使う。
- **Rationale**: 5.1 の側に日本語の目印を持ち込まない。目印は 1 か所のままで済む。
- **Trade-offs**: 合格でも毎回 90 秒かかる。

#### Decision: `-Msix` のときだけ MSIX の完成品に触る
- **Context**: 要件 1.1 と 1.8。
- **Selected Approach**: 指定なしの回は、前の `.msix` を消しも作りもしない。指定ありの回は、CPU 種別が 1 つでも束と upload を消す。
- **Trade-offs**: 指定なしで回した後は、新しい zip の隣に古い `.msix` が残り得る。

### 10.5 Risks & Mitigations

- 骨組みが変わる値は見つからなかった。W1 の arm64・W4・W6・W10 は、外れると要件かアプリの側の決めに戻る（設計の表の ⚠）。測るのを最初のタスクに置く。
- PowerShell のコードは 1 行も実行していない。純関数と自動テストを先に書き、Windows で `package.ps1 -SelfTest` を通してから包む段に進む。

### 10.6 設計の見直しの結果

`design-review-gate.md` の機械の検査（要件 66 項目の対応・境界の節・ファイルの置き場・部品の漏れ）を通した。直したのは 1 回で、言い回し 2 つと、移した定数の置き場を `Get-Help` に書くことの 3 点。

## 11. 実機で測った結果

### 11.1 道具

2026-12-25 に、Windows 11 Pro 10.0.26300.0・PowerShell 7.7.1 の機械で確かめた。

| 道具 | 結果 |
|---|---|
| `makeappx.exe`・`makepri.exe`・`signtool.exe` | 在る。`C:\Program Files (x86)\Windows Kits\10\bin\` の下の 10.0.19041.0・10.0.22621.0・10.0.26100.0・10.0.28000.0 に、x64 の 3 つが揃っている。測りには 10.0.28000.0 を使った |
| `appcert.exe`（WACK） | 在る。`C:\Program Files (x86)\Windows Kits\10\App Certification Kit\` |
| `WindowsSandbox.exe` | 1.1 を始めたときは無かった。同じ日に開発者が `dism.exe` で機能を有効にした。再起動の後に使えるようになり、W6 と W16 を測った（11.5） |

### 11.2 測った値

areka 0.4.0 の `package.ps1` が作った中身を `target\msix-hand\` へ写し、手元用の Identity で x64 と arm64 の `.msix` と束を作った。W3・W10・W11 の PRI の分・W13 は署名の無い物で測った。W4・W9・W11 のタスクバーの分・W17 は、x64 の `.msix` と束の写しに手元用の証明書で署名して測った。

| # | 測った値 | Windows の版 | 日付 |
|---|---|---|---|
| W13 | 断らない。設計の雛形をそのまま使い、x64 と arm64 の `.msix` と束を作れた（終了コード 0）。`resources.pri` を入れない配置も断らない。x64 の配置は、SDK の 4 つの版の `makeappx` がどれも通した | 10.0.26300.0 | 2026-12-25 |
| W11（PRI の分だけ） | `priconfig.xml` で `resources.pri` ができる。`makepri dump` で、`Square44x44Logo.png` に 5 寸法 × 3 種類（修飾なし・`UNPLATED`・`LIGHTUNPLATED`）の 15 枚と、修飾の無い 1 枚が候補として出る。資源のマップの名前は Identity の Name と同じ `areka.LocalDev` | 10.0.26300.0 | 2026-12-25 |
| W10（`makeappx` の分だけ） | 通る。`頬差分.pdn` は `ghost/emo2/shell/master/CityPop/%E9%A0%AC%E5%B7%AE%E5%88%86.pdn` という名前で入る。UTF-8 の % 符号化を復号すると元の名前に戻る。WACK の分は 11.6。ストアの分は、まだ測っていない | 10.0.26300.0 | 2026-12-25 |
| W3 | 使えない。1 つの Application に別名の `Extension` を 2 つ並べると、`makeappx` が断る（0x80080204、`The Extension element with Category attribute value "windows.appExecutionAlias" must only be declared once.`）。10.0.19041.0 と 10.0.28000.0 の `makeappx` が同じ文で断る。2 つ目を `uap3:Extension` にしても同じだった。`.msix` ができないので、導入は試していない | 10.0.26300.0 | 2026-12-25 |
| W15 | 使える。ストア版の PowerShell 7.7.1 で、`Import-Module Appx -UseWindowsPowerShell` と `Import-Module PKI -UseWindowsPowerShell` が通り、`Get-AppxPackage` と `New-SelfSignedCertificate` が動く。この機械では、`-UseWindowsPowerShell` を付けなくても 2 つとも読み込めた。ただし、`-UseWindowsPowerShell` で読み込むと `Add-AppxPackage -DependencyPath` に配列を渡せない（11.3） | 10.0.26300.0 | 2026-12-25 |
| W17 | 読める。署名した `.msix` と `.msixbundle` の両方で、`SignerCertificate.Thumbprint` が署名に使った証明書の拇印と一致した。証明書を信頼に入れる前でも拇印を読める。そのときの `Status` は `UnknownError` なので、`Status` では判定しない。署名の無い束では `NotSigned` で、証明書は空になる | 10.0.26300.0 | 2026-12-25 |
| W11（タスクバーの分） | 地の板は見えない。署名した束を入れ、別名で起こした areka のボタンを、暗い色のタスクバーで撮って確かめた。明るい色のタスクバーは Sandbox の中で撮り、そこでも地の板は見えない（11.5）。areka は自分の窓にもアイコンを付ける（`taskbar_button.rs`）ので、写った絵がパッケージの絵か窓のアイコンかは区別していない | 10.0.26300.0 | 2026-12-25 |
| W4 | つながる。`Subsystem` は要らない。別名の `areka-mcp-bridge.exe` を起こし、標準入力へ MCP の `initialize` を 1 行書いて閉じると、標準出力に JSON が 1 行返り、記録は標準エラーに出て、終了コードは 0 だった。動いた exe は `C:\Program Files\WindowsApps\` の下のパッケージの物。包む前の exe も同じ応答を返した。areka につながない設定（`AREKA_MCP_PORT=0`）で測ったので、返った行は「areka は待ち受けていない」という応答である | 10.0.26300.0 | 2026-12-25 |
| W9 | 効かない。署名して入れた物に `Remove-AppxPackage -PreserveApplicationData` を打つと、0x80073CFA で断られ、パッケージも記憶も残る。OS の文は「PreserveApplicationData フラグが使用できるのは、開発モードで展開されたパッケージだけです」。付けずに外すと、`LocalState`・`LocalCache`・`RoamingState` がフォルダごと消える | 10.0.26300.0 | 2026-12-25 |

### 11.3 測って分かったこと

- `makeappx` が足すファイルは `AppxBlockMap.xml` と `[Content_Types].xml` の 2 つだけ。ほかの項目は、名前もバイトも配置と同じだった（x64 は 333 個、arm64 は 334 個）。
- `makepri` は出力を UTF-16 で書き、`makeappx` は 1 バイト単位の文字で書く。`makepri` の出力を `makeappx` と同じ読み方で取り込むと文字化けする。
- `makeappx` は、`runFullTrust` を `rescap` の名前空間なしで書いた雛形を断る。設計で検証できていなかった `rescap` の行も、`makeappx` の検査を通っている。
- `-UseWindowsPowerShell` で読み込んだ `Get-AppxPackage` の返す物では、`Architecture` が列挙値ではなく文字列になる。
- `-UseWindowsPowerShell` は、読み込みのたびに警告を 1 件出す。`-WarningAction SilentlyContinue` で消える。
- `New-SelfSignedCertificate` は、証明書を `CurrentUser\My` に作るほかに、公開の部分だけの写しを `CurrentUser\CA` にも置く。片付けるときは、同じ拇印の物を両方から消す。
- 1 つの `Extension` の中に別名を 2 つ書いた形は `makeappx` を通る。ただし、起こす exe は `Extension` の `Executable` で 1 つに決まるので、areka と中継を分けて起こす用には使えない。
- 署名した `.msix` も束も、`Add-AppxPackage` で入る。スタートメニューの項目は `areka` の 1 つだけ増え、中継は出ない。
- 別名のファイルは `%LOCALAPPDATA%\Microsoft\WindowsApps\` に 2 つでき、それぞれ `areka.exe` と `areka-mcp-bridge.exe` を指す。パッケージを外すと 2 つとも消える。
- 別名の `areka.exe` を起こすと、パッケージのフォルダの `areka.exe` が動く。タスクバーのボタンの AppId は `areka.LocalDev_n827cc1x854pp!areka` だった。`AREKA_APP_SMOKE_EXIT_MS` で時間を決めて終わらせると、終了コードは 0 だった。
- 同じ版の入れ直しは、中身で結果が分かれる。中身も同じ物は成功し、記憶は残る。中身が違う物は 0x80073CFB で断られ、`-ForceUpdateFromAnyVersion` を付けても同じだった。先に外す設計のままでよい。
- 版が新しい物（0.4.0.0 の上に 0.4.0.1）は、外さずに入り、記憶も残る。
- 依存のファイルを `-DependencyPath` で 2 つとも渡すと、同じ版のフレームワークが既に入っているこの機械では 0x80073D02 で失敗した。ほかのアプリ（メモ帳・ウィジェットなど）を閉じるよう求められる。何も渡さなければ入る。`install` は、入っている物では足りない依存だけを渡す。
- `Appx` を `-UseWindowsPowerShell` で読み込むと、`Add-AppxPackage -DependencyPath` に配列を渡せない。2 つのパスが 1 つの文字列につながって読まれ、「パス '…\Microsoft.VCLibs.x64.14.00.Desktop.appx …\Microsoft.WindowsAppRuntime.2.msix' が存在しないため検出できません。」というエラーになる（`…` はフォルダの省略。ログは後の実行で上書きしたので、画面に出た文から写した）。同じセッションの中で配列の数を数えると 2 個のままなので、どこでつながるかは分かっていない。`powershell.exe` の子で打つか、`Import-Module Appx` で直に読み込むと、配列のまま渡る。
- フレームワークが入っていない Windows へ依存と一緒に入れることは、Sandbox で測った。入る（11.5）。

### 11.4 `package.ps1 -Msix` の失敗と、今の呼び方

2026-12-25 に同じ機械で、`package.ps1` を 5 回続けて走らせた。失敗を起こす 3 回は、追跡しているファイルを一時的に書き換え、走り終わってからバイトまで元に戻した。5 回目の後の `git status` に変更は無い。

| # | 走らせ方 | 期待 | 結果 |
|---|---|---|---|
| 1 | 道具を探す既定の置き場を無いフォルダにして、`-Arch x64 -Msix` | ビルドの前に終了コード 3 | 終了コード 3。`makeappx.exe` と `makepri.exe` の両方の名前が出た。走った段は `preflight` だけで、`target\package` の直下のファイルは変わらない |
| 2 | 雛形の `<Logo>` を `<Logoo>` にして、`-Arch all -Msix` | 終了コード 1 で、zip も MSIX も残らない | 終了コード 1。`x64 msix pack` で `makeappx` が 0x80080204 で断った（arm64 の MSIX の段には進んでいない）。zip・`.sha256`・`.msix`・束・提出用・`.tmp` は残らない |
| 3 | 段「完成」の `.msix` の移動の直前に例外を足して、`-Arch all -Msix` | 同上 | 終了コード 1。改名の済んでいた x64 と arm64 の zip も消え、2 と同じ物は 1 つも残らない |
| 4 | 束と提出用の名前（手元用）を付けた仮のファイルと、ストア用の名前を付けた束の仮のファイルを置いて、`-Arch x64 -Msix` | 手元用の 2 つが消える | 終了コード 0。手元用の 2 つは消え、ストア用の名前の束はそのまま。x64 の zip・`.sha256`・`.msix` ができ、束と提出用を作らないことを印字した |
| 5 | 指定なしで `-Arch x64` | zip と `.sha256` だけを作り、MSIX に触らない | 終了コード 0。zip と `.sha256` は新しくなった。4 の `.msix`（ハッシュと時刻）と `msix-x64` は変わらず、MSIX の段は走っていない。`msix-work` にも触っていない |

5 の `msix-work` は、フォルダの時刻を直に読んで判定した。最後の変更は 4 が終わる前で、ファイルは 1 つも無い（親フォルダの一覧に出る時刻は、NTFS では遅れて更新されるので使わない）。

### 11.5 Windows Sandbox の中での起動

2026-12-25 に同じ機械で、Windows Sandbox を 2 回開いて測った。1 回目は vGPU あり、2 回目は vGPU なしである。ネットワークは切り、入れる物は読むだけのフォルダで、結果は別の書けるフォルダ 1 つで受け渡した。中では `LogonCommand` から `powershell.exe -ExecutionPolicy Bypass -File` でスクリプトを回し、証明書・依存・束を入れ、別名の `areka.exe` を起こした。中の Windows は 10.0.26100、PowerShell は 5.1 である。使ったスクリプトと結果は `target\sandbox-14\` に在る。

| # | 測った値 | 日付 |
|---|---|---|
| W6 | 開く。vGPU ありでもなしでも、ゴースト 2 人の絵と、文字の入ったバルーン 2 つが画面の写しに出ている。ログにはゴーストの窓が開いた行とトークが始まった行が 1 行ずつ在り、SHIORI の接続の失敗の行は 0 行だった | 2026-12-25 |
| W16 | 動く。`LogonCommand` のプロセスは `WDAGUtilityAccount` で、Administrators の権限が有効な高い整合性レベルだった。`Import-Certificate` で `LocalMachine\TrustedPeople` へ入れ、同じ拇印の証明書を読み戻せた。2 回とも同じ | 2026-12-25 |

かかった秒数は次のとおり。

| 区間 | vGPU あり | vGPU なし |
|---|---|---|
| Sandbox を起動してから、中のスクリプトの最初の記録が外に届くまで | 55.0 | 54.4 |
| 証明書を入れる | 5.9 | 6.2 |
| 依存と束を入れる | 19.7（依存 2 つを先に入れて 14.1、束 5.6） | 18.1（束に `-DependencyPath` で依存 2 つを付けて 1 回） |
| 別名を起こし始めてから、窓が開いた行まで | 4.8 | 3.4 |
| 別名を起こし始めてから、トークが始まった行まで | 7.1 | 5.5 |
| Sandbox を起動してから、結果が外に届くまで | 108.8 | 102.0 |
| 結果が届いてから、Sandbox が閉じるまで | 20.5 | 17.3 |

窓とトークの秒数は、中のスクリプトが別名を起こす直前の時刻と、areka のログの行の時刻との差である。ほかは外と中のスクリプトの時計で測った。

**待つ時間は 90 秒と 600 秒のまま直さない。** トークは遅いほうでも 7.1 秒で始まったので、90 秒には 10 倍以上の余りがある。この測りでは、トークの行を見つけてから 10 秒足らずで切り上げた。90 秒待つ形に置き換えると、結果が届くのは起動から約 184 秒と見込まれ、600 秒の 3 分の 1 に収まる。`vGPU` の値も `Enable` のまま直さない。

測って分かったこと:

- 依存のフレームワークは、始めは入っていなかった（在ったのは Windows の部品の `Microsoft.WindowsAppRuntime.CBS.*` だけ）。別々に入れても、`-DependencyPath` に 2 つを並べて 1 回で入れても、`Microsoft.VCLibs.140.00.UWPDesktop`・`Microsoft.WindowsAppRuntime.2`・`areka.LocalDev` の 3 つが入った。
- ログのファイルは `%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalCache\Local\areka\profile\areka\logs\` にできた。areka が動いている間に読めた。
- 窓が開いた行がログに出た直後の写しには、ゴーストはまだ写っていない。トークが始まった後の写しには写っている。画面を撮るなら、トークの行を待ってから撮る。
- vGPU なしでは、Windows が挙げる表示の部品は `Microsoft Remote Display Adapter` だけで、ありのときは機械の GPU も並ぶ。areka がどの描画の装置を使ったかはログに出ず、確かめていない。
- 起動から中のスクリプトが始まるまでの時間には幅がある。同じ日に、`cmd.exe` でファイルを 1 つ書くだけの Sandbox を開いたときは 34 秒だった。この測りの約 55 秒には、PowerShell が始まって最初の記録を書くまでの時間も入っている。
- `shutdown.exe /s /t 2` を中で打つと、Sandbox は自分で閉じた。
- 中のタスクバーは明るい色で、areka のボタンに地の板は見えなかった。

どちらの設定も 1 回ずつしか測っていない。この機械でその設定が動くことは分かるが、毎回成功することや、秒数のばらつきは分からない。2 回は入れ方も違うので、秒数の差を vGPU の有り無しのせいとは言えない。GPU の違う機械、遅い機械、ARM64 の機械では測っていない。

測った後、手元用のパッケージ `areka.LocalDev` は、この PC に入っていない。11.2 の測りで手で作った証明書（拇印 `AE195EA6A10DB484F75550C98A0D1BC784E9B5F8`）は `LocalMachine\TrustedPeople` にだけ残っていて、開発者が消すまで残る。今の手元用の証明書（拇印 `97F312B4E6556ECEA814D7EA83EBACF4DB368C8B`）は、この後の確かめでも使うので残してある。

### 11.6 WACK の結果と報告書の形

2026-12-25 に同じ機械（x64）で、管理者の窓から WACK（版 10.0.28000.3231）を 1 回回した。対象は、手元用の証明書で署名した `areka-localdev-0.4.0-x64.msix` である。`appcert.exe reset` の後に `appcert.exe test -appxpackagepath <物> -reportoutputpath <報告書>` を打った。85 秒で終わり、`appcert.exe` の終了コードは 0、全体の結果は `WARNING` だった。束は掛けていない。

`appcert.exe` の画面の出力には「アプリケーションを展開せずにテストを実行します。」と出た。報告書の `APPLICATIONS` と `DEPENDENCY_INFORMATION` に出るファイルのパスは、`c:\windows\temp\` の下に取り出したフォルダを指す。出力の始めと終わりには「IDE シナリオでアプリ パッケージの展開/クリーンアップを実行します。」という名前のタスクも出て、どちらも「成功」だった。このタスクが何をしたかは、出力からは分からない。署名の無い `.msix` は、この回では掛けていない（掛けた結果は 11.7）。

| # | 測った値 | 日付 |
|---|---|---|
| W1（x64 の分） | 「プラットフォームに適したファイル」（`INDEX="63"`・任意の検査）は `PASS`。このパッケージの補助 exe は `areka-shiori-host.x64.exe` と `areka-shiori-host.x86.exe` の 2 つで、arm64 の物は入っていない。arm64 の `.msix` は、arm64 の機械が無いので測っていない。x64 の機械で arm64 の `.msix` を WACK に掛けることも試していない | 2026-12-25 |
| W10（WACK の分） | 通る。`ghost/emo2/shell/master/CityPop/` の `頬差分.pdn`（パッケージの中の名前は % 符号化）を含むパッケージを掛け、このファイルに触れる文は報告書に 1 つも無かった | 2026-12-25 |
| W12 | 下の「報告書の形」のとおり | 2026-12-25 |

検査は 24 項目で、`PASS` が 21、`FAIL` が 2、`WARNING` が 1 だった。`PASS` でない 3 項目は次のとおり。どれもパッケージの中身についての結果で、手元用の署名についての文は無かった。

| `INDEX` | 名前 | `OPTIONAL` | 結果 | 文の中身 | 何についてか |
|---|---|---|---|---|---|
| 77 | アプリケーション数 | `TRUE` | `FAIL` | 「Microsoft Store では、マニフェストに定義された複数のアプリケーションを含むパッケージはサポートされません。」 | 中身。マニフェストに Application が 2 つ（`areka` と中継の `arekaMcpBridge`）在る |
| 88 | ブロック済みの実行可能ファイル | `TRUE` | `FAIL` | 15 件。プロセスを起こす API の参照（2 つのゴーストの `pasta.dll` が `CreateProcessW`、`areka.exe` が `CreateProcessW`・`ShellExecuteW`・`ShellExecuteExW`）と、`REG` か `cmd.exe` の字への参照（`areka.exe`・`pasta.dll`・`boot.lua`・`boot.pasta`・`event.pasta`・`menu.pasta`・`pose.pasta`・`tategaki.pasta`） | 中身 |
| 92 | DPIAwarenessValidation | `FALSE` | `WARNING` | 「バイナリ areka-mcp-bridge.exe を処理できませんでした。」と「アプリ areka.LocalDev_0.4.0.0_x64__n827cc1x854pp は DPI 対応ではありません。」 | 中身（中継の exe とパッケージ）。処理できなかった理由は、報告書からは分からない |

「署名されたドライバーおよび実行可能ファイルのインストール」と「プライベート コード署名」は `PASS` で、exe や DLL に署名が無いという警告は出なかった。

「アプリケーション数」の `FAIL` がストアの合否に効くかは、次のとおり分からない。

- **必須か任意か**: [windows-desktop-bridge-app-tests](https://learn.microsoft.com/en-us/windows/uwp/debug-test-perf/windows-desktop-bridge-app-tests) は、「Application Count」と「Platform appropriate files」を必須の検査に並べ、ストアの受け付けの合否は必須の検査で決め、任意の検査は使わないと書く。今回の報告書は、どちらも `OPTIONAL="TRUE"` としている。ストアの扱いがどちらに合うかは分からない。
- **ストアが断るか**: 分からない。初回の提出で、W2 と一緒に確かめる。断られる側の材料は、マニフェストの文書の「packages that contain multiple apps won't pass the Store certification process」である。【確】[Applications の要素](https://learn.microsoft.com/uwp/schemas/appxpackage/uapmanifestschema/element-f-applications)。通る側の材料は、winget の CLI と CPython のマニフェストが Application を複数書いていること（4.1 節）である。この 2 つがストアの検査をどう通ったかは確かめていない。
- **断られたとき**: 中継をスタートメニューに見せても、Application は 2 つのままである。1 つの Application に別名を 2 つ付ける形は作れない（W3）。別の形を開発者と決める（`msix-store-release`）。

報告書の形:

- UTF-8 の BOM 付き、改行は CRLF。XML の宣言の次に `results.xsl` を指す `xml-stylesheet` の行が在る。
- 根は `REPORT`。全体の結果は属性 `OVERALL_RESULT` に入る。ほかに `VERSION`・`APP_TYPE`（今回は `Centennial`）・`APP_NAME`・`APP_VERSION`・`OSVERSION`・`PARTIAL_RUN` などの属性が在る。
- 項目は `REPORT/REQUIREMENTS/REQUIREMENT/TEST`。`REQUIREMENT` の属性は `NUMBER`・`TITLE`・`RATIONALE`、`TEST` の属性は `INDEX`・`NAME`・`DESCRIPTION`・`EXECUTIONTIME`・`OPTIONAL`（`TRUE` か `FALSE`）。
- 項目の結果は、`TEST` の子の `RESULT` の中の CDATA に入る（`<RESULT><![CDATA[PASS]]></RESULT>`）。
- 文は `TEST/MESSAGES/MESSAGE` の属性 `TEXT`。文が無い項目は `<MESSAGES />`。
- `NAME`・`TITLE`・`TEXT` は日本語（根の `xml:lang` は `ja-JP`）。
- `REQUIREMENTS` の後に `APPLICATIONS` と `DEPENDENCY_INFORMATION` が続く。合否には要らない。

実際に見た値は、`OVERALL_RESULT` が `WARNING`、`RESULT` が `PASS`・`FAIL`・`WARNING` である。`OVERALL_RESULT` の `PASS` と `FAIL`、ほかの `RESULT` の値は見ていない。任意の検査（`OPTIONAL="TRUE"`）に `FAIL` が 2 つ在っても全体は `WARNING` だった。任意でない検査の `FAIL` は無かったので、そのときの全体の値は分からない。

### 11.7 手順の文書のとおりに通した結果

2026-12-25 の 22:35 から 22:58 に、同じ機械（x64、Windows 11 の 10.0.26300.10253）で、`doc/msix-packaging.md` の 2 章・4 章・6 章のコマンドをスクリプトから打って通した。文書のパスはこの作業木のパスに、版は 0.4.0 に読み替えた。Identity は手元用の値である。

| 段 | 結果 |
|---|---|
| 作る（`-Arch all -Msix`） | 終了コード 0。zip 2 つ・`.msix` 2 つ・束・`.msixupload` ができた |
| 署名（束と x64 の `.msix`） | どちらも終了コード 0。証明書は 5.2 で信頼に入れた物を使った |
| WACK（署名済みの x64 の `.msix`） | 終了コード 0、78 秒。全体は `WARNING`、24 項目のうち `PASS` でない物は 3 つ（11.6 と同じ） |
| WACK（署名の無い x64 の `.msix`） | 終了コード 0、57 秒。全体も `PASS` でない 3 項目も、署名済みの物と同じ |
| 入れる | 終了コード 0。名前と版 0.4.0.0 を印字した |
| 別名で areka を起こす | パスは `C:\Program Files\WindowsApps\areka.LocalDev_0.4.0.0_x64__n827cc1x854pp\areka.exe`。ログに `reason="env_var"` と試し用のフォルダが出た |
| 動いている間の `install` と `remove` | どちらも終了コード 3。`areka` と `areka-shiori-host.x86` の pid を印字し、パッケージは残った |
| 別名で中継を起こす | 文書に書いた JSON が 1 行出て、終了コード 0 |
| 同じ版の入れ直し | 終了コード 0。記憶が消えることを印字してから外し、入れ直した |
| Sandbox | 終了コード 0、2 分 31 秒。3 つの条件がどれも `PASS` |
| 外す | 終了コード 0 |
| 証明書の片付け | `clean-cert` が終了コード 0 で、開発者の管理者の窓で `certutil -delstore` を 2 つの証明書に打った。その後、`CN=areka-localdev` の証明書は `CurrentUser` の `My`・`CA`・`Root`・`TrustedPeople` に 0 件、`LocalMachine` の `TrustedPeople`・`Root` に 0 件 |

前と後の比べ:

- `Get-AppxPackage` の一覧（200 件）に違いは無かった。フレームワークもほかのアプリも残っている。
- winget で入れた areka の exe は残っている。
- `%LOCALAPPDATA%\areka`（本物の記憶。438 件）の名前・大きさ・更新の時刻に違いは無かった。
- `%LOCALAPPDATA%\Packages` に `areka.LocalDev` のフォルダは残らず、別名のファイルも残らなかった。

文書と違えた所:

- 5 章のコマンドは打たず、前に用意した `target\msix-frameworks\x64\` の 2 ファイル（Windows App Runtime と VCLibs）を依存に渡した。
- WACK は、Sandbox の後ではなく、署名の後に回した。
- パッケージを外すのは、Sandbox の前ではなく後にした。
- areka は、右クリックの「すべて終了」ではなく、決めた時間で終わる `AREKA_APP_SMOKE_EXIT_MS` で終わらせた。

通した後に、マニフェストの `MaxVersionTested` を `10.0.26100.0` から `10.0.26300.0` に直した。直した物は `makeappx` が断らないことだけを確かめ、入れて起こす所は通していない。

通していないこと:

- 1 章の道具の導入と、3 章の `dism`・`certutil -addstore`。この回より前に済ませてあった。
- 5 章のとおりに取り寄せて展開したフォルダを、`install` と `sandbox` に渡すこと。
- `install` が依存も一緒に入れること。この PC には 2 つとも入っている。入っていない Windows での導入は、Sandbox で通った。
- スタートメニューに出る項目が 1 つだけかを見ること。11.3 で、手で作った包みを入れて確かめてある。
- arm64 の `.msix` を入れて起こすこと（arm64 の機械が無い）。
- ストア用の値で作った物と束を WACK に掛けること。
- `msix-app-identity` の着地の前なので、パッケージの中で動いていることを見分ける動き。`AREKA_USER_ROOT` を付けずに起こしたときの記憶の置き場も、本物の記憶が在るこの PC では試していない。
- Claude Desktop から別名で中継を起こすこと。
