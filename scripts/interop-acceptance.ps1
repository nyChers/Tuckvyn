#requires -Version 7.0
<#
.SYNOPSIS
    Run the Tuckvyn v0.1 acceptance suite in one or both codec variants, with
    external interop tools probed and the matching CLI binary wired in.

.DESCRIPTION
    For each variant ("hp" = default features, "rust" = pure-Rust codec mode):
      1. builds the `tuckvyn` CLI for that variant,
      2. records `tuckvyn version --json` and `tuckvyn info --json` (mode check),
      3. runs `cargo test -p tuckvyn-acceptance` with TUCKVYN_CLI_BIN pointing
         at the variant's CLI binary and TUCKVYN_PYTHON / TUCKVYN_BSDTAR set to
         whatever this machine has,
      4. parses `test result:` and `SKIP[...]` lines into a summary.

    The two variants are mutually exclusive feature sets; they are never mixed
    in one cargo invocation. Logs and the summary are written to
    <repo>/target/acceptance/.

.PARAMETER Mode
    all (default), hp, or rust.

.PARAMETER LogDir
    Where to write logs/summary. Defaults to <repo>/target/acceptance.

.PARAMETER SkipBuild
    Do not rebuild the CLI; assume it already exists at the expected path.

.EXAMPLE
    pwsh scripts/interop-acceptance.ps1
    pwsh scripts/interop-acceptance.ps1 -Mode rust
