<#
.SYNOPSIS
  Generate crates/nicxlive-sys/src/raw.rs from shim/nicx_shim.h with bindgen, or check that it is current.

.DESCRIPTION
  This file is ASCII only. Runs on PowerShell 7 on Windows and Linux, from any directory:
    pwsh -NoProfile -File <repository>/tools/nicxlive-bindings.ps1 [-Check]

  Run it after every change of nicx_shim.h. Without a switch it writes raw.rs. -Check writes
  nothing and compares the file with a new output.

  raw.rs starts with the FNV-1a 64-bit hash of the bytes of nicx_shim.h. src/lib.rs computes the same
  hash at compile time, so a header changed without running this tool does not compile.
  The clang target is fixed, so every machine gives the same output.

  Needs bindgen (bindgen-cli, the version named below) and rustfmt on PATH, and libclang where bindgen
  looks for it: the folder named by LIBCLANG_PATH, or the usual places of the system. A libclang without
  its own C headers (the PyPI package) works on Windows when Visual Studio C++ is installed.
  Output is ASCII. Exit code: 0 = green, 1 = red.
#>
#Requires -Version 7
param([switch]$Check)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# Invoke-Utf8Child (UTF-8 child output) and Show-Ascii
. (Join-Path $PSScriptRoot 'tool-common.ps1')

$BINDGEN_VERSION = '0.73.2'
$MAX_LINES = 1000

$Crate = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates' 'nicxlive-sys'
$Header = Join-Path $Crate 'shim' 'nicx_shim.h'
$Raw = Join-Path $Crate 'src' 'raw.rs'

# What a tool prints for --version; empty when it is missing or does not run.
function Get-ToolVersion([string]$Name) {
    if (-not (Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue)) { return '' }
    $r = Invoke-Utf8Child $Name @('--version')
    $r.Code ? '' : $r.Out.Trim()
}

function Get-Fnv1a64([byte[]]$Bytes) {
    $mask = [bigint][uint64]::MaxValue
    $hash = [bigint][uint64]0xcbf29ce484222325ul
    foreach ($b in $Bytes) { $hash = (($hash -bxor [bigint]$b) * [bigint]0x100000001b3) -band $mask }
    '{0:x16}' -f [uint64]$hash
}

function New-Bindings {
    $version = Get-ToolVersion bindgen
    if ($version -cne "bindgen $BINDGEN_VERSION") {
        throw "bindgen $BINDGEN_VERSION is needed (found: $($version ? $version : 'none')); install it with: cargo install bindgen-cli --version $BINDGEN_VERSION --locked"
    }
    # Without rustfmt, bindgen only warns and gives unformatted output.
    if (-not (Get-ToolVersion rustfmt)) { throw 'rustfmt is needed; install it with: rustup component add rustfmt' }

    $bytes = [System.IO.File]::ReadAllBytes($Header)
    if ($bytes -contains 13) { throw 'nicx_shim.h has CR characters; its line endings must be LF, because the hash is taken from its bytes' }
    $hash = (Get-Fnv1a64 $bytes) -replace '(?<=.)(?=(.{4})+\z)', '_'

    # rustfmt reads the rustfmt.toml of the working folder, so the caller's folder must not decide the output.
    Push-Location -LiteralPath $Crate
    try {
        $r = Invoke-Utf8Child bindgen @(
            $Header
            '--use-core'
            '--allowlist-function', 'nicx_.*'
            '--allowlist-type', 'Nicx.*'
            '--allowlist-var', 'NICX_.*'
            '--no-doc-comments'
            '--merge-extern-blocks'
            '--rust-edition', '2024'
            # bindgen assumes Rust 1.82, which does not have the 2024 edition.
            '--rust-target', '1.85'
            '--raw-line', '// Written by tools/nicxlive-bindings.ps1 from shim/nicx_shim.h. Do not edit by hand.'
            '--raw-line', "pub(crate) const HEADER_FNV1A64: u64 = 0x$hash;"
            '--', '-x', 'c', '-std=c11', '--target=x86_64-pc-windows-msvc', '-ffreestanding'
        )
    }
    finally { Pop-Location }
    if ($r.Code) {
        $err = $r.ErrLines -join ' | '
        if ($err.Contains('Unable to find libclang')) {
            throw 'libclang is needed; install LLVM (Ubuntu: apt-get install libclang-dev) or set LIBCLANG_PATH to the folder that holds libclang'
        }
        throw "bindgen exited with code $($r.Code): $err"
    }
    $text = $r.Out.Replace("`r`n", "`n")
    $lines = $text.Split("`n").Count - 1
    if ($lines -gt $MAX_LINES) { throw "the output has $lines lines; raw.rs must stay within $MAX_LINES" }
    $text
}

try {
    $text = New-Bindings
    $count = $text.Split("`n").Count - 1
    if (-not $Check) {
        [System.IO.File]::WriteAllText($Raw, $text)
        "nicxlive-bindings: wrote src/raw.rs ($count lines)"
        exit 0
    }
    $current = [System.IO.File]::Exists($Raw) ? [System.IO.File]::ReadAllText($Raw) : ''
    if ($current -cne $text) {
        $old, $new = $current.Split("`n"), $text.Split("`n")
        $i = 0
        while ($i -lt $old.Count -and $i -lt $new.Count -and $old[$i] -ceq $new[$i]) { $i++ }
        throw "src/raw.rs is not what bindgen gives for shim/nicx_shim.h (first difference: line $($i + 1)); run tools/nicxlive-bindings.ps1"
    }
    "nicxlive-bindings: src/raw.rs is current ($count lines)"
}
catch {
    "nicxlive-bindings: FAILED $(Show-Ascii $_.Exception.Message 0)"
    exit 1
}
