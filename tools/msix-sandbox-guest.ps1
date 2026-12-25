<#
.SYNOPSIS
  Runs inside Windows Sandbox: installs the signed localdev package, starts areka, copies its logs out, shuts the Sandbox down.

.DESCRIPTION
  Not for use by hand. Anywhere but in a Windows Sandbox it changes nothing and exits with 3.
  Windows PowerShell 5.1 reads a file without a BOM in the ANSI code page, so this file is ASCII only, comments included.

  Reads its own folder (mapped read-only):
    areka-localdev.cer         the certificate to trust
    *.msix or *.msixbundle     the signed package, exactly one
    frameworks\                the .msix and .appx files of the frameworks, installed in the order of their names
  Writes C:\out (mapped writable), in UTF-8:
    progress.txt   one line per stage: "<stage> ok" or "<stage> FAIL <reason>". The first failure is the last line
    logs\          the log files of areka, as <number>-<original name>
    result.txt     written last, always complete: "ok", or the FAIL line
#>
if ([Environment]::UserName -cne 'WDAGUtilityAccount') { Write-Output 'This script runs only inside Windows Sandbox.'; exit 3 }

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$OUT = 'C:\out'
$PACKAGE_NAME = 'areka.LocalDev'
$RUN_SEC = 90

# Add-AppxPackage reads a path as a wildcard, and reports success when nothing matches it.
function Install-File([IO.FileInfo]$File) { Add-AppxPackage -Path ([WildcardPattern]::Escape($File.FullName)) }

$STAGES = [ordered]@{
    start      = { }
    cert       = {
        $cert = Import-Certificate -FilePath "$PSScriptRoot\areka-localdev.cer" -CertStoreLocation Cert:\LocalMachine\TrustedPeople
        if (-not $cert.Thumbprint -or -not (Test-Path -LiteralPath "Cert:\LocalMachine\TrustedPeople\$($cert.Thumbprint)")) { throw 'the certificate is not in the store after the import' }
    }
    frameworks = {
        $files = @(Get-ChildItem -LiteralPath "$PSScriptRoot\frameworks" -File | Where-Object { $_.Extension -in '.msix', '.appx' } | Sort-Object Name)
        if (-not $files) { throw 'no framework file' }
        foreach ($f in $files) { Install-File $f }
    }
    package    = {
        $files = @(Get-ChildItem -LiteralPath $PSScriptRoot -File | Where-Object { $_.Extension -in '.msix', '.msixbundle' })
        if ($files.Count -ne 1) { throw "$($files.Count) package files, not 1" }
        Install-File $files[0]
        if (-not (Get-AppxPackage -Name $PACKAGE_NAME)) { throw "$PACKAGE_NAME is not installed after Add-AppxPackage" }
    }
    launch     = {
        Start-Process -FilePath "$env:LOCALAPPDATA\Microsoft\WindowsApps\areka.exe"
        Start-Sleep -Seconds $RUN_SEC
    }
    logs       = {
        $family = (Get-AppxPackage -Name $PACKAGE_NAME).PackageFamilyName
        # Files come and go while areka runs, so errors of the search are ignored; finding no log is the failure.
        $files = @(foreach ($folder in "$env:LOCALAPPDATA\Packages\$family", "$env:LOCALAPPDATA\areka") {
                Get-ChildItem -LiteralPath $folder -Recurse -File -Filter 'areka-*.log' -ErrorAction SilentlyContinue |
                    Where-Object { $_.Directory.Name -eq 'logs' } | Sort-Object Name
            })
        if (-not $files) { throw 'no log file of areka' }
        $null = [IO.Directory]::CreateDirectory("$OUT\logs")
        for ($i = 0; $i -lt $files.Count; $i++) {
            # areka still writes the log; a plain copy does not share it for writing and is refused.
            $from = [IO.File]::Open($files[$i].FullName, 'Open', 'Read', 'ReadWrite, Delete')
            try {
                $to = [IO.File]::Create("$OUT\logs\$($i + 1)-$($files[$i].Name)")
                try { $from.CopyTo($to) } finally { $to.Dispose() }
            } finally { $from.Dispose() }
        }
    }
}

$result = 'ok'
try {
    foreach ($name in $STAGES.Keys) {
        $null = & $STAGES[$name]
        [IO.File]::AppendAllText("$OUT\progress.txt", "$name ok`r`n")
    }
} catch {
    $result = "$name FAIL $($_.Exception.Message -replace '\s+', ' ')"
    [IO.File]::AppendAllText("$OUT\progress.txt", "$result`r`n")
} finally {
    try {
        [IO.File]::WriteAllText("$OUT\result.tmp", "$result`r`n")
        [IO.File]::Move("$OUT\result.tmp", "$OUT\result.txt")
    } finally { shutdown.exe /s /t 2 }
}
