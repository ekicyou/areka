#Requires -Version 7.0
<#
================================================================================
invoke-perf-run.procs.ps1 — 相手のプロセスと WorkingSet の採取（procs.csv）・走りの前の確かめ・条件の欄

読み込み用。invoke-perf-run.ps1 が perf-tool-base.ps1 の後で
    . (Join-Path $PSScriptRoot 'invoke-perf-run.procs.ps1')
として読み込む。単独で回しても何もしない。頼ってよいのは perf-tool-base.ps1 の関数だけ。

procs.csv は cpu.csv と同じ Get-Counter の呼び出しの結果から書く（同じ瞬間・同じ 1 コア換算）。
SSP のゴーストと面は SSTP の EXECUTE（GetProperty）を 127.0.0.1:9801 へ送って読む。
  - 起動中のゴーストは activeghostlist.count と activeghostlist.index(<i>).path で引く
    （この SSP は素の activeghostlist に 204 を返す。index で引けばゴーストの名前を送らずに済む）。
  - 相手のゴーストの名前と面は、確かめで選んだゴーストの位置 i の activeghostlist.index(<i>).name と
    .scope(0).surface.num で読む。currentghost は前に居るゴーストで、ほかのゴーストが並ぶと相手と違う。
  - 答えは Charset の見出しが無ければ送った Charset（UTF-8）で読む。
================================================================================
#>

$PROCS_CSV_HEADER    = 'timestamp,process,pid,cpu_percent_1core,working_set_bytes,private_bytes,gpu_dedicated_bytes,gpu_shared_bytes,surface'
$PROCS_NAME_PATTERN  = '^[A-Za-z0-9_-]+$'
$SSTP_HOST           = '127.0.0.1'
$SSTP_PORT           = 9801
$SSTP_TIMEOUT_MS     = 3000
$SSTP_SENDER         = 'areka-perf'
$COUNTER_GPU_SET     = 'GPU Process Memory'
$COUNTER_MACHINE_CPU = '\Processor(_Total)\% Processor Time'
$HELPER_INSTANCE_PREFIX = 'areka-shiori-host'

# 新しい引数の検査（純関数）。戻り: 正規化した相手の名前の並び・ゴースト・面。読めなければ Error に理由
function Test-CompanionArgs {
    param([string[]]$Companions, [string]$CompanionGhost, [string]$CompanionSurface)
    $names = @(@($Companions) | Where-Object { $null -ne $_ } | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() })
    $r = [pscustomobject]@{ Names = $names; Ghost = $CompanionGhost; Surface = $null; Error = '' }
    if ($names.Count -eq 0) {
        if ($CompanionGhost -or $CompanionSurface) { $r.Error = '-CompanionGhost and -CompanionSurface need -Companions.' }
        return $r
    }
    foreach ($n in $names) {
        if ($n -notmatch $PROCS_NAME_PATTERN) { $r.Error = "invalid -Companions name (got: '$(ConvertTo-PrintableAscii $n)'). Use only A-Z a-z 0-9 _ - (a process name without .exe)."; return $r }
    }
    if (@($names | Select-Object -Unique).Count -ne $names.Count) { $r.Error = "-Companions has the same name twice."; return $r }
    if ($CompanionGhost -and $CompanionGhost -notmatch $PROCS_NAME_PATTERN) {
        $r.Error = 'invalid -CompanionGhost (not A-Z a-z 0-9 _ -). Pass the folder name under the SSP ghost folder (e.g. emo2), not the ghost name.'
        return $r
    }
    if ($CompanionSurface) {
        $num = 0
        if ($CompanionSurface -notmatch '^[0-9]+$' -or -not [int]::TryParse($CompanionSurface, [ref]$num)) {
            $r.Error = "invalid -CompanionSurface (got: '$(ConvertTo-PrintableAscii $CompanionSurface)'). Use an integer 0 or more."
            return $r
        }
        $r.Surface = $num
    }
    return $r
}

# 端末へ出す文を印字できる ASCII の 1 行にする（純関数）。地域語の例外文や利用者の入力が混ざる
function ConvertTo-PrintableAscii {
    param([string]$Text)
    return (($Text -replace '\s*\r?\n\s*', ' ') -replace '[^\x20-\x7E]', '?')
}

