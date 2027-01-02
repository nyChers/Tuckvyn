#requires -Version 7.0
<#
.SYNOPSIS
    Tuckvyn v0.1 throughput baseline: compress + extract of a 64 MiB
    compressible file and a 64 MiB high-entropy file, in both codec variants.

.DESCRIPTION
    For each variant ("hp" default features, "rust" pure-Rust codec mode) the
    release CLI is built into its own target dir (target/bench-hp,
    target/bench-rust), so the two feature sets never mix. For each format the
    variant advertises as writable (zip, tar.gz, 7z), and for each dataset
    (compressible = repeated text, random = Random(seed).NextBytes):
      * create --overwrite is timed N times, median reported;
      * extract is timed N times into a fresh directory, median reported;
      * archive size and compression ratio are recorded.
    Throughput is input-MiB / median-seconds. The result is a markdown table,
    written to target/bench/bench-results.md and, with -UpdateReport, embedded
    into docs/v0.1-test-report.md between the BENCH markers.
    A failing create/extract that reports the transient environment error
    E_IO_PERMISSION (Windows AV/indexer lock on the output directory, see v0.1
    report DEF-06) is retried up to 2 more times; the retry count is recorded
    in the Notes section so a hidden flake can never pass as a clean run.

.PARAMETER SizeMB
    Dataset size in MiB (default 64).

.PARAMETER Iterations
    Timed repetitions per (variant, format, dataset, operation); median is
    reported (default 3).

.PARAMETER Mode
    all (default), hp or rust.

.PARAMETER Formats
    Formats to attempt; default zip,tar.gz,7z. Unsupported ones are recorded.

.PARAMETER UpdateReport
    Replace the <!-- BENCH:BEGIN --> ... <!-- BENCH:END --> block in
    docs/v0.1-test-report.md with the generated table.

.EXAMPLE
    pwsh scripts/bench.ps1
    pwsh scripts/bench.ps1 -Iterations 3 -UpdateReport
#>
param(
    [int]$SizeMB = 64,
    [int]$Iterations = 3,
    [ValidateSet('all', 'hp', 'rust')]
    [string]$Mode = 'all',
    [string[]]$Formats = @('zip', 'tar.gz', '7z'),
    [switch]$UpdateReport
)

$ErrorActionPreference = 'Stop'
if ($SizeMB -lt 1) { throw 'SizeMB must be >= 1' }
if ($Iterations -lt 1) { throw 'Iterations must be >= 1' }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (Test-Path (Join-Path $root 'scripts/rust-env.ps1')) {
    . (Join-Path $root 'scripts/rust-env.ps1')
}
$exeSuffix = if ($IsWindows) { '.exe' } else { '' }

function Get-Median {
    param([double[]]$Values)
    $sorted = @($Values | Sort-Object)
    $n = $sorted.Count
    if ($n -eq 0) { return [double]::NaN }
    if ($n % 2 -eq 1) { return [double]$sorted[[int]($n / 2)] }
    return ([double]$sorted[$n / 2 - 1] + [double]$sorted[$n / 2]) / 2.0
}

# --- datasets --------------------------------------------------------------
$dataDir = Join-Path $root 'target/bench-data'
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$total = [long]$SizeMB * 1MB
$compressiblePath = Join-Path $dataDir "compressible-$($SizeMB)mb.bin"
$randomPath = Join-Path $dataDir "random-$($SizeMB)mb.bin"

