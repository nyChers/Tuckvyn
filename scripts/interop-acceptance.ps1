#requires -Version 7.0
<#
.SYNOPSIS
    Run the Tuckvyn v0.1/v0.2 acceptance suite in one or both codec variants,
    with external interop tools probed, the matching CLI binary wired in, and
    a CLI smoke of browse/cat/extract/plugins against the same binary.

.DESCRIPTION
    For each variant ("hp" = default features, "rust" = pure-Rust codec mode):
      1. builds the `tuckvyn` CLI for that variant,
      2. records `tuckvyn version --json` and `tuckvyn info --json` (mode check),
      3. runs `cargo test -p tuckvyn-acceptance` with TUCKVYN_CLI_BIN pointing
         at the variant's CLI binary and TUCKVYN_PYTHON / TUCKVYN_BSDTAR set to
         whatever this machine has,
      4. runs a CLI smoke of the v0.2 surfaces against a tiny archive created
         by the CLI itself: `browse` (JSON + text, nested path), `cat`
         (stdout, normalized request spelling, explicit `-o`, conflict and
         `--overwrite`, absolute request never reading the host), `extract`
         (landing at the destination), and `plugins list|test|enable` with
         the plugin locations redirected to a throw-away directory,
      5. parses `test result:` and `SKIP[...]` lines into a summary.

    The two variants are mutually exclusive feature sets; they are never mixed
    in one cargo invocation. Logs and the summary are written to
    <repo>/target/acceptance/.

.PARAMETER Mode
    all (default), hp, or rust.

.PARAMETER LogDir
    Where to write logs/summary. Defaults to <repo>/target/acceptance.

.PARAMETER SkipBuild
    Do not rebuild the CLI; assume it already exists at the expected path.

.PARAMETER SkipTests
    Do not run `cargo test -p tuckvyn-acceptance`; only build (unless -SkipBuild)
    and run the CLI smoke. The summary marks the acceptance rows as smoke-only.

.EXAMPLE
    pwsh scripts/interop-acceptance.ps1
    pwsh scripts/interop-acceptance.ps1 -Mode rust
    pwsh scripts/interop-acceptance.ps1 -SkipTests -Mode all
