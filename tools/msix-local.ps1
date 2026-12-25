<#
.SYNOPSIS
  手元用の MSIX（tools/package.ps1 -Msix が作る areka-localdev-*）を、この PC で確かめる。
  sign で自己署名し、install で入れ（入れ直しも同じ）、remove で外し、clean-cert で証明書を片付ける。
  sandbox は、何も入っていない Windows（Windows Sandbox）で起動するかを確かめる。
  wack は、WACK（Windows App Certification Kit）を回して結果を読む。

.DESCRIPTION
  変える所は、target/msix-local/ の下・今の利用者の証明書の置き場・今の利用者に入っている手元用のパッケージだけ。
  例外は、install が一緒に入れる、足りないフレームワークと、wack の間に appcert.exe が物を取り出す c:\windows\temp\ の下。
  管理者権限が要るのは wack だけ。
  ほかの操作が管理者で行うことを案内するときは、コマンドを印字するだけで、自分では打たない。

  sign -Path <.msix か .msixbundle>
    渡した物の写しに署名して、同じ名前で target/msix-local/signed/ に置く（前の回の写しは置き換える）。渡した物は書き換えない。
    束に署名すると、中の .msix にも効く。target/msix-local/ の下の物は受け付けない。元の物を渡す。
    手元用の Identity（Name が areka.LocalDev、Publisher が CN=areka-localdev）の物だけを受け付け、ストア用の物は断る。
    Windows SDK の signtool.exe が要る。
    証明書の変更: 期限内の自分の証明書が無ければ、コード署名用に期限 2 年で作り、CurrentUser\My に置く。
      Windows が、公開の部分だけの写しを CurrentUser\CA にも置く。
      秘密の鍵は書き出せない指定で作り、ファイルには出さない。
      公開の部分は、署名のたびに target/msix-local/areka-localdev.cer に書く。
    証明書がこの PC で信頼されていなければ、信頼に入れる certutil のコマンドを印字する。署名は済んでいるので、終了コードは 0。

  install -Path <署名済みの .msix か .msixbundle> [-DependencyPath <フォルダ>]
    今の利用者に入れて、入ったパッケージの名前と版を印字する。
    先に次を全部確かめ、揃わなければ、今入っている物を外さずに終了コード 3 で止まる。
      手元用の Identity である・この PC の CPU 種別の物が入っている・署名が在り、その証明書をこの PC が信頼している・
      署名の後で中身が変わっていない（一緒に入れるフレームワークも見る）・依存のフレームワークが足りる・
      入っている手元用の areka が動いていない（自分では終わらせない）。
    同じ版か新しい版が入っていれば、それを外してから入れる。操作は 1 回で済むが、MSIX 版の記憶
      （ゴーストの記憶・設定・ログ）が消える。消す前にそのことを印字する。残す方法は無い。
      古い版が入っているときは、ふつうの更新になり、記憶は残る。
    外した後で導入に失敗すると、前の物も記憶も戻らない。そのことを印字して終了コード 1 で終わる。
    -DependencyPath は、依存のフレームワークの .msix・.appx を置いたフォルダ。下の階層まで見る。
      この PC に足りない物だけを一緒に入れる。全部入っていれば、省いてよい。

  remove
    手元用のパッケージを今の利用者から外す。MSIX 版の記憶も一緒に消える。外す前にそのことを印字する。
    外す相手は、Name も Publisher も手元用と一致する物だけ。ストアから入れた areka・zip 版・フレームワークには触らない。
    入っていなければ、そう印字して終了コード 0。手元用の areka が動いていれば、外さずに終了コード 3。

  clean-cert
    自分の証明書を全部片付ける。自分の証明書とは、CurrentUser\My に在って、Subject が CN=areka-localdev、
    FriendlyName が「areka MSIX local dev (tools/msix-local.ps1)」の物。ほかの証明書には触らない。
    証明書の変更: CurrentUser\CA の同じ拇印の写しと、CurrentUser\My の自分の証明書を鍵ごと消す。
      最後に target/msix-local/areka-localdev.cer を消す。署名済みの写しは残る。
      この PC の信頼（LocalMachine\TrustedPeople）に同じ拇印の物が在れば、それを消す certutil のコマンドを先に印字する。
      拇印は、証明書を消した後の回では印字できない。
    片付ける物が無ければ、そう印字して終了コード 0。

  sandbox -Path <署名済みの .msix か .msixbundle> -DependencyPath <フォルダ>
    Windows Sandbox を開き、その中で証明書の信頼・依存のフレームワーク・渡した物を入れ、areka を起動する。中での操作は要らない。
    この PC には何も入れない。証明書をこの PC が信頼していなくてもよい。
    開く前に次を全部確かめ、揃わなければ、Sandbox を開かずに終了コード 3 で止まる。
      Windows Sandbox が有効である（無効なら、有効にする手順を印字する）・ほかの Sandbox が開いていない・
      手元用の Identity である・この PC の CPU 種別の物が入っている・今の sign の証明書で署名してある・
      署名の後で中身が変わっていない・依存のフレームワークが全部フォルダに在る（この PC に入っている物は数えない）。
    判定するのは、ゴーストの窓が開いた・トークが始まった・SHIORI の接続の失敗が無い、の 3 つ。
      Sandbox から写した areka のログだけで決めるので、絵が描かれたことまでは分からない。
    合否は画面と target/msix-local/sandbox-<日時>/verdict.txt に、写したログは同じフォルダの out/logs/ に出す。
      Sandbox から書けるのは out/ だけ。ネットワークは切ってある。このフォルダは自動では消さない。
    結果は 3 分ほどで出て、その後 Sandbox は自分で閉じる。600 秒待っても結果が無ければ不合格とし、
      最後に進んだ段を印字する。そのときの Sandbox は、調べられるように開いたままにする。

  wack -Path <.msix か .msixbundle>
    管理者の窓（PowerShell 7 を管理者として開き、リポジトリの根に移る）で回す。
      pwsh -NoProfile -File tools/msix-local.ps1 wack -Path target/msix-local/signed/<名前>.msix
    WACK は手元の目安で、合否を決めるのはストアの認定。手元用の物もストア用の物も受け付ける。
    手元用の物は sign が作った署名済みの写しを、ストア用の物は署名の無いまま渡す。署名の無い物を WACK に掛けたことは
      まだ無いので、そのことを印字してから続ける。
    提出用の .msixupload は受け付けない。中の束と同じ物が隣に在るので、その .msixbundle を渡す。
    先に次を順に確かめ、外れたら、appcert.exe を起こさずに終了コード 3 で止まる。
      管理者である・対話のセッションである（番号が 0 でない）・Windows SDK の appcert.exe が在る・
      渡した物が在って読める。
    appcert.exe の reset の後に test を回す。約 1 分半かかる。areka の窓がひとりでに開いて閉じることが
      あるので、その間はマウスとキーボードに触らない。
    報告書は target/msix-local/wack-<日時>.xml に残す。全体の結果・項目の数・PASS でない項目とその文を
      印字し、同じ内容を日本語のまま wack-<日時>.txt にも書く（画面では日本語が \uXXXX になる）。
    終了コードは全体の結果だけで決める。PASS と WARNING は 0、ほかは 2、報告書が無いか読めなければ 1。
      0 でも、任意の検査の FAIL が印字されうる。

  終了コード:
    0 … 成功
    1 … 操作の失敗（証明書を作れない・signtool の失敗・入れられない・外せない・消せない物が残った・Sandbox を起こせない）
    2 … sandbox の不合格と時間切れ・wack の全体の結果が PASS でも WARNING でもない
    3 … 引数の誤りか前提の欠け（操作の名前・ファイルが無いか読めない・手元用の物でない・signtool.exe が無い・
        CPU 種別が違う・install か sandbox に渡した物に署名が無い・証明書が信頼されていない・署名が中身と合わない・
        依存が足りない・areka が動いている・Windows Sandbox が使えないか、もう開いている・
        wack で管理者でないか、セッションが 0 か、appcert.exe が無い）。
        このときは、何も作らず、何も入れず、何も消していない

