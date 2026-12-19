#Requires -Version 7
# Starts areka on the hover test root and waits for its exit (run in the background, desk held).
param([string]$Run = 'run1')
$w = git -C $PSScriptRoot rev-parse --show-toplevel
$v = "$w\target\test-roots\hover-real"
$null = New-Item -ItemType Directory -Force -Path "$v\logs", "$v\shots\$Run"
Remove-Item Env:AREKA_NO_ALERT, Env:AREKA_USER_ROOT -ErrorAction SilentlyContinue
Remove-Item Env:PASTA_DEBUG -ErrorAction SilentlyContinue
$env:AREKA_ROOT = "$v\root"
$env:AREKA_PROFILE_DIR = "$v\profile"
$env:RUST_LOG = 'info,areka_session::boot_resolve=debug,areka_input=debug,areka_seriko=debug,areka_menu=debug,areka::menu=debug'
$env:AREKA_APP_SMOKE_EXIT_MS = '1200000'
$env:NO_COLOR = '1'
$p = Start-Process -FilePath "$w\target\debug\areka.exe" -ArgumentList @('--ghost', "`"$v\root\ghost\emo2`"") -WorkingDirectory $v -WindowStyle Hidden -RedirectStandardOutput "$v\logs\$Run.stdout.log" -RedirectStandardError "$v\logs\$Run.stderr.log" -PassThru
"areka pid=$($p.Id)" | Tee-Object -FilePath "$v\logs\$Run.pid.txt"
$p.WaitForExit(); "areka exit=$($p.ExitCode)" | Tee-Object -FilePath "$v\logs\$Run.exitcode.txt"
