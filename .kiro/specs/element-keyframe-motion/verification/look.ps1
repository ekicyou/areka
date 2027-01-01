#requires -Version 7
<#
動きの見え方を、本物の areka（release）の画面で確かめる。見る人へ番号つきの場面を順に見せ、同時に、画面の更新ごとの画素を数えて残す。
窓を出すので、排他テストの机を持ち、帯を付けて走らせる（README の手順）。

  look.ps1                 場面 1〜6（約 1 分半）
  look.ps1 -More           続けて、人が見なくてよい場面 7〜9（文字の箱・タグの倍率）も出す（約 2 分）
  look.ps1 -Minimize       動かないシェルを最小化して戻し、次に話したバルーンの位置を見る（約 20 秒）
  look.ps1 -Read <folder>  取ってある記録を読み直すだけ（窓は出さない）

記録と写しは target\kf-look\ の下で、利用者の物には触れない。
終了コード: 0 = 出し終えて、数えた値に外れが無い。1 = 外れか警告が在る（端末に CHECK の行を書く）。
#>
param([switch]$More, [switch]$Minimize, [string]$Read)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'areka-run.ps1')

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -CompilerOptions '/unsafe' -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
// 画面の矩形を更新ごとに写し、服の色と帯の色の画素の数と広がり、口の所の赤と黒の画素の数を 1 行にする。
public sealed unsafe class KfScan {
    public const int Fields = 13;
    public readonly List<long[]> Rows = new List<long[]>();
    public readonly List<KeyValuePair<string, int[]>> Kept = new List<KeyValuePair<string, int[]>>();
    public readonly int X, Y, W, H;
    volatile bool stop;
    readonly int every;
    Thread thread;
    [StructLayout(LayoutKind.Sequential)] struct Header { public int Size, W, H; public short Planes, Bits; public int Comp, Img, Xp, Yp, Used, Imp, Pad; }
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref Header h, uint use, out IntPtr bits, IntPtr s, uint o);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, uint op);
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] struct Edges { public int L, T, R, B; }
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Edges r);
    // そのプロセスの見えている窓のうち、一番背の高い物。同じ高さなら右の物（本体側）。
    public static IntPtr Tallest(int pid) {
        IntPtr best = IntPtr.Zero; int height = 0, left = 0;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p); Edges r;
            if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && (r.B - r.T > height || r.B - r.T == height && r.L > left)) { height = r.B - r.T; left = r.L; best = h; }
            return true;
        }, IntPtr.Zero);
        return best;
    }
    public static int[] RectOf(IntPtr h) { Edges r; GetWindowRect(h, out r); return new[] { r.L, r.T, r.R, r.B }; }

    // everyMs は、決まった間隔で 1 枚まるごと残す間。
    public KfScan(int x, int y, int w, int h, int everyMs) { X = x; Y = y; W = w; H = h; every = everyMs; }
    public void Start() { thread = new Thread(Run); thread.IsBackground = true; thread.Start(); }
    public void Stop() { stop = true; thread.Join(); }

    void Run() {
        var head = new Header { Size = 40, W = W, H = -H, Planes = 1, Bits = 32 };
        IntPtr bits, screen = GetDC(IntPtr.Zero), dc = CreateCompatibleDC(screen);
        IntPtr dib = CreateDIBSection(screen, ref head, 0, out bits, IntPtr.Zero, 0), old = SelectObject(dc, dib);
        long next = 0; int timed = 0, changed = 0; long[] last = null;
        while (!stop) {
            long now = DateTime.UtcNow.Ticks;
            BitBlt(dc, 0, 0, W, H, screen, X, Y, 0x00CC0020);
            var row = Measure((uint*)bits, W, H); row[0] = now;
            string why = null;
            if (last != null && changed < 16 && (Math.Abs(row[1] - last[1]) * 10 > last[1] || Math.Abs(row[11] - last[11]) * 2 > Math.Max(row[11], last[11]))) { why = "changed"; changed++; }
            else if (now >= next && timed < 40) { why = "timed"; timed++; next = now + every * 10000L; }
            if (why != null) {
                var copy = new int[W * H]; Marshal.Copy(bits, copy, 0, copy.Length);
                Kept.Add(new KeyValuePair<string, int[]>(new DateTime(now).ToString("HHmmss.fff") + "-" + why, copy));
            }
            Rows.Add(row);
            last = row;
        }
        SelectObject(dc, old); DeleteObject(dib); DeleteDC(dc); ReleaseDC(IntPtr.Zero, screen);
    }
    static void Add(long[] r, int at, int x, int y) {
        if (r[at]++ == 0) { r[at + 1] = r[at + 3] = x; r[at + 2] = r[at + 4] = y; return; }
        r[at + 1] = Math.Min(r[at + 1], x); r[at + 3] = Math.Max(r[at + 3], x); r[at + 4] = y;
    }
    // 時刻・服（数・左・上・右・下）・帯（同じ 5 つ）・口の赤・口の黒。口の所は服の広がりから求める。
    public static long[] Measure(uint* p, int w, int h) {
        var r = new long[Fields];
        for (int y = 0; y < h; y++) {
            uint* row = p + (long)y * w;
            for (int x = 0; x < w; x++) {
                uint c = row[x] & 0xFFFFFF;
                if (c == 0xD9A441) Add(r, 1, x, y); else if (c == 0xC0455A) Add(r, 6, x, y);
            }
        }
        if (r[1] == 0) return r;
        double k = (r[4] - r[2] + 1) / 184.0, mid = (r[2] + r[4]) / 2.0;
        int top = Math.Max(0, (int)(r[5] - 236 * k)), low = Math.Min(h, (int)(r[5] - 176 * k));
        for (int y = top; y < low; y++) for (int x = Math.Max(0, (int)(mid - 14 * k)); x < Math.Min(w, mid + 14 * k); x++) {
            uint c = p[(long)y * w + x] & 0xFFFFFF;
            if (c == 0xB4535C) r[11]++; else if (c == 0x2B2333) r[12]++;
        }
        return r;
    }
    public static long[] Measure(int[] pixels, int w, int h) { fixed (int* p = pixels) return Measure((uint*)p, w, h); }
}
'@

