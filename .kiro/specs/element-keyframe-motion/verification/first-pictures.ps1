#requires -Version 7
<#
最小化からの戻り・起動と切り替えの最初の絵・大きいシェルへの切り替えのフレームを、本物の areka（release）で測る。約 2 分。
窓を出すので、排他テストの机を持ち、帯を付けて走らせる（README の手順）。

  first-pictures.ps1                走らせて読む
  first-pictures.ps1 -Read <folder>  取ってある記録を読み直すだけ（窓は出さない）

髪の色（体の絵にだけ在る）を画面から探し、その矩形の位置を時刻つきで残す。見る所は走りごとに 1 つで、落ち着いた位置（here）か、
窓だけが余白の分だけ先に動いたときに体が見える、左上へ余白の分ずれた位置（away）。小さく写すので、画面の更新に付いていける。
記録と写しは target\kf-first-pictures\ の下で、利用者の物には触れない。
#>
param([string]$Read)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'areka-run.ps1')

Add-Type -AssemblyName System.Drawing
$drawing = [System.Drawing.Bitmap].Assembly.Location, [System.Drawing.Color].Assembly.Location
Add-Type -CompilerOptions '/unsafe' -ReferencedAssemblies (@($drawing) + 'System.Collections', 'System.Threading', 'System.Threading.Thread', 'System.Linq', 'System.Runtime', 'System.Console' | Select-Object -Unique) -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
public sealed unsafe class KfEye {
    public struct Sample { public long Ticks; public int L, T, R, B; }
    public readonly List<Sample> Samples = new List<Sample>();
    public readonly List<KeyValuePair<string, int[]>> Kept = new List<KeyValuePair<string, int[]>>();
    public readonly int X, Y, W, H;
    readonly uint color;
    volatile bool stop;
    volatile string ask;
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
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out KfRect r);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
    public struct KfRect { public int L, T, R, B; }

    public KfEye(int x, int y, int w, int h, uint rgb) { X = x; Y = y; W = w; H = h; color = rgb; }
    public void Start() { thread = new Thread(Run); thread.IsBackground = true; thread.Start(); }
    public void Stop() { stop = true; thread.Join(); }
    public void Keep(string name) { ask = name; }

    void Run() {
        var head = new Header { Size = 40, W = W, H = -H, Planes = 1, Bits = 32 };
        IntPtr bits, screen = GetDC(IntPtr.Zero), dc = CreateCompatibleDC(screen);
        IntPtr dib = CreateDIBSection(screen, ref head, 0, out bits, IntPtr.Zero, 0), old = SelectObject(dc, dib);
        var last = new Sample();
        while (!stop) {
            long now = DateTime.UtcNow.Ticks;
            BitBlt(dc, 0, 0, W, H, screen, X, Y, 0x00CC0020);
            var s = Find((uint*)bits); s.Ticks = now;
            string why = ask; ask = null;
            if (why == null && s.R > 0 && last.R == 0) why = "appeared";
            if (why == null && s.R > 0 && Math.Abs(s.L - last.L) > 8) why = "shifted";
            if (why != null && Kept.Count < 40) {
                var copy = new int[W * H]; Marshal.Copy(bits, copy, 0, copy.Length);
                lock (Kept) Kept.Add(new KeyValuePair<string, int[]>(new DateTime(now).ToString("HHmmss.fff") + "-" + why, copy));
            }
            lock (Samples) Samples.Add(s);
            last = s;
        }
        SelectObject(dc, old); DeleteObject(dib); DeleteDC(dc); ReleaseDC(IntPtr.Zero, screen);
    }
    // 2 px おきに見て、同じ色が 20 px 続く所だけを数える。無ければ全部 0。
    Sample Find(uint* p) {
        int l = int.MaxValue, t = int.MaxValue, r = 0, b = 0;
        for (int y = 0; y < H; y += 2) {
            uint* row = p + (long)y * W; int run = 0;
            for (int x = 0; x < W; x += 2) {
                if ((row[x] & 0xFFFFFF) != color) { run = 0; continue; }
                if (++run < 10) continue;
                l = Math.Min(l, x - 18); r = Math.Max(r, x); t = Math.Min(t, y); b = Math.Max(b, y);
            }
        }
        return r == 0 ? new Sample() : new Sample { L = X + l, T = Y + t, R = X + r, B = Y + b };
    }
    public Sample[] Take() { lock (Samples) return Samples.ToArray(); }

    // 点 (x, y) を含む、そのプロセスの見えている窓。背の高い順（体の窓はバルーンより高い）。
    public static List<IntPtr> At(int pid, int x, int y) {
        var list = new List<KeyValuePair<int, IntPtr>>();
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p); KfRect r;
            if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && r.L <= x && x < r.R && r.T <= y && y < r.B) list.Add(new KeyValuePair<int, IntPtr>(r.T - r.B, h));
            return true;
        }, IntPtr.Zero);
        return list.OrderBy(v => v.Key).Select(v => v.Value).ToList();
    }
    // 7＝前面を変えずに最小化・4＝前面を変えずに元へ戻す。
    public static void Show(IntPtr h, int cmd) { ShowWindowAsync(h, cmd); }
    public static int[] Screen() { return new[] { GetSystemMetrics(0), GetSystemMetrics(1) }; }
    public static bool Minimized(IntPtr h) { return IsIconic(h); }
}
'@