if (-not (Test-Path -LiteralPath $compressiblePath) -or (Get-Item -LiteralPath $compressiblePath).Length -ne [long]$SizeMB * 1MB) {
    Write-Host "generating compressible dataset ($SizeMB MiB)..."
    $line = "The quick brown fox jumps over the lazy dog. Tuckvyn v0.1 acceptance baseline. 0123456789`n"
    # A 1 MiB block of repeated ASCII text, tiled $SizeMB times.
    $patternBytes = [System.Text.Encoding]::UTF8.GetBytes(($line * 2000))
    $block = [byte[]]::new(1MB)
    [System.Buffer]::BlockCopy($patternBytes, 0, $block, 0, [Math]::Min($patternBytes.Length, 1MB))
    $buf = [byte[]]::new([int]$SizeMB * 1MB)
    for ($i = 0; $i -lt $SizeMB; $i++) {
        [System.Buffer]::BlockCopy($block, 0, $buf, $i * 1MB, 1MB)
    }
    [System.IO.File]::WriteAllBytes($compressiblePath, $buf)
}
if (-not (Test-Path -LiteralPath $randomPath) -or (Get-Item -LiteralPath $randomPath).Length -ne [long]$SizeMB * 1MB) {
    Write-Host "generating high-entropy dataset ($SizeMB MiB)..."
    $rng = [System.Random]::new(0x5EED1234)
    $buf = [byte[]]::new([int]$SizeMB * 1MB)
    $rng.NextBytes($buf)
    [System.IO.File]::WriteAllBytes($randomPath, $buf)
}
$datasets = @(
    @{ Name = 'compressible'; Path = $compressiblePath },
    @{ Name = 'random'; Path = $randomPath }
)
$inputBytes = (Get-Item -LiteralPath $compressiblePath).Length
foreach ($d in $datasets) {
    $actual = (Get-Item -LiteralPath $d.Path).Length
    if ($actual -ne $inputBytes) { throw "dataset $($d.Name) is $actual bytes, expected $inputBytes" }
}

# --- variant builds --------------------------------------------------------
$modes = if ($Mode -eq 'all') { @('hp', 'rust') } else { @($Mode) }
$workDir = Join-Path $root 'target/bench-work'
New-Item -ItemType Directory -Force -Path $workDir | Out-Null
$rows = [System.Collections.Generic.List[string]]::new()
$rows.Add('| variant | format | dataset | input MiB | archive MiB | ratio | create median s | create MiB/s | extract median s | extract MiB/s | n |')
$rows.Add('|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|')
$notes = [System.Collections.Generic.List[string]]::new()
$failed = $false

