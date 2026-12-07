<#
heap-trace-broker-install.ps1 - one-time elevated install (or -Uninstall) of the heap trace broker.

Copies heap-trace-broker.ps1 into C:\ProgramData\areka-heap-trace\ (writable by Administrators and SYSTEM only)
and registers the scheduled task "areka-heap-trace" for the current user with highest privileges, so a
non-elevated session can run `schtasks /run /tn areka-heap-trace`. The admin side only runs that copied
broker, which only runs xperf with fixed arguments after validating request.json.
Run it through UAC:  Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','<this file>'
Ends with "HEAP-TRACE-BROKER INSTALL RESULT code=<n>" also appended to %LOCALAPPDATA%\areka-heap-trace\install.txt.
#>
param([switch]$Uninstall, [string]$User = "$env:USERDOMAIN\$env:USERNAME")

$ErrorActionPreference = 'Stop'
$TASK = 'areka-heap-trace'
$DIR = 'C:\ProgramData\areka-heap-trace'
$io = Join-Path $env:LOCALAPPDATA 'areka-heap-trace'
New-Item -ItemType Directory -Force -Path $io | Out-Null
$log = Join-Path $io 'install.txt'
function Finish([int]$code, [string]$detail) {
    $line = "HEAP-TRACE-BROKER INSTALL RESULT code=$code uninstall=$([bool]$Uninstall) detail=$detail"
    Add-Content -LiteralPath $log -Value $line -Encoding ASCII
    Write-Output $line
    exit $code
}

$id = [Security.Principal.WindowsIdentity]::GetCurrent()
if (-not (New-Object Security.Principal.WindowsPrincipal $id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Finish 5 'not_elevated'
}
try {
    if ($Uninstall) {
        & schtasks.exe /delete /tn $TASK /f 2>&1 | Out-Null
        if (Test-Path -LiteralPath $DIR) { Remove-Item -LiteralPath $DIR -Recurse -Force }
        Finish 0 'removed'
    }
    New-Item -ItemType Directory -Force -Path $DIR | Out-Null
    & icacls.exe $DIR /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
    if ($LASTEXITCODE -ne 0) { Finish 1 "icacls_failed:$LASTEXITCODE" }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'heap-trace-broker.ps1') -Destination (Join-Path $DIR 'heap-trace-broker.ps1') -Force
    $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    # No trigger: runs only on `schtasks /run` (schtasks /create /st rejects locale-dependent times).
    $action = New-ScheduledTaskAction -Execute $ps -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$DIR\heap-trace-broker.ps1`""
    $principal = New-ScheduledTaskPrincipal -UserId $User -LogonType Interactive -RunLevel Highest
    Register-ScheduledTask -TaskName $TASK -Action $action -Principal $principal -Force | Out-Null
    Finish 0 "installed task=$TASK dir=$DIR user=$User"
} catch {
    Finish 1 $_.Exception.Message
}