.PARAMETER Operation
  操作の名前。sign・install・remove・clean-cert・sandbox・wack のどれか。

.PARAMETER Path
  sign・install・sandbox・wack に渡す .msix か .msixbundle。相対パスは今のフォルダから読む。
  install と sandbox には署名済みの物を渡す。wack には、手元用なら署名済みの写しを、ストア用なら署名の無いまま渡す。

.PARAMETER DependencyPath
  install と sandbox に渡す、依存のフレームワークの .msix・.appx を置いたフォルダ。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 sign -Path target/package/areka-localdev-0.4.1.msixbundle

  束の写しに署名して、target/msix-local/signed/areka-localdev-0.4.1.msixbundle に置く。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 install -Path target/msix-local/signed/areka-localdev-0.4.1.msixbundle -DependencyPath target/msix-frameworks

  署名済みの束を入れる。足りないフレームワークが在れば、target/msix-frameworks から一緒に入れる。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 remove

  手元用のパッケージを、記憶ごと外す。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 clean-cert

  sign が作った証明書を片付ける。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 sandbox -Path target/msix-local/signed/areka-localdev-0.4.1.msixbundle -DependencyPath target/msix-frameworks

  Windows Sandbox の中で起動を確かめ、3 つの条件の合否を印字する。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 wack -Path target/msix-local/signed/areka-localdev-0.4.1-x64.msix

  管理者の窓で WACK を回し、全体の結果と PASS でない項目を印字する。
#>