$center = '\![move,--X=0,--base=primaryscreen,--base-offset=center.bottom,--move-offset=center.bottom]'

# body は場面の台本。見出しは場面の間、バルーンに残る。settle は写し始めるまでの待ち。
function Get-Scenes {
    $list = @(
        @{ no = 1; title = '呼吸と揺れ'; seconds = 14; shots = 1000; body = '\s[0]<t>\_w[13000]' }
        @{ no = 2; title = '跳ねる'; seconds = 12; shots = 120; body = '\s[0]<t>\_w[800]' + '\s[1]\_w[2200]\s[0]\_w[400]' * 4 }
        @{ no = 3; title = '表情をすばやく替える'; seconds = 12; shots = 2000; body = '\s[0]<t>\_w[900]' + '\s[3]\_w[250]\s[0]\_w[250]' * 20 }
        @{ no = 4; title = '回る板と切り抜かれる板と赤い帯'; seconds = 16; shots = 400; body = '\s[2]<t>\_w[15000]' }
        @{ no = 5; title = '隠して戻す'; seconds = 11; shots = 2000; body = '\s[0]<t>\_w[1500]' + '\s[-1]\_w[1000]\s[0]\_w[1800]' * 3 }
    )
    $other = [System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
    if ($other) {
        $x = [int](($other.Bounds.Left + $other.Bounds.Width / 2) * 96 / [KfScan]::GetDpiForSystem())
        $list += @{ no = 6; title = '別のモニター'; seconds = 15; shots = 400; settle = 1800; body = "\s[0]\![move,--X=$x,--base=global,--move-offset=center.bottom]<t>\_w[6000]\s[2]\_w[8000]" }
    }
    else { Write-Host 'no other monitor: scene 6 is skipped' }
    if ($More) {
        $list += @{ no = 7; title = '文字の箱'; seconds = 7; shots = 300; settle = 1500; body = "$center\s[4]<t>\_w[6000]" }
        $list += @{ no = 8; title = '倍率 75%'; seconds = 8; shots = 400; settle = 1500; body = '\s[2]\![set,scaling,75]<t>\_w[7000]' }
        $list += @{ no = 9; title = '倍率 50%'; seconds = 8; shots = 400; settle = 1500; body = '\s[2]\![set,scaling,50]<t>\_w[7000]' }
    }
    $list
}

function Send-Script([string]$Dir, [string]$Script) {
    $port = (Select-String -LiteralPath (Join-Path $Dir 'stdout.log') -Pattern 'url=http://127\.0\.0\.1:(\d+)/' | Select-Object -First 1).Matches[0].Groups[1].Value
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = 'sakurascript'; arguments = @{ script = $Script } } } | ConvertTo-Json -Depth 6 -Compress
    $null = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' -Headers @{ Accept = 'application/json, text/event-stream' } -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 10
}

