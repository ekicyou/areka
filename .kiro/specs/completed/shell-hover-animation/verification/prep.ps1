#Requires -Version 7
# Builds the hover test root from the cached emo2 sample (the original is not touched).
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$w = git -C $PSScriptRoot rev-parse --show-toplevel
$v = "$w\target\test-roots\hover-real"
$lines = cargo run -q --locked --manifest-path "$w\Cargo.toml" -p sample-ghost-kit --bin nar-sample-path -- emo2
if ($LASTEXITCODE -ne 0) { throw "nar-sample-path emo2 exit=$LASTEXITCODE" }
$emo2 = ($lines | Where-Object { $_ -like 'folder=*' } | Select-Object -First 1) -replace '^folder=', ''

Remove-Item -LiteralPath "$v\root", "$v\profile" -Recurse -Force -ErrorAction SilentlyContinue
$null = New-Item -ItemType Directory -Force -Path "$v\root\ghost", "$v\root\balloon", "$v\profile", "$v\logs", "$v\shots"
Copy-Item -LiteralPath $emo2 -Destination "$v\root\ghost\emo2" -Recurse
Copy-Item -LiteralPath "$emo2\balloon\emo2-kakukaku" -Destination "$v\root\balloon\emo2-kakukaku" -Recurse
$shell = "$v\root\ghost\emo2\shell\master"

# ---- pictures (382x547 like purple/0/base1.png) ----
Add-Type -AssemblyName System.Drawing
function New-Pic([string]$Path, [int]$W, [int]$H, [scriptblock]$Draw) {
    $bmp = New-Object System.Drawing.Bitmap $W, $H, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.Clear([System.Drawing.Color]::Transparent)
    & $Draw $g
    $g.Dispose(); $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
}
# red x over the 閉じる box (150,380)-(230,430)
New-Pic "$shell\hover_red_x.png" 382 547 {
    param($g)
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 230, 0, 0)), 9
    $g.DrawRectangle($pen, 150, 380, 80, 50)
    $g.DrawLine($pen, 160, 385, 220, 425); $g.DrawLine($pen, 220, 385, 160, 425)
}
# two frames of a looping mark right of the head (the hover,Head animation)
New-Pic "$shell\hover_head_a.png" 382 547 {
    param($g); $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 255, 140, 0))), 285, 20, 40, 40)
}
New-Pic "$shell\hover_head_b.png" 382 547 {
    param($g); $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 0, 160, 255))), 325, 20, 40, 40)
}
# opaque strip below surface0's height: surface1001 becomes 434x787 against surface1000's 382x547, so the window moves
New-Pic "$shell\hover_pad.png" 434 100 {
    param($g); $g.Clear([System.Drawing.Color]::FromArgb(255, 200, 230, 200))
}

# ---- surfaces.txt: add to surface1000; surface1001 = surface1000 + pad; surface1003 = 閉じる where Bust was ----
$text = [System.IO.File]::ReadAllText("$shell\surfaces.txt")
$add = @'
collision2,150,380,230,430,閉じる
animation1900.interval,bind
animation1900.pattern0,overlay,1900,0,0,0
animation1950.interval,hover,Head
animation1950.pattern0,overlay,1950,250,0,0
animation1950.pattern1,overlay,1951,250,0,0
'@
$anchor = 'collision1,133,270,229,326,Bust'
if (-not $text.Contains($anchor)) { throw 'anchor line not found in surfaces.txt' }
$text = $text.Replace($anchor, "$anchor`r`n$($add -replace "`r?`n", "`r`n")")
$m = [regex]::Match($text, '(?s)\r?\nsurface1000\r?\n\{(.*?)\r?\n\}')
if (-not $m.Success) { throw 'surface1000 block not found' }
$body1001 = "`r`nsurface1001`r`n{`r`nelement0,overlay,hover_pad.png,0,687$($m.Groups[1].Value)`r`n}`r`nsurface1003`r`n{$($m.Groups[1].Value.Replace('collision1,133,270,229,326,Bust', 'collision1,133,270,229,326,閉じる').Replace('collision2,150,380,230,430,閉じる', ''))`r`n}"
$more = @'

surface1900
{
element0,overlay,hover_red_x.png,0,0
}
surface1950
{
element0,overlay,hover_head_a.png,0,0
}
surface1951
{
element0,overlay,hover_head_b.png,0,0
}
'@
$text = $text + "`r`n" + $body1001 + ($more -replace "`r?`n", "`r`n") + "`r`n"
[System.IO.File]::WriteAllText("$shell\surfaces.txt", $text, (New-Object System.Text.UTF8Encoding $false))

# ---- descript.txt: the bindgroup shaped like pasta's x (default OFF, ON while over 閉じる) ----
$d = [System.IO.File]::ReadAllText("$shell\descript.txt")
$d = $d.TrimEnd() + "`r`n`r`nsakura.bindgroup1900.name,テスト,赤い×`r`nsakura.bindgroup1900.hover,閉じる`r`n"
[System.IO.File]::WriteAllText("$shell\descript.txt", $d, (New-Object System.Text.UTF8Encoding $false))

'prep ok: ' + $shell
Select-String -LiteralPath "$shell\surfaces.txt" -Pattern 'hover|閉じる|surface1001|hover_pad' | ForEach-Object { $_.LineNumber.ToString() + ': ' + $_.Line }
Select-String -LiteralPath "$shell\descript.txt" -Pattern 'bindgroup1900' | ForEach-Object { $_.Line }