#Requires -Version 7.3
param(
    [string]$Operation,
    [string]$Path,
    [string]$DependencyPath
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. (Join-Path $PSScriptRoot 'msix-common.ps1')

$EXIT_OK = 0; $EXIT_FAILED = 1; $EXIT_CHECK_FAILED = 2; $EXIT_BAD_ARGS = 3

$DEV_CERT_FRIENDLY_NAME = 'areka MSIX local dev (tools/msix-local.ps1)'
$LOCAL_DIR = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../target/msix-local'))
$MACHINE_ARCH = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$DEV_CER   = Join-Path $LOCAL_DIR 'areka-localdev.cer'
$SANDBOX_EXE = Join-Path ([Environment]::SystemDirectory) 'WindowsSandbox.exe'
$SANDBOX_GUEST = Join-Path $PSScriptRoot 'msix-sandbox-guest.ps1'
$SANDBOX_TIMEOUT_SEC = 600
$APPCERT = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\App Certification Kit\appcert.exe'

# 引数の誤りの文。通れば $null。$Rest は、どの引数にも当たらなかった物
function Get-LocalArgsError([string]$Operation, [string]$Path, [string]$DependencyPath, [string[]]$Rest) {
    if ($Operation -notin 'sign', 'install', 'remove', 'clean-cert', 'sandbox', 'wack') { return "no such operation '$Operation' (available: sign, install, remove, clean-cert, sandbox, wack)" }
    if ($Rest) { return "unexpected argument: $($Rest -join ' ')" }
    $needsPath = $Operation -in 'sign', 'install', 'sandbox', 'wack'
    if ($needsPath -and -not $Path) { return "$Operation needs -Path <.msix or .msixbundle>" }
    if (-not $needsPath -and $Path) { return "$Operation takes no -Path" }
    if ($Operation -eq 'sandbox' -and -not $DependencyPath) { return 'sandbox needs -DependencyPath <folder with the .msix or .appx files of the frameworks>' }
    if ($Operation -notin 'install', 'sandbox' -and $DependencyPath) { return "$Operation takes no -DependencyPath" }
}

# 手元用の Identity でなければその文、手元用なら $null。ストアの値は文に出さない
function Get-DevIdentityError([pscustomobject]$Info) {
    foreach ($k in 'Name', 'Publisher') {
        if (-not [string]::Equals($Info.$k, $MSIX_DEV_IDENTITY[$k], [StringComparison]::Ordinal)) {
            return "the $k of the package is not $($MSIX_DEV_IDENTITY[$k]); only the localdev package is accepted, never a store package"
        }
    }
}

# 自分が作った証明書だけを残す
function Select-OwnCertificates([object[]]$Certificates) {
    $Certificates | Where-Object { $_.Subject -ceq $MSIX_DEV_IDENTITY.Publisher -and $_.FriendlyName -ceq $DEV_CERT_FRIENDLY_NAME }
}

# 署名に使える物（期限内で秘密の鍵を持つ）のうち、期限が一番先の物。無ければ $null
function Select-UsableCertificate([object[]]$Certificates, [datetime]$Now) {
    $Certificates | Where-Object { $_.HasPrivateKey -and $_.NotBefore -le $Now -and $_.NotAfter -gt $Now } |
        Sort-Object NotAfter -Descending | Select-Object -First 1
}

function Get-OwnCertificates { Select-OwnCertificates @(Get-ChildItem -LiteralPath Cert:\CurrentUser\My) }

# PowerShell 7 で直に読むと失敗する例が在る Windows のモジュールを、Windows PowerShell を通して読み込む。
# このスクリプトを & で呼ぶと $ErrorActionPreference がモジュールの関数に届かないので、使う所ごとに -ErrorAction Stop を付ける
function Import-WindowsModule([string]$Name) { Import-Module $Name -UseWindowsPowerShell -WarningAction SilentlyContinue -ErrorAction Stop }

# この PC の信頼（LocalMachine\TrustedPeople）に在る拇印。読むだけで開く
function Get-TrustedThumbprints {
    $store = [Security.Cryptography.X509Certificates.X509Store]::new('TrustedPeople', 'LocalMachine')
    try {
        $store.Open('ReadOnly, OpenExistingOnly')
        $store.Certificates | ForEach-Object Thumbprint
    } finally { $store.Dispose() }
}

# ファイルに署名した証明書の拇印。Status は信頼に入れる前だと UnknownError になるので見ない
function Get-SignerThumbprint([string]$File) { (Get-AuthenticodeSignature -LiteralPath $File).SignerCertificate?.Thumbprint }

function Test-DevCertTrusted([string]$File) {
    $signer = Get-SignerThumbprint $File
    [bool]$signer -and $signer -in @(Get-TrustedThumbprints)
}

# 今の .cer の拇印。無ければ $null
function Get-DevCerThumbprint { if (Test-Path -LiteralPath $DEV_CER) { (Get-PfxCertificate -LiteralPath $DEV_CER).Thumbprint } }

# 拇印は、署名の後で中身が変わっても読める。この PC が証明書を信頼していないだけの物は UnknownError になる
function Assert-SignatureValid([string]$File, [string]$Advice, [switch]$AllowUntrusted) {
    $status = (Get-AuthenticodeSignature -LiteralPath $File).Status
    if ($status -ne 'Valid' -and -not ($AllowUntrusted -and $status -eq 'UnknownError')) { throw "the signature of $File is not valid ($status): the file may be damaged. $Advice" }
}

function Write-TrustCommand([string]$Cer) {
    Write-Host 'This PC does not trust the certificate yet. To add it to LocalMachine\TrustedPeople, run this in an elevated terminal:'
    Write-Host "  certutil -addstore TrustedPeople `"$(Show-Ascii $Cer 0)`""
}

# 署名した証明書が信頼されていないときの案内。今の .cer が署名した物と違えば、信頼に入れても効かないので署名し直しを勧める
function Write-UntrustedHelp([string]$Signer, [string]$CerThumbprint) {
    if ($Signer -and $Signer -eq $CerThumbprint) { Write-TrustCommand $DEV_CER; return }
    Write-Host 'The package was not signed with the certificate that this tool uses now. Sign the original package again, then use the new copy:'
    Write-Host '  pwsh -NoProfile -File tools/msix-local.ps1 sign -Path <original .msix or .msixbundle>'
}

# 渡されたファイルを読み、{ File; Info } で返す。読めなければ throw
function Read-GivenPackage([string]$Path) {
    $source = [IO.Path]::GetFullPath($Path, (Get-Location -PSProvider FileSystem).ProviderPath)
    if ([IO.Path]::GetExtension($source) -notin '.msix', '.msixbundle') { throw "not a .msix or .msixbundle: $source" }
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "file not found: $source" }
    try { $info = Read-MsixInfo $source $MACHINE_ARCH } catch { throw "cannot read ${source}: $($_.Exception.GetBaseException().Message)" }
    [pscustomobject]@{ File = $source; Info = $info }
}

# 渡されたファイルを読み、手元用の物だけを { File; Info } で返す。ほかは throw
function Read-DevPackage([string]$Path) {
    $package = Read-GivenPackage $Path
    $fault = Get-DevIdentityError $package.Info
    if ($fault) { throw $fault }
    $package
}

function Invoke-Sign([string]$Path) {
    $source = (Read-DevPackage $Path).File
    if ($source.StartsWith("$LOCAL_DIR\", [StringComparison]::OrdinalIgnoreCase)) { throw "$source is under $LOCAL_DIR; give the original package" }
    $signtool = Find-SdkTool 'signtool.exe'
    if (-not $signtool) { throw 'signtool.exe not found: install the Windows SDK (Windows SDK Signing Tools for Desktop Apps)' }
    $cert = Select-UsableCertificate @(Get-OwnCertificates) (Get-Date)
    if (-not $cert) { Import-WindowsModule PKI }

    $script:ExitCode = $EXIT_FAILED
    if (-not $cert) {
        $null = New-SelfSignedCertificate -Type CodeSigningCert -Subject $MSIX_DEV_IDENTITY.Publisher -FriendlyName $DEV_CERT_FRIENDLY_NAME `
            -CertStoreLocation Cert:\CurrentUser\My -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(2) -ErrorAction Stop
        $cert = Select-UsableCertificate @(Get-OwnCertificates) (Get-Date)
        if (-not $cert) { throw 'the new certificate is not in CurrentUser\My' }
        Write-Host "created certificate $($cert.Thumbprint) in CurrentUser\My (valid until $($cert.NotAfter.ToString('yyyy-MM-dd')), private key not exportable)"
    }

    # 署名できた物だけが signed\ に現れるよう、別のフォルダで署名してから移す
    $work = Join-Path $LOCAL_DIR 'signing'
    $signed = Join-Path $LOCAL_DIR "signed\$([IO.Path]::GetFileName($source))"
    $temp = Join-Path $work ([IO.Path]::GetFileName($source))
    try {
        $null = New-Item -ItemType Directory -Force $work, (Split-Path -Parent $signed)
        [IO.File]::WriteAllBytes($DEV_CER, $cert.Export('Cert'))
        Copy-Item -LiteralPath $source -Destination $temp -Force
        $r = Invoke-Utf8Child $signtool @('sign', '/fd', 'SHA256', '/sha1', $cert.Thumbprint, $temp)
        (@($r.ErrLines) + $r.Out) -split '[\r\n]+' | Where-Object { $_ } | ForEach-Object { Write-Host (Show-Ascii $_ 0) }
        if ($r.Code) { throw "signtool exited with code $($r.Code)" }
        if ((Get-SignerThumbprint $temp) -ne $cert.Thumbprint) { throw 'the copy does not carry the signature of the certificate' }
        Move-Item -LiteralPath $temp -Destination $signed -Force
    } finally {
        if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    }
    Write-Host (Show-Ascii "signed $signed" 0)
    Write-Host "signer $($cert.Thumbprint)"
    if (Test-DevCertTrusted $signed) { Write-Host 'This PC trusts the certificate.' } else { Write-TrustCommand $DEV_CER }
}

