# Run in an elevated window. Waits for wack-go.txt (written when the desk is free), then runs WACK once on the signed x64 package.
$ErrorActionPreference = 'Stop'
$h = $PSScriptRoot
$cert = "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe"
$pkg = "$h\signed\areka-localdev-0.4.0-x64.msix"
$report = "$h\wack-x64.xml"
$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { Write-Host 'NOT ELEVATED: open an administrator window and run again' -ForegroundColor Red; exit 3 }
foreach ($p in $cert, $pkg) { if (-not (Test-Path -LiteralPath $p)) { Write-Host "missing: $p" -ForegroundColor Red; exit 3 } }
Remove-Item "$h\wack-go.txt", "$h\wack-done.txt", $report -ErrorAction SilentlyContinue
Set-Content "$h\wack-ready.txt" (Get-Date -Format s)
Write-Host 'Ready. Waiting for the test desk; nothing to do here. WACK starts by itself.'
$limit = (Get-Date).AddHours(3)
while (-not (Test-Path "$h\wack-go.txt")) {
    if ((Get-Date) -gt $limit) { Write-Host 'gave up waiting after 3 hours'; exit 1 }
    Start-Sleep 2
}
Write-Host 'WACK is running. areka may open and close by itself. Please do not touch the mouse or keyboard.'
$sw = [Diagnostics.Stopwatch]::StartNew()
$code = -1
try {
    & $cert reset *> "$h\wack-reset.log"
    & $cert test -appxpackagepath $pkg -reportoutputpath $report 2>&1 | Tee-Object "$h\wack-test.log" | ForEach-Object { Write-Host $_ }
    $code = $LASTEXITCODE
} finally {
    Set-Content "$h\wack-done.txt" "exit=$code sec=$([int]$sw.Elapsed.TotalSeconds) report=$(Test-Path $report)"
}
Write-Host "Finished (exit $code). You can close this window." -ForegroundColor Green