function Save-Scan($Scan, [string]$Dir) {
    New-Item -ItemType Directory -Force $Dir | Out-Null
    $Scan.Rows | ForEach-Object { $_ -join ',' } | Set-Content (Join-Path $Dir 'rows.csv')
    $n = 0
    foreach ($kept in $Scan.Kept) {
        $bmp = [System.Drawing.Bitmap]::new($Scan.W, $Scan.H, [System.Drawing.Imaging.PixelFormat]::Format32bppRgb)
        $data = $bmp.LockBits([System.Drawing.Rectangle]::new(0, 0, $Scan.W, $Scan.H), 'WriteOnly', $bmp.PixelFormat)
        [Runtime.InteropServices.Marshal]::Copy($kept.Value, 0, $data.Scan0, $kept.Value.Length)
        $bmp.UnlockBits($data)
        $bmp.Save((Join-Path $Dir ('{0:d2}-{1}.png' -f $n++, $kept.Key)))
        $bmp.Dispose()
    }
}

function Invoke-Look([string]$Out) {
    $scenes = @(Get-Scenes)
    New-ArekaGhost (Initialize-Areka) $Out 'look' "\1\s[-1]\0\s[0]$center"
    # 既定の位置ではバルーンが顔に重なるので、写しの側だけ体の左へ離す。
    $balloon = Join-Path $Out 'root\ghost\emo2\balloon\emo2-kakukaku\balloons0s.txt'
    (Get-Content $balloon) -replace '^windowposition\.x,.*', 'windowposition.x,-30' -replace '^windowposition\.y,.*', 'windowposition.y,0' | Set-Content $balloon -Encoding utf8NoBOM
    $exit = 1000 * (($scenes.seconds | Measure-Object -Sum).Sum + 8)
    $scans = @()
    $p = Start-Areka $Out $exit
    try {
        if (-not (Wait-ArekaWindow $p $Out)) { throw 'no ghost window' }
        Start-Sleep -Milliseconds 2500
        $body = [KfScan]::Tallest($p.Id)
        foreach ($scene in $scenes) {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            Write-Host "scene $($scene.no)"
            Send-Script $Out ('\0' + $scene.body.Replace('<t>', "$($scene.no)　$($scene.title)") + '\e')
            Start-Sleep -Milliseconds ($scene.settle ?? 500)
            $l, $t, $right, $low = [KfScan]::RectOf($body)
            $scan = [KfScan]::new($l - 30, $t - 30, $right - $l + 60, $low - $t + 60, $scene.shots)
            $scan.Start()
            try { Start-Sleep -Milliseconds ([math]::Max(0, 1000 * $scene.seconds - 300 - $clock.ElapsedMilliseconds)) }
            finally { $scan.Stop() }
            $scans += @{ no = $scene.no; scan = $scan }
            Start-Sleep -Milliseconds ([math]::Max(0, 1000 * $scene.seconds - $clock.ElapsedMilliseconds))
        }
        if (-not $p.WaitForExit(20000)) { throw 'areka did not end' }
    }
    finally {
        if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
        foreach ($one in $scans) { Save-Scan $one.scan (Join-Path $Out "scene$($one.no)") }
    }
}

function Get-Middle($Values) { $v = @($Values | Sort-Object); $v[[int][math]::Floor($v.Count / 2)] }

