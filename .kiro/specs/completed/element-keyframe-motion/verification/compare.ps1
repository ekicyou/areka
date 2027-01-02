#requires -Version 7
<#
.SYNOPSIS
  見た目が変わらない時刻を飛ばす描き方と、値が変わるたびに描く描き方を、左右に並べて見比べる（約 1 分）

.DESCRIPTION
  本物の areka を 2 つ同時に出す。組は 2 つで、1 組目は breath（立ち絵の呼吸）、2 組目は look（丸い頭の絵。表情を 2 回替える）。
  どちらの側が飛ばす描き方かは、組ごとに無作為に決めて target\kf-compare\answer.txt に書き、画面にも端末にも出さない。
  見る人は「左が滑らか」「右が滑らか」「違いが分からない」のどれかを組ごとに答え、その後で answer.txt を読む。
  窓を出すので、排他テストの机を持ち、帯の中で走らせる。-Seconds は 1 組を出す秒。

    pwsh -NoProfile -File tools/real-run.ps1 -- pwsh -NoProfile -File .kiro/specs/completed/element-keyframe-motion/verification/compare.ps1

  終了コード: 0 = 2 組とも出て、終わった。1 = 出なかったか、描き方か置き場が指定どおりでない（端末に理由を書く）。
#>
param([int]$Seconds = 25)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'areka-run.ps1')
$emo2 = Initialize-Areka
$out = Join-Path $arekaRepo 'target\kf-compare'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }

$pairs = @(
    @{ shell = 'breath'; script = '\s[0]' }
    @{ shell = 'look'; script = '\s[0]\_w[9000]\s[1]\_w[5000]\s[2]' }
)
foreach ($pair in $pairs) {
    $pair.every = 'left', 'right' | Get-Random
    foreach ($side in 'left', 'right') {
        $x = $side -eq 'left' ? -420 : 420
        $move = "\![move,--X=$x,--base=primaryscreen,--base-offset=center.bottom,--move-offset=center.bottom]"
        New-ArekaGhost $emo2 (Join-Path $out "$($pair.shell)-$side") $pair.shell "$move$($pair.script)"
    }
}
Set-Content (Join-Path $out 'answer.txt') -Encoding utf8 -Value ($pairs | ForEach-Object { "$($_.shell): every change = $($_.every) / skipping = $($_.every -eq 'left' ? 'right' : 'left')" })

$why = @()
$running = @()
try {
    foreach ($pair in $pairs) {
        $running = @(foreach ($side in 'left', 'right') {
            $dir = Join-Path $out "$($pair.shell)-$side"
            $extra = @{ AREKA_KEYFRAME_DRAW_EVERY_CHANGE = $pair.every -eq $side ? '1' : $null }
            [pscustomobject]@{ Side = $side; Dir = $dir; Process = Start-Areka $dir (($Seconds + 2) * 1000) $extra }
        })
        foreach ($one in $running) {
            if (-not (Wait-ArekaWindow $one.Process $one.Dir)) { $why += "$($pair.shell) $($one.Side): no ghost window" }
        }
        Write-Output "showing $($pair.shell) for $Seconds s"
        Start-Sleep -Seconds 3
        $middle = @(foreach ($one in $running) {
            $r = [KfWin]::Of($one.Process.Id) | Sort-Object { $_.B - $_.T }, R | Select-Object -Last 1
            if ($r) { ($r.L + $r.R) / 2 }
        })
        if ($middle.Count -ne 2 -or $middle[0] -ge $middle[1]) { $why += "$($pair.shell): not side by side ($($middle -join ', '))" }
        foreach ($one in $running) {
            if (-not $one.Process.WaitForExit(($Seconds + 15) * 1000)) { $one.Process.Kill(); $why += "$($pair.shell) $($one.Side): did not end" }
            $asked = [bool](Select-String -LiteralPath (Join-Path $one.Dir 'stdout.log') 'AREKA_KEYFRAME_DRAW_EVERY_CHANGE' -Quiet)
            if ($asked -ne ($pair.every -eq $one.Side)) { $why += "$($pair.shell): a side draws the other way" }
            $n = @(Get-ArekaWarning $one.Dir | Where-Object { $_ -match "$motionWarning|move_" }).Count
            if ($n) { $why += "$($pair.shell) $($one.Side): $n warnings" }
        }
    }
}
finally {
    $running | Where-Object { -not $_.Process.HasExited } | ForEach-Object { $_.Process.Kill() }
}
Write-Output "the answer is in $(Join-Path $out 'answer.txt') (read it after the person has answered)"
if ($why) { Write-Output "FAIL $($why -join '; ')"; exit 1 }
exit 0