#>
param(
    [ValidateSet('all', 'hp', 'rust')]
    [string]$Mode = 'all',
    [string]$LogDir = '',
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (Test-Path (Join-Path $root 'scripts/rust-env.ps1')) {
    . (Join-Path $root 'scripts/rust-env.ps1')
}
if (-not $LogDir) { $LogDir = Join-Path $root 'target/acceptance' }
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$LogDir = (Resolve-Path -LiteralPath $LogDir).Path

# --- probe external tools --------------------------------------------------
function Find-Python {
    $candidates = @()
    if ($env:TUCKVYN_PYTHON) { $candidates += $env:TUCKVYN_PYTHON }
    $candidates += @('python', 'python3', 'py')
    foreach ($c in $candidates) {
        $cmd = Get-Command $c -ErrorAction SilentlyContinue
        if (-not $cmd) { continue }
        try {
            $ver = (& $cmd.Source --version 2>&1 | Out-String).Trim()
            if ($ver -match '^Python 3') {
                return @{ Path = $cmd.Source; Version = $ver }
            }
        } catch { }
    }
    return $null
}

function Find-Bsdtar {
    $candidates = @()
    if ($env:TUCKVYN_BSDTAR) { $candidates += $env:TUCKVYN_BSDTAR }
    $candidates += @('D:\miniforge3\Library\bin\bsdtar.exe', 'bsdtar', 'tar')
    foreach ($c in $candidates) {
        if ($c -match '[\\/]' -and -not (Test-Path -LiteralPath $c)) { continue }
        $cmd = Get-Command $c -ErrorAction SilentlyContinue
        if (-not $cmd) { continue }
        try {
            $ver = (& $cmd.Source --version 2>&1 | Out-String).Trim()
            if ($ver -match 'bsdtar') {
                return @{ Path = $cmd.Source; Version = ($ver -split "`n")[0].Trim() }
            }
        } catch { }
    }
    return $null
}

$python = Find-Python
$bsdtar = Find-Bsdtar
if ($python) {
    $env:TUCKVYN_PYTHON = $python.Path
    Write-Host "python : $($python.Version) -> $($python.Path)"
} else {
    Write-Host 'python : NOT FOUND (python interop checks will SKIP with a reason)'
}
if ($bsdtar) {
    $env:TUCKVYN_BSDTAR = $bsdtar.Path
    Write-Host "bsdtar : $($bsdtar.Version) -> $($bsdtar.Path)"
} else {
    Write-Host 'bsdtar : NOT FOUND (bsdtar interop checks will SKIP with a reason)'
}

# --- helpers ---------------------------------------------------------------
function Invoke-Logged {
    param(
        [string]$Label,
        [string]$Exe,
        [string[]]$Arguments,
        [string]$LogFile
    )
    Write-Host ">> $Label"
    $lines = & $Exe @Arguments 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    if ($null -eq $code) { $code = 0 }
    Add-Content -LiteralPath $LogFile -Value ("`n===== {0} (exit {1}) =====" -f $Label, $code) -Encoding utf8
    if ($lines) {
        $lines | Add-Content -LiteralPath $LogFile -Encoding utf8
        $tail = $lines | Select-Object -Last 8
        foreach ($l in $tail) { Write-Host "   $l" }
    }
    return $code
}

$modes = if ($Mode -eq 'all') { @('hp', 'rust') } else { @($Mode) }
$summary = [System.Collections.Generic.List[string]]::new()
$summary.Add("# Acceptance run $(Get-Date -Format o)")
$summary.Add("")
$summary.Add("| variant | cli mode | passed | failed | ignored | skip-reasons | result |")
$summary.Add("|---|---|---|---|---|---|---|")
$overallOk = $true

foreach ($variant in $modes) {
    $logFile = Join-Path $LogDir "acceptance-$variant.log"
    Set-Content -LiteralPath $logFile -Value "# Tuckvyn acceptance log - variant $variant - $(Get-Date -Format o)" -Encoding utf8

    if ($variant -eq 'hp') {
        $featArgs = @()
        $targetDir = (Join-Path $root 'target')
    } else {
        $featArgs = @('--no-default-features', '--features', 'mode-rust')
        $targetDir = (Join-Path $root 'target/rust-variant')
    }
    $targetArgs = @('--target-dir', $targetDir)
    $exeSuffix = if ($IsWindows) { '.exe' } else { '' }
    $cliBin = Join-Path $targetDir "debug/tuckvyn$exeSuffix"

    if (-not $SkipBuild) {
        $code = Invoke-Logged -Label "build cli ($variant)" -Exe 'cargo' -Arguments (@('build', '-p', 'tuckvyn-cli') + $featArgs + $targetArgs) -LogFile $logFile
        if ($code -ne 0 -or -not (Test-Path -LiteralPath $cliBin)) {
            Write-Host "!! could not build the $variant CLI (exit $code); recording failure"
            $summary.Add("| $variant | ? | 0 | 0 | 0 | 0 | BUILD FAILED |")
            $overallOk = $false
            continue
        }
    }
    $env:TUCKVYN_CLI_BIN = $cliBin

    # Record what the CLI says about itself (mode must match the variant).
    $versionText = (& $cliBin version --json 2>&1 | Out-String).Trim()
    $infoText = (& $cliBin info --json 2>&1 | Out-String).Trim()
    $cliMode = '?'
    try { $cliMode = ($versionText | ConvertFrom-Json).mode } catch { }
    Add-Content -LiteralPath $logFile -Value "`n===== cli version --json =====`n$versionText`n===== cli info --json =====`n$infoText" -Encoding utf8
    Write-Host ">> cli ($variant): $versionText"
    $expectMode = if ($variant -eq 'hp') { 'hp' } else { 'rust' }
    if ($cliMode -ne $expectMode) {
        Write-Host "!! CLI reports mode '$cliMode' but variant '$variant' expects '$expectMode'"
        $overallOk = $false
    }

    $code = Invoke-Logged -Label "acceptance tests ($variant)" -Exe 'cargo' -Arguments (@('test', '-p', 'tuckvyn-acceptance') + $featArgs + $targetArgs + @('--', '--nocapture', '--test-threads=1')) -LogFile $logFile
    if ($code -ne 0) { $overallOk = $false }

    # Parse the log: sum "test result:" lines and collect SKIP[...] reasons.
    $passed = 0; $failed = 0; $ignored = 0; $skips = [System.Collections.Generic.List[string]]::new()
    foreach ($line in Get-Content -LiteralPath $logFile) {
        if ($line -match 'test result:\s+\w+\.\s+(\d+) passed;\s+(\d+) failed;\s+(\d+) ignored') {
            $passed += [int]$Matches[1]; $failed += [int]$Matches[2]; $ignored += [int]$Matches[3]
        }
        if ($line -match '^\s*SKIP\[([^\]]+)\]:\s*(.*)$') {
            $s = "SKIP[$($Matches[1])]: $($Matches[2])"
            if (-not $skips.Contains($s)) { $skips.Add($s) }
        }
    }
    $skipFile = Join-Path $LogDir "skips-$variant.txt"
    Set-Content -LiteralPath $skipFile -Value $skips -Encoding utf8
    $result = if ($code -eq 0) { 'PASS' } else { 'FAIL' }
    $summary.Add("| $variant | $cliMode | $passed | $failed | $ignored | $($skips.Count) | $result |")

    Write-Host ""
    Write-Host "== ${variant}: passed=$passed failed=$failed ignored=$ignored distinct-skips=$($skips.Count) exit=$code"
    foreach ($s in $skips) { Write-Host "   $s" }
}

# --- write summary ---------------------------------------------------------
if ($python) { $summary.Add(""); $summary.Add("tools: python = $($python.Version) ($($python.Path))") } else { $summary.Add(""); $summary.Add('tools: python = NOT FOUND') }
if ($bsdtar) { $summary.Add("tools: bsdtar = $($bsdtar.Version) ($($bsdtar.Path))") } else { $summary.Add('tools: bsdtar = NOT FOUND') }
$summary.Add("")
$summary.Add("overall: " + $(if ($overallOk) { 'PASS' } else { 'FAIL' }))
$summaryPath = Join-Path $LogDir 'interop-summary.md'
Set-Content -LiteralPath $summaryPath -Value $summary -Encoding utf8
Write-Host ""
Get-Content -LiteralPath $summaryPath | ForEach-Object { Write-Host $_ }
Write-Host ""
Write-Host "Logs: $LogDir"

if (-not $overallOk) { exit 1 }
exit 0