# 相手の確かめが通らなかったときの failed: の理由（純関数）
function Format-CompanionFailure {
    param([object]$Precheck)
    return "companion check failed: reason=$($Precheck.Reason) $(ConvertTo-PrintableAscii $Precheck.Message) areka was not started."
}

# パスの末尾のフォルダ名（末尾の \ と / を落とす）
function Get-PathLeafName {
    param([string]$Path)
    return Split-Path -Leaf ($Path.TrimEnd('\', '/'))
}

# SSTP の答えのバイト列から値を取る（純関数）。200 は値（本文の最初の行）、204 は $null、ほかは投げる
function ConvertFrom-SstpResponse {
    param([byte[]]$Bytes, [string]$Charset = 'UTF-8')
    $head = [System.Text.Encoding]::ASCII.GetString($Bytes)
    $m = [regex]::Match($head, '(?im)^Charset:\s*([^\r\n]+)')
    if ($m.Success) { $Charset = $m.Groups[1].Value.Trim() }
    [System.Text.Encoding]::RegisterProvider([System.Text.CodePagesEncodingProvider]::Instance)
    $text = [System.Text.Encoding]::GetEncoding($Charset).GetString($Bytes).TrimEnd([char]0)
    $status = [regex]::Match($text, '^SSTP/\d\.\d (\d{3})')
    if (-not $status.Success) { throw "not an SSTP answer: $(($text -split "`r?`n")[0])" }
    $code = [int]$status.Groups[1].Value
    if ($code -eq 204) { return $null }
    if ($code -ne 200) { throw "SSTP answered $(($text -split "`r?`n")[0])" }
    $body = $text -split "`r`n`r`n", 2
    if ($body.Count -lt 2) { return '' }
    return ($body[1] -split "`r`n", 2)[0]
}

# SSTP の GetProperty を 1 回送る。届かなければ投げる
function Invoke-SstpGetProperty {
    param([Parameter(Mandatory)][string]$Property, [int]$Port = $SSTP_PORT)
    $client = [System.Net.Sockets.TcpClient]::new()
    try {
        if (-not $client.ConnectAsync($SSTP_HOST, $Port).Wait($SSTP_TIMEOUT_MS)) { throw "SSTP ${SSTP_HOST}:$Port did not accept within $SSTP_TIMEOUT_MS ms" }
        $stream = $client.GetStream()
        $stream.ReadTimeout = $SSTP_TIMEOUT_MS
        $stream.WriteTimeout = $SSTP_TIMEOUT_MS
        $req = "EXECUTE SSTP/1.1`r`nCharset: UTF-8`r`nSender: $SSTP_SENDER`r`nCommand: GetProperty[$Property]`r`n`r`n"
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($req)
        $stream.Write($bytes, 0, $bytes.Length)
        $ms = [System.IO.MemoryStream]::new()
        $stream.CopyTo($ms)
        return ConvertFrom-SstpResponse -Bytes $ms.ToArray()
    } finally {
        $client.Dispose()
    }
}

# 確かめで選んだゴースト（-CompanionGhost が無ければ前に居るゴースト）の汎用プロパティ。読めなければ投げる
function Invoke-CompanionGhostProperty {
    param($Precheck, [string]$Property)
    if (-not $Precheck.GhostPath) { return Invoke-SstpGetProperty -Property "currentghost.$Property" }
    $i = $Precheck.GhostIndex
    if ((Invoke-SstpGetProperty -Property "activeghostlist.index($i).path") -ne $Precheck.GhostPath) {
        throw "ghost list changed: index $i is no longer $(Get-PathLeafName $Precheck.GhostPath)"
    }
    return Invoke-SstpGetProperty -Property "activeghostlist.index($i).$Property"
}

# 読めなければ '(unavailable: <理由>)'（記録用・走りは止めない）
function Get-SstpValueOrNote {
    param($Precheck, [string]$Property)
    try {
        $v = Invoke-CompanionGhostProperty -Precheck $Precheck -Property $Property
        if ($null -eq $v) { return '(unavailable: 204 No Content)' }
        return $v
    } catch { return "(unavailable: $($_.Exception.Message -replace '\s*\r?\n\s*', ' '))" }
}

# SSP の起動中のゴーストのフォルダ（path）の並び（位置は activeghostlist.index の i）。読めなければ投げる
function Get-SspActiveGhostPaths {
    $count = 0
    $raw = Invoke-SstpGetProperty -Property 'activeghostlist.count'
    if (-not [int]::TryParse([string]$raw, [ref]$count)) { throw "activeghostlist.count is not a number: '$raw'" }
    $paths = @()
    for ($i = 0; $i -lt $count; $i++) {
        $paths += [string](Invoke-SstpGetProperty -Property "activeghostlist.index($i).path")
    }
    return $paths
}

# 起動中のゴーストのフォルダから、末尾のフォルダ名が求めたものを選ぶ（純関数・無ければ $null）
function Select-CompanionGhostPath {
    param([string[]]$ActivePaths, [string]$Ghost)
    foreach ($p in @($ActivePaths)) {
        if ($p -and (Get-PathLeafName $p) -ieq $Ghost) { return $p }
    }
    return $null
}

function Get-FileSha256OrNull {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

# 走りの前の確かめ。戻り: Reason（'ok' か理由の語）・Message・相手ごとの pid／path／version・SSP のゴーストのフォルダ・両方の pasta.dll の sha256
function Invoke-CompanionPrecheck {
    param([string[]]$Names, [string]$Ghost, [string]$ArekaGhostRoot)
    $r = [pscustomobject]@{ Reason = 'ok'; Message = ''; Pids = [ordered]@{}; Paths = [ordered]@{}; Versions = [ordered]@{}
                            GhostPath = ''; GhostIndex = -1; ArekaDll = $null; SspDll = $null }
    foreach ($n in $Names) {
        $procs = @(Get-Process -Name $n -ErrorAction Ignore)
        if ($procs.Count -eq 0) { $r.Reason = 'companion_absent'; $r.Message = "no process named $n is running."; return $r }
        if ($procs.Count -gt 1) { $r.Reason = 'companion_ambiguous'; $r.Message = "$($procs.Count) processes named $n are running (pids $(($procs.Id) -join ','))."; return $r }
        $r.Pids[$n] = $procs[0].Id
        $r.Paths[$n] = if ($procs[0].Path) { $procs[0].Path } else { '-' }
        $r.Versions[$n] = if ($procs[0].FileVersion) { $procs[0].FileVersion.Trim() } else { '-' }
    }
    if (-not $Ghost) { return $r }
    try { $active = @(Get-SspActiveGhostPaths) }
    catch { $r.Reason = 'companion_ghost_mismatch'; $r.Message = "cannot read the running ghosts over SSTP: $($_.Exception.Message)"; return $r }
    $r.GhostPath = Select-CompanionGhostPath -ActivePaths $active -Ghost $Ghost
    if (-not $r.GhostPath) {
        $r.Reason = 'companion_ghost_mismatch'
        $r.Message = "no running ghost has the folder name $Ghost (running: $((@($active) | ForEach-Object { Get-PathLeafName $_ }) -join ','))."
        return $r
    }
    $r.GhostIndex = [array]::IndexOf($active, $r.GhostPath)
    $rel = Join-Path 'ghost' (Join-Path 'master' 'pasta.dll')
    $r.ArekaDll = Get-FileSha256OrNull (Join-Path $ArekaGhostRoot $rel)
    $r.SspDll = Get-FileSha256OrNull (Join-Path $r.GhostPath $rel)
    if (-not $r.ArekaDll -or $r.ArekaDll -ne $r.SspDll) {
        $r.Reason = 'sample_version_mismatch'
        $r.Message = "pasta.dll differs (areka $(if ($r.ArekaDll) { $r.ArekaDll } else { 'missing' }), companion $(if ($r.SspDll) { $r.SspDll } else { 'missing' }))."
    }
    return $r
}

# Get-Counter に足すパス（areka の 2 本は呼び手が先頭に置く）
function Get-ProcsCounterPaths {
    param([string]$ArekaFilter, [string[]]$Names, [bool]$Gpu)
    $paths = @('Working Set', 'Private Bytes', 'Creating Process ID' | ForEach-Object { "\Process($ArekaFilter)\$_" })
    foreach ($n in $Names) {
        $paths += @('ID Process', '% Processor Time', 'Working Set', 'Private Bytes' | ForEach-Object { "\Process($n*)\$_" })
    }
    $paths += $COUNTER_MACHINE_CPU
    if ($Gpu) { $paths += @("\$COUNTER_GPU_SET(*)\Dedicated Usage", "\$COUNTER_GPU_SET(*)\Shared Usage") }
    return $paths
}

# 有効な標本だけを残す（純関数）。Status は PDH_CSTATUS_VALID_DATA(0) と NEW_DATA(1) が有効、Status の無い標本も残す
function Select-ValidCounterSamples {
    param([object[]]$Samples)
    return @(@($Samples) | Where-Object { $_ -and (-not $_.PSObject.Properties['Status'] -or [uint32]$_.Status -le 1) })
}

# カウンタの結果を読む（純関数）。Proc: パスの頭（枝番つき）→ 値の表、Gpu: pid → ded/shr の和、MachineCpu
function Read-ProcsSamples {
    param([object[]]$Samples)
    $out = [pscustomobject]@{ Proc = @{}; Gpu = @{}; MachineCpu = $null }
    foreach ($s in @($Samples)) {
        $path = ([string]$s.Path).ToLowerInvariant()
        $cut = $path.LastIndexOf('\')
        if ($cut -lt 0) { continue }
        $key = $path.Substring(0, $cut)
        $counter = $path.Substring($cut + 1)
        if ($key -like '*\processor(_total)') { $out.MachineCpu = [double]$s.CookedValue; continue }
        $gm = [regex]::Match($key, '\\gpu process memory\(pid_(\d+)_')
        if ($gm.Success) {
            $gpid = [int]$gm.Groups[1].Value
            if (-not $out.Gpu.ContainsKey($gpid)) { $out.Gpu[$gpid] = @{ 'dedicated usage' = 0.0; 'shared usage' = 0.0 } }
            if ($out.Gpu[$gpid].ContainsKey($counter)) { $out.Gpu[$gpid][$counter] += [double]$s.CookedValue }
            continue
        }
        if (-not $out.Proc.ContainsKey($key)) { $out.Proc[$key] = @{} }
        $out.Proc[$key][$counter] = [double]$s.CookedValue
    }
    return $out
}

function Find-ProcsEntry {
    param($Parsed, [int]$ProcessId)
    foreach ($kv in $Parsed.Proc.GetEnumerator()) {
        if ($kv.Value.ContainsKey('id process') -and [int]$kv.Value['id process'] -eq $ProcessId) { return $kv }
    }
    return $null
}

# procs.csv の行を組む（純関数）。CompanionPids の値が 0 か、その pid が結果に無い相手は欄を空にした行
function Format-ProcsLines {
    param($Parsed, [string]$Stamp, [int]$ArekaPid, [System.Collections.IDictionary]$CompanionPids, [string]$Surface = '')
    $inv = [Globalization.CultureInfo]::InvariantCulture
    $row = {
        param([string]$Name, $Entry, [string]$Surf)
        $v = $Entry.Value
        $procId = [int]$v['id process']
        $gpu = if ($Parsed.Gpu.ContainsKey($procId)) { $Parsed.Gpu[$procId] } else { @{ 'dedicated usage' = 0.0; 'shared usage' = 0.0 } }
        $cpu = if ($v.ContainsKey('% processor time')) { ([double]$v['% processor time']).ToString('F2', $inv) } else { '' }
        $ws = if ($v.ContainsKey('working set')) { [long]$v['working set'] } else { '' }
        $pb = if ($v.ContainsKey('private bytes')) { [long]$v['private bytes'] } else { '' }
        '{0},{1},{2},{3},{4},{5},{6},{7},{8}' -f $Stamp, $Name, $procId, $cpu, $ws, $pb, [long]$gpu['dedicated usage'], [long]$gpu['shared usage'], $Surf
    }
    $lines = @()
    $areka = Find-ProcsEntry -Parsed $Parsed -ProcessId $ArekaPid
    if ($areka) {
        $lines += & $row 'areka' $areka ''
        foreach ($kv in $Parsed.Proc.GetEnumerator()) {
            if ($kv.Value.ContainsKey('creating process id') -and [int]$kv.Value['creating process id'] -eq $ArekaPid -and
                $kv.Key -ne $areka.Key -and ($kv.Key -split '\\')[-1] -like "process($HELPER_INSTANCE_PREFIX*") {
                $lines += & $row 'helper' $kv ''
            }
        }
    }
    foreach ($n in @($CompanionPids.Keys)) {
        $entry = if ($CompanionPids[$n]) { Find-ProcsEntry -Parsed $Parsed -ProcessId $CompanionPids[$n] } else { $null }
        if ($entry) { $lines += & $row $n $entry $Surface }
        else { $lines += "$Stamp,$n,,,,,,," }
    }
    return $lines
}

# 採取の状態（走りの前の確かめの後に作る）
function New-ProcsState {
    param([string]$CsvPath, $Precheck, $SurfaceNum)
    return [pscustomobject]@{ CsvPath = $CsvPath; Pids = $Precheck.Pids; Precheck = $Precheck; ReadSurface = ($null -ne $SurfaceNum)
                              MachineCpu = [System.Collections.Generic.List[double]]::new(); LostAt = '' }
}

# 1 回の採取の後に procs.csv へ行を足す。相手が消えたら以後その欄を空にし、最初に消えた時刻を残す
function Add-ProcsRows {
    param($State, [object[]]$Samples, [int]$ArekaPid, [string]$Stamp,
          [scriptblock]$IsAlive = { param($id) [bool](Get-Process -Id $id -ErrorAction Ignore) })
    $parsed = Read-ProcsSamples -Samples $Samples
    if ($null -ne $parsed.MachineCpu) { $State.MachineCpu.Add($parsed.MachineCpu) }
    foreach ($n in @($State.Pids.Keys)) {
        # 無効な状態の標本は落とすので、行が 1 回抜けただけでは消えたと決めない
        if ($State.Pids[$n] -and -not (Find-ProcsEntry -Parsed $parsed -ProcessId $State.Pids[$n]) -and -not (& $IsAlive $State.Pids[$n])) {
            $State.Pids[$n] = 0
            if (-not $State.LostAt) { $State.LostAt = $Stamp }
        }
    }
    $surface = ''
    if ($State.ReadSurface) {
        try { $surface = [string](Invoke-CompanionGhostProperty -Precheck $State.Precheck -Property 'scope(0).surface.num') } catch { $surface = '' }
    }
    Add-Content -LiteralPath $State.CsvPath -Value (Format-ProcsLines -Parsed $parsed -Stamp $Stamp -ArekaPid $ArekaPid -CompanionPids $State.Pids -Surface $surface) -Encoding utf8
}

# 合成の色空間（descript.txt の areka.compose・無い／読めない値は U8。crates/areka-emo-present/src/compose_mode.rs と同じ読み）
function Get-ComposeModeFact {
    param([string]$GhostRoot)
    $path = Join-Path $GhostRoot (Join-Path 'ghost' (Join-Path 'master' 'descript.txt'))
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { return 'U8' }
    foreach ($line in [System.IO.File]::ReadAllLines($path, [System.Text.Encoding]::Latin1)) {
        $m = [regex]::Match($line, '^\s*areka\.compose\s*,(.*)$')
        if ($m.Success) { return $(if ($m.Groups[1].Value.Trim() -ieq 'f16') { 'F16' } else { 'U8' }) }
    }
    return 'U8'
}

# 検体: 同梱の書庫（vendors/sample_ghost/<名前>.nar）があればその sha256 と最後のコミット、無ければゴーストの根の git の HEAD
function Get-SampleFacts {
    param([string]$GhostRoot, [string]$RepoRoot)
    $name = Get-PathLeafName $GhostRoot
    $facts = [ordered]@{ 'sample_name' = $name; 'sample_sha256' = '-'; 'sample_commit' = '-' }
    $git = Get-Command git -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    $nar = Join-Path $RepoRoot (Join-Path 'vendors' (Join-Path 'sample_ghost' "$name.nar"))
    if (Test-Path -LiteralPath $nar -PathType Leaf) {
        $facts['sample_name'] = "$name.nar"
        $facts['sample_sha256'] = Get-FileSha256OrNull $nar
        if ($git) {
            $r = Invoke-Child -Exe $git.Source -Arguments @('-C', $RepoRoot, 'log', '-1', '--format=%H', '--', $nar) -Quiet
            if ($r.Code -eq 0 -and ($r.Out -join '').Trim()) { $facts['sample_commit'] = ($r.Out -join '').Trim() }
        }
    } elseif ($git) {
        $r = Invoke-Child -Exe $git.Source -Arguments @('-C', $GhostRoot, 'rev-parse', 'HEAD') -Quiet
        if ($r.Code -eq 0) { $facts['sample_commit'] = ($r.Out -join '').Trim() }
    }
    return $facts
}

# [conditions] の欄（走りの前に作り、走りの後に Complete-Conditions で埋める）
function New-Conditions {
    param([string[]]$Names, [string]$Ghost, $Surface, $Precheck, [string]$GhostRoot, [string]$RepoRoot, [string]$RustLog)
    $c = [ordered]@{}
    try { $hz = @(Get-CimInstance -ClassName Win32_VideoController -ErrorAction Stop | ForEach-Object { $_.CurrentRefreshRate } | Where-Object { $_ }) -join ',' }
    catch { $hz = "(unavailable: $($_.Exception.Message))" }
    $c['display_refresh_hz'] = if ($hz) { $hz } else { '-' }
    $dpi = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name AppliedDPI -ErrorAction Ignore).AppliedDPI
    $c['display_scale_pct'] = if ($dpi) { [math]::Round($dpi * 100 / 96) } else { '-' }
    $c['machine_cpu_mean_pct'] = '-'
    $c['companions'] = if ($Names.Count) { $Names -join ',' } else { 'none' }
    foreach ($n in $Names) {
        $c["companion_${n}_version"] = if ($Precheck -and $Precheck.Versions.Contains($n)) { $Precheck.Versions[$n] } else { '-' }
        $c["companion_${n}_path"] = if ($Precheck -and $Precheck.Paths.Contains($n)) { $Precheck.Paths[$n] } else { '-' }
    }
    $sstp = $Names.Count -and ($Ghost -or $null -ne $Surface) -and $Precheck -and $Precheck.Reason -eq 'ok'
    if ($Names.Count) {
        $n = $Names[0]
        $c["companion_${n}_ghost"] = if ($sstp) { Get-SstpValueOrNote $Precheck 'name' } else { '-' }
        $c["companion_${n}_ghost_path"] = if ($Precheck -and $Precheck.GhostPath) { $Precheck.GhostPath } else { '-' }
        $c["companion_${n}_surface_start"] = if ($sstp) { Get-SstpValueOrNote $Precheck 'scope(0).surface.num' } else { '-' }
        $c["companion_${n}_surface_end"] = '-'
    }
    $c['companion_lost_at'] = '-'
    foreach ($kv in (Get-SampleFacts -GhostRoot $GhostRoot -RepoRoot $RepoRoot).GetEnumerator()) { $c[$kv.Key] = $kv.Value }
    $c['sample_pasta_dll_sha256'] = if ($Precheck -and ($Precheck.ArekaDll -or $Precheck.SspDll)) {
        "areka:$(if ($Precheck.ArekaDll) { $Precheck.ArekaDll } else { 'missing' }),companion:$(if ($Precheck.SspDll) { $Precheck.SspDll } else { 'missing' })"
    } else { '-' }
    $c['compose_mode'] = Get-ComposeModeFact -GhostRoot $GhostRoot
    $c['rust_log_profile'] = if ($RustLog -match '::cost=(debug|trace)') { 'marks-on' } else { 'marks-off' }
    $c['precheck'] = if ($Precheck) { $Precheck.Reason } else { 'ok' }
    return $c
}

function Complete-Conditions {
    param([System.Collections.IDictionary]$Conditions, $State, [string[]]$Names, [bool]$ReadSstp)
    if ($State.MachineCpu.Count) {
        $Conditions['machine_cpu_mean_pct'] = ($State.MachineCpu | Measure-Object -Average).Average.ToString('F2', [Globalization.CultureInfo]::InvariantCulture)
    }
    if ($State.LostAt) { $Conditions['companion_lost_at'] = $State.LostAt }
    if ($Names.Count -and $ReadSstp) { $Conditions["companion_$($Names[0])_surface_end"] = Get-SstpValueOrNote $State.Precheck 'scope(0).surface.num' }
}