$hair = [uint32]0x3F6F73
$waits = @{ still = 2500; wide = 2500; 'many-surfaces' = 3000; 'shared-breath' = 3000; breath = 3000 }
# 起動は wide（余白 274 px × 表示倍率）。続けて余白の無いシェルと行き来する。
$switches = 'still', 'wide', 'still', 'many-surfaces', 'still', 'shared-breath', 'breath'

function Save-Eye($Eye, [string]$Dir, [string]$Side) {
    $Eye.Stop()
    $Eye.Take() | ForEach-Object { "$($_.Ticks),$($_.L),$($_.T),$($_.R),$($_.B)" } | Set-Content (Join-Path $Dir "samples-$Side.csv")
    $n = 0
    foreach ($kept in $Eye.Kept) {
        $bmp = [System.Drawing.Bitmap]::new($Eye.W, $Eye.H, [System.Drawing.Imaging.PixelFormat]::Format32bppRgb)
        $data = $bmp.LockBits([System.Drawing.Rectangle]::new(0, 0, $Eye.W, $Eye.H), 'WriteOnly', $bmp.PixelFormat)
        [Runtime.InteropServices.Marshal]::Copy($kept.Value, 0, $data.Scan0, $kept.Value.Length)
        $bmp.UnlockBits($data)
        $bmp.Save((Join-Path $Dir ('{0}{1:d2}-{2}.png' -f $Side, $n++, $kept.Key)))
        $bmp.Dispose()
    }
}

function Set-Mark([string]$Dir, [string]$Name) { Add-Content (Join-Path $Dir 'marks.csv') "$([DateTime]::UtcNow.Ticks),$Name" }

function Send-Script([int]$Port, [string]$Script) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = 'sakurascript'; arguments = @{ script = $Script } } } | ConvertTo-Json -Depth 6 -Compress
    $null = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$Port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' -Headers @{ Accept = 'application/json, text/event-stream' } -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 10
}

function New-Run([string]$Emo2, [string]$Dir) {
    New-ArekaGhost $Emo2 $Dir 'wide' '\s[0]'
    foreach ($shell in $switches | Select-Object -Unique) {
        Copy-Item (Join-Path $PSScriptRoot "shells\$shell") (Join-Path $Dir "root\ghost\emo2\shell\$shell") -Recurse
    }
    # 起動で出すのは master で、切り替えの宛名は descript の name。master の名前が wide と重なると選べない。
    $descript = Join-Path $Dir 'root\ghost\emo2\shell\master\descript.txt'
    (Get-Content $descript) -replace '^name,.*', 'name,keyframe-start' | Set-Content $descript -Encoding utf8NoBOM
}

