# Measures the cursor shape while a list opens. Steps: smoke, scale, zoom, check (comma separated), and selftest (no areka, no input).
# Everything but selftest sends real input: start it through with-banner.ps1 only. ASCII output only.
param([Parameter(Mandatory)][string]$Step, [ValidateSet('both','settings','readme')][string]$Window = 'both',
    [int]$Rounds = 0, [string]$Exe = 'original', [ValidateSet('0','1','2')][string]$Trial = '0')
. "$PSScriptRoot\lib.ps1"
if (($Trial -ne '0') -eq ($Exe -eq 'original')) { if ($Step -ne 'selftest') { throw 'a candidate needs the trial exe, and the original exe takes no candidate' } }
$Steps = @($Step -split ',' | ForEach-Object Trim)
foreach ($s in $Steps) { if ($s -notin 'smoke', 'scale', 'zoom', 'check', 'field', 'selftest') { throw "unknown step $s" } }
$RunDir = "$PSScriptRoot\runs\$(Get-Date -Format 'MMdd-HHmmss')-$Exe-t$Trial-$($Steps -join '+')"
$null = New-Item -ItemType Directory -Force $RunDir
$Clock = [Diagnostics.Stopwatch]::StartNew()
# The banner lasts 400 s after its countdown; the idle wait can take 90 of them.
$LimitS = 280
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Globalization;
using System.Runtime.InteropServices; using System.Text; using System.Threading;
public struct S { public double T; public string Shape; public bool Showing, Front, Popup; }
public class Verdict { public string Kind, Reason, Segments; public double NonArrowMs, MaxGapMs, PopupMs; public int Samples; public bool Seen; }
public static class Cur {
  public const string PopupClass = "Microsoft.UI.Content.PopupWindowSiteBridge";
  [StructLayout(LayoutKind.Sequential)] struct PT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct CI { public int cb, flags; public IntPtr cur; public PT pos; }
  [DllImport("user32")] static extern bool GetCursorInfo(ref CI c);
  [DllImport("user32", EntryPoint = "LoadCursorW")] static extern IntPtr LoadCursor(IntPtr i, IntPtr id);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  static readonly Dictionary<IntPtr, string> names = Names();
  static Dictionary<IntPtr, string> Names() {
    var o = new Dictionary<IntPtr, string>(); var ids = new[] { 32512, 32513, 32514, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32649, 32650, 32651 };
    var n = new[] { "ARROW", "IBEAM", "WAIT", "CROSS", "UPARROW", "SIZENWSE", "SIZENESW", "SIZEWE", "SIZENS", "SIZEALL", "NO", "HAND", "APPSTARTING", "HELP" };
    for (int i = 0; i < ids.Length; i++) o[LoadCursor(IntPtr.Zero, new IntPtr(ids[i]))] = n[i];
    return o;
  }
  static string Name(IntPtr c) { string s; return names.TryGetValue(c, out s) ? s : "OTHER_0x" + c.ToInt64().ToString("x"); }
  public static string Now() { var c = new CI(); c.cb = Marshal.SizeOf(typeof(CI)); if (!GetCursorInfo(ref c)) return "READ_FAILED"; return c.flags == 1 ? Name(c.cur) : "HIDDEN"; }
  static string ClassOf(IntPtr h) { var s = new StringBuilder(128); GetClassNameW(h, s, 128); return s.ToString(); }
  struct Raw { public long T; public IntPtr C; public bool Showing, Front, Popup; }
  static Raw[] raw; static int count; static long pressed; static volatile bool stop; static Thread reader; static double tail;
  static bool IsPopup(IntPtr h, Dictionary<IntPtr, bool> known) {
    bool p; if (known.TryGetValue(h, out p)) return p;
    p = ClassOf(h) == PopupClass || ClassOf(GetAncestor(h, 2)) == PopupClass; known[h] = p; return p;
  }
  // Reads until `tailMs` after Mark, or until Stop. It spins: a sleeping thread cannot keep a 2 ms interval.
  public static void Start(IntPtr want, double tailMs) {
    raw = new Raw[20000]; count = 0; Interlocked.Exchange(ref pressed, 0); stop = false; tail = tailMs; var up = new ManualResetEvent(false);
    reader = new Thread(() => {
      SetThreadDpiAwarenessContext(new IntPtr(-4)); var known = new Dictionary<IntPtr, bool>(); long every = Stopwatch.Frequency / 500, next = Stopwatch.GetTimestamp();
      up.Set();
      while (!stop && count < raw.Length) {
        long now = Stopwatch.GetTimestamp();
        if (now < next) { Thread.SpinWait(50); continue; }
        next = now + every;
        var c = new CI(); c.cb = Marshal.SizeOf(typeof(CI)); bool ok = GetCursorInfo(ref c); var f = GetForegroundWindow();
        raw[count].T = now; raw[count].C = c.cur; raw[count].Showing = ok && c.flags == 1;
        raw[count].Front = f == want || (IsPopup(f, known) && GetAncestor(f, 3) == want);
        raw[count].Popup = IsPopup(WindowFromPoint(c.pos), known); count++;
        long p = Interlocked.Read(ref pressed); if (p != 0 && (now - p) * 1000.0 / Stopwatch.Frequency > tail) break;
      }
    });
    reader.IsBackground = true; reader.Priority = ThreadPriority.Highest; reader.Start(); up.WaitOne();
  }
  public static void Mark() { Interlocked.Exchange(ref pressed, Stopwatch.GetTimestamp()); }
  public static void Stop() { stop = true; if (reader != null) reader.Join(3000); }
  public static S[] Finish() {
    if (!reader.Join((int)tail + 3000)) { Stop(); throw new Exception("the cursor reader did not end"); }
    long p = Interlocked.Read(ref pressed); if (p == 0) p = raw[0].T; var o = new S[count];
    for (int i = 0; i < count; i++) o[i] = new S { T = (raw[i].T - p) * 1000.0 / Stopwatch.Frequency, Shape = Name(raw[i].C), Showing = raw[i].Showing, Front = raw[i].Front, Popup = raw[i].Popup };
    return o;
  }
  static string F(double d) { return d.ToString("0", CultureInfo.InvariantCulture); }
  // Times count from the press. "+" after a length: that shape was still there at the last reading.
  public static Verdict Judge(S[] a) {
    var v = new Verdict { Samples = a.Length, PopupMs = -1, Segments = "" }; bool front = true, showing = true; int i = 0;
    for (int k = 0; k < a.Length; k++) {
      if (k > 0) v.MaxGapMs = Math.Max(v.MaxGapMs, a[k].T - a[k - 1].T);
      front &= a[k].Front; showing &= a[k].Showing;
      if (a[k].Popup && a[k].T >= 0 && v.PopupMs < 0) v.PopupMs = a[k].T;
    }
    while (i < a.Length) {
      int j = i; while (j < a.Length && a[j].Shape == a[i].Shape && a[j].Showing == a[i].Showing) j++;
      if (a[i].Showing && a[i].Shape != "ARROW") {
        bool open = j == a.Length; double len = (open ? a[j - 1].T : a[j].T) - a[i].T; v.Seen = true; v.NonArrowMs += len;
        v.Segments += (v.Segments == "" ? "" : ",") + a[i].Shape + "@" + F(a[i].T) + "+" + F(len) + (open ? "+" : "");
      }
      i = j;
    }
    if (v.Segments == "") v.Segments = "none";
    var r = new List<string>();
    if (v.MaxGapMs > 5 && !v.Seen) r.Add("gap_over_5ms");
    if (v.PopupMs < 0) r.Add("no_list_under_cursor");
    if (!front) r.Add("window_not_front");
    if (!showing) r.Add("cursor_hidden");
    v.Reason = r.Count == 0 ? "-" : string.Join("+", r); v.Kind = r.Count > 0 ? "REJECT" : v.Seen ? "SEEN" : "CLEAR"; return v;
  }
}
'@
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$Expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$Boxes = @{
    scale = @{ Name = '表示倍率の候補'; Window = 'settings' }
    zoom  = @{ Name = '拡大率'; Window = 'readme' }
}