# Get-AppxPackage の結果のうち、名前と発行者の両方が手元用と一致する物
function Select-DevPackages([object[]]$Packages) { $Packages | Where-Object { $_ -and -not (Get-DevIdentityError $_) } }

function Get-DevPackages { Select-DevPackages @(Get-AppxPackage -Name $MSIX_DEV_IDENTITY.Name -ErrorAction Stop) }

# 入っている物のうち、外さないと $New を入れられない物（同じ版か新しい版）
function Select-BlockingPackages([object[]]$Installed, [version]$New) { $Installed | Where-Object { [version]$_.Version -ge $New } }

# パッケージのフォルダの exe で動いているプロセス
function Select-PackageProcesses([object[]]$Processes, [object[]]$Packages) {
    foreach ($p in $Packages) { $Processes | Where-Object { "$($_.Path)".StartsWith("$($p.InstallLocation)\", [StringComparison]::OrdinalIgnoreCase) } }
}

# 動いている間に外すと、OS が areka を断りなく終わらせる
function Assert-NotRunning([object[]]$Packages) {
    $running = @(Select-PackageProcesses @(Get-Process) $Packages)
    if ($running) { throw "running from the installed package: $(@($running | ForEach-Object { "$($_.Name) (pid $($_.Id))" }) -join ', '). Exit it, then run this again" }
}

function Remove-DevPackage([object[]]$Packages) {
    foreach ($p in $Packages) {
        Write-Host "removing $($p.PackageFullName). Its data (ghost memories, settings, logs) is deleted with it and cannot be restored."
        Remove-AppxPackage -Package $p.PackageFullName -ErrorAction Stop
        Write-Host "removed $($p.PackageFullName)"
    }
}

# Add-AppxPackage はパスをワイルドカードとして読み、当たる物が無くても成功で終わるので、[ ] なども逃がす
function New-AddPackageCommand([string]$File, [string[]]$Dependencies) {
    $literal = { param($Text) "'$([Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent([WildcardPattern]::Escape($Text)))'" }
    $command = "Add-AppxPackage -Path $(& $literal $File)"
    if ($Dependencies) { $command += " -DependencyPath $(@($Dependencies | ForEach-Object { & $literal $_ }) -join ',')" }
    $command
}

# -UseWindowsPowerShell を通すと -DependencyPath の並びが 1 つにつながるので、Windows PowerShell の子で打つ。失敗は throw
function Invoke-AddPackage([string]$File, [string[]]$Dependencies) {
    $script = @"
`$ErrorActionPreference = 'Stop'
`$ProgressPreference = 'SilentlyContinue'
try { $(New-AddPackageCommand $File $Dependencies) } catch {
    `$bytes = [Text.Encoding]::UTF8.GetBytes(`$_.Exception.Message)
    [Console]::OpenStandardOutput().Write(`$bytes, 0, `$bytes.Length)
    exit 1
}
"@
    $r = Invoke-Utf8Child powershell.exe @('-NoProfile', '-NonInteractive', '-EncodedCommand', [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script)))
    if ($r.Code) { throw "Add-AppxPackage failed (code $($r.Code)): $((@($r.Out) + $r.ErrLines) -join ' ' -replace '\s+', ' ')" }
}

# この PC の CPU 種別の、署名済みの手元用の物だけを { File; Info } で返す。ほかは throw
function Read-SignedPackage([string]$Path) {
    $package = Read-DevPackage $Path
    $archs = $package.Info.Archs
    if ($MACHINE_ARCH -notin $archs) { throw "the package is for $($archs -join ', '), but this PC is ${MACHINE_ARCH}: give the bundle or the $MACHINE_ARCH .msix" }
    if (-not $package.Info.Signed) { throw "$($package.File) is not signed: run 'msix-local.ps1 sign -Path <this file>', then give the copy in $LOCAL_DIR\signed" }
    $package
}

function Assert-NoMissingFrameworks([object[]]$Missing) {
    if (-not $Missing) { return }
    foreach ($m in $Missing) { Write-Host (Show-Ascii "missing framework: $($m.Name) $($m.MinVersion) or later ($MACHINE_ARCH)" 0) }
    Write-Host 'Put the .msix or .appx files of these frameworks in a folder, and give the folder with -DependencyPath <folder>.'
    throw "$($Missing.Count) framework(s) missing"
}

function Invoke-Install([string]$Path, [string]$DependencyPath) {
    $package = Read-SignedPackage $Path
    $file = $package.File
    $info = $package.Info
    if (-not (Test-DevCertTrusted $file)) {
        Write-UntrustedHelp (Get-SignerThumbprint $file) (Get-DevCerThumbprint)
        throw 'this PC does not trust the certificate that signed the package'
    }
    Assert-SignatureValid $file 'Sign the original package again, then install the new copy'

    Import-WindowsModule Appx
    $files = $DependencyPath ? (Find-FrameworkFiles $DependencyPath $info.Dependencies $MACHINE_ARCH) : @{}
    $installed = @(Get-AppxPackage -PackageTypeFilter Framework -ErrorAction Stop | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Arch = "$($_.Architecture)"; Version = $_.Version } })
    Assert-NoMissingFrameworks @(Get-MissingFrameworks $info.Dependencies $files $installed $MACHINE_ARCH)
    # 入っている物まで渡すと、それを使っているほかのアプリを閉じるよう求められて失敗する
    $dependencies = @(Get-MissingFrameworks $info.Dependencies @{} $installed $MACHINE_ARCH | ForEach-Object { $files[$_.Name] })
    foreach ($d in $dependencies) { Assert-SignatureValid $d 'Get this framework file again' }

    $old = @(Get-DevPackages)
    Assert-NotRunning $old
    $blocking = @(Select-BlockingPackages $old $info.Version)

    $script:ExitCode = $EXIT_FAILED
    if ($blocking) {
        Write-Host "The same or a newer version is installed, so it is removed before $($info.Version) is installed."
        Remove-DevPackage $blocking
    }
    try {
        Invoke-AddPackage $file $dependencies
        $new = Get-DevPackages | Where-Object { [version]$_.Version -eq $info.Version }
        if (-not $new) { throw "Add-AppxPackage reported success, but $($MSIX_DEV_IDENTITY.Name) $($info.Version) is not installed" }
    } catch {
        if ($blocking) { Write-Host 'The previous package and its data have already been removed. Fix the cause below, then run install again.' -ForegroundColor Red }
        throw
    }
    Write-Host "installed $($new.PackageFullName)"
    Write-Host "version $($new.Version)"
}

