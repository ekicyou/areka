# Loads a test ghost's pasta.dll without a window and prints its answers to the boot and install events (32-bit Windows PowerShell).
param([Parameter(Mandatory)][string]$Master)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ([IntPtr]::Size -ne 4) { throw 'run it with SysWOW64\WindowsPowerShell' }
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Shiori {
  [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr LoadLibraryExW(string p, IntPtr f, uint flags);
  [DllImport("kernel32", CharSet=CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr m, string n);
  [DllImport("kernel32")] static extern IntPtr GlobalAlloc(uint f, IntPtr n);
  [DllImport("kernel32")] static extern IntPtr GlobalFree(IntPtr h);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] [return: MarshalAs(UnmanagedType.I1)] delegate bool LoadFn(IntPtr h, int len);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] [return: MarshalAs(UnmanagedType.I1)] delegate bool UnloadFn();
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate IntPtr RequestFn(IntPtr h, ref int len);
  static IntPtr mod;
  static T Fn<T>(string n) { return (T)(object)Marshal.GetDelegateForFunctionPointer(GetProcAddress(mod, n), typeof(T)); }
  static IntPtr Give(byte[] b) { IntPtr h = GlobalAlloc(0, (IntPtr)b.Length); Marshal.Copy(b, 0, h, b.Length); return h; }
  public static bool Load(string dir) {
    mod = LoadLibraryExW(dir + "pasta.dll", IntPtr.Zero, 8);
    if (mod == IntPtr.Zero) throw new Exception("LoadLibrary " + Marshal.GetLastWin32Error());
    byte[] b = Encoding.Default.GetBytes(dir); return Fn<LoadFn>("load")(Give(b), b.Length);
  }
  public static string Request(string r) {
    byte[] b = Encoding.UTF8.GetBytes(r); int n = b.Length; IntPtr h = Fn<RequestFn>("request")(Give(b), ref n);
    byte[] o = new byte[n]; Marshal.Copy(h, o, 0, n); GlobalFree(h); return Encoding.UTF8.GetString(o);
  }
  public static bool Unload() { return Fn<UnloadFn>("unload")(); }
}
'@
"load: $([Shiori]::Load($Master.TrimEnd('\') + '\'))"
$asks = @(
    @('OnFirstBoot', '0'), @('OnBoot', 'master'), @('OnGhostChanged', 'A', '', 'B', 'x'), @('OnInstallBegin'), @('OnInstallCompleteEx', 'package', 'A', 'x'),
    @('OnInstallComplete', 'package', 'A', 'B'), @('OnInstallRefuse', 'who', 'package', 'A'), @('OnInstallFailure', 'unsupported'), @('OnInstallCompleteAll', 'package', 'A', 'x'))
foreach ($a in $asks) {
    $refs = for ($i = 1; $i -lt $a.Count; $i++) { "Reference$($i - 1): $($a[$i])`r`n" }
    $r = [Shiori]::Request("GET SHIORI/3.0`r`nCharset: UTF-8`r`nSender: areka`r`nSecurityLevel: local`r`nID: $($a[0])`r`n$(-join $refs)`r`n")
    "$($a[0]) -> $(($r -split "`r`n")[0])$(if ($r -match '(?m)^Value: ([^\r\n]*)') { ' ' + $Matches[1] })"
}
"unload: $([Shiori]::Unload())"
