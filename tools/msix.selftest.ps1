<#
.SYNOPSIS
  Self-test items of the functions of tools/msix-common.ps1, as the table $msixChecks.

.DESCRIPTION
  pwsh -NoProfile -File tools/package.ps1 -SelfTest

  Dot-sourced by package.selftest.ps1, which adds the table to its own checks and runs them
  (never run on its own). Uses Assert of package.selftest.ps1. ASCII only.
#>

function Assert-Throws([scriptblock]$Body, [string]$Pattern, [string]$What) {
    $message = $null
    try { $null = & $Body } catch { $message = $_.Exception.Message }
    Assert ($null -ne $message) "${What}: did not throw"
    Assert ($message -cmatch $Pattern) "${What}: threw '$message'"
    Assert ($message -cnotmatch '[^\x20-\x7E]') "${What}: message is not printable ASCII"
}

$msixChecks = [ordered]@{
    'msix version'               = {
        foreach ($c in @(@('0.4.1', '0.4.1.0'), @('0.0.0', '0.0.0.0'), @('65535.65535.65535', '65535.65535.65535.0'))) {
            $got = ConvertTo-MsixVersion $c[0]
            Assert ($got -ceq $c[1]) "$($c[0]) -> $got"
        }
    }
    'msix version refused'       = {
        foreach ($v in '0.4.1-rc.1', '0.4.1+b1', '0.4', '0.4.1.0', '', ' 0.4.1', "0.4.1`n", "`n0.4.1", '-1.4.1', '0.04.1', '0..1', "0.4.`u{0661}", "0.`u{FF14}.1") {
            Assert-Throws { ConvertTo-MsixVersion $v } 'not X\.Y\.Z' "'$(Show-Ascii $v)'"
        }
        Assert-Throws { ConvertTo-MsixVersion '0.4.1-rc.1' } '0\.4\.1-rc\.1' 'the message names the version'
        foreach ($v in '0.65536.0', '65536.0.0', '0.0.65536', '0.4294967297.0', "0.0.$('9' * 60)") {
            Assert-Throws { ConvertTo-MsixVersion $v } "$([regex]::Escape($v)).*65535" $v
        }
    }
    'runtime real files'         = {
        $r = Get-RequiredRuntime
        Assert ($r.Name -cmatch '\AMicrosoft\.WindowsAppRuntime\.[0-9.]+\z') "name $($r.Name)"
        Assert ($r.Family -ceq "$($r.Name)_8wekyb3d8bbwe") "family $($r.Family)"
        Assert ($r.Version -cmatch '\A[0-9]+(\.[0-9]+){3}\z') "version $($r.Version)"

        $src = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates/areka-reactor/src'
        $api = [IO.File]::ReadAllText((Join-Path $src 'api.rs'))
        $check = [IO.File]::ReadAllText((Join-Path $src 'runtime_check.rs'))
        $bumped = $api -creplace 'RuntimeVersion\(\[[^\]]*\]\)', 'RuntimeVersion([31, 7, 65535, 0])'
        $n = Get-RequiredRuntime $bumped $check
        Assert ($n.Version -ceq '31.7.65535.0') "changed value: $($n.Version)"
        Assert ($n.Name -ceq $r.Name) "changed value: name $($n.Name)"
        $n = Get-RequiredRuntime $api ($check.Replace($r.Family, 'Some.Runtime.3_0123456789abc'))
        Assert ($n.Name -ceq 'Some.Runtime.3' -and $n.Family -ceq 'Some.Runtime.3_0123456789abc') "changed family: $($n.Name) $($n.Family)"
        Assert ($n.Version -ceq $r.Version) "changed family: version $($n.Version)"
    }
    'runtime spelling tolerated' = {
        $api = 'pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);'
        $check = 'pub(crate) const FRAMEWORK_FAMILY: PCWSTR = w!("Some.Runtime.2_8wekyb3d8bbwe");'
        $apis = $api, $api.Replace('pub ', ''), $api.Replace('pub ', 'pub(crate) '),
        "// const REQUIRED_RUNTIME`n$api`n// $api`n    // $api`n/// $api`nlet v = REQUIRED_RUNTIME;`n",
        "x`r`npub const REQUIRED_RUNTIME:`r`n    RuntimeVersion =`r`n    RuntimeVersion([`r`n        2,`r`n        6,`r`n        4,`r`n        0,`r`n    ]);`r`n",
        "pub  const`tREQUIRED_RUNTIME :RuntimeVersion=RuntimeVersion( [2,6,4,0] ) ;"
        foreach ($a in $apis) {
            $got = (Get-RequiredRuntime $a $check).Version
            Assert ($got -ceq '2.6.4.0') "$(Show-Ascii $a) -> $got"
        }
        $checks2 = $check, $check.Replace('pub(crate) ', ''), $check.Replace('pub(crate) ', 'pub '), "// $check`n$check",
        "const FRAMEWORK_FAMILY: PCWSTR =`n    w!(`n        `"Some.Runtime.2_8wekyb3d8bbwe`"`n    );"
        foreach ($c in $checks2) {
            $got = (Get-RequiredRuntime $api $c).Name
            Assert ($got -ceq 'Some.Runtime.2') "$(Show-Ascii $c) -> $got"
        }
    }
    'runtime unreadable'         = {
        $api = 'pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);'
        $check = 'pub(crate) const FRAMEWORK_FAMILY: PCWSTR = w!("Some.Runtime.2_8wekyb3d8bbwe");'
        foreach ($a in '', "// $api", "    // $api", $api.Replace('REQUIRED', 'required'), $api.Replace(', 0]', ']'),
            $api.Replace('0]', '0, 0]'), $api.Replace('6', "`u{0666}"), $api.Replace('REQUIRED_', 'OLD_REQUIRED_')) {
            Assert-Throws { Get-RequiredRuntime $a $check } 'api\.rs.*REQUIRED_RUNTIME.*found 0' "api 0: $(Show-Ascii $a)"
        }
        Assert-Throws { Get-RequiredRuntime "$api`n$api" $check } 'api\.rs.*REQUIRED_RUNTIME.*found 2' 'api 2'
        foreach ($c in '', "// $check", $check.Replace('w!', 's!')) {
            Assert-Throws { Get-RequiredRuntime $api $c } 'runtime_check\.rs.*FRAMEWORK_FAMILY.*found 0' "family 0: $c"
        }
        Assert-Throws { Get-RequiredRuntime $api "$check`n$check" } 'runtime_check\.rs.*FRAMEWORK_FAMILY.*found 2' 'family 2'
        foreach ($n in '65536', ('9' * 60)) {
            Assert-Throws { Get-RequiredRuntime $api.Replace('6', $n) $check } "REQUIRED_RUNTIME.*2\.$n\.4\.0.*65535" "number $n"
        }
        foreach ($f in 'Some.Runtime.2', 'Some.Runtime.2_8wekyb3d8bbw', 'Some.Runtime.2_8wekyb3d8bbwee', '_8wekyb3d8bbwe', "Some.Runtime.2_8wekyb3d8bbwe`n") {
            Assert-Throws { Get-RequiredRuntime $api $check.Replace('Some.Runtime.2_8wekyb3d8bbwe', $f) } 'FRAMEWORK_FAMILY.*13' "family $(Show-Ascii $f)"
        }
    }
}
