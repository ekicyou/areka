#requires -Version 7
<#
look・many-surfaces・shared-breath を本物の areka（release）に順に出し、警告が無いことと動くことを見る。約 1 分。
窓を出すので、排他テストの机を持ち、帯を付けて走らせる（README の手順）。
検体 emo2 の写しの shell\master を検体のシェルに、辞書を「台本を 1 つ流すだけ」の物に替える。
根・記憶の置き場・一時の置き場・記録・画面の写しは target\kf-load-check\ の下で、利用者の物には触れない。
#>
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'areka-run.ps1')
$emo2 = Initialize-Areka
$out = Join-Path $arekaRepo 'target\kf-load-check'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }

Add-Type -AssemblyName System.Drawing

function Get-Shot($rect) {
    $bmp = [System.Drawing.Bitmap]::new($rect.R - $rect.L, $rect.B - $rect.T)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.L, $rect.T, 0, 0, $bmp.Size)
    $g.Dispose()
    $bmp
}

# 窓を 0.4 秒あけて 2 枚写し、違う画素（4 px おき）の数を返す。
function Measure-Move($process, $name) {
    $rects = [KfWin]::Of($process.Id)
    if ($rects.Count -eq 0) { return 0 }
    $changed = 0
    $i = 0
    foreach ($r in $rects) {
        $a = Get-Shot $r
        Start-Sleep -Milliseconds 400
        $b = Get-Shot $r
        $a.Save((Join-Path $out "$name-$i-a.png"))
        $b.Save((Join-Path $out "$name-$i-b.png"))
        for ($y = 0; $y -lt $a.Height; $y += 4) {
            for ($x = 0; $x -lt $a.Width; $x += 4) {
                if ($a.GetPixel($x, $y) -ne $b.GetPixel($x, $y)) { $changed++ }
            }
        }
        $a.Dispose(); $b.Dispose(); $i++
    }
    $changed
}

# shots は、ゴースト窓が出てから写しを撮るまでの秒。
$runs = @(
    @{ name = 'look'; script = '\s[0]\_w[5000]\s[1]\_w[4000]\s[2]\_w[20000]'; exit = 24000; shots = @(2.0, 9.5) }
    @{ name = 'many-surfaces'; script = '\s[0]\_w[3000]\s[500]\_w[3000]\s[999]\_w[20000]'; exit = 13000; shots = @(2.0) }
    @{ name = 'shared-breath'; script = '\s[0]\_w[3000]\s[500]\_w[3000]\s[999]\_w[20000]'; exit = 13000; shots = @(2.0) }
)
$failed = @()
foreach ($run in $runs) {
    $name = $run.name
    $dir = Join-Path $out $name
    New-ArekaGhost $emo2 $dir $name $run.script
    $p = Start-Areka $dir $run.exit
    $opened = Wait-ArekaWindow $p $dir
    $moves = @()
    if ($opened) {
        $n = 0
        foreach ($at in $run.shots) {
            $wait = ($opened.AddSeconds($at) - (Get-Date)).TotalMilliseconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            $moves += Measure-Move $p "$name\shot$n"
            $n++
        }
    }
    if (-not $p.WaitForExit($run.exit + 15000)) { $p.Kill(); $p.WaitForExit() }

    $bad = @(Get-ArekaWarning $dir)
    Set-Content (Join-Path $dir 'warn.log') -Value $bad -Encoding utf8
    $motion = @($bad | Where-Object { $_ -match $motionWarning })
    $why = @()
    if (-not $opened) { $why += 'no ghost window' }
    if ($p.ExitCode -ne 0) { $why += "exit $($p.ExitCode)" }
    if ($motion.Count) { $why += "$($motion.Count) shell/motion warnings" }
    if ($moves -contains 0) { $why += 'did not move' }
    Write-Output "$name : $(if ($why) { 'FAIL ' + ($why -join ', ') } else { 'ok' }) | changed pixels=$($moves -join ',') | WARN/ERROR lines=$($bad.Count)"
    $bad | Select-Object -First 15
    if ($why) { $failed += $name }
}
Write-Output "logs and screenshots: $out"
if ($failed) { Write-Output "FAILED: $($failed -join ', ')"; exit 1 }
exit 0