function Show-Look([string]$Dir) {
    $why = @()
    $breath = $null
    foreach ($folder in Get-ChildItem $Dir -Directory -Filter 'scene*' | Sort-Object Name) {
        $no = [int]$folder.Name.Substring(5)
        $rows = @(Get-Content (Join-Path $folder.FullName 'rows.csv') | ForEach-Object { , [long[]]($_ -split ',') })
        $seen = @($rows | Where-Object { $_[1] -gt 0 })
        if (-not $seen) { $why += "scene ${no}: no body in the pictures"; continue }
        $gaps = @(for ($i = 1; $i -lt $rows.Count; $i++) { ($rows[$i][0] - $rows[$i - 1][0]) / 10000 }) | Sort-Object
        $dress = Get-Middle ($seen | ForEach-Object { $_[1] })
        $foot = Get-Middle ($seen | ForEach-Object { $_[5] })
        $k = (Get-Middle ($seen | ForEach-Object { $_[4] - $_[2] + 1 })) / 184
        # 呼吸は体の下端を動かさない。板が服に重なる分は変わるので、体の欠けは 7 割を線にする。
        $thin = @($seen | Where-Object { $_[1] -lt 0.7 * $dress })
        $jumps = @(for ($i = 1; $i -lt $rows.Count; $i++) { if ($rows[$i][1] -and $rows[$i - 1][1] -and [math]::Abs($rows[$i][3] - $rows[$i - 1][3]) -gt 2) { , $rows[$i] } })
        Write-Output ("scene {0}: pictures={1} interval median={2:f1} max={3:f1} ms scale={4:f2} dress median={5} min={6} | body missing={7} partly missing={8} top jumps={9}" -f $no, $rows.Count, (Get-Middle $gaps), $gaps[-1], $k, $dress, ($seen | ForEach-Object { $_[1] } | Measure-Object -Minimum).Minimum, ($rows.Count - $seen.Count), $thin.Count, $jumps.Count)
        $thin + $jumps | Select-Object -First 6 | ForEach-Object { Write-Output "  at $([DateTime]::new($_[0]).ToString('HHmmss.fff')) dress=$($_[1]) top=$($_[3])" }
        if ($seen | Where-Object { $_[2] -eq 0 }) { $why += "scene ${no}: the body runs out of the picture" }
        if ($no -in 1, 3, 4, 5, 7 -and $thin) { $why += "scene ${no}: the body is partly missing in $($thin.Count)" }
        if ($no -in 1, 3, 4, 7 -and $seen.Count -ne $rows.Count) { $why += "scene ${no}: the body is missing in $($rows.Count - $seen.Count)" }
        if ($no -in 1, 3, 4, 7 -and $jumps) { $why += "scene ${no}: the body jumped $($jumps.Count) times" }

        if ($no -eq 1) { $breath = @($seen) }
        if ($no -in 3, 5 -and $breath) {
            # 呼吸は 4 秒で 1 周する。場面 1 の最後の 1 周の同じ位相と、服の上端の高さを比べる。
            $end = $breath[-1][0]
            $lap = @($breath | Where-Object { $_[0] -gt $end - 40000000 })
            $off = foreach ($row in $seen) {
                $want = $row[0] - 40000000 * [math]::Ceiling(($row[0] - $end) / 40000000)
                $at = [int](($want - $lap[0][0]) / ($end - $lap[0][0]) * ($lap.Count - 1))
                [math]::Abs($row[3] - $lap[[math]::Clamp($at, 0, $lap.Count - 1)][3])
            }
            $far = ($off | Measure-Object -Maximum).Maximum
            Write-Output "  top against the breath of scene 1: median=$(Get-Middle $off) max=$far px (the breath moves it $(($lap | ForEach-Object { $_[3] } | Measure-Object -Minimum -Maximum | ForEach-Object { $_.Maximum - $_.Minimum })) px)"
            if ($far -gt 3) { $why += "scene ${no}: the breath is off by $far px" }
        }
        if ($no -eq 3) {
            $red = Get-Middle ($seen | Where-Object { $_[11] -gt 0 } | ForEach-Object { $_[11] })
            # 一文字の口は細く、呼吸の高さで、混ざらない黒の行の数が変わる。在るか無いかだけを見る。
            $kind = $seen | Group-Object { "$($_[11] -gt 0.85 * $red ? 'red' : $_[11] -gt 0 ? 'part-red' : '')$($_[12] -gt 0 ? 'black' : '')" }
            Write-Output "  mouths: $(($kind | ForEach-Object { "$($_.Name ? $_.Name : 'none')=$($_.Count)" }) -join ' ')"
            $bad = @($kind | Where-Object Name -notin 'red', 'black')
            if ($bad -or @($kind).Count -ne 2) { $why += 'scene 3: a picture with no mouth, two mouths, or a partial red one' }
        }
        if ($no -in 4, 6, 8, 9) {
            $bar = @($seen | Where-Object { $_[6] -gt 0 })
            if (-not $bar) { $why += "scene ${no}: no bar"; continue }
            $wide = $bar | ForEach-Object { $_[9] - $_[7] + 1 } | Measure-Object -Minimum -Maximum
            $high = $bar | ForEach-Object { $_[10] - $_[8] + 1 } | Measure-Object -Minimum -Maximum
            $reach = ($bar | ForEach-Object { $_[9] - $_[4] } | Measure-Object -Maximum).Maximum
            # 枠を除いた帯の幅は 118 px で、その右端は、いちばん右で服の右端より 67 px 先。高さは呼吸と縁の混ざりで変わる。
            Write-Output ("  bar: width {0}..{1} (in full {2:f0}), height {3}..{4}, right end beyond the dress={5} px (in full {6:f0})" -f $wide.Minimum, $wide.Maximum, (118 * $k), $high.Minimum, $high.Maximum, $reach, (67 * $k))
            if ($wide.Minimum -lt 118 * $k - 5 -or $high.Minimum -lt 0.8 * $high.Maximum -or $reach -lt 67 * $k - 4) { $why += "scene ${no}: the bar is cut" }
        }
    }
    $bad = @(Get-ArekaWarning $Dir)
    Write-Output "WARN/ERROR lines=$($bad.Count)"
    $bad | Select-Object -First 8 | ForEach-Object { Write-Output "  $($_.Substring(0, [math]::Min(300, $_.Length)))" }
    if ($bad -match $motionWarning) { $why += 'shell or motion warnings' }
    $why | ForEach-Object { Write-Output "CHECK $_" }
    $script:failed = [bool]$why
}

