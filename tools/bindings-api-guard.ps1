<#
.SYNOPSIS
  公開の口の見張り: 較正の検体 -> 束縛を持つ crate の rustdoc の JSON -> 判定（tools/bindings_api_guard.py）。

.DESCRIPTION
  1. The dated nightly in $NIGHTLY must be installed; otherwise prints the one install line and exits 1.
  2. Calibration: rustdoc JSON of tools/bindings-api-guard-fixture (its own workspace and Cargo.lock),
     then the judge must find exactly its 6 leaks and see its 3 non-leaks without reporting them
     (the third is an impl of a crate-private trait for a public type). Runs every time, also
     with -Package.
  3. Targets: crates whose lib instruction in crates/tool-bindings/src writes
     crates/<package>/src/bindings.rs and that have a lib target. -Package narrows them (several
     allowed; a name that is not a target is red), and the c_void allowlist check "listed but not
     found" then looks only at the named crates.
  4. rustdoc JSON per target, then the judge: leak: / c_void: lines and walked item counts.
  JSON goes to -TargetDir (default target\bindings-api-guard; one per parallel seat). Prints ASCII
  only. Exit code 0 = green, 1 = red.

  To raise the nightly: change $NIGHTLY, run rustup toolchain install <new nightly> --profile minimal,
  run this once without -Package and commit the change only when it is green.

.EXAMPLE
  pwsh -NoProfile -File tools/bindings-api-guard.ps1
  pwsh -NoProfile -File tools/bindings-api-guard.ps1 -Package wintf -TargetDir target\bindings-api-guard-3
#>
param([string[]]$Package = @(), [string]$TargetDir = 'target\bindings-api-guard')
# pwsh -File passes "-Package a,b" as the single string "a,b".
$Package = @($Package | ForEach-Object { $_ -split ',' } | Where-Object { $_ })

Set-StrictMode -Version Latest
$NIGHTLY = 'nightly-2026-12-08'

$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$judge = Join-Path $PSScriptRoot 'bindings_api_guard.py'

if (-not (@(rustup toolchain list) -like "$NIGHTLY-*")) {
    Write-Host "missing toolchain, install it with: rustup toolchain install $NIGHTLY --profile minimal"
    exit 1
}

$env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($TargetDir, $root)
$docDir = Join-Path $env:CARGO_TARGET_DIR 'doc'

# --document-private-items: without it rustdoc strips a trait impl whose generic arguments name a
# private item (impl From<bindings::X> for Public), so that leak would never be seen.
function Invoke-RustdocJson([string[]]$Selector) {
    $null = cargo "+$NIGHTLY" rustdoc -q @Selector --lib --offline -- -Z unstable-options --output-format json --document-private-items
    $LASTEXITCODE -eq 0
}

if (-not (Invoke-RustdocJson @('--manifest-path', 'tools/bindings-api-guard-fixture/Cargo.toml', '--locked'))) {
    Write-Host 'calibration: rustdoc of the fixture failed'
    exit 1
}
python -I $judge calibrate (Join-Path $docDir 'bindings_api_guard_fixture.json')
if ($LASTEXITCODE -ne 0) { exit 1 }

$lines = @(python -I $judge targets)
if ($LASTEXITCODE -ne 0) { $lines | ForEach-Object { Write-Host $_ }; exit 1 }
$targets = [ordered]@{}
foreach ($line in $lines) {
    $name, $stem = $line -split ' ', 2
    $targets[$name] = $stem
}

$red = $false
$selected = @($targets.Keys)
if ($Package.Count -gt 0) {
    foreach ($name in $Package) {
        if (-not $targets.Contains($name)) {
            Write-Host "unknown package: $name (targets: $($targets.Keys -join ' '))"
            $red = $true
        }
    }
    $selected = @($Package | Where-Object { $targets.Contains($_) })
}

$pairs = @()
foreach ($name in $selected) {
    if (Invoke-RustdocJson @('-p', $name)) {
        $pairs += "$name=$(Join-Path $docDir "$($targets[$name]).json")"
    } else {
        Write-Host "rustdoc failed: $name"
        $red = $true
    }
}
if ($pairs.Count -gt 0) {
    python -I $judge check @pairs
    if ($LASTEXITCODE -ne 0) { $red = $true }
}

if ($red) {
    Write-Host 'bindings api guard: red'
    exit 1
}
Write-Host "bindings api guard: green ($($selected.Count) crates)"
exit 0