function Invoke-Remove {
    Import-WindowsModule Appx
    $packages = @(Get-DevPackages)
    if (-not $packages) { Write-Host "nothing to remove: $($MSIX_DEV_IDENTITY.Name) is not installed"; return }
    Assert-NotRunning $packages
    $script:ExitCode = $EXIT_FAILED
    Remove-DevPackage $packages
}

function Invoke-CleanCert {
    $thumbprints = @(Get-OwnCertificates | ForEach-Object Thumbprint)
    $targets = @(
        # My を先に消すと、CA の写しを消し損ねたとき、次の回で見つけられない
        foreach ($store in 'CA', 'My') { foreach ($t in $thumbprints) { "Cert:\CurrentUser\$store\$t" } }
        $DEV_CER
    ) | Where-Object { Test-Path -LiteralPath $_ }
    if (-not $targets) { Write-Host 'nothing to clean: no certificate made by this tool'; return }

    # 拇印は証明書を消すと分からなくなるので、消す前に印字する
    $trusted = @(Get-TrustedThumbprints)
    foreach ($t in $thumbprints | Where-Object { $_ -in $trusted }) {
        Write-Host 'This PC still trusts the certificate. To remove it from LocalMachine\TrustedPeople, run this in an elevated terminal:'
        Write-Host "  certutil -delstore TrustedPeople $t"
    }

    $script:ExitCode = $EXIT_FAILED
    $left = 0
    foreach ($target in $targets) {
        $key = $target -like 'Cert:\CurrentUser\My\*' ? @{ DeleteKey = $true } : @{}
        try {
            Remove-Item -LiteralPath $target @key
            Write-Host (Show-Ascii "removed $target" 0)
        } catch {
            $left++
            Write-Host (Show-Ascii "still there: $target ($($_.Exception.Message))" 0) -ForegroundColor Red
        }
    }
    if ($left) { throw "$left item(s) could not be removed" }
}