function Say([string]$Line) {
    $Line = [regex]::Replace($Line, '[^\x20-\x7e]', { param($m) '\u{0:x4}' -f [int]$m.Value[0] })
    Write-Host $Line
    Add-Content "$RunDir\result.log" $Line
}
function Format-Ms([double]$Ms) { $Ms.ToString('0.0', [cultureinfo]::InvariantCulture) }
function Wait-For([string]$What, [int]$Seconds, [scriptblock]$Test) {
    $end = $Clock.Elapsed.TotalSeconds + $Seconds
    while ($true) {
        $r = & $Test
        if ($r) { return $r }
        if ($Clock.Elapsed.TotalSeconds -gt [Math]::Min($end, $LimitS)) { throw "timeout: $What" }
        Start-Sleep -Milliseconds 100
    }
}

function Start-Areka([string]$Kind) {
    $exeDir = "$PSScriptRoot\exe\$Exe"
    $dir = "$RunDir\$Kind-$([int]$Clock.Elapsed.TotalSeconds)"
    foreach ($d in 'root', 'profile', 'temp') { $null = New-Item -ItemType Directory -Force "$dir\$d" }
    Copy-Item -Recurse "$PSScriptRoot\sample\emo2" "$dir\emo2"
    Get-ChildItem env:AREKA_* | Remove-Item
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0); $listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
    $vars = @{
        AREKA_ROOT = "$dir\root"; AREKA_PROFILE_DIR = "$dir\profile"; TEMP = "$dir\temp"; TMP = "$dir\temp"
        AREKA_MCP_PORT = "$port"; AREKA_NO_ALERT = '1'; NO_COLOR = '1'; PASTA_DEBUG = '0'
        AREKA_APP_SMOKE_EXIT_MS = "$(1000 * ($LimitS + 20))"; RUST_LOG = 'info,areka_reactor=debug,areka::reactor=debug'
        AREKA_REACTOR_TRIAL = "${Kind}:0,0"
    }
    if ($Trial -ne '0') { $vars.AREKA_TRIAL_CURSOR = $Trial }
    $p = Start-Process "$exeDir\areka.exe" -PassThru -NoNewWindow -WorkingDirectory $dir -Environment $vars `
        -ArgumentList "`"$dir\emo2`"", "`"$dir\emo2\balloon\emo2-kakukaku`"" -RedirectStandardOutput "$dir\stdout.log" -RedirectStandardError "$dir\stderr.log"
    $null = $p.Handle # keeps the pid ours and the exit code readable
    @{ P = $p; Dir = $dir; Kind = $Kind; H = [IntPtr]::Zero }
}
function Stop-Areka($Run) {
    $p = $Run.P
    $how = 'closed'
    if (-not $p.HasExited) {
        $null = taskkill /PID $p.Id 2>&1
        if (-not $p.WaitForExit(15000)) { $p.Kill($true); $p.WaitForExit(); $how = 'killed' }
    } else { $how = 'already_ended' }
    $bad = @(Get-Content "$($Run.Dir)\stdout.log", "$($Run.Dir)\stderr.log" | Where-Object { $_ -match '\bERROR\b|panicked|_window_failed"' })
    Say "areka end=$how exit=$($p.ExitCode) error_lines=$($bad.Count)"
    $bad | Select-Object -First 5 | ForEach-Object { Say "  areka: $_" }
}
function Test-Alive($Run) { if ($Run.P.HasExited) { throw "areka ended by itself, exit=$($Run.P.ExitCode)" } }

