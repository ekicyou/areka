# Finds one thing Windows shows for a taskbar button in a rectangle of the screen. Reads only: no input, no window.
#
#   pwsh -NoProfile -File shell_find.ps1 <what> <name> <left> <top> <right> <bottom>
#     button    the taskbar button whose automation id is <name>
#     preview   the preview, above the taskbar, of the window whose title is <name>
#     item      the menu item that closes a window and whose name begins with <name>
#
# Exit code 0: "ok <x> <y>", a point where the thing is on top. 1: "error <reason>", then what the rectangle held.
# Output is ASCII. Coordinates are physical pixels.
#
# It asks what is at each point of a grid of 40 x 20 pixels, about 10 ms a point, so keep the rectangle small:
# the previews are in a window that lists no parts to the automation tree.
# The COM interface is declared here because the managed one stops at the taskbar window.
#Requires -Version 7
param([string]$What, [string]$Name, [int]$Left, [int]$Top, [int]$Right, [int]$Bottom)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
[StructLayout(LayoutKind.Sequential)] public struct ScreenPoint { public int X, Y; }
[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IUIAutomation {
    void CompareElements(); void CompareRuntimeIds(); void GetRootElement(); void ElementFromHandle();
    [PreserveSig] int ElementFromPoint(ScreenPoint point, out IntPtr element);
}
public class Part { public int Type; public string Name, Id, Class; }
public static class ScreenParts {
    delegate int GetText(IntPtr self, out IntPtr text);
    delegate int GetNumber(IntPtr self, out int number);
    static readonly IUIAutomation automation =
        (IUIAutomation)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e")));
    static T Method<T>(IntPtr self, int slot) {
        return Marshal.GetDelegateForFunctionPointer<T>(Marshal.ReadIntPtr(Marshal.ReadIntPtr(self), slot * IntPtr.Size));
    }
    static string Text(IntPtr self, int slot) {
        if (Method<GetText>(self, slot)(self, out IntPtr text) != 0 || text == IntPtr.Zero) return "";
        try { return Marshal.PtrToStringBSTR(text); } finally { Marshal.FreeBSTR(text); }
    }
    // null: nothing there, or a window this process may not read.
    public static Part At(int x, int y) {
        if (automation.ElementFromPoint(new ScreenPoint { X = x, Y = y }, out IntPtr e) != 0 || e == IntPtr.Zero) return null;
        try {
            // The places of CurrentControlType, CurrentName, CurrentAutomationId and CurrentClassName.
            Method<GetNumber>(e, 21)(e, out int type);
            return new Part { Type = type, Name = Text(e, 23), Id = Text(e, 29), Class = Text(e, 30) };
        }
        finally { Marshal.Release(e); }
    }
}
'@
$MenuItem = 50011
$CloseCommand = '61536' # SC_CLOSE

function Show-Text([string]$Text) {
    [regex]::Replace($Text, '[^\x20-\x7e]', { param($m) '\u{0:x4}' -f [int]$m.Value[0] })
}

function Test-Wanted($Part) {
    if ($null -eq $Part) { return $false }
    switch ($What) {
        'button' { $Part.Id -eq $Name }
        'preview' { $Part.Name.StartsWith($Name, 'Ordinal') }
        'item' { $Part.Type -eq $MenuItem -and $Part.Id -eq $CloseCommand -and $Part.Name.StartsWith($Name, 'Ordinal') }
        default { throw "unknown kind: $What" }
    }
}

try {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $held = [ordered]@{}
        for ($y = $Top; $y -lt $Bottom; $y += 20) {
            for ($x = $Left; $x -lt $Right; $x += 40) {
                $part = [ScreenParts]::At($x, $y)
                if ($null -eq $part) { continue }
                $held["$($part.Type) | $($part.Class) | $($part.Id) | $($part.Name)"] = "$x,$y"
                if (-not (Test-Wanted $part)) { continue }
                # It slides in: still there a moment later means it has arrived.
                Start-Sleep -Milliseconds 200
                if (Test-Wanted ([ScreenParts]::At($x, $y))) { "ok $x $y"; exit 0 }
            }
        }
        Start-Sleep -Milliseconds 100
    } while ($clock.Elapsed.TotalSeconds -lt 6)
    "error no $What $(Show-Text $Name)"
    foreach ($key in $held.Keys) { Show-Text "  $($held[$key]) | $key" }
}
catch { "error $(Show-Text $_.Exception.GetBaseException().Message)" }
exit 1