function Test-SandboxAvailable { Test-Path -LiteralPath $SANDBOX_EXE -PathType Leaf }

# vmmemCmZygote は閉じた後も残るので、開いている印に数えない
function Test-SandboxOpen { [bool](Get-Process -Name 'WindowsSandbox*') }

function Write-SandboxSetupHelp {
    Write-Host 'Windows Sandbox is not enabled on this PC. After the command below, it works only once this PC has been restarted; the command itself does not restart it.'
    Write-Host 'To enable it, run this in an elevated Windows PowerShell:'
    Write-Host '  dism.exe /online /enable-feature /featurename:Containers-DisposableClientVM /all /norestart'
}

# .wsb の文。Sandbox から書けるのは $OutDir だけ
function New-SandboxConfig([string]$InDir, [string]$OutDir) {
    $in, $out = $InDir, $OutDir | ForEach-Object { [Security.SecurityElement]::Escape($_) }
    @"
<Configuration>
  <Networking>Disable</Networking>
  <vGPU>Enable</vGPU>
  <MappedFolders>
    <MappedFolder><HostFolder>$in</HostFolder><SandboxFolder>C:\in</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>$out</HostFolder><SandboxFolder>C:\out</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
  <LogonCommand><Command>powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\in\guest.ps1</Command></LogonCommand>
</Configuration>
"@
}