function Invoke-MinimizeStill([string]$Out) {
    New-ArekaGhost (Initialize-Areka) $Out 'still' '\1\s[-1]\0\s[0]'
    $p = Start-Areka $Out 20000
    $show = { param($Name) Write-Output "${Name}: $(([KfWin]::Of($p.Id) | ForEach-Object { "$($_.L),$($_.T),$($_.R),$($_.B)" }) -join ' | ')" }
    try {
        if (-not (Wait-ArekaWindow $p $Out)) { throw 'no ghost window' }
        Start-Sleep -Milliseconds 2000
        Send-Script $Out '\0最小化の前\_w[1500]\e'
        Start-Sleep -Milliseconds 1000
        & $show 'talking before'
        $body = [KfScan]::Tallest($p.Id)
        $null = [KfScan]::ShowWindowAsync($body, 7)
        Start-Sleep -Milliseconds 3000
        if (-not [KfScan]::IsIconic($body)) { throw 'the body window is not minimized' }
        & $show 'minimized'
        $null = [KfScan]::ShowWindowAsync($body, 4)
        Start-Sleep -Milliseconds 2000
        & $show 'restored'
        Send-Script $Out '\0戻した後\_w[3000]\e'
        foreach ($n in 1..2) { Start-Sleep -Milliseconds 1000; & $show "talking after +$n s" }
        $n = 0
        foreach ($w in [KfWin]::Of($p.Id)) {
            $bmp = [System.Drawing.Bitmap]::new($w.R - $w.L, $w.B - $w.T)
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($w.L, $w.T, 0, 0, $bmp.Size)
            $bmp.Save((Join-Path $Out "after$($n++)-$($w.L).png"))
            $g.Dispose(); $bmp.Dispose()
        }
        if (-not $p.WaitForExit(25000)) { throw 'areka did not end' }
    }
    finally { if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() } }
    Write-Output "visibility warnings=$(@(Get-ArekaWarning $Out | Where-Object { $_ -match 'visibility' }).Count)"
    Select-String -LiteralPath (Join-Path $Out 'stdout.log') -Pattern 'monitor_bounds|work_area' | Select-Object -First 2 | ForEach-Object { $_.Line.Substring(0, [math]::Min(300, $_.Line.Length)) }
}

$failed = $false
if ($Read) { Show-Look (Resolve-Path $Read).Path; exit [int]$failed }
$out = Join-Path $arekaRepo "target\kf-look\$($Minimize ? 'minimize' : $More ? 'more' : 'person')"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
if ($Minimize) { Invoke-MinimizeStill $out }
else { Invoke-Look $out; Show-Look $out }
Write-Output "logs and pictures: $out"
exit [int]$failed