function Open-Window($Run) {
    $event_ = @{ settings = 'reactor_settings_window_raised'; readme = 'reactor_text_window_raised' }[$Run.Kind]
    # The trial asks for the window twice, 10 s apart. The second one brings it to the front, so wait it out.
    $null = Wait-For $event_ 60 { Test-Alive $Run; Select-String -Quiet -SimpleMatch "event=`"$event_`"" "$($Run.Dir)\stdout.log" }
    foreach ($w in [D]::Windows($Run.P.Id)) { if ($w.Visible -and $w.Kind -eq 'info') { [D]::Close($Run.P.Id, $w.H) } }
    $w = Wait-For "$($Run.Kind) window" 10 { [D]::Windows($Run.P.Id) | Where-Object { $_.Visible -and $_.Kind -eq $Run.Kind } | Select-Object -First 1 }
    $Run.H = $w.H
    $work = @([D]::Monitors() | Where-Object Primary)[0].Work
    [D]::Move($Run.P.Id, $Run.H, $work[0] + 1400, $work[1] + 150)
    Start-Sleep -Milliseconds 1500
    $Run.P.Refresh()
    $dirs = @($Run.P.Modules | ForEach-Object { [regex]::Match($_.FileName, '[^\\]*WindowsAppRuntime[^\\]*(?=\\)').Value } | Where-Object { $_ } | Sort-Object -Unique)
    Say "runtime=$($dirs -join ',')"
    $w = [D]::Read($Run.H)
    Say "window kind=$($Run.Kind) rect=$($w.Rect -join ',') dpi=$($w.Dpi)"
}
function Set-Front($Run) {
    if ([D]::IsForeground($Run.P.Id, $Run.H)) { return $false }
    $w = [D]::Read($Run.H)
    $y = $w.Rect[1] + [int](16 * $w.Dpi / 96)
    $x = [int](($w.Rect[0] + $w.Rect[2]) / 2) # the empty middle of the title bar
    [D]::Click($Run.P.Id, $Run.H, $x, $y)
    if (-not [D]::IsForeground($Run.P.Id, $Run.H)) { throw 'the window did not come to the front' }
    $true
}

# The types are needed: a label can carry the same name as its part.
function Get-Named($Run, [string]$Name, [string[]]$Types) {
    $c = [System.Windows.Automation.PropertyCondition]::new($A::NameProperty, $Name)
    Wait-For "element $Name" 10 {
        $A::FromHandle($Run.H).FindAll('Descendants', $c) | Where-Object { ($_.Current.ControlType.ProgrammaticName -replace '^ControlType\.') -in $Types } | Select-Object -First 1
    }
}
function Get-Box($Run, [string]$Box) { Get-Named $Run $Boxes[$Box].Name 'ComboBox' }
function Get-Rect($E) { $r = $E.Current.BoundingRectangle; if ($r.IsEmpty) { throw 'an element has no rectangle' }; @([int]$r.X, [int]$r.Y, [int]$r.Width, [int]$r.Height) }
function Get-State($E) { "$($E.GetCurrentPattern($Expand).Current.ExpandCollapseState)" }
function Close-List($E) {
    if ((Get-State $E) -ne 'Collapsed') { $E.GetCurrentPattern($Expand).Collapse() }
    $null = Wait-For 'the list to close' 5 { (Get-State $E) -eq 'Collapsed' }
}
function Get-Choice($E) {
    $p = $null
    if ($E.TryGetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern, [ref]$p)) { $s = @($p.Current.GetSelection()); if ($s.Count) { return $s[0].Current.Name } }
    if ($E.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { return $p.Current.Value }
    '?'
}
# Moves in small steps, so that every window frame on the way is really crossed. Returns the shapes seen on the way.
function Move-Slowly([int]$X0, [int]$Y0, [int]$X1, [int]$Y1) {
    [D]::Step($X0, $Y0)
    $n = [int][Math]::Ceiling([Math]::Max([Math]::Abs($X1 - $X0), [Math]::Abs($Y1 - $Y0)) / 8)
    $seen = [Collections.Generic.List[string]]::new()
    for ($i = 1; $i -le $n; $i++) {
        [D]::Step($X0 + [int](($X1 - $X0) * $i / $n), $Y0 + [int](($Y1 - $Y0) * $i / $n))
        Start-Sleep -Milliseconds 3
        $s = [Cur]::Now(); if (-not $seen.Contains($s)) { $seen.Add($s) }
    }
    $seen -join '/'
}

function Measure-List($Run, [string]$Box, [int]$Wanted, [bool]$StopOnSeen, [string]$Label) {
    $counted = 0; $seen = 0; $rejected = 0; $rejectedSeen = 0; $attempt = 0; $gaveUp = '-'
    while ($counted -lt $Wanted) {
        # One round takes about 6 s; leave time to close areka.
        if ($Clock.Elapsed.TotalSeconds -gt $LimitS - 25) { $gaveUp = 'time'; break }
        if ($rejected -ge 5 + $Wanted) { $gaveUp = 'too_many_rejects'; break }
        $attempt++
        Test-Alive $Run
        $e = Get-Box $Run $Box
        Close-List $e
        $null = Set-Front $Run
        $r = Get-Rect $e
        $x = $r[0] + [int]($r[2] / 2); $y = $r[1] + [int]($r[3] / 2)
        $path = '-'; $n0 = Get-Entered $Run
        if ($counted % 2 -eq 0) { $enter = 'outside'; $path = Move-Slowly ([D]::Read($Run.H).Rect[0] - 80) $y $x $y }
        elseif ([D]::At($x, $y)) { $enter = 'stay' }
        else { $enter = 'moved'; [D]::Step($x, $y); Start-Sleep -Milliseconds 500 }
        Start-Sleep -Milliseconds 300; $hover = (Get-Entered $Run) - $n0
        [Cur]::Start($Run.H, 1600)
        try {
            Start-Sleep -Milliseconds 200
            [Cur]::Mark()
            [D]::Press($Run.P.Id, $Run.H, $x, $y)
            $samples = [Cur]::Finish()
        } finally { [Cur]::Stop() }
        $v = [Cur]::Judge($samples)
        if ($v.Kind -eq 'REJECT') { $rejected++; if ($v.Seen) { $rejectedSeen++ }; $no = '-' }
        else { $counted++; if ($v.Seen) { $seen++ }; $no = $counted }
        Say ("round=$no try=$attempt list=$Box enter=$enter verdict=$($v.Kind) reason=$($v.Reason) nonarrow=$($v.Segments) nonarrow_ms=$(Format-Ms $v.NonArrowMs)" +
            " max_gap_ms=$(Format-Ms $v.MaxGapMs) list_at_ms=$(Format-Ms $v.PopupMs) samples=$($v.Samples) entered_before_press=$hover path=$path t_s=$([int]$Clock.Elapsed.TotalSeconds)")
        Close-List $e
        Start-Sleep -Milliseconds 800
        if ($v.Kind -eq 'SEEN' -and $StopOnSeen) { $gaveUp = 'seen'; break }
    }
    Say "result step=$Label list=$Box exe=$Exe trial=$Trial wanted=$Wanted counted=$counted seen=$seen rejected=$rejected rejected_with_nonarrow=$rejectedSeen stopped=$gaveUp"
    if ($gaveUp -in 'time', 'too_many_rejects') { $script:Failed = $true }
    $gaveUp -ne 'seen'
}

function Get-Items($Run, $E) {
    $c = [System.Windows.Automation.PropertyCondition]::new($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)
    Wait-For 'the list items' 5 {
        $i = @($E.FindAll('Descendants', $c)); if ($i.Count) { return , $i }
        $own = [System.Windows.Automation.PropertyCondition]::new($A::ProcessIdProperty, $Run.P.Id)
        foreach ($w in $A::RootElement.FindAll('Children', $own)) { $i = @($w.FindAll('Descendants', $c)); if ($i.Count) { return , $i } }
    }
}
function Test-Selected($Item) { $Item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected }
# One of: mouse or keys, and Esc or picking the neighbour of the selected item.
function Test-Box($Run, [string]$Box, [string]$How, [string]$Act) {
    $null = Set-Front $Run
    $e = Get-Box $Run $Box
    Close-List $e
    $before = Get-Choice $e
    if ($How -eq 'mouse') { $r = Get-Rect $e; [D]::Click($Run.P.Id, $Run.H, $r[0] + [int]($r[2] / 2), $r[1] + [int]($r[3] / 2)) }
    else { $e.SetFocus(); Start-Sleep -Milliseconds 200; [D]::KeyPress($Run.P.Id, $Run.H, 0x73, $false) } # F4
    Start-Sleep -Milliseconds 700
    $opened = Get-State $e
    $picked = '-'
    if ($opened -ne 'Expanded') { Say "check list=$Box how=$How act=$Act opened=$opened"; $script:Failed = $true; return }
    if ($Act -eq 'esc') { [D]::Esc($Run.P.Id, $Run.H) } # only with the list open: on the bare window Esc closes it
    else {
        $items = @(Get-Items $Run $e)
        $at = [Array]::FindIndex([object[]]$items, [Predicate[object]] { param($i) Test-Selected $i })
        $down = $at + 1 -lt $items.Count
        $picked = $items[$(if ($down) { $at + 1 } else { $at - 1 })]
        if ($How -eq 'mouse') { $q = Get-Rect $picked; $picked = $picked.Current.Name; [D]::Click($Run.P.Id, $Run.H, $q[0] + [int]($q[2] / 2), $q[1] + [int]($q[3] / 2)) }
        else { $picked = $picked.Current.Name; [D]::KeyPress($Run.P.Id, $Run.H, $(if ($down) { 0x28 } else { 0x26 }), $true); Start-Sleep -Milliseconds 200; [D]::KeyPress($Run.P.Id, $Run.H, 0x0D, $false) }
    }
    Start-Sleep -Milliseconds 1000
    $alive = [D]::IsWindow($Run.H)
    if ($alive) { $e = Get-Box $Run $Box; $after = Get-Choice $e; $closed = Get-State $e } else { $after = '?'; $closed = '?' }
    Say "check list=$Box how=$How act=$Act opened=$opened closed=$closed picked=$picked before=$before after=$after window=$(if ($alive) { 'alive' } else { 'gone' })"
}
function Get-Entered($Run) { @(Select-String -SimpleMatch 'reactor_list_cursor_entered' "$($Run.Dir)\stdout.log").Count }
function Test-NumberField($Run) {
    $null = Set-Front $Run
    $r = Get-Rect (Get-Box $Run 'scale'); $x = $r[0] + [int]($r[2] / 2); $y = $r[1] + [int]($r[3] / 2)
    $n0 = Get-Entered $Run
    $on = Move-Slowly ([D]::Read($Run.H).Rect[0] - 80) $y $x $y
    Start-Sleep -Milliseconds 1000
    $n1 = Get-Entered $Run
    Say "check number_field entered_rows_before_move=$($n1 - $n0) on_box_after_wait=$([Cur]::Now())"
    if ($Trial -eq '1' -and $n1 -le $n0) { throw 'candidate 1 did not run before the move to the field' }
    # The field is on the other page; changing it without the mouse keeps the way box -> field.
    $page = Get-Named $Run '詳しい設定' 'ListItem', 'TabItem'
    $page.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    $field = Get-Named $Run '動く絵のコマ数の上限' 'Spinner', 'Edit'
    Start-Sleep -Milliseconds 800
    $q = Get-Rect $field; $fx = $q[0] + [int]($q[2] / 6); $fy = $q[1] + [int]($q[3] / 2)
    $path = Move-Slowly $x $y $fx $fy
    [Cur]::Start($Run.H, 600); try { [Cur]::Mark(); $s = [Cur]::Finish() } finally { [Cur]::Stop() }
    $shapes = @($s | ForEach-Object { if ($_.Showing) { $_.Shape } else { 'HIDDEN' } } | Select-Object -Unique) -join '/'
    $u = $A::FromPoint([System.Windows.Point]::new($fx, $fy))
    Say "check number_field enabled=$($field.Current.IsEnabled) under=$($u.Current.ControlType.ProgrammaticName)/$($u.Current.ClassName)/$($u.Current.Name) under_enabled=$($u.Current.IsEnabled) at=$fx,$fy"
    # Small moves inside the text part, then after a click into it.
    $in = Move-Slowly $fx $fy ($fx + 24) $fy; Start-Sleep -Milliseconds 300; $rest = [Cur]::Now()
    [D]::Click($Run.P.Id, $Run.H, $fx, $fy); Start-Sleep -Milliseconds 300; $clicked = Move-Slowly $fx $fy ($fx + 24) $fy
    Say "check number_field inside=$in rest=$rest after_click=$clicked last=$([Cur]::Now())"
    Say "check number_field shapes=$shapes last=$([Cur]::Now()) rect=$($q -join ',') on_box=$on path=$path"
}
function Test-Boxes($Run, [string]$Box) {
    $w = [D]::Read($Run.H).Rect; $r = Get-Rect (Get-Box $Run $Box)
    Say "check list=$Box rect_xywh=$($r -join ',') in_window=$($r[0] - $w[0]),$($r[1] - $w[1])"
    foreach ($how in 'mouse', 'keys') { foreach ($act in 'esc', 'pick') { Test-Box $Run $Box $how $act } }
    if ($Box -eq 'scale') { Test-NumberField $Run }
    Get-Content "$($Run.Dir)\stdout.log" | Select-String -SimpleMatch 'event="setting_changed"' | ForEach-Object { Say "check log $($_.Line -replace '^.*event="setting_changed"', 'setting_changed')" }
}

function Invoke-WithAreka([string]$Kind, [scriptblock]$Do) {
    $Run = Start-Areka $Kind
    try { Open-Window $Run; & $Do $Run }
    finally { [Cur]::Stop(); Stop-Areka $Run }
}

function Test-Self {
    $bad = 0
    function New-Samples([scriptblock]$Edit) {
        $a = for ($t = -200; $t -le 1600; $t += 2) { $s = [S]::new(); $s.T = $t; $s.Shape = 'ARROW'; $s.Showing = $true; $s.Front = $true; $s.Popup = $t -ge 80; . $Edit; $s }
        [S[]]$a
    }
    $gap = { if ($t -gt 300) { $s.T = $t + 4 } }
    $wait = { if ($t -ge 100 -and $t -lt 114) { $s.Shape = 'WAIT' } }
    $cases = @(
        @('clear', {}, 'CLEAR', '-', 'none'),
        @('seen', $wait, 'SEEN', '-', 'WAIT@100+14'),
        @('seen_to_end', { if ($t -ge 100) { $s.Shape = 'WAIT' } }, 'SEEN', '-', 'WAIT@100+1500+'),
        @('seen_twice', { . $wait; if ($t -ge 140 -and $t -lt 150) { $s.Shape = 'SIZEWE' } }, 'SEEN', '-', 'WAIT@100+14,SIZEWE@140+10'),
        @('gap', $gap, 'REJECT', 'gap_over_5ms', 'none'),
        @('gap_but_seen', { . $gap; . $wait }, 'SEEN', '-', 'WAIT@100+14'),
        @('no_list', { $s.Popup = $false }, 'REJECT', 'no_list_under_cursor', 'none'),
        @('list_only_before', { $s.Popup = $t -lt -100 }, 'REJECT', 'no_list_under_cursor', 'none'),
        @('not_front', { if ($t -gt 1000) { $s.Front = $false } }, 'REJECT', 'window_not_front', 'none'),
        @('hidden', { if ($t -eq 500) { $s.Showing = $false } }, 'REJECT', 'cursor_hidden', 'none'),
        @('rejected_with_shape', { . $wait; if ($t -gt 1000) { $s.Front = $false } }, 'REJECT', 'window_not_front', 'WAIT@100+14')
    )
    foreach ($c in $cases) {
        $v = [Cur]::Judge((New-Samples $c[1]))
        $ok = $v.Kind -eq $c[2] -and $v.Reason -eq $c[3] -and $v.Segments -eq $c[4]
        if (-not $ok) { $bad++ }
        Say "$(if ($ok) { 'ok' } else { 'FAIL' }) judge $($c[0]): $($v.Kind) $($v.Reason) $($v.Segments) max_gap_ms=$(Format-Ms $v.MaxGapMs)"
    }
    $over = 0
    foreach ($i in 1..5) {
        [Cur]::Start([IntPtr]::Zero, 1800); try { Start-Sleep -Milliseconds 200; [Cur]::Mark(); $s = [Cur]::Finish() } finally { [Cur]::Stop() }
        $v = [Cur]::Judge($s); $span = $s[-1].T - $s[0].T
        if ($v.MaxGapMs -gt 5) { $over++ }
        Say "reader run=$i samples=$($v.Samples) span_ms=$(Format-Ms $span) mean_ms=$(($span / ($v.Samples - 1)).ToString('0.00')) max_gap_ms=$(Format-Ms $v.MaxGapMs) shape=$([Cur]::Now())"
    }
    if ($over -gt 2) { $bad++; Say "FAIL reader: $over of 5 runs were over 5 ms" }
    Say "selftest failed=$bad"
    if ($bad) { $script:Failed = $true }
}

$Failed = $false
try {
    if ($Steps -contains 'selftest') { Test-Self }
    else {
        Say "start steps=$($Steps -join ',') exe=$Exe trial=$Trial $(Get-Content "$PSScriptRoot\exe\$Exe\stage.txt") sha256_now=$((Get-FileHash "$PSScriptRoot\exe\$Exe\areka.exe").Hash.Substring(0, 8)) at=$(Get-Date -Format s)"
        foreach ($s in $Steps) {
            if ($s -eq 'field') { Invoke-WithAreka 'settings' { param($Run) Test-NumberField $Run }; continue }
            if ($s -eq 'check') {
                foreach ($box in 'scale', 'zoom') {
                    if ($Window -in 'both', $Boxes[$box].Window) { Invoke-WithAreka $Boxes[$box].Window { param($Run) Test-Boxes $Run $box } }
                }
                continue
            }
            $box = $s -eq 'smoke' ? 'scale' : $s
            $n = $s -eq 'smoke' ? 1 : $Rounds -gt 0 ? $Rounds : $Trial -eq '0' ? 5 : 10
            $go = Invoke-WithAreka $Boxes[$box].Window { param($Run) Measure-List $Run $box $n ($Trial -ne '0') $s }
            if ($go -contains $false) { break }
        }
    }
} catch { Say "FAIL $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber)"; $Failed = $true }
Say "end failed=$Failed took_s=$([int]$Clock.Elapsed.TotalSeconds) log=$RunDir\result.log"
exit [int]$Failed
