<#
.SYNOPSIS
  手元用の MSIX（tools/package.ps1 -Msix が作る areka-localdev-*）を、この PC で確かめる。
  sign で自己署名し、clean-cert で証明書を片付ける。

.DESCRIPTION
  書く先は target/msix-local/ の下と、今の利用者の証明書の置き場だけ。管理者権限は求めない。
  管理者で行う操作は、コマンドを印字するだけで、自分では打たない。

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

  clean-cert
    自分の証明書を全部片付ける。自分の証明書とは、CurrentUser\My に在って、Subject が CN=areka-localdev、
    FriendlyName が「areka MSIX local dev (tools/msix-local.ps1)」の物。ほかの証明書には触らない。
    証明書の変更: CurrentUser\CA の同じ拇印の写しと、CurrentUser\My の自分の証明書を鍵ごと消す。
      最後に target/msix-local/areka-localdev.cer を消す。署名済みの写しは残る。
      この PC の信頼（LocalMachine\TrustedPeople）に同じ拇印の物が在れば、それを消す certutil のコマンドを先に印字する。
      拇印は、証明書を消した後の回では印字できない。
    片付ける物が無ければ、そう印字して終了コード 0。

  終了コード:
    0 … 成功
    1 … 操作の失敗（証明書を作れない・signtool の失敗・消せない物が残った）
    3 … 引数の誤りか前提の欠け（操作の名前・ファイルが無いか読めない・手元用の物でない・signtool.exe が無い）。
        このときは、何も作らず、何も消していない

.PARAMETER Operation
  操作の名前。sign か clean-cert。

.PARAMETER Path
  sign に渡す .msix か .msixbundle。相対パスは今のフォルダから読む。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 sign -Path target/package/areka-localdev-0.4.1.msixbundle

  束の写しに署名して、target/msix-local/signed/areka-localdev-0.4.1.msixbundle に置く。

.EXAMPLE
  pwsh -NoProfile -File tools/msix-local.ps1 clean-cert

  sign が作った証明書を片付ける。
#>

#Requires -Version 7.3
param(
    [string]$Operation,
    [string]$Path
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. (Join-Path $PSScriptRoot 'msix-common.ps1')

$EXIT_OK = 0; $EXIT_FAILED = 1; $EXIT_BAD_ARGS = 3

$DEV_CERT_FRIENDLY_NAME = 'areka MSIX local dev (tools/msix-local.ps1)'
$LOCAL_DIR = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../target/msix-local'))
$DEV_CER   = Join-Path $LOCAL_DIR 'areka-localdev.cer'

# 引数の誤りの文。通れば $null。$Rest は、どの引数にも当たらなかった物
function Get-LocalArgsError([string]$Operation, [string]$Path, [string[]]$Rest) {
    if ($Operation -notin 'sign', 'clean-cert') { return "no such operation '$Operation' (available: sign, clean-cert)" }
    if ($Rest) { return "unexpected argument: $($Rest -join ' ')" }
    if ($Operation -eq 'sign' -and -not $Path) { return 'sign needs -Path <.msix or .msixbundle>' }
    if ($Operation -eq 'clean-cert' -and $Path) { return 'clean-cert takes no -Path' }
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

# PowerShell 7 で直に読むと失敗する例が在る Windows のモジュールを、Windows PowerShell を通して読み込む
function Import-WindowsModule([string]$Name) { Import-Module $Name -UseWindowsPowerShell -WarningAction SilentlyContinue }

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

function Write-TrustCommand([string]$Cer) {
    Write-Host 'This PC does not trust the certificate yet. To add it to LocalMachine\TrustedPeople, run this in an elevated terminal:'
    Write-Host "  certutil -addstore TrustedPeople `"$(Show-Ascii $Cer 0)`""
}

function Invoke-Sign([string]$Path) {
    $source = [IO.Path]::GetFullPath($Path, (Get-Location -PSProvider FileSystem).ProviderPath)
    if ([IO.Path]::GetExtension($source) -notin '.msix', '.msixbundle') { throw "not a .msix or .msixbundle: $source" }
    if ($source.StartsWith("$LOCAL_DIR\", [StringComparison]::OrdinalIgnoreCase)) { throw "$source is under $LOCAL_DIR; give the original package" }
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "file not found: $source" }
    try { $info = Read-MsixInfo $source 'x64' } catch { throw "cannot read ${source}: $($_.Exception.GetBaseException().Message)" }
    $fault = Get-DevIdentityError $info
    if ($fault) { throw $fault }
    $signtool = Find-SdkTool 'signtool.exe'
    if (-not $signtool) { throw 'signtool.exe not found: install the Windows SDK (Windows SDK Signing Tools for Desktop Apps)' }
    $cert = Select-UsableCertificate @(Get-OwnCertificates) (Get-Date)
    if (-not $cert) { Import-WindowsModule PKI }

    $script:ExitCode = $EXIT_FAILED
    if (-not $cert) {
        $null = New-SelfSignedCertificate -Type CodeSigningCert -Subject $MSIX_DEV_IDENTITY.Publisher -FriendlyName $DEV_CERT_FRIENDLY_NAME `
            -CertStoreLocation Cert:\CurrentUser\My -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(2)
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

# 前提の検査が済むまでは 3。操作が何かを変え始める所で 1 にする
$ExitCode = $EXIT_BAD_ARGS
try {
    $fault = Get-LocalArgsError $Operation $Path $args
    if ($fault) { throw $fault }
    switch ($Operation) {
        'sign' { Invoke-Sign $Path }
        'clean-cert' { Invoke-CleanCert }
    }
    $ExitCode = $EXIT_OK
} catch {
    Write-Host (Show-Ascii "ERROR $($_.Exception.Message)" 0) -ForegroundColor Red
}
exit $ExitCode
