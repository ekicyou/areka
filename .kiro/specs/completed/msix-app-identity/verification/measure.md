# 実機の先の測り

**決め: 進む。** 止まる条件の M1・M2・M4・M5・M6 は、どれも仮の答えと同じだった。

- 測った日: 2026-12-26
- Windows: 11 Pro 10.0.26300（x64）。PowerShell 7.7.1。Claude Desktop はパッケージ版の 20.3155.1.0
- 測った物: `package_facts` を `areka.exe` と `areka-mcp-bridge.exe` の名前で置いて包み、手元用の証明書で署名したパッケージ `areka.LocalDev_0.0.1.0_x64__n827cc1x854pp`
- 入れ方: `tools/msix-local.ps1` の `sign` と `install`

## 起こし方

| 印 | 起こし方 | 誰が |
|---|---|---|
| A | Claude の外の端末から、別名で起こす | 開発者 |
| B | Claude の外の端末から、入れ先の `areka.exe` を別名を通さずに起こす | 開発者 |
| C | Claude Desktop が、設定の `command` に書いた別名で中継を起こす | Claude Desktop |
| D | Claude の中のシェルから、別名で中継を起こす | エージェント |
| E | Windows の設定で中継の別名を切った後に、A をもう一度行う | 開発者 |

E の端末は、始めのフォルダが `C:\Windows\System32` だったので、管理者の窓だったかもしれない。A の窓が管理者だったかは記録していない。C と D も A と同じ答えだった。

## 結果

| 番号 | 結果 | 仮の答えと |
|---|---|---|
| M1 | 持つ。A で `areka.exe` も `areka-mcp-bridge.exe` も自分のパッケージの identity を持ち、判定は `Msix` | 同じ |
| M2 | 返す。`current_exe()` は `C:\Program Files\WindowsApps\areka.LocalDev_0.0.1.0_x64__n827cc1x854pp\` の下のパス | 同じ |
| M3 | 判る。exe のフォルダは `GetCurrentPackagePath` と同じ | 同じ |
| M4 | 同じ場所。組んだ `LocalState` は `CreateForPackageFamily` の LocalFolder と一致した。入れた直後（1 度も起こす前）に、親のフォルダも `LocalState` も在った。`LocalState` を消すと、道具が 1 段作って書けた。その後の LocalFolder も同じ場所を指した | 同じ |
| M5 | 見える。`LocalState` へ書いたファイルを、パッケージの外の PowerShell が同じパスで読めた。エクスプローラーでは、開発者が「あったはず」と答えた | 同じ |
| M6 | 起こせる（C）。Claude Desktop の記録に、別名のパスを起こしたことと、道具の出力が在る。道具はすぐ終わるので、接続は失敗と出る。パッケージ版でない Claude Desktop は、この PC に無いので測れなかった | 同じ（パッケージ版だけ） |
| M7 | areka の identity を持つ（C）。Claude の identity は受け継がない。`LocalState` にも書けた | 同じ |
| M8 | 見える。identity の無い PowerShell から、入れ先の `AppxManifest.xml` が在ると分かった。B では、別名を通さなくても exe が identity を持ち、判定は `Msix` だった。identity の無い exe を入れ先から起こす形は、この測りでは作れなかった | 同じ |
| M9 | 直下に在り、属性を読める（`0x00000420`・大きさ 0）。切ると直下の物だけが消え、起こせなくなる（E）。`WindowsApps\<ファミリー名>\` の下の別名は、切っても残る | 同じ |
| M13 | 端末の今のフォルダ（A）。C では `C:\Windows\System32` | 同じ |
| M15 | 見える。`%TEMP%` は `C:\Users\<利用者>\AppData\Local\Temp\` で、そこへ書いたファイルをパッケージの外から同じパスで読めた。エクスプローラーでの答えは M5 と同じ | 同じ |

「後」の行のうち、M12 も分かった。画面の名前は「アプリ実行エイリアス」で、中継は `areka-mcp-bridge`（下に `areka-mcp-bridge.exe`）と出る。仮の答えと同じ。

## 後の作業への申し送り

- `BridgeCommand` が見る別名は、直下のパスにする。ファミリー名の下のパスは、切れていても在るので使えない。設計はもう直下のパスを使っている。
- 6.2 で入れ直した後、中継の別名がオンかを先に見る。この測りで切ったまま外したので、オフを覚えているかもしれない。
- 試しのパッケージは外した。証明書（拇印 `A2877F0106E4E70D3BC2AD183D3731C371E31900`）は 6.2 まで残す。

## 使ったマニフェスト

```xml
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap3 uap5 rescap">
  <Identity Name="areka.LocalDev" Publisher="CN=areka-localdev" Version="0.0.1.0" ProcessorArchitecture="x64"/>
  <Properties>
    <DisplayName>areka</DisplayName>
    <PublisherDisplayName>areka (local dev)</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0" MaxVersionTested="10.0.26300.0"/>
    <PackageDependency Name="Microsoft.WindowsAppRuntime.2" MinVersion="2.6.4.0"
      Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"/>
    <PackageDependency Name="Microsoft.VCLibs.140.00.UWPDesktop" MinVersion="14.0.24217.0"
      Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"/>
  </Dependencies>
  <Resources><Resource Language="ja-JP"/></Resources>
  <Applications>
    <Application Id="areka" Executable="areka.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="areka" Description="デスクトップマスコット" BackgroundColor="transparent"
        Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png"/>
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="areka.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="areka.exe"/></uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
    <Application Id="arekaMcpBridge" Executable="areka-mcp-bridge.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="areka-mcp-bridge" Description="Claude Desktop と areka をつなぐ中継" BackgroundColor="transparent"
        Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png" AppListEntry="none"/>
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="areka-mcp-bridge.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="areka-mcp-bridge.exe"/></uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <uap3:Capability Name="userNotificationListener"/>
    <rescap:Capability Name="runFullTrust"/>
  </Capabilities>
</Package>
```