foreach ($variant in $modes) {
    if ($variant -eq 'hp') {
        $featArgs = @()
        $targetDir = Join-Path $root 'target/bench-hp'
    } else {
        $featArgs = @('--no-default-features', '--features', 'mode-rust')
        $targetDir = Join-Path $root 'target/bench-rust'
    }
    Write-Host ">> building release CLI ($variant) into $targetDir ..."
    $buildLog = Join-Path $workDir "build-$variant.log"
    $null = & cargo build --release -p tuckvyn-cli @featArgs --target-dir $targetDir 2>&1 | Tee-Object -FilePath $buildLog
    if ($LASTEXITCODE -ne 0) {
        Write-Host "!! release build failed for $variant (see $buildLog)"
        $notes.Add("variant $variant`: release build failed (see $buildLog)")
        $failed = $true
        continue
    }
    $cli = Join-Path $targetDir "release/tuckvyn$exeSuffix"
    if (-not (Test-Path -LiteralPath $cli)) {
        Write-Host "!! CLI binary missing after build: $cli"
        $notes.Add("variant $variant`: CLI binary missing after build")
        $failed = $true
        continue
    }
    $versionText = (& $cli version --json 2>&1 | Out-String).Trim()
    Write-Host "   cli: $versionText"
    $notes.Add("variant $variant`: CLI reports $versionText")
    $infoText = (& $cli info --json 2>&1 | Out-String).Trim()
    $writable = @()
    try {
        $info = $infoText | ConvertFrom-Json
        $writable = @($info.formats | Where-Object { $_.can_write } | ForEach-Object { $_.id })
    } catch {
        Write-Host "!! could not query formats from $variant CLI: $infoText"
        $notes.Add("variant $variant`: `info --json` failed: $infoText")
        $failed = $true
        continue
    }
    Write-Host "   writable formats: $($writable -join ', ')"

    foreach ($format in $Formats) {
        if ($writable -notcontains $format) {
            $rows.Add("| $variant | $format | - | $SizeMB | - | - | n/a | n/a | n/a | n/a | 0 |")
            $notes.Add("variant $variant format $format`: not writable in this build (skip)")
            continue
        }
        $ext = switch ($format) { 'zip' { 'zip' } 'tar.gz' { 'tar.gz' } '7z' { '7z' } default { $format } }
        foreach ($dataset in $datasets) {
            $caseDir = Join-Path $workDir "$variant/$format/$($dataset.Name)"
            New-Item -ItemType Directory -Force -Path $caseDir | Out-Null
            $archivePath = Join-Path $caseDir "out.$ext"

            # --- create ---
            $createTimes = @()
            $createFailure = $null
            $archiveBytes = 0
            $createRetries = 0
            for ($i = 1; $i -le $Iterations; $i++) {
                $attempt = 0
                while ($true) {
                    $attempt++
                    $sw = [System.Diagnostics.Stopwatch]::StartNew()
                    $out = & $cli create $dataset.Path -o $archivePath --format $format --level normal --overwrite --json 2>&1 | Out-String
                    $code = $LASTEXITCODE
                    $sw.Stop()
                    if ($code -eq 0) { break }
                    if ($attempt -le 2 -and $out -match 'E_IO_PERMISSION') {
                        $createRetries++
                        Write-Host ("   retry: {0} {1} {2} create hit transient E_IO_PERMISSION (attempt {3})" -f $variant, $format, $dataset.Name, $attempt)
                        Start-Sleep -Milliseconds 2000
                        continue
                    }
                    $createFailure = "exit $code`: $($out.Trim())"
                    break
                }
                if ($createFailure) { break }
                $createTimes += $sw.Elapsed.TotalSeconds
                if (Test-Path -LiteralPath $archivePath) { $archiveBytes = (Get-Item -LiteralPath $archivePath).Length }
            }
            if ($createRetries -gt 0) {
                $notes.Add("variant $variant format $format dataset $($dataset.Name)`: create retried $createRetries time(s) after transient E_IO_PERMISSION (environment lock, see v0.1 DEF-06)")
            }
            if ($createFailure) {
                $rows.Add("| $variant | $format | $($dataset.Name) | $SizeMB | - | - | FAILED | - | - | - | 0 |")
                $notes.Add("variant $variant format $format dataset $($dataset.Name)`: create failed ($createFailure)")
                $failed = $true
                continue
            }
            $createMedian = Get-Median -Values ([double[]]$createTimes)
            $createRate = if ($createMedian -gt 0) { $SizeMB / $createMedian } else { [double]::NaN }

            # --- extract ---
            $extractTimes = @()
            $extractFailure = $null
            $extractRetries = 0
            for ($i = 1; $i -le $Iterations; $i++) {
                $destDir = Join-Path $caseDir "extract-$i"
                $attempt = 0
                while ($true) {
                    $attempt++
                    if (Test-Path -LiteralPath $destDir) { Remove-Item -Recurse -Force -LiteralPath $destDir -ErrorAction SilentlyContinue }
                    New-Item -ItemType Directory -Force -Path $destDir | Out-Null
                    $sw = [System.Diagnostics.Stopwatch]::StartNew()
                    $out = & $cli extract $archivePath -C $destDir --json 2>&1 | Out-String
                    $code = $LASTEXITCODE
                    $sw.Stop()
                    if ($code -eq 0) { break }
                    if ($attempt -le 2 -and $out -match 'E_IO_PERMISSION') {
                        $extractRetries++
                        Write-Host ("   retry: {0} {1} {2} extract hit transient E_IO_PERMISSION (attempt {3})" -f $variant, $format, $dataset.Name, $attempt)
                        Start-Sleep -Milliseconds 2000
                        continue
                    }
                    $extractFailure = "exit $code`: $($out.Trim())"
                    break
                }
                if ($extractFailure) { break }
                $extractTimes += $sw.Elapsed.TotalSeconds
                Remove-Item -Recurse -Force -LiteralPath $destDir -ErrorAction SilentlyContinue
            }
            if ($extractRetries -gt 0) {
                $notes.Add("variant $variant format $format dataset $($dataset.Name)`: extract retried $extractRetries time(s) after transient E_IO_PERMISSION (environment lock, see v0.1 DEF-06)")
            }
            if ($extractFailure) {
                $notes.Add("variant $variant format $format dataset $($dataset.Name)`: extract failed ($extractFailure)")
                $failed = $true
            }
            $extractMedian = if ($extractTimes.Count -gt 0) { Get-Median -Values ([double[]]$extractTimes) } else { [double]::NaN }
            $extractRate = if ($extractMedian -gt 0) { $SizeMB / $extractMedian } else { [double]::NaN }

            $ratio = if ($inputBytes -gt 0) { $archiveBytes / [double]$inputBytes } else { [double]::NaN }
            $fmt = [System.Globalization.CultureInfo]::InvariantCulture
            $rows.Add(("| {0} | {1} | {2} | {3} | {4:F2} | {5:P1} | {6:F3} | {7:F1} | {8:F3} | {9:F1} | {10} |" -f `
                $variant, $format, $dataset.Name, $SizeMB, ($archiveBytes / 1MB), $ratio, `
                $createMedian, $createRate, $extractMedian, $extractRate, $Iterations))
            Write-Host ("   {0} {1} {2}: create {3:F3}s ({4:F1} MiB/s), extract {5:F3}s ({6:F1} MiB/s), archive {7:F2} MiB" -f `
                $variant, $format, $dataset.Name, $createMedian, $createRate, $extractMedian, $extractRate, ($archiveBytes / 1MB))
            Remove-Item -LiteralPath $archivePath -ErrorAction SilentlyContinue
        }
    }
}

# --- output ----------------------------------------------------------------
$header = [System.Collections.Generic.List[string]]::new()
$header.Add("### Tuckvyn v0.1 performance baseline (generated $(Get-Date -Format 'yyyy-MM-dd HH:mm'))")
$header.Add("")
$header.Add("- dataset: $SizeMB MiB file per run; compressible = repeated text, random = System.Random(0x5EED1234).NextBytes; warm OS cache, no warm-up run, median of $Iterations iterations")
$header.Add("- throughput = input MiB / median seconds (create = pack+compress, extract = decompress+unpack); archive/input ratio printed as a percentage")
$header.Add("- release build; each variant built into its own target dir (target/bench-hp, target/bench-rust) so the feature sets never mix")
$header.Add("- environment: $( [System.Runtime.InteropServices.RuntimeInformation]::OSDescription ); $(rustc --version 2>&1)")
$header.Add("")
$header.AddRange($rows)
if ($notes.Count -gt 0) {
    $header.Add("")
    $header.Add("Notes:")
    foreach ($n in $notes) { $header.Add("- $n") }
}
$text = ($header -join "`n") + "`n"

$outDir = Join-Path $root 'target/bench'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$outFile = Join-Path $outDir 'bench-results.md'
Set-Content -LiteralPath $outFile -Value $text -Encoding utf8
Write-Host ""
Write-Host "results written to $outFile"

if ($UpdateReport) {
    $report = Join-Path $root 'docs/v0.1-test-report.md'
    if (-not (Test-Path -LiteralPath $report)) {
        Write-Host "!! -UpdateReport: $report not found"
        $failed = $true
    } else {
        $content = Get-Content -Raw -LiteralPath $report
        $begin = '<!-- BENCH:BEGIN -->'
        $end = '<!-- BENCH:END -->'
        $bi = $content.IndexOf($begin)
        $ei = $content.IndexOf($end)
        if ($bi -lt 0 -or $ei -lt 0 -or $ei -lt $bi) {
            Write-Host "!! -UpdateReport: BENCH markers not found in $report"
            $failed = $true
        } else {
            $newContent = $content.Substring(0, $bi + $begin.Length) + "`n" + $text + $content.Substring($ei)
            Set-Content -LiteralPath $report -Value $newContent -Encoding utf8 -NoNewline
            Write-Host "report updated: $report"
        }
    }
}

if ($failed) { exit 1 }
exit 0
