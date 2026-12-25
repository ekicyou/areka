# shared by phase-b.ps1 and phase-c.ps1
$ErrorActionPreference='Stop'
$h=$PSScriptRoot; $NAME='areka.LocalDev'; $PUB='CN=areka-localdev'
$fw=@(Get-ChildItem "$h\..\msix-frameworks\x64\*" -Include *.msix,*.appx | ForEach-Object FullName)
$wa="$env:LOCALAPPDATA\Microsoft\WindowsApps"
Import-Module Appx -UseWindowsPowerShell -WarningAction SilentlyContinue
function Get-Dev { @(Get-AppxPackage -Name $NAME | Where-Object { $_.Name -ceq $NAME -and $_.Publisher -ceq $PUB }) }
function Assert-Trusted([string]$f){ $t=(Get-AuthenticodeSignature $f).SignerCertificate.Thumbprint
  if(-not $t -or -not (Test-Path "Cert:\LocalMachine\TrustedPeople\$t")){ throw "not trusted: $f signer=[$t]" }; "trusted signer $t" }
function Remove-Dev([switch]$Keep){ foreach($p in Get-Dev){ if($Keep){Remove-AppxPackage -Package $p.PackageFullName -PreserveApplicationData}else{Remove-AppxPackage -Package $p.PackageFullName} ; "removed $($p.PackageFullName) keep=$Keep" } }
function Snap([string]$out){ Get-ChildItem -LiteralPath "$env:LOCALAPPDATA\areka" -Recurse -Force -ErrorAction SilentlyContinue | Sort-Object FullName |
  ForEach-Object { '{0}|{1}|{2:o}' -f $_.FullName,($_.PSIsContainer ? 'dir' : $_.Length),$_.LastWriteTimeUtc } | Set-Content $out; "$out lines=$((Get-Content $out).Count)" }
function SnapDiff($a,$b){ $d=@(Compare-Object @(Get-Content $a) @(Get-Content $b)); "real areka folder differences: $($d.Count)"; $d | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" } }
# one initialize line through the exe; stdout must hold exactly one JSON line
function Test-Bridge([string]$exe){
  $i=[Diagnostics.ProcessStartInfo]::new($exe); $i.UseShellExecute=$false; $i.CreateNoWindow=$true
  $i.RedirectStandardInput=$i.RedirectStandardOutput=$i.RedirectStandardError=$true
  $i.StandardOutputEncoding=$i.StandardErrorEncoding=[Text.UTF8Encoding]::new($false)
  $i.Environment['AREKA_MCP_PORT']='0'; $i.Environment['AREKA_PROFILE_DIR']="$h\bridge-profile"; $null=$i.Environment.Remove('RUST_LOG'); $null=$i.Environment.Remove('AREKA_USER_ROOT')
  $p=[Diagnostics.Process]::Start($i); $o=$p.StandardOutput.ReadToEndAsync(); $e=$p.StandardError.ReadToEndAsync()
  Start-Sleep -Milliseconds 700
  $img=try{ (Get-Process -Id $p.Id).Path }catch{ "? $_" }
  $p.StandardInput.Write('{"jsonrpc":"2.0","id":7,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"hand","version":"0"}}}'+"`n"); $p.StandardInput.Close()
  if(-not $p.WaitForExit(20000)){ $p.Kill(); 'TIMEOUT' }
  "exe:    $exe"; "image:  $img"; "exit:   $($p.ExitCode)"; "stdout: $($o.Result.TrimEnd())"; "stderr: $($e.Result.TrimEnd())" }
# both frameworks are already installed; passing their files fails with 0x80073D02 while other apps use them
function Add-Dev([string]$f){ Add-AppxPackage -Path $f }