function Get-Settled($Eye) {
    $seen = @($Eye.Take() | Select-Object -Last 1)
    if (-not $seen -or $seen[0].R -eq 0) { throw 'the body is not on the screen' }
    $seen[0]
}

# 動いている絵を最小化して戻す。髪の上端が一番高い時刻に最小化し、10 秒（2 周半）後の一番低い時刻に戻す。
function Invoke-Minimize($Eye, $Process, [string]$Dir) {
    $from = [DateTime]::UtcNow.Ticks
    Set-Mark $Dir 'series'
    Start-Sleep -Milliseconds 4500
    $series = @($Eye.Take() | Where-Object { $_.Ticks -ge $from -and $_.R -gt 0 })
    $highest = ($series.T | Measure-Object -Minimum).Minimum
    $near = @($series | Where-Object { $_.T -le $highest + 1 -and $_.Ticks -lt $from + 40000000 })
    $peak = $near[[int][math]::Floor($near.Count / 2)].Ticks
    while ($peak -lt [DateTime]::UtcNow.Ticks + 2000000) { $peak += 40000000 }
    $box = $series[-1]
    $windows = @([KfEye]::At($Process.Id, ($box.L + $box.R) / 2, ($box.T + $box.B) / 2))
    if (-not $windows) { throw 'no window at the body' }
    $Eye.Keep('before-minimize')
    Start-Sleep -Milliseconds ([math]::Max(0, ($peak - [DateTime]::UtcNow.Ticks) / 10000))
    Set-Mark $Dir 'minimize'
    [KfEye]::Show($windows[0], 7)
    Start-Sleep -Milliseconds 5000
    if (-not [KfEye]::Minimized($windows[0])) { throw 'the window is not minimized' }
    $Eye.Keep('minimized')
    Start-Sleep -Milliseconds ([math]::Max(0, ($peak + 100000000 - [DateTime]::UtcNow.Ticks) / 10000))
    Set-Mark $Dir 'restore'
    [KfEye]::Show($windows[0], 4)
    foreach ($ms in 100, 200, 700) { Start-Sleep -Milliseconds $ms; $Eye.Keep('restored') }
    Start-Sleep -Milliseconds 4500
    if ([KfEye]::Minimized($windows[0])) { throw 'the window did not come back' }
    Set-Mark $Dir 'end'
}

function Invoke-Runs([string]$Out) {
    $emo2 = Initialize-Areka
    $log = 'info,wintf::tick=debug,wintf::damage=debug,wintf::transition=debug,areka_runtime::frame_cost=debug'
    $screen = [KfEye]::Screen()
    # 1 度目は、画面の全体から体の立つ場所を探す。2 度目からは、その周りだけを写す。
    $regions = [ordered]@{ here = @(0, 0, $screen[0], $screen[1]) }
    foreach ($name in 'place', 'start1', 'start2', 'all') {
        $dir = Join-Path $Out $name
        New-Run $emo2 $dir
        $side = $name -like 'start*' ? 'away' : 'here'
        $q = $regions[$side]
        $eye = [KfEye]::new($q[0], $q[1], $q[2] - $q[0], $q[3] - $q[1], $hair)
        $exit = $name -eq 'all' ? 56000 : 5000
        $eye.Start()
        Set-Mark $dir 'launch'
        $p = Start-Areka $dir $exit @{ RUST_LOG = $log }
        try {
            if (-not (Wait-ArekaWindow $p $dir)) { throw 'no ghost window' }
            Start-Sleep -Milliseconds 2500
            if ($name -eq 'place') {
                $box = Get-Settled $eye
                $scale = ($box.R - $box.L + 2) / 190
                Write-Output "the body: hair=$($box.L),$($box.T),$($box.R),$($box.B) scale=$('{0:f2}' -f $scale) screen=$($screen -join 'x')"
                foreach ($spot in @{ here = 0; away = [int](274 * $scale) }.GetEnumerator()) {
                    $d = $spot.Value
                    $regions[$spot.Key] = @([math]::Max(0, $box.L - $d - 50), [math]::Max(0, $box.T - $d - 50), [math]::Min($screen[0], $box.R - $d + 50), [math]::Min($screen[1], $box.B - $d + 50))
                }
            }
            if ($name -eq 'all') {
                $port = [int](Select-String -LiteralPath (Join-Path $dir 'stdout.log') -Pattern 'url=http://127\.0\.0\.1:(\d+)/' | Select-Object -First 1).Matches[0].Groups[1].Value
                foreach ($shell in $switches) {
                    Set-Mark $dir "switch:$shell"
                    Send-Script $port "\![change,shell,keyframe-$shell]\e"
                    Start-Sleep -Milliseconds $waits[$shell]
                }
                Invoke-Minimize $eye $p $dir
            }
            if (-not $p.WaitForExit($exit + 15000)) { throw 'areka did not end' }
        }
        finally {
            if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
            Save-Eye $eye $dir $side
        }
        $bad = @(Get-ArekaWarning $dir)
        Write-Output "$name : exit $($p.ExitCode) | WARN/ERROR lines=$($bad.Count) | shell/motion=$(@($bad | Where-Object { $_ -match $motionWarning }).Count)"
    }
}