# Sandbox が書く文字を読む。まだ無いか、今は開けなければ $null。書き込みを許して開かないと、中のスクリプトの書き込みが失敗する
function Read-GuestText([string]$File) {
    try {
        $stream = [IO.File]::Open($File, 'Open', 'Read', 'ReadWrite, Delete')
        try { [IO.StreamReader]::new($stream).ReadToEnd() } finally { $stream.Dispose() }
    } catch [IO.IOException], [UnauthorizedAccessException] { $null }
}

# out フォルダから合否を決め、{ Ok; Lines } を返す。result.txt が無ければ時間切れとみなす
function Get-SandboxVerdict([string]$OutDir) {
    $result = Read-GuestText (Join-Path $OutDir 'result.txt')
    if ($null -eq $result) {
        # 書きかけの行は、進んだ段に数えない
        $stages = [regex]::Matches("$(Read-GuestText (Join-Path $OutDir 'progress.txt'))", '([^\r\n]+)\r?\n')
        $last = $stages.Count ? $stages[-1].Groups[1].Value : 'none (the script in the Sandbox did not begin)'
        return [pscustomobject]@{ Ok = $false; Lines = @("FAIL no result in $SANDBOX_TIMEOUT_SEC seconds; last stage: $last") }
    }
    if ($result.Trim() -cne 'ok') { return [pscustomobject]@{ Ok = $false; Lines = @("FAIL stopped in the Sandbox: $($result.Trim())") } }
    $log = @(Get-ChildItem -LiteralPath (Join-Path $OutDir 'logs') -File | Sort-Object Name | Get-Content -Raw) -join "`n"
    $rows = @(Test-SandboxRun $log)
    [pscustomobject]@{
        Ok    = $rows.Count -eq 3 -and -not @($rows | Where-Object { -not $_.Ok })
        Lines = @($rows | ForEach-Object { "$($_.Ok ? 'PASS' : 'FAIL') $($_.Name): $($_.Detail)" })
    }
}

