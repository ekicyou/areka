# -Prep installs, -Run needs the exclusive-test desk (about a minute), -Clean removes
param([switch]$Prep,[switch]$Run,[switch]$Clean)
. "$PSScriptRoot\lib.ps1"
if($Prep){ $f="$h\signed\areka-localdev-0.4.0.msixbundle"; Assert-Trusted $f; if(Get-Dev){throw 'already installed'}; Snap "$h\real-before-c.txt"; Add-Dev $f; "installed $((Get-Dev).PackageFullName)" }
if($Run){
  $loc=(Get-Dev).InstallLocation; if(-not $loc){ throw 'not installed' }
  Add-Type -AssemblyName System.Drawing,UIAutomationClient,UIAutomationTypes
  Add-Type -Namespace H -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr SetThreadDpiAwarenessContext(System.IntPtr c);[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern System.IntPtr FindWindowW(string c,string n);'
  $null=[H.W]::SetThreadDpiAwarenessContext([IntPtr]-4)
  $bar=[Windows.Automation.AutomationElement]::FromHandle([H.W]::FindWindowW('Shell_TrayWnd',$null))
  function Shot([string]$n,$r){ $m=[Drawing.Bitmap]::new([int]$r.Width,[int]$r.Height); $g=[Drawing.Graphics]::FromImage($m); $g.CopyFromScreen([int]$r.X,[int]$r.Y,0,0,$m.Size); $m.Save("$h\$n.png"); $g.Dispose(); $m.Dispose(); "$n.png $r" }
  function Buttons { @($bar.FindAll('Descendants',[Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.AutomationId -like 'Appid:*' }) }
  'running before:'; Get-CimInstance Win32_Process -Filter "Name='areka.exe'" | ForEach-Object { "$($_.ProcessId) $($_.ExecutablePath)" }
  Shot 'w11-before' $bar.Current.BoundingRectangle
  $e=@{AREKA_APP_SMOKE_EXIT_MS='35000';AREKA_NO_ALERT='1';AREKA_MCP_PORT='0';AREKA_USER_ROOT="$h\c-root";AREKA_PROFILE_DIR="$h\c-root\profile\areka"}
  $null=New-Item -ItemType Directory -Force "$h\c-root"
  Get-ChildItem Env: | Where-Object { $_.Name -like 'AREKA_*' -or $_.Name -like 'WINTF_*' } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
  foreach($k in $e.Keys){ Set-Item "Env:$k" $e[$k] }
  $c=Start-Process "$wa\areka.exe" -PassThru -RedirectStandardOutput "$h\c-out.log" -RedirectStandardError "$h\c-err.log"; $null=$c.Handle
  try{
    Start-Sleep 20
    $path=(Get-Process -Id $c.Id).Path; "pid $($c.Id) image $path"; "inside the package: $("$path".StartsWith($loc,[StringComparison]::OrdinalIgnoreCase))"
    Shot 'w11-after' $bar.Current.BoundingRectangle
    foreach($b in Buttons){ $u=$b.Current; "$($u.AutomationId) | $($u.Name) | $($u.BoundingRectangle)"; if($u.AutomationId -like '*areka.LocalDev*'){ Shot 'w11-button' $u.BoundingRectangle } }
  } finally {
    if(-not $c.WaitForExit(30000)){ 'did not exit by itself; stopping only our own process'; $c.Kill(); $null=$c.WaitForExit(5000) }
    "exit code $($c.ExitCode)"
  }
}
if($Clean){ Remove-Dev; "installed at the end: $((Get-Dev).Count)"; Snap "$h\real-after-c.txt"; SnapDiff "$h\real-before-c.txt" "$h\real-after-c.txt" }