function Read-Log([string]$Dir) {
    foreach ($line in [IO.File]::ReadLines((Join-Path $Dir 'stdout.log'))) {
        if ($line -match '^(\S+Z)\s+(.*)$') {
            [pscustomobject]@{ Ticks = ([DateTimeOffset]$Matches[1]).UtcTicks; Text = $Matches[2] }
        }
    }
}

function Get-Ms([long]$From, [long]$To) { '{0:f0}' -f (($To - $From) / 10000) }

function Read-Samples([string]$Path) {
    if (-not (Test-Path $Path)) { return }
    Get-Content $Path | ForEach-Object { $v = [long[]]($_ -split ','); [pscustomobject]@{ Ticks = $v[0]; L = $v[1]; T = $v[2]; R = $v[3]; B = $v[4] } }
}

# 1 つの区間の写しを、落ち着いた位置（最後の写し）と比べる。呼吸は左右を動かさず、上下は 40 px 未満しか動かさない。
# missing は、体が 1 度見えた後に、落ち着いた位置から消えた写し。
function Show-Shift([string]$Name, $Here, $Away) {
    if ($Away) {
        $apart = @($Away | Where-Object { $_.R -gt 0 })
        Write-Output "$Name : pictures off to the upper left=$($apart.Count) of $($Away.Count)"
        return
    }
    $seen = @($Here | Where-Object { $_.R -gt 0 })
    if (-not $seen) { Write-Output "$Name : no body on the screen"; return }
    $still = $seen[-1]; $first = $seen[0]
    $off = @($seen | Where-Object { [math]::Abs($_.L - $still.L) -gt 2 -or [math]::Abs($_.R - $still.R) -gt 2 -or [math]::Abs($_.T - $still.T) -gt 45 })
    $missing = @($Here | Where-Object { $_.R -eq 0 -and $_.Ticks -gt $first.Ticks })
    Write-Output "$Name : pictures=$($seen.Count) shifted=$($off.Count) missing=$($missing.Count) first=$($first.L),$($first.T),$($first.R),$($first.B) settled=$($still.L),$($still.T),$($still.R),$($still.B)"
    foreach ($kind in @{ shifted = $off; missing = $missing }.GetEnumerator()) {
        $kind.Value | Select-Object -First 6 | ForEach-Object { Write-Output "  $($kind.Key) at $([DateTime]::new($_.Ticks).ToString('HH:mm:ss.fff')) : $($_.L),$($_.T),$($_.R),$($_.B)" }
    }
}