function Invoke-Sandbox([string]$Path, [string]$DependencyPath) {
    if (-not (Test-SandboxAvailable)) { Write-SandboxSetupHelp; throw 'Windows Sandbox is not enabled' }
    if (Test-SandboxOpen) { throw 'a Windows Sandbox is already open. Close it (after a finished run it closes by itself in about 20 seconds), then run this again' }
    $package = Read-SignedPackage $Path
    $file = $package.File
    $signer = Get-SignerThumbprint $file
    $cer = Get-DevCerThumbprint
    if (-not $signer -or $signer -ne $cer) {
        Write-UntrustedHelp $signer $cer
        throw "the certificate that signed the package is not the one in $DEV_CER"
    }
    Assert-SignatureValid $file 'Sign the original package again, then use the new copy' -AllowUntrusted
    $needed = $package.Info.Dependencies
    $frameworks = Find-FrameworkFiles $DependencyPath $needed $MACHINE_ARCH
    Assert-NoMissingFrameworks @(Get-MissingFrameworks $needed $frameworks @() $MACHINE_ARCH)
    foreach ($f in $frameworks.Values) { Assert-SignatureValid $f 'Get this framework file again' }

    $script:ExitCode = $EXIT_FAILED
    $root = Join-Path $LOCAL_DIR "sandbox-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    $in = Join-Path $root 'in'
    $out = Join-Path $root 'out'
    foreach ($d in "$in\frameworks", $out) { $null = [IO.Directory]::CreateDirectory($d) }
    [IO.File]::Copy($SANDBOX_GUEST, "$in\guest.ps1")
    [IO.File]::Copy($DEV_CER, "$in\areka-localdev.cer")
    [IO.File]::Copy($file, "$in\$([IO.Path]::GetFileName($file))")
    # 元の名前は、別のフォルダの物どうしで重なりうる
    foreach ($name in $frameworks.Keys) { [IO.File]::Copy($frameworks[$name], "$in\frameworks\$name$([IO.Path]::GetExtension($frameworks[$name]))") }
    $wsb = Join-Path $root 'run.wsb'
    [IO.File]::WriteAllText($wsb, (New-SandboxConfig $in $out))

    Write-Host (Show-Ascii "opening Windows Sandbox: $root" 0)
    Write-Host "waiting for the result (usually about 3 minutes, at most $SANDBOX_TIMEOUT_SEC seconds). Do not close the Sandbox window."
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Process $SANDBOX_EXE -ArgumentList "`"$wsb`""
    while ($null -eq (Read-GuestText "$out\result.txt") -and $clock.Elapsed.TotalSeconds -lt $SANDBOX_TIMEOUT_SEC) { Start-Sleep -Seconds 1 }

    $verdict = Get-SandboxVerdict $out
    $lines = @($verdict.Lines) + "result: $($verdict.Ok ? 'PASS' : 'FAIL')"
    [IO.File]::WriteAllLines((Join-Path $root 'verdict.txt'), [string[]]$lines)
    foreach ($l in $lines) { Write-Host (Show-Ascii $l 0) }
    if (-not $verdict.Ok) {
        $script:ExitCode = $EXIT_CHECK_FAILED
        if (-not [IO.File]::Exists("$out\result.txt")) {
            Write-Host ((Test-SandboxOpen) ? 'The Sandbox is left open so that you can look inside. Close it before the next run.' : 'The Sandbox is no longer running: it was closed or it stopped before it gave a result.')
        }
        throw "areka did not pass in the Sandbox; see $root"
    }
}

function Test-Elevated { ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }

function Get-SessionId { [Diagnostics.Process]::GetCurrentProcess().SessionId }

# 出力は画面へ流し、終了コードだけを返す
function Invoke-AppCert([string[]]$Arguments) {
    & $APPCERT @Arguments | Out-Host
    $LASTEXITCODE
}

function Invoke-Wack([string]$Path) {
    # appcert.exe は管理者でないと起動もできないので、最初に見る
    if (-not (Test-Elevated)) { throw 'wack needs administrator rights: open PowerShell 7 as administrator, then run this again' }
    if ((Get-SessionId) -eq 0) { throw 'wack needs an interactive session, but this is session 0: run it in an administrator window on the desktop' }
    if (-not (Test-Path -LiteralPath $APPCERT -PathType Leaf)) { throw "appcert.exe not found at ${APPCERT}: install the Windows SDK (Windows App Certification Kit)" }
    $package = Read-GivenPackage $Path

    $script:ExitCode = $EXIT_FAILED
    $null = [IO.Directory]::CreateDirectory($LOCAL_DIR)
    $report = Join-Path $LOCAL_DIR "wack-$(Get-Date -Format 'yyyyMMdd-HHmmss').xml"
    if (-not $package.Info.Signed) { Write-Host 'This package is not signed. An unsigned package has not been tried with WACK yet.' }
    Write-Host 'WACK may open and close areka by itself. Do not touch the mouse or keyboard until it finishes (about 1.5 minutes).'
    $code = Invoke-AppCert @('reset')
    if ($code) { throw "appcert reset exited with code $code" }
    $code = Invoke-AppCert @('test', '-appxpackagepath', $package.File, '-reportoutputpath', $report)
    if (-not [IO.File]::Exists($report)) { throw "no report at $report (appcert test exited with code $code)" }
    Write-Host (Show-Ascii "report: $report" 0)

    # appcert の終了コードは警告でも 0 なので、合否は報告書だけで決める
    $result = Read-WackReport ([IO.File]::ReadAllText($report))
    $others = @($result.Items | Where-Object { $_.Result -cne 'PASS' })
    $lines = @(
        "overall result: $($result.Overall)"
        "items: $($result.Items.Count), not PASS: $($others.Count)"
        foreach ($item in $others) {
            "$($item.Result ? $item.Result : '(no result)') $($item.Name)"
            foreach ($message in $item.Messages) { "  $message" }
        }
    )
    [IO.File]::WriteAllLines([IO.Path]::ChangeExtension($report, '.txt'), [string[]]$lines)
    foreach ($l in $lines) { Write-Host (Show-Ascii $l 0) }
    if ($result.Overall -cnotin 'PASS', 'WARNING') {
        $script:ExitCode = $EXIT_CHECK_FAILED
        throw "WACK did not pass; see $report"
    }
}

# 前提の検査が済むまでは 3。操作が何かを変え始める所で 1 にする
$ExitCode = $EXIT_BAD_ARGS
try {
    $fault = Get-LocalArgsError $Operation $Path $DependencyPath $args
    if ($fault) { throw $fault }
    switch ($Operation) {
        'sign' { Invoke-Sign $Path }
        'install' { Invoke-Install $Path $DependencyPath }
        'remove' { Invoke-Remove }
        'clean-cert' { Invoke-CleanCert }
        'sandbox' { Invoke-Sandbox $Path $DependencyPath }
        'wack' { Invoke-Wack $Path }
    }
    $ExitCode = $EXIT_OK
} catch {
    Write-Host (Show-Ascii "ERROR $($_.Exception.Message)" 0) -ForegroundColor Red
}
exit $ExitCode