#>
param(
    [ValidateSet('all', 'hp', 'rust')]
    [string]$Mode = 'all',
    [string]$LogDir = '',
    [switch]$SkipBuild,
    [switch]$SkipTests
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

$script:smokePassed = 0
$script:smokeFailed = 0

# Run one smoke command, require an exact exit code and literal output
# substrings, and count it as a pass or failure. Output is appended to the
# per-variant acceptance log.
function Invoke-Check {
    param(
        [string]$Label,
        [string]$Exe,
        [string[]]$Arguments,
        [int]$ExpectExit,
        [string[]]$MustContain = @(),
        [string]$LogFile
    )
    $lines = & $Exe @Arguments 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    if ($null -eq $code) { $code = 0 }
    $text = (($lines | Out-String).Trim())
    $missing = @()
    foreach ($needle in $MustContain) {
        if (-not $text.Contains($needle)) { $missing += $needle }
    }
    $ok = ($code -eq $ExpectExit) -and ($missing.Count -eq 0)
    $verdict = if ($ok) { 'OK' } else { 'FAIL' }
    Add-Content -LiteralPath $LogFile -Value ("`n===== smoke: {0} (exit {1}, expect {2}, {3}) =====`n{4}" -f $Label, $code, $ExpectExit, $verdict, $text) -Encoding utf8
    if ($ok) {
        $script:smokePassed++
        Write-Host "   [smoke OK] $Label"
    } else {
        $script:smokeFailed++
        Write-Host "   [smoke FAIL] $Label (exit $code, expect $ExpectExit)"
        if ($missing.Count -gt 0) { Write-Host "      missing output: $($missing -join ' | ')" }
        if ($text) { Write-Host "      $text" }
    }
    return @{ Ok = $ok; Text = $text; Exit = $code }
}

# A smoke assertion that is not a plain CLI invocation (file landing checks).
function Assert-Smoke {
    param(
        [string]$Label,
        [bool]$Condition,
        [string]$Detail = '',
        [string]$LogFile
    )
    if ($Condition) {
        $script:smokePassed++
        Write-Host "   [smoke OK] $Label"
        if ($LogFile) { Add-Content -LiteralPath $LogFile -Value "`n===== smoke: $Label (assert OK) =====" -Encoding utf8 }
    } else {
        $script:smokeFailed++
        Write-Host "   [smoke FAIL] $Label $Detail"
        if ($LogFile) { Add-Content -LiteralPath $LogFile -Value "`n===== smoke: $Label (assert FAILED) $Detail=====" -Encoding utf8 }
    }
}

$modes = if ($Mode -eq 'all') { @('hp', 'rust') } else { @($Mode) }
$summary = [System.Collections.Generic.List[string]]::new()
$summary.Add("# Acceptance run $(Get-Date -Format o)")
$summary.Add("")
$summary.Add("| variant | cli mode | passed | failed | ignored | skip-reasons | result |")
$summary.Add("|---|---|---|---|---|---|---|")
if ($SkipTests) { $summary.Add(""); $summary.Add("NOTE: -SkipTests was passed; acceptance test counts below are not measured by this run (CLI smoke only).") }
$smokeSummary = [System.Collections.Generic.List[string]]::new()
$overallOk = $true

foreach ($variant in $modes) {
    $script:smokePassed = 0
    $script:smokeFailed = 0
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

    if ($SkipTests) {
        Write-Host ">> [$variant] cargo test skipped (-SkipTests): running only the CLI smoke"
        $code = 0
    } else {
        $code = Invoke-Logged -Label "acceptance tests ($variant)" -Exe 'cargo' -Arguments (@('test', '-p', 'tuckvyn-acceptance') + $featArgs + $targetArgs + @('--', '--nocapture', '--test-threads=1')) -LogFile $logFile
        if ($code -ne 0) { $overallOk = $false }
    }

    # --- CLI smoke: browse / cat / extract / plugins (task-33) --------------
    $smokeDir = Join-Path $LogDir "cli-smoke-$variant"
    if (Test-Path -LiteralPath $smokeDir) { Remove-Item -LiteralPath $smokeDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path (Join-Path $smokeDir 'src/nested') | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $smokeDir 'src/hello.txt'), "hello from acceptance smoke`n")
    [System.IO.File]::WriteAllText((Join-Path $smokeDir 'src/nested/deep.txt'), "deep`n")
    $srcDir = Join-Path $smokeDir 'src'
    $archive = Join-Path $smokeDir 'smoke.zip'
    $outFile = Join-Path $smokeDir 'out/hello.txt'
    $extractDest = Join-Path $smokeDir 'extracted'
    $hostRequest = if ($IsWindows) { 'C:\Windows\win.ini' } else { '/etc/passwd' }

    Write-Host ""
    Write-Host ">> CLI smoke ($variant)"
    $r = Invoke-Check -Label "create probe zip ($variant)" -Exe $cliBin -Arguments @('create', $srcDir, '-o', $archive, '--format', 'zip', '--json') -ExpectExit 0 -MustContain @('"format":"zip"', '"entries":') -LogFile $logFile
    Assert-Smoke -Label "smoke: CLI create wrote smoke.zip" -Condition (Test-Path -LiteralPath $archive) -Detail "missing $archive" -LogFile $logFile

    $r = Invoke-Check -Label "browse --json ($variant)" -Exe $cliBin -Arguments @('browse', $archive, '--json') -ExpectExit 0 -MustContain @('"format":"zip"', '"entries":[', '"path":"src"', '"is_dir":true') -LogFile $logFile
    $browseRoot = $null
    try { $browseRoot = $r.Text | ConvertFrom-Json } catch { }
    $rootEntries = if ($browseRoot) { @($browseRoot.entries) } else { @() }
    $rootSrc = @($rootEntries | Where-Object { $_.path -eq 'src' -and $_.is_dir -eq $true })
    Assert-Smoke -Label "smoke: browse --json lists the source directory" -Condition ($rootEntries.Count -eq 1 -and $rootSrc.Count -eq 1) -Detail $r.Text -LogFile $logFile
    $r = Invoke-Check -Label "browse --path src --json ($variant)" -Exe $cliBin -Arguments @('browse', $archive, '--path', 'src', '--json') -ExpectExit 0 -MustContain @('"path":"src/hello.txt"', '"path":"src/nested"') -LogFile $logFile
    $r = Invoke-Check -Label "browse --path src/nested --json ($variant)" -Exe $cliBin -Arguments @('browse', $archive, '--path', 'src/nested', '--json') -ExpectExit 0 -MustContain @('"path":"src/nested/deep.txt"') -LogFile $logFile
    $r = Invoke-Check -Label "browse --path src text ($variant)" -Exe $cliBin -Arguments @('browse', $archive, '--path', 'src') -ExpectExit 0 -MustContain @('TYPE', 'SIZE', 'NAME', 'src/hello.txt', 'src/nested') -LogFile $logFile

    $r = Invoke-Check -Label "cat to stdout ($variant)" -Exe $cliBin -Arguments @('cat', $archive, 'src/hello.txt', '-o', '-') -ExpectExit 0 -MustContain @('hello from acceptance smoke') -LogFile $logFile
    Assert-Smoke -Label "smoke: cat to stdout emits only the entry bytes" -Condition ($r.Text.Trim() -eq 'hello from acceptance smoke') -Detail $r.Text -LogFile $logFile
    $r = Invoke-Check -Label "cat normalized request ($variant)" -Exe $cliBin -Arguments @('cat', $archive, 'src/nested/../hello.txt', '-o', '-') -ExpectExit 0 -MustContain @('hello from acceptance smoke') -LogFile $logFile
    $r = Invoke-Check -Label "cat hostile absolute request ($variant)" -Exe $cliBin -Arguments @('cat', $archive, $hostRequest, '-o', '-') -ExpectExit 1 -MustContain @('error [E_IO]') -LogFile $logFile
    Assert-Smoke -Label "smoke: absolute request never returns host file content" -Condition (-not $r.Text.Contains('hello from acceptance smoke') -and -not $r.Text.Contains('[extensions]')) -Detail $r.Text -LogFile $logFile

    $r = Invoke-Check -Label "cat -o explicit file ($variant)" -Exe $cliBin -Arguments @('cat', $archive, 'src/hello.txt', '-o', $outFile) -ExpectExit 0 -MustContain @('src/hello.txt') -LogFile $logFile
    $landed = if (Test-Path -LiteralPath $outFile) { [System.IO.File]::ReadAllText($outFile) } else { $null }
    Assert-Smoke -Label "smoke: cat -o landed the entry bytes at the explicit path" -Condition ($null -ne $landed -and $landed -eq "hello from acceptance smoke`n") -Detail "content: $landed" -LogFile $logFile
    $r = Invoke-Check -Label "cat -o conflict without --overwrite ($variant)" -Exe $cliBin -Arguments @('cat', $archive, 'src/hello.txt', '-o', $outFile) -ExpectExit 1 -MustContain @('error [E_CONFLICT]') -LogFile $logFile
    $r = Invoke-Check -Label "cat -o conflict with --overwrite ($variant)" -Exe $cliBin -Arguments @('cat', $archive, 'src/hello.txt', '-o', $outFile, '--overwrite') -ExpectExit 0 -MustContain @('src/hello.txt') -LogFile $logFile

    $r = Invoke-Check -Label "extract to destination ($variant)" -Exe $cliBin -Arguments @('extract', $archive, '-C', $extractDest, '--json') -ExpectExit 0 -MustContain @('"entries_written"') -LogFile $logFile
    $extracted = Join-Path $extractDest 'src/hello.txt'
    $extractedText = if (Test-Path -LiteralPath $extracted) { [System.IO.File]::ReadAllText($extracted) } else { $null }
    Assert-Smoke -Label "smoke: extract landed src/hello.txt under the destination" -Condition ($null -ne $extractedText -and $extractedText -eq "hello from acceptance smoke`n") -Detail "content: $extractedText" -LogFile $logFile

    # --- plugins smoke with redirected plugin locations ----------------------
    $pluginRoot = Join-Path $smokeDir 'plugin-root'
    $extDir = Join-Path $pluginRoot 'plugins/sample-ext'
    New-Item -ItemType Directory -Force -Path $extDir | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $pluginRoot 'bundled') | Out-Null
    $manifest = @(
        'id = "sample-ext"',
        'name = "Sample External"',
        'version = "1.2.3"',
        'abi = "1"',
        'kind = "archive"',
        'capabilities = { read = true, list = true, extract = true }',
        'entry = "plugin.bin"',
        'description = "acceptance smoke plugin"',
        'license = "MIT"'
    ) -join "`n"
    [System.IO.File]::WriteAllText((Join-Path $extDir 'plugin.toml'), $manifest + "`n")
    $entryName = if ($IsWindows) { 'plugin.bin.exe' } else { 'plugin.bin' }
    $entryPath = Join-Path $extDir $entryName
    [System.IO.File]::WriteAllText($entryPath, "#!/bin/sh`nexit 0`n")
    if (-not $IsWindows) { & chmod +x $entryPath 2>$null | Out-Null }

    # Preferred TUCKVYN_* names; the old TUCKUYN_* spellings remain accepted
    # as deprecated aliases (new name wins, old name is the fallback).
    $savedConfig = $env:TUCKVYN_PLUGIN_CONFIG_DIR
    $savedPlugins = $env:TUCKVYN_PLUGINS_DIR
    $savedBundled = $env:TUCKVYN_BUILTIN_PLUGINS_DIRS
    $env:TUCKVYN_PLUGIN_CONFIG_DIR = $pluginRoot
    $env:TUCKVYN_PLUGINS_DIR = (Join-Path $pluginRoot 'plugins')
    $env:TUCKVYN_BUILTIN_PLUGINS_DIRS = (Join-Path $pluginRoot 'bundled')
    try {
        $r = Invoke-Check -Label "plugins list --json ($variant)" -Exe $cliBin -Arguments @('plugins', 'list', '--json') -ExpectExit 0 -MustContain @('"builtin.zip"', '"builtin.tar"', '"builtin.gz"', '"builtin.7z"', '"sample-ext"', '"abi_ok": true', '"enabled": false', 'user:') -LogFile $logFile
        $plist = $null
        try { $plist = $r.Text | ConvertFrom-Json } catch { }
        $listed = if ($plist) { @($plist.plugins) } else { @() }
        Assert-Smoke -Label "smoke: plugins list --json has four built-ins then the external plugin" -Condition ($listed.Count -eq 5 -and $listed[0].id -eq 'builtin.zip' -and $listed[1].id -eq 'builtin.tar' -and $listed[2].id -eq 'builtin.gz' -and $listed[3].id -eq 'builtin.7z' -and $listed[4].id -eq 'sample-ext' -and $listed[4].enabled -eq $false) -Detail $r.Text -LogFile $logFile

        $r = Invoke-Check -Label "plugins list text ($variant)" -Exe $cliBin -Arguments @('plugins', 'list') -ExpectExit 0 -MustContain @('ID', 'CAPABILITIES', 'builtin.zip', 'sample-ext', 'user:') -LogFile $logFile
        $r = Invoke-Check -Label "plugins test builtin.zip --json ($variant)" -Exe $cliBin -Arguments @('plugins', 'test', 'builtin.zip', '--json') -ExpectExit 0 -MustContain @('"id":"builtin.zip"', '"ok":true', 'built-in plugin handles: zip') -LogFile $logFile
        $r = Invoke-Check -Label "plugins test builtin.zip --archive smoke.zip ($variant)" -Exe $cliBin -Arguments @('plugins', 'test', 'builtin.zip', '--archive', $archive, '--json') -ExpectExit 0 -MustContain @('"id":"builtin.zip"', '"ok":true', 'archive detected as zip and routed to builtin.zip') -LogFile $logFile
        $r = Invoke-Check -Label "plugins test builtin.tar --archive smoke.zip ($variant)" -Exe $cliBin -Arguments @('plugins', 'test', 'builtin.tar', '--archive', $archive, '--json') -ExpectExit 3 -MustContain @('"id":"builtin.tar"', '"ok":false', 'not builtin.tar') -LogFile $logFile
        $r = Invoke-Check -Label "plugins test disabled external ($variant)" -Exe $cliBin -Arguments @('plugins', 'test', 'sample-ext', '--json') -ExpectExit 1 -MustContain @('error [E_PLUGIN_DISABLED]') -LogFile $logFile
        $r = Invoke-Check -Label "plugins test unknown id ($variant)" -Exe $cliBin -Arguments @('plugins', 'test', 'no-such-plugin', '--json') -ExpectExit 1 -MustContain @('error [E_PLUGIN_NOT_FOUND]') -LogFile $logFile
        $r = Invoke-Check -Label "plugins enable builtin.zip ($variant)" -Exe $cliBin -Arguments @('plugins', 'enable', 'builtin.zip') -ExpectExit 1 -MustContain @('error [E_PLUGIN_BUILTIN]') -LogFile $logFile
        $r = Invoke-Check -Label "plugins enable sample-ext --json ($variant)" -Exe $cliBin -Arguments @('plugins', 'enable', 'sample-ext', '--json') -ExpectExit 0 -MustContain @('"id":"sample-ext"', '"enabled":true') -LogFile $logFile
        $cfgPath = Join-Path $pluginRoot 'plugins.json'
        $cfgText = if (Test-Path -LiteralPath $cfgPath) { Get-Content -Raw -LiteralPath $cfgPath } else { '' }
        Assert-Smoke -Label "smoke: plugins enable persisted plugins.json" -Condition ($cfgText -match '"sample-ext"\s*:\s*true') -Detail $cfgText -LogFile $logFile
        $r = Invoke-Check -Label "plugins list --json after enable ($variant)" -Exe $cliBin -Arguments @('plugins', 'list', '--json') -ExpectExit 0 -MustContain @('"id": "sample-ext"') -LogFile $logFile
        $plist2 = $null
        try { $plist2 = $r.Text | ConvertFrom-Json } catch { }
        $extMatches = if ($plist2) { @($plist2.plugins | Where-Object { $_.id -eq 'sample-ext' }) } else { @() }
        $extInfo = if ($extMatches.Count -gt 0) { $extMatches[0] } else { $null }
        Assert-Smoke -Label "smoke: plugins list reflects the enabled external plugin" -Condition ($null -ne $extInfo -and $extInfo.enabled -eq $true -and $extInfo.abi_ok -eq $true) -Detail $r.Text -LogFile $logFile
        $r = Invoke-Check -Label "plugins disable sample-ext --json ($variant)" -Exe $cliBin -Arguments @('plugins', 'disable', 'sample-ext', '--json') -ExpectExit 0 -MustContain @('"id":"sample-ext"', '"enabled":false') -LogFile $logFile
    } finally {
        if ($null -eq $savedConfig) { Remove-Item Env:TUCKVYN_PLUGIN_CONFIG_DIR -ErrorAction SilentlyContinue } else { $env:TUCKVYN_PLUGIN_CONFIG_DIR = $savedConfig }
        if ($null -eq $savedPlugins) { Remove-Item Env:TUCKVYN_PLUGINS_DIR -ErrorAction SilentlyContinue } else { $env:TUCKVYN_PLUGINS_DIR = $savedPlugins }
        if ($null -eq $savedBundled) { Remove-Item Env:TUCKVYN_BUILTIN_PLUGINS_DIRS -ErrorAction SilentlyContinue } else { $env:TUCKVYN_BUILTIN_PLUGINS_DIRS = $savedBundled }
    }

    $smokeTotal = $script:smokePassed + $script:smokeFailed
    $smokeResult = if ($smokeTotal -gt 0 -and $script:smokeFailed -eq 0) { 'PASS' } else { 'FAIL' }
    if ($smokeResult -ne 'PASS') { $overallOk = $false }
    $smokeSummary.Add("| $variant | $smokeTotal | $($script:smokePassed) | $($script:smokeFailed) | $smokeResult |")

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
    $result = if ($SkipTests) {
        if ($smokeResult -eq 'PASS') { 'PASS (smoke only)' } else { 'FAIL' }
    } elseif ($code -eq 0 -and $smokeResult -eq 'PASS') { 'PASS' } else { 'FAIL' }
    $summary.Add("| $variant | $cliMode | $passed | $failed | $ignored | $($skips.Count) | $result |")

    Write-Host ""
    Write-Host "== ${variant}: passed=$passed failed=$failed ignored=$ignored distinct-skips=$($skips.Count) exit=$code"
    Write-Host "== ${variant}: cli-smoke passed=$($script:smokePassed) failed=$($script:smokeFailed) result=$smokeResult"
    foreach ($s in $skips) { Write-Host "   $s" }
}

# --- write summary ---------------------------------------------------------
$summary.Add("")
$summary.Add("## CLI smoke (browse / cat / extract / plugins)")
$summary.Add("")
$summary.Add("| variant | checks | passed | failed | result |")
$summary.Add("|---|---|---|---|---|")
foreach ($row in $smokeSummary) { $summary.Add($row) }
$summary.Add("")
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