function Show-Run([string]$Dir) {
    $name = Split-Path $Dir -Leaf
    $samples = @(Read-Samples (Join-Path $Dir 'samples-here.csv'))
    $apart = @(Read-Samples (Join-Path $Dir 'samples-away.csv'))
    $marks = @(Get-Content (Join-Path $Dir 'marks.csv') | ForEach-Object { $v = $_ -split ','; [pscustomobject]@{ Ticks = [long]$v[0]; Name = $v[1] } })
    foreach ($side in @{ here = $samples; away = $apart }.GetEnumerator()) {
        $v = $side.Value
        if ($v.Count -lt 2) { continue }
        $gaps = @(for ($i = 1; $i -lt $v.Count; $i++) { ($v[$i].Ticks - $v[$i - 1].Ticks) / 10000 }) | Sort-Object
        Write-Output ("== {0} {1}: samples={2} interval median={3:f1} p99={4:f1} max={5:f1} ms" -f $name, $side.Key, $v.Count, $gaps[[int][math]::Floor($gaps.Count / 2)], $gaps[[int][math]::Floor($gaps.Count * 0.99)], $gaps[-1])
    }
    $log = @(Read-Log $Dir)
    $draws = @($log | Where-Object { $_.Text -match '\[render_surface\] damage .*mode="(?!skip)' })
    # areka が窓を閉じ始めた時刻。その後に体が見えないのは当たり前なので数えない。
    $quit = ($log | Where-Object { $_.Text -match '\[WinApp::run\] exit requested' } | Select-Object -First 1).Ticks
    if (-not $quit) { $quit = [long]::MaxValue }
    for ($i = 0; $i -lt $marks.Count; $i++) {
        $mark = $marks[$i]
        $until = $i + 1 -lt $marks.Count ? $marks[$i + 1].Ticks : $quit
        if ($mark.Name -notmatch '^(launch|switch:)') { continue }
        $part = @($samples | Where-Object { $_.Ticks -ge $mark.Ticks -and $_.Ticks -lt $until })
        $own = @($log | Where-Object { $_.Ticks -ge $mark.Ticks -and $_.Ticks -lt $until })
        if ($mark.Name -notmatch 'many-surfaces|shared-breath') {
            Show-Shift "$name $($mark.Name)" $part @($apart | Where-Object { $_.Ticks -ge $mark.Ticks -and $_.Ticks -lt $until })
        }
        # 窓の余白か大きさを書いた行と、同じ tick（開始から書き込みまで）に描いた面。
        foreach ($w in $own | Where-Object { $_.Text -match 'kind=write .*origin=window-(insets|pos)' }) {
            if ($w.Text -notmatch 'frame=(\d+) t_us=(\d+) .* hwnd=(\S+) origin=(\S+) .* x=(\S+) y=(\S+) cx=(\S+) cy=(\S+) flags=0x(\S+)' -or [Convert]::ToInt32($Matches[9], 16) -band 1) { continue }
            $m = $Matches
            $begin = $w.Ticks - [long]$m[2] * 10
            $same = @($draws | Where-Object { $_.Ticks -ge $begin -and $_.Ticks -le $w.Ticks })
            Write-Output "  window write $([DateTime]::new($w.Ticks).ToString('HH:mm:ss.fff')) frame=$($m[1]) t_us=$($m[2]) hwnd=$($m[3]) $($m[4]) body rect without the margin=$($m[5]),$($m[6]),$($m[7]),$($m[8]) | draws in the same frame=$($same.Count)"
        }
        if ($mark.Name -like 'switch:*') {
            foreach ($done in $own | Where-Object { $_.Text -match 'event="skin_switch_done"' }) {
                $null = $done.Text -match 'swap_ms=(\S+) since_commit_ms=(\S+)'
                Write-Output "  switch done +$(Get-Ms $mark.Ticks $done.Ticks) ms swap_ms=$($Matches[1]) since_commit_ms=$($Matches[2])"
                # 集計は 1 秒ごとに閉じるので、合図から、切り替えの後に最初に出る行までを並べる。
                foreach ($key in '\[tick\] kind=window', '\[frame_cost\] kind=window') {
                    foreach ($line in $log | Where-Object { $_.Ticks -ge $mark.Ticks -and $_.Text -match $key }) {
                        $fields = [regex]::Matches($line.Text, '\b(t_ms|ticks|max_us|update_us|runs|keyframe_motion_us|switch_us|drain_us)=\d+').Value -join ' '
                        Write-Output "    $fields"
                        if ($line.Ticks -ge $done.Ticks) { break }
                    }
                }
            }
        }
    }
    if ($marks.Name -notcontains 'restore') { return }

    $at = @{}; $marks | ForEach-Object { $at[$_.Name] = $_.Ticks }
    # 最小化の頼みが届くまでの 300 ms は、別に数える。
    $down = $at.minimize + 3000000
    $inside = @($draws | Where-Object { $_.Ticks -ge $down -and $_.Ticks -lt $at.restore })
    $early = @($draws | Where-Object { $_.Ticks -ge $at.minimize -and $_.Ticks -lt $down })
    $frames = 0; $sec = 0.0
    foreach ($t in $log | Where-Object { $_.Ticks -ge $down + 10000000 -and $_.Ticks -lt $at.restore -and $_.Text -match '\[tick\] kind=window' }) {
        $null = $t.Text -match '\bt_ms=(\d+) ticks=(\d+) '; $sec += [double]$Matches[1] / 1000; $frames += [int]$Matches[2]
    }
    Write-Output ("minimized for {0} ms: draws after the first 300 ms={1} (first 300 ms={2}) frames/s={3:f1}" -f (Get-Ms $at.minimize $at.restore), $inside.Count, $early.Count, ($frames / $sec))
    $after = @($draws | Where-Object { $_.Ticks -ge $at.restore -and $_.Ticks -lt $at.end })
    Write-Output "restored: first draw +$(Get-Ms $at.restore $after[0].Ticks) ms, draws until the end=$($after.Count)"

    $series = @($samples | Where-Object { $_.Ticks -ge $at.series -and $_.Ticks -lt $at.minimize -and $_.R -gt 0 })
    $back = @($samples | Where-Object { $_.Ticks -ge $at.restore -and $_.Ticks -lt $at.end -and $_.R -gt 0 })
    $old = $series[-1].T
    Write-Output "hair top before minimizing=$old, seen range=$(($series.T | Measure-Object -Minimum -Maximum | ForEach-Object { "$($_.Minimum)..$($_.Maximum)" })), first picture after restoring +$(Get-Ms $at.restore $back[0].Ticks) ms"
    # 呼吸は 4 秒で 1 周する。戻した後の上端を、最小化の前の同じ位相の上端と比べる。
    $errors = foreach ($s in $back) {
        $want = $s.Ticks - 40000000 * [math]::Ceiling(($s.Ticks - $at.minimize) / 40000000)
        $ref = $series | Sort-Object { [math]::Abs($_.Ticks - $want) } -Top 1
        [pscustomobject]@{ Ms = ($s.Ticks - $at.restore) / 10000; T = $s.T; Off = $s.T - $ref.T; Width = $s.R - $s.L }
    }
    $errors | Select-Object -First 30 | ForEach-Object { Write-Output ("  +{0:f0} ms top={1} expected={2} width={3}" -f $_.Ms, $_.T, ($_.T - $_.Off), $_.Width) }
    $late = @($errors | Where-Object Ms -gt 500 | ForEach-Object { [math]::Abs($_.Off) } | Sort-Object)
    Write-Output "off from the value of the time after 500 ms: median=$($late[$late.Count / 2]) max=$($late[-1]) px"
}

if (-not $Read) {
    $Read = Join-Path $arekaRepo 'target\kf-first-pictures'
    if (Test-Path $Read) { Remove-Item $Read -Recurse -Force }
    Invoke-Runs $Read
}
foreach ($name in 'place', 'start1', 'start2', 'all') { Show-Run (Join-Path $Read $name) }
Write-Output "logs and pictures: $Read"
