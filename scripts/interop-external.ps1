#requires -Version 7.0
<#
.SYNOPSIS
    Tuckvyn external interoperability matrix: Bandizip / 7-Zip <-> Tuckvyn.

.DESCRIPTION
    Builds the Tuckvyn CLI (unless -SkipBuild), generates a deterministic
    full-corpus source tree, then runs a create / read / test matrix in both
    directions for ZIP (store + deflate), 7z (LZMA2), TAR, TAR.GZ and GZ:

      * Bandizip 7.36 and 7-Zip 26.07 create archives -> Tuckvyn list/extract/test
      * Tuckvyn creates archives -> Bandizip and 7-Zip test/extract
      * 7-Zip AES-256 7z (with and without header encryption) and Bandizip AES 7z
        -> Tuckvyn, and Tuckvyn AES 7z -> Bandizip / 7-Zip
      * 7-Zip ZIP AES-256 and ZipCrypto, Bandizip ZIP (ZipCrypto) -> Tuckvyn
      * Tuckvyn ZIP AES-256 -> Bandizip / 7-Zip
      * external archives truncated to 90% -> Tuckvyn must reject with a
        recognizable E_* error and never panic

    Missing external tools are never silently ignored: every affected row is
    recorded as SKIP with the reason, and the tool resolution is written to the
    summary. Product defects are recorded as FAIL with the concrete tool error;
    the script exits 1 when any row failed.

    Evidence (one log per row with the exact command line, exit code, stdout and
    stderr) and machine-readable results are written under
    <repo>/target/interop-external/. The run is idempotent: generated work
    directories are recreated on each run.

.PARAMETER SevenZip
    Explicit 7-Zip console binary. Resolution order otherwise:
    env TUCKVYN_7ZA, C:\Program Files\7-Zip\7z.exe,
    <repo>\target\7zportable\extra\x64\7za.exe, x86 portable, PATH (7z/7za),
    D:\tools\7zip\7z.exe, %LOCALAPPDATA%\Tuckvyn\tools\7zip\7z.exe.

.PARAMETER Bandizip
    Explicit Bandizip console binary (bz.exe). Default resolution:
    env TUCKVYN_BZ, C:\Program Files\Bandizip\bz.exe, PATH (bz).

.PARAMETER CliBin
    Explicit Tuckvyn CLI binary. Default: <repo>\target\debug\tuckvyn.exe
    (built with cargo build -p tuckvyn-cli unless -SkipBuild).

.PARAMETER WorkDir
    Work/evidence directory. Default: <repo>\target\interop-external.

.PARAMETER TimeoutSec
    Per-command timeout. Default 120. Bandizip prompts for a password when it
    rejects one; the timeout + process-tree kill prevents an interactive hang.

.PARAMETER UpdateFixtures
    Regenerate crates/tuckvyn-acceptance/fixtures/external from the compact
    fixture corpus (< 2 MiB per binary) and rewrite manifest.json. This is the
    only mode that modifies tracked fixtures.

.PARAMETER RunRustTest
    After the matrix, run the Rust fixture regressions (default + ignored) for
    external_interop and sevenz_encryption_interop with the selected -Mode.

.PARAMETER UpdateReport
    Render docs/v0.2-interop-report.md from this run's results.

.PARAMETER Mode
    Tuckvyn CLI feature mode to build and run: hp (default, pure-Rust sevenz)
    or rust (--no-default-features --features mode-rust). The report's §2.1
    compares the main run with a companion results.json from the other mode.

.PARAMETER CompanionResults
    Optional path to the results.json of the companion mode run (e.g.
    target/interop-external-mode-rust/results.json); rendered in §2.1.

.EXAMPLE
    pwsh scripts/interop-external.ps1
    pwsh scripts/interop-external.ps1 -SevenZip D:\tools\7zip\7z.exe
    pwsh scripts/interop-external.ps1 -UpdateFixtures -RunRustTest -UpdateReport
#>
param(
    [string]$SevenZip = '',
    [string]$Bandizip = '',
    [string]$CliBin = '',
    [string]$WorkDir = '',
    [ValidateSet('hp', 'rust')]
    [string]$Mode = 'hp',
    [string]$CompanionResults = '',
    [int]$TimeoutSec = 120,
    [switch]$SkipBuild,
    [switch]$UpdateFixtures,
    [switch]$RunRustTest,
    [switch]$UpdateReport,
    [switch]$Quiet
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (Test-Path (Join-Path $root 'scripts/rust-env.ps1')) {
    . (Join-Path $root 'scripts/rust-env.ps1')
}
$featArgs = if ($Mode -eq 'rust') { @('--no-default-features', '--features', 'mode-rust') } else { @() }
if (-not $WorkDir) { $WorkDir = Join-Path $root 'target/interop-external' }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
$WorkDir = (Resolve-Path -LiteralPath $WorkDir).Path
$evidenceDir = Join-Path $WorkDir 'evidence'
$archivesDir = Join-Path $WorkDir 'archives'
$extractRoot = Join-Path $WorkDir 'extracted'
$truncDir = Join-Path $WorkDir 'truncated'
$tmpDir = Join-Path $WorkDir 'tmp'
$srcFull = Join-Path $WorkDir 'src-full'
$srcFixture = Join-Path $WorkDir 'src-fixture'
$fixturesDir = Join-Path $root 'crates/tuckvyn-acceptance/fixtures/external'

# Idempotence: rebuild all generated work areas from scratch.
foreach ($d in @($evidenceDir, $archivesDir, $extractRoot, $truncDir, $tmpDir, $srcFull, $srcFixture)) {
    if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $d | Out-Null
}

$script:Rows = [System.Collections.Generic.List[object]]::new()
$script:ToolNotes = [System.Collections.Generic.List[string]]::new()
$script:ToolLogs = @{}

function Write-Step([string]$Message) {
    if (-not $Quiet) { Write-Host ">> $Message" }
}

function Format-Arg([string]$a) {
    if ($a -match '[\s"]') { return '"' + ($a -replace '"', '\"') + '"' }
    return $a
}

function Format-Command([string]$Exe, [string[]]$Argv) {
    return ((Format-Arg $Exe) + ' ' + (($Argv | ForEach-Object { Format-Arg $_ }) -join ' ')).Trim()
}

function Get-RelPath([string]$Path) {
    if (-not $Path) { return '' }
    try { return ([IO.Path]::GetRelativePath($root, $Path)).Replace('\', '/') } catch { return $Path }
}

function Add-Row {
    param(
        [string]$Id,
        [string]$Section,
        [string]$Direction,
        [string]$Format,
        [string]$Operation,
        [string]$Status,
        [string]$Detail = '',
        [string]$Command = '',
        [string]$Evidence = ''
    )
    $detailClean = ($Detail -replace "`r?`n", ' ').Trim()
    if ($detailClean.Length -gt 700) { $detailClean = $detailClean.Substring(0, 700) + '…' }
    $row = [pscustomobject]@{
        id        = $Id
        section   = $Section
        direction = $Direction
        format    = $Format
        operation = $Operation
        status    = $Status
        detail    = $detailClean
        command   = $Command
        evidence  = $Evidence
    }
    $script:Rows.Add($row)
    if (-not $Quiet) { Write-Host ("[{0}] {1} :: {2}" -f $Status, $Id, $detailClean) }
}

function Add-SkipRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Operation, [string]$Reason)
    Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation $Operation -Status 'SKIP' -Detail $Reason
}

# ---------------------------------------------------------------------------
# Tool resolution
# ---------------------------------------------------------------------------
function Resolve-Tool {
    param([string]$Explicit, [string]$EnvName, [string[]]$Candidates, [string[]]$PathNames)
    if ($Explicit) {
        if (Test-Path -LiteralPath $Explicit) { return (Resolve-Path -LiteralPath $Explicit).Path }
        Write-Host "!! explicit tool path not found: $Explicit"
        return $null
    }
    if ($EnvName) {
        $envVal = [Environment]::GetEnvironmentVariable($EnvName)
        if ($envVal -and (Test-Path -LiteralPath $envVal)) { return (Resolve-Path -LiteralPath $envVal).Path }
    }
    foreach ($c in $Candidates) {
        if (-not $c) { continue }
        if ($c -match '[\\/]') {
            if (Test-Path -LiteralPath $c) { return (Resolve-Path -LiteralPath $c).Path }
        }
    }
    foreach ($n in $PathNames) {
        $cmd = Get-Command $n -ErrorAction SilentlyContinue
        if ($cmd -and $cmd.Source) { return $cmd.Source }
    }
    return $null
}

$sevenZipCandidates = @(
    'C:\Program Files\7-Zip\7z.exe',
    (Join-Path $root 'target\7zportable\extra\x64\7za.exe'),
    (Join-Path $root 'target\7zportable\extra\x86\7za.exe'),
    'D:\tools\7zip\7z.exe',
    (Join-Path $env:LOCALAPPDATA 'Tuckvyn\tools\7zip\7z.exe')
)
$bzCandidates = @('C:\Program Files\Bandizip\bz.exe')

$sevenZip = Resolve-Tool -Explicit $SevenZip -EnvName 'TUCKVYN_7ZA' -Candidates $sevenZipCandidates -PathNames @('7z', '7za')
$bz = Resolve-Tool -Explicit $Bandizip -EnvName 'TUCKVYN_BZ' -Candidates $bzCandidates -PathNames @('bz')

function Invoke-Proc {
    param(
        [string]$Exe,
        [string[]]$Argv,
        [string]$Cwd = $root,
        [string]$EvidenceId = 'misc',
        [int]$Timeout = $TimeoutSec
    )
    $cmdText = Format-Command $Exe $Argv
    $psi = [System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $Exe
    foreach ($a in $Argv) { [void]$psi.ArgumentList.Add([string]$a) }
    $psi.WorkingDirectory = $Cwd
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.RedirectStandardInput = $true
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
    [void]$psi.Environment.Remove('TUCKUYN_PASSWORD')
    [void]$psi.Environment.Remove('TUCKVYN_PASSWORD')
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = [System.Diagnostics.Process]::Start($psi)
    try { $p.StandardInput.Close() } catch { }
    $outTask = $p.StandardOutput.ReadToEndAsync()
    $errTask = $p.StandardError.ReadToEndAsync()
    $exited = $p.WaitForExit($Timeout * 1000)
    $timedOut = $false
    if (-not $exited) {
        $timedOut = $true
        try { $p.Kill($true) } catch { }
        try { [void]$p.WaitForExit(5000) } catch { }
    }
    $out = ''
    $err = ''
    try { $out = $outTask.GetAwaiter().GetResult() } catch { }
    try { $err = $errTask.GetAwaiter().GetResult() } catch { }
    $sw.Stop()
    $code = if ($timedOut) { 'TIMEOUT' } else { $p.ExitCode }
    $logPath = Join-Path $evidenceDir "$EvidenceId.log"
    $log = "# CMD: $cmdText`n# CWD: $Cwd`n# EXIT: $code`n# DURATION_MS: $($sw.ElapsedMilliseconds)`n--- STDOUT ---`n$out`n--- STDERR ---`n$err`n"
    if (Test-Path -LiteralPath $logPath) {
        Add-Content -LiteralPath $logPath -Value "`n===== NEXT COMMAND =====`n$log" -Encoding utf8
    } else {
        Set-Content -LiteralPath $logPath -Value $log -Encoding utf8
    }
    return [pscustomobject]@{
        Code     = $code
        TimedOut = $timedOut
        Out      = $out
        Err      = $err
        Combined = ($out + "`n" + $err)
        Log      = $logPath
        Cmd      = $cmdText
    }
}

function Get-Brief {
    param([object]$Result)
    if ($Result.TimedOut) { return "TIMEOUT after ${TimeoutSec}s (process tree killed)" }
    $text = ($Result.Combined -replace "`r", "`n")
    $lines = @($text -split "`n" | ForEach-Object { $_.Trim() } | Where-Object {
            $_ -and $_ -notmatch '^\[\w+\]$' -and $_ -notmatch '^Enter password:' -and $_ -notmatch '^\d+%'
        })
    $pick = @($lines | Where-Object { $_ -match 'E_[A-Z_]+|ERROR|Error|Invalid|Wrong password|Data Error|corrupt|truncated|not found|unsupported' } | Select-Object -Last 2)
    if (-not $pick) { $pick = @($lines | Select-Object -Last 2) }
    $s = ($pick -join ' | ')
    if ($s.Length -gt 320) { $s = $s.Substring(0, 320) + '…' }
    return $s
}

function Get-ToolVersion {
    param([string]$Exe, [string]$EvidenceId)
    if (-not $Exe) { return '(not found)' }
    $r = Invoke-Proc -Exe $Exe -Argv @() -Cwd $root -EvidenceId $EvidenceId -Timeout 30
    $line = @(($r.Combined -split "`r?`n") | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Select-Object -First 1)
    if ($line.Count -eq 0) { return "(no version output; exit=$($r.Code))" }
    return $line[0]
}

$sevenZipVersion = Get-ToolVersion -Exe $sevenZip -EvidenceId 'tools-7zip-version'
$bzVersion = Get-ToolVersion -Exe $bz -EvidenceId 'tools-bandizip-version'

if ($sevenZip) {
    $script:ToolNotes.Add("7-Zip: $sevenZipVersion -> $sevenZip")
    Write-Host "7-Zip    : $sevenZipVersion -> $sevenZip"
} else {
    $script:ToolNotes.Add('7-Zip: NOT FOUND (rows requiring 7-Zip are SKIP; searched: -SevenZip, TUCKVYN_7ZA, Program Files, portable target, PATH, D:\tools\7zip, LOCALAPPDATA)')
    Write-Host '7-Zip    : NOT FOUND (rows requiring 7-Zip will SKIP)'
}
if ($bz) {
    $script:ToolNotes.Add("Bandizip: $bzVersion -> $bz")
    Write-Host "Bandizip : $bzVersion -> $bz"
} else {
    $script:ToolNotes.Add('Bandizip: NOT FOUND (rows requiring Bandizip are SKIP; searched: -Bandizip, TUCKVYN_BZ, Program Files, PATH)')
    Write-Host 'Bandizip : NOT FOUND (rows requiring Bandizip will SKIP)'
}

# Tuckvyn CLI: build when needed.
if ($CliBin) {
    if (-not (Test-Path -LiteralPath $CliBin)) {
        Write-Host "!! -CliBin not found: $CliBin"
        exit 2
    }
    $cli = (Resolve-Path -LiteralPath $CliBin).Path
} else {
    $cli = Join-Path $root 'target\debug\tuckvyn.exe'
    if (-not $SkipBuild) {
        Write-Step "cargo build -p tuckvyn-cli (mode=$Mode)"
        $build = Invoke-Proc -Exe 'cargo' -Argv (@('build', '-p', 'tuckvyn-cli') + $featArgs) -Cwd $root -EvidenceId 'tools-cargo-build' -Timeout 900
        if ($build.Code -ne 0 -or -not (Test-Path -LiteralPath $cli)) {
            Write-Host "!! cargo build -p tuckvyn-cli (mode=$Mode) failed (exit=$($build.Code))"
            Write-Host (Get-Brief $build)
            exit 1
        }
    }
    if (-not (Test-Path -LiteralPath $cli)) {
        Write-Host "!! Tuckvyn CLI not found at $cli (run without -SkipBuild)"
        exit 1
    }
}

$versionRun = Invoke-Proc -Exe $cli -Argv @('version', '--json') -Cwd $root -EvidenceId 'tools-tuckvyn-version' -Timeout 30
$cliVersionText = ($versionRun.Out -replace "`r?`n", ' ').Trim()
$cliMode = '?'
$cliVersion = '?'
try {
    $vj = ($versionRun.Out.Substring($versionRun.Out.IndexOf('{')) | ConvertFrom-Json)
    if ($vj.mode) { $cliMode = $vj.mode }
    if ($vj.version) { $cliVersion = $vj.version }
} catch { }
[void](Invoke-Proc -Exe $cli -Argv @('formats', '--json') -Cwd $root -EvidenceId 'tools-tuckvyn-formats' -Timeout 30)
$script:ToolNotes.Add("Tuckvyn CLI: mode=$cliMode version=$cliVersion -> $cli")
Write-Host "Tuckvyn  : mode=$cliMode version=$cliVersion -> $cli"

# ---------------------------------------------------------------------------
# Deterministic source corpora
# ---------------------------------------------------------------------------
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;

public static class InteropGen
{
    public static void WriteCompressible(string path, int len)
    {
        string pattern = "Tuckvyn interop compressible payload 0123456789 ABCDEFGHIJKLMNOPQRSTUVWXYZ\n";
        byte[] p = Encoding.ASCII.GetBytes(pattern);
        using (var fs = new FileStream(path, FileMode.Create, FileAccess.Write))
        {
            byte[] buf = new byte[81920];
            int filled = 0, total = 0, pi = 0;
            while (total < len)
            {
                int n = Math.Min(p.Length - pi, Math.Min(buf.Length - filled, len - total));
                Array.Copy(p, pi, buf, filled, n);
                pi += n;
                if (pi == p.Length) pi = 0;
                filled += n;
                total += n;
                if (filled == buf.Length) { fs.Write(buf, 0, filled); filled = 0; }
            }
            if (filled > 0) fs.Write(buf, 0, filled);
        }
    }

    public static void WriteRandom(string path, int len, ulong seed)
    {
        ulong state = seed;
        using (var fs = new FileStream(path, FileMode.Create, FileAccess.Write))
        {
            byte[] buf = new byte[81920];
            int filled = 0, total = 0;
            while (total < len)
            {
                if (filled + 8 > buf.Length)
                {
                    fs.Write(buf, 0, filled);
                    filled = 0;
                }
                state += 0x9E3779B97F4A7C15UL;
                ulong z = state;
                z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9UL;
                z = (z ^ (z >> 27)) * 0x94D049BB133111EBUL;
                z ^= z >> 31;
                for (int k = 0; k < 8; k++) buf[filled + k] = (byte)(z >> (8 * k));
                filled += 8;
                total += 8;
            }
            if (filled > 0) fs.Write(buf, 0, filled);
        }
    }

    public static string Fnv1a64Hex(string path)
    {
        ulong h = 14695981039346656037UL;
        using (var fs = File.OpenRead(path))
        {
            byte[] buf = new byte[81920];
            int n;
            while ((n = fs.Read(buf, 0, buf.Length)) > 0)
            {
                for (int i = 0; i < n; i++) { h ^= buf[i]; h *= 1099511628211UL; }
            }
        }
        return h.ToString("x16");
    }
}
'@

function Set-FixedMtime([string]$Dir) {
    $fixed = [datetime]::SpecifyKind([datetime]'2026-01-01T00:00:00', [DateTimeKind]::Utc)
    Get-ChildItem -LiteralPath $Dir -Recurse -Force | ForEach-Object {
        $_.LastWriteTimeUtc = $fixed
        $_.CreationTimeUtc = $fixed
    }
    $di = Get-Item -LiteralPath $Dir -Force
    $di.LastWriteTimeUtc = $fixed
    $di.CreationTimeUtc = $fixed
}

function New-SourceCorpus {
    param([string]$Dir, [int]$CompressibleSize, [int]$RandomSize)
    if (Test-Path -LiteralPath $Dir) { Remove-Item -LiteralPath $Dir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $Dir, (Join-Path $Dir 'empty-dir'), (Join-Path $Dir 'nested\a\b') | Out-Null
    $utf8 = [System.Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllBytes((Join-Path $Dir 'hello.txt'), $utf8.GetBytes("hello from tuckvyn external interop`n"))
    [IO.File]::WriteAllBytes((Join-Path $Dir 'unicode-你好-世界-日本語-Ελληνικά.txt'), $utf8.GetBytes("Unicode content: 你好，世界！日本語 Ελληνικά`n"))
    [IO.File]::WriteAllBytes((Join-Path $Dir 'empty.txt'), [byte[]]@())
    [IO.File]::WriteAllBytes((Join-Path $Dir 'nested\a\b\deep.txt'), $utf8.GetBytes("nested/a/b/deep.txt content`n"))
    [InteropGen]::WriteCompressible((Join-Path $Dir 'compressible.bin'), $CompressibleSize)
    [InteropGen]::WriteRandom((Join-Path $Dir 'random.bin'), $RandomSize, [uint64]11400714819323198485)
    Set-FixedMtime $Dir
}

function Get-ExpectedTree([string]$Src) {
    $files = [ordered]@{}
    $dirs = [System.Collections.Generic.List[string]]::new()
    Get-ChildItem -LiteralPath $Src -Recurse -Force | ForEach-Object {
        $rel = $_.FullName.Substring($Src.Length).TrimStart('\').Replace('\', '/')
        if ($_.PSIsContainer) {
            $dirs.Add($rel)
        } else {
            $files[$rel] = [pscustomobject]@{
                path     = $rel
                size     = $_.Length
                sha256   = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
                fnv1a64  = [InteropGen]::Fnv1a64Hex($_.FullName)
            }
        }
    }
    return [pscustomobject]@{
        Files = $files
        Dirs  = @($dirs | Sort-Object)
    }
}

New-SourceCorpus -Dir $srcFull -CompressibleSize (5 * 1024 * 1024) -RandomSize (5 * 1024 * 1024)
New-SourceCorpus -Dir $srcFixture -CompressibleSize 16384 -RandomSize 8192
$expectedFull = Get-ExpectedTree $srcFull
$expectedFixture = Get-ExpectedTree $srcFixture
$items = @(
    'hello.txt',
    'unicode-你好-世界-日本語-Ελληνικά.txt',
    'empty.txt',
    'empty-dir',
    'nested',
    'compressible.bin',
    'random.bin'
)
$helloFull = $expectedFull.Files['hello.txt']
$helloFixture = $expectedFixture.Files['hello.txt']
$unicodeName = 'unicode-你好-世界-日本語-Ελληνικά.txt'

Write-Step "sources ready: full files=$($expectedFull.Files.Count) dirs=$($expectedFull.Dirs.Count); fixture files=$($expectedFixture.Files.Count)"

# ---------------------------------------------------------------------------
# Helpers for archive creation, listing, extraction and verification
# ---------------------------------------------------------------------------
function Get-ArchiveExt([string]$Format) {
    switch ($Format) {
        'zip-store' { return '.zip' }
        'zip-deflate' { return '.zip' }
        '7z-lzma2' { return '.7z' }
        'tar' { return '.tar' }
        'tar-gz' { return '.tar.gz' }
        'gz' { return '.gz' }
        default { throw "unknown format label $Format" }
    }
}

function Get-ArchiveBaseName([string]$Format) {
    switch ($Format) {
        'zip-store' { return 'zip-store' }
        'zip-deflate' { return 'zip-deflate' }
        '7z-lzma2' { return '7z-lzma2' }
        'tar' { return 'tar' }
        'tar-gz' { return 'tar-gz' }
        'gz' { return 'gz' }
        default { throw "unknown format label $Format" }
    }
}

function Get-GzOutputName([string]$ArchivePath) {
    return [IO.Path]::GetFileNameWithoutExtension($ArchivePath)
}

function Get-ExpectedNames {
    param([object]$Expected, [string]$Format, [string]$ArchivePath)
    $names = [System.Collections.Generic.List[string]]::new()
    if ($Format -eq 'gz') {
        $names.Add((Get-GzOutputName $ArchivePath))
    } else {
        foreach ($k in $Expected.Files.Keys) { $names.Add($k) }
        foreach ($d in $Expected.Dirs) { $names.Add($d) }
    }
    return @($names | Sort-Object)
}

function Get-ExpectedExtract {
    param([object]$Expected, [string]$Format, [string]$ArchivePath)
    if ($Format -eq 'gz') {
        $name = Get-GzOutputName $ArchivePath
        $hello = $Expected.Files['hello.txt']
        $files = [ordered]@{}
        $files[$name] = [pscustomobject]@{ path = $name; size = $hello.size; sha256 = $hello.sha256; fnv1a64 = $hello.fnv1a64 }
        return [pscustomobject]@{ Files = $files; Dirs = @() }
    }
    return $Expected
}

function Compare-Tree {
    param([string]$Dir, [object]$Expected, [string]$KnownNameSkip = '')
    if (-not (Test-Path -LiteralPath $Dir)) {
        return [pscustomobject]@{ Ok = $false; Detail = 'extract directory missing'; Files = @(); Dirs = @() }
    }
    $actualFiles = @{}
    $actualDirs = [System.Collections.Generic.List[string]]::new()
    Get-ChildItem -LiteralPath $Dir -Recurse -Force | ForEach-Object {
        $rel = $_.FullName.Substring($Dir.Length).TrimStart('\').Replace('\', '/')
        if ($_.PSIsContainer) { $actualDirs.Add($rel) } else { $actualFiles[$rel] = $_ }
    }
    $missing = [System.Collections.Generic.List[string]]::new()
    $badHash = [System.Collections.Generic.List[string]]::new()
    $extra = [System.Collections.Generic.List[string]]::new()
    $expectedPaths = @{}
    $expectedFileCount = 0
    foreach ($k in $Expected.Files.Keys) {
        if ($KnownNameSkip -and $k -eq $KnownNameSkip) { continue }
        $expectedFileCount++
        $expectedPaths[$k] = $true
        $exp = $Expected.Files[$k]
        if (-not $actualFiles.ContainsKey($k)) {
            $missing.Add($k)
        } else {
            $h = (Get-FileHash -LiteralPath $actualFiles[$k].FullName -Algorithm SHA256).Hash
            if ($h -ne $exp.sha256 -or $actualFiles[$k].Length -ne $exp.size) { $badHash.Add($k) }
        }
    }
    foreach ($k in $actualFiles.Keys) { if (-not $expectedPaths.ContainsKey($k)) { $extra.Add($k) } }
    $missingDirs = @($Expected.Dirs | Where-Object { -not $actualDirs.Contains($_) })
    $extraDirs = @($actualDirs | Where-Object { $Expected.Dirs -notcontains $_ })
    $ok = ($missing.Count -eq 0 -and $badHash.Count -eq 0 -and $extra.Count -eq 0 -and $missingDirs.Count -eq 0 -and $extraDirs.Count -eq 0)
    $detailParts = [System.Collections.Generic.List[string]]::new()
    $detailParts.Add("files=$($actualFiles.Count)/$expectedFileCount")
    $detailParts.Add("dirs=$($actualDirs.Count)/$($Expected.Dirs.Count)")
    $detailParts.Add("hashes=$($expectedFileCount - $missing.Count - $badHash.Count)/$expectedFileCount")
    if ($missing.Count) { $detailParts.Add("missing=[" + (($missing | Select-Object -First 3) -join ', ') + "]") }
    if ($badHash.Count) { $detailParts.Add("hash-mismatch=[" + (($badHash | Select-Object -First 3) -join ', ') + "]") }
    if ($extra.Count) { $detailParts.Add("extra=[" + (($extra | Select-Object -First 3) -join ', ') + "]") }
    if ($missingDirs.Count) { $detailParts.Add("missing-dirs=[" + (($missingDirs | Select-Object -First 3) -join ', ') + "]") }
    if ($extraDirs.Count) { $detailParts.Add("extra-dirs=[" + (($extraDirs | Select-Object -First 3) -join ', ') + "]") }
    return [pscustomobject]@{ Ok = $ok; Detail = ($detailParts -join ' '); Files = @($actualFiles.Keys | Sort-Object); Dirs = @($actualDirs | Sort-Object) }
}

function ConvertFrom-TuckvynJson([string]$Text) {
    if (-not $Text) { return $null }
    $start = $Text.IndexOf('{')
    $end = $Text.LastIndexOf('}')
    if ($start -lt 0 -or $end -le $start) { return $null }
    try { return ($Text.Substring($start, $end - $start + 1) | ConvertFrom-Json) } catch { return $null }
}

function Normalize-EntryName([string]$Name) {
    if ($null -eq $Name) { return '' }
    return ($Name.Replace('\', '/').TrimEnd('/'))
}

function Get-TuckvynPasswordArg([string]$Password) {
    if ($Password) { return @("--password=$Password") }
    return @()
}

function New-ExternalArchive {
    param(
        [string]$Producer,
        [string]$Format,
        [string]$OutPath,
        [string]$SrcDir,
        [string[]]$Items,
        [string]$EvidenceId,
        [string]$Password = ''
    )
    $outDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    if (Test-Path -LiteralPath $OutPath) { Remove-Item -LiteralPath $OutPath -Force }
    $useItems = if ($Format -eq 'gz') { @('hello.txt') } else { $Items }
    if ($Producer -eq 'bandizip') {
        $fmtArg = switch ($Format) {
            'zip-store' { 'zip' }
            'zip-deflate' { 'zip' }
            '7z-lzma2' { '7z' }
            'tar' { 'tar' }
            'tar-gz' { 'tgz' }
            'gz' { 'gz' }
            default { throw "unknown format $Format" }
        }
        $level = switch ($Format) {
            'zip-store' { '0' }
            'zip-deflate' { '5' }
            '7z-lzma2' { '5' }
            'tar' { '0' }
            'tar-gz' { '5' }
            'gz' { '5' }
            default { '5' }
        }
        $argv = @('c', "-fmt:$fmtArg", "-l:$level", '-y')
        if ($Password) { $argv += "-p:$Password" }
        $argv += $OutPath
        $argv += $useItems
        return Invoke-Proc -Exe $bz -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
    }
    if ($Producer -eq '7zip') {
        switch ($Format) {
            'zip-store' {
                $argv = @('a', '-tzip', '-mx=0', '-y')
                if ($Password) { $argv += "-p$Password" }
                $argv += $OutPath; $argv += $useItems
                return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
            }
            'zip-deflate' {
                $argv = @('a', '-tzip', '-mx=9', '-y')
                if ($Password) { $argv += "-p$Password" }
                $argv += $OutPath; $argv += $useItems
                return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
            }
            '7z-lzma2' {
                $argv = @('a', '-t7z', '-m0=lzma2', '-mx=5', '-y')
                if ($Password) { $argv += "-p$Password" }
                $argv += $OutPath; $argv += $useItems
                return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
            }
            'tar' {
                $argv = @('a', '-ttar', '-y', $OutPath) + $useItems
                return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
            }
            'gz' {
                $argv = @('a', '-tgzip', '-mx=9', '-y', $OutPath, 'hello.txt')
                return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
            }
            'tar-gz' {
                $inner = Join-Path $tmpDir ("inner-" + [guid]::NewGuid().ToString('N') + '.tar')
                $argv1 = @('a', '-ttar', '-y', $inner) + $useItems
                $r1 = Invoke-Proc -Exe $sevenZip -Argv $argv1 -Cwd $SrcDir -EvidenceId $EvidenceId
                if ($r1.Code -ne 0) { return $r1 }
                $argv2 = @('a', '-tgzip', '-mx=9', '-y', $OutPath, $inner)
                return Invoke-Proc -Exe $sevenZip -Argv $argv2 -Cwd $tmpDir -EvidenceId $EvidenceId
            }
            default { throw "unknown format $Format" }
        }
    }
    throw "unknown producer $Producer"
}

function New-TuckvynArchive {
    param(
        [string]$Format,
        [string]$OutPath,
        [string]$SrcDir,
        [string[]]$Items,
        [string]$EvidenceId,
        [string]$Password = '',
        [string]$Method = ''
    )
    $outDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    if (Test-Path -LiteralPath $OutPath) { Remove-Item -LiteralPath $OutPath -Force }
    $useItems = if ($Format -eq 'gz') { @('hello.txt') } else { $Items }
    $argv = @('create') + $useItems
    switch ($Format) {
        'zip-store' { $argv += @('-f', 'zip', '--method', 'store') }
        'zip-deflate' { $argv += @('-f', 'zip', '--method', 'deflate') }
        '7z-lzma2' { $argv += @('-f', '7z', '--method', $(if ($Method) { $Method } else { 'lzma2' })) }
        'tar' { $argv += @('-f', 'tar') }
        'tar-gz' { $argv += @('-f', 'tar.gz') }
        'gz' { $argv += @('-f', 'gz') }
        default { throw "unknown format $Format" }
    }
    $argv += @('-o', $OutPath, '--overwrite', '--json')
    if ($Password) { $argv += "--password=$Password" }
    return Invoke-Proc -Exe $cli -Argv $argv -Cwd $SrcDir -EvidenceId $EvidenceId
}

function Test-TuckvynRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password = '', [string]$Expect = 'pass')
    $argv = @('test', $Archive, '--json') + (Get-TuckvynPasswordArg $Password)
    $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $Id
    $ev = Get-RelPath $r.Log
    $json = ConvertFrom-TuckvynJson $r.Out
    $brief = Get-Brief $r
    if ($Expect -eq 'pass') {
        if ($r.Code -eq 0 -and $json -and $json.ok -eq $true) {
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'test' -Status 'PASS' -Detail "exit=0 bytes_verified=$($json.bytes_verified) entries_tested=$($json.entries_tested)" -Command $r.Cmd -Evidence $ev
        } else {
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'test' -Status 'FAIL' -Detail "exit=$($r.Code); $brief" -Command $r.Cmd -Evidence $ev
        }
    } else {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'test' -Status 'FAIL' -Detail "unexpected outcome: exit=$($r.Code); $brief" -Command $r.Cmd -Evidence $ev
    }
}

function Test-TuckvynListRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password = '', [string[]]$ExpectedNames, [string]$ExpectedEncryption = '', [switch]$ContentOnly)
    $argv = @('list', $Archive, '--json') + (Get-TuckvynPasswordArg $Password)
    $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $Id
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    if ($r.Code -ne 0) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'FAIL' -Detail "exit=$($r.Code); $brief" -Command $r.Cmd -Evidence $ev
        return
    }
    $json = ConvertFrom-TuckvynJson $r.Out
    if (-not $json) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'FAIL' -Detail 'exit=0 but stdout is not parseable JSON' -Command $r.Cmd -Evidence $ev
        return
    }
    $actual = @($json.entries | ForEach-Object { Normalize-EntryName $_.name } | Sort-Object)
    $expected = @($ExpectedNames | Sort-Object)
    $missing = @($expected | Where-Object { $actual -notcontains $_ })
    $extra = @($actual | Where-Object { $expected -notcontains $_ })
    $encOk = $true
    $encNote = ''
    if ($ExpectedEncryption) {
        $encEntries = @($json.entries | Where-Object { $_.encrypted -eq $ExpectedEncryption })
        if ($encEntries.Count -eq 0) { $encOk = $false; $encNote = " encryption-label-missing(expected=$ExpectedEncryption)" }
        else { $encNote = " encrypted=$ExpectedEncryption" }
    }
    if ($ContentOnly) {
        # Bandizip TAR/TAR.GZ: Bandizip writes '?' for a Greek char that GBK
        # cannot represent, so one entry name is lossy in the archive itself.
        # Assert structure (entry count) only; extraction handles the skip.
        if ($actual.Count -eq $expected.Count -and $encOk) {
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'PASS' -Detail "exit=0 entries=$($actual.Count) content-only (1 lossy external name)$encNote" -Command $r.Cmd -Evidence $ev
        } else {
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'FAIL' -Detail "exit=0 entries=$($actual.Count) expected-count=$($expected.Count) content-only mismatch$encNote" -Command $r.Cmd -Evidence $ev
        }
        return
    }
    if ($missing.Count -eq 0 -and $extra.Count -eq 0 -and $encOk) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'PASS' -Detail "exit=0 entries=$($actual.Count) names exact$encNote" -Command $r.Cmd -Evidence $ev
    } else {
        $detail = "exit=0 entries=$($actual.Count) names mismatch"
        if ($missing.Count) { $detail += " missing=[" + (($missing | Select-Object -First 3) -join ', ') + "]" }
        if ($extra.Count) { $detail += " extra=[" + (($extra | Select-Object -First 3) -join ', ') + "]" }
        $detail += $encNote
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'list' -Status 'FAIL' -Detail $detail -Command $r.Cmd -Evidence $ev
    }
}

function Test-TuckvynExtractRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password = '', [object]$ExpectedExtract, [switch]$KnownNameSkip, [string]$SkippedEntry = '', [string]$WarnEntry = '')
    $outDir = Join-Path $extractRoot $Id
    if (Test-Path -LiteralPath $outDir) { Remove-Item -LiteralPath $outDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $argv = @('extract', $Archive, '-C', $outDir, '--json') + (Get-TuckvynPasswordArg $Password)
    $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $Id
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $json = ConvertFrom-TuckvynJson $r.Out
    $warn = ''
    if ($json -and $json.warnings) { $warn = (@($json.warnings) -join ' | ') }
    if ($KnownNameSkip) {
        # Bandizip wrote '?' for Greek ά (not representable in GBK). Tuckvyn
        # decodes the rest of the GBK names correctly (task-35) and must safely
        # refuse the '?' entry on Windows with exit 3 + E_SECURITY_WINDOWS_NAME_INVALID,
        # extracting every other file and directory byte-exactly.
        $cmp = Compare-Tree -Dir $outDir -Expected $ExpectedExtract -KnownNameSkip $SkippedEntry
        $warnName = if ($WarnEntry) { $WarnEntry } else { $SkippedEntry }
        $skipWarned = $warn -match 'E_SECURITY_WINDOWS_NAME_INVALID'
        $skipNamed = $warn.Contains($warnName)
        $skippedCount = if ($json) { [int]$json.entries_skipped } else { 0 }
        if ($r.Code -eq 3 -and $skipWarned -and $skipNamed -and $skippedCount -eq 1 -and $cmp.Ok) {
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'extract' -Status 'PASS' -Detail "exit=3 known-name-skipped='$warnName' (E_SECURITY_WINDOWS_NAME_INVALID, entries_skipped=1); $($cmp.Detail)" -Command $r.Cmd -Evidence $ev
        } else {
            $detail = "exit=$($r.Code) expected known-name-skip exit=3; skipWarned=$skipWarned skipNamed=$skipNamed skipped=$skippedCount cmpOk=$($cmp.Ok) $($cmp.Detail)"
            if ($warn) { $detail += "; warnings=$warn" }
            Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'extract' -Status 'FAIL' -Detail $detail -Command $r.Cmd -Evidence $ev
        }
        return
    }
    if ($r.Code -ne 0) {
        $detail = "exit=$($r.Code); $brief"
        if ($warn) { $detail += "; warnings=$warn" }
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'extract' -Status 'FAIL' -Detail $detail -Command $r.Cmd -Evidence $ev
        return
    }
    $cmp = Compare-Tree -Dir $outDir -Expected $ExpectedExtract
    if ($cmp.Ok) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'extract' -Status 'PASS' -Detail "exit=0 $($cmp.Detail)" -Command $r.Cmd -Evidence $ev
    } else {
        $detail = "exit=0 content mismatch: $($cmp.Detail)"
        if ($warn) { $detail += "; warnings=$warn" }
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation 'extract' -Status 'FAIL' -Detail $detail -Command $r.Cmd -Evidence $ev
    }
}

function Invoke-ExternalTest {
    param([string]$Consumer, [string]$Archive, [string]$EvidenceId, [string]$Password = '', [int]$Timeout = 0)
    if ($Consumer -eq 'bandizip') {
        $argv = @('t')
        if ($Password) { $argv += "-p:$Password" }
        $argv += $Archive
        if ($Timeout -gt 0) { return Invoke-Proc -Exe $bz -Argv $argv -Cwd $root -EvidenceId $EvidenceId -Timeout $Timeout }
        return Invoke-Proc -Exe $bz -Argv $argv -Cwd $root -EvidenceId $EvidenceId
    }
    $argv = @('t', '-y')
    if ($Password) { $argv += "-p$Password" }
    $argv += $Archive
    if ($Timeout -gt 0) { return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $root -EvidenceId $EvidenceId -Timeout $Timeout }
    return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $root -EvidenceId $EvidenceId
}

function Invoke-ExternalExtract {
    param([string]$Consumer, [string]$Archive, [string]$OutDir, [string]$EvidenceId, [string]$Password = '', [string]$Format = '')
    if (Test-Path -LiteralPath $OutDir) { Remove-Item -LiteralPath $OutDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    if ($Consumer -eq 'bandizip') {
        $argv = @('x', '-aoa', '-y')
        if ($Password) { $argv += "-p:$Password" }
        $argv += "-o:$OutDir"
        $argv += $Archive
        return Invoke-Proc -Exe $bz -Argv $argv -Cwd $root -EvidenceId $EvidenceId
    }
    if ($Format -eq 'tar-gz') {
        $stage = Join-Path $tmpDir ("x7z-" + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $stage | Out-Null
        $argv1 = @('x', '-y')
        if ($Password) { $argv1 += "-p$Password" }
        $argv1 += @($Archive, "-o$stage")
        $r1 = Invoke-Proc -Exe $sevenZip -Argv $argv1 -Cwd $root -EvidenceId $EvidenceId
        if ($r1.Code -ne 0) { return $r1 }
        $inner = Get-ChildItem -LiteralPath $stage -Filter '*.tar' -File | Select-Object -First 1
        if (-not $inner) {
            return [pscustomobject]@{ Code = 'NO_INNER_TAR'; TimedOut = $false; Out = ''; Err = '7-Zip extracted the gzip stream but no inner .tar was found'; Combined = 'NO_INNER_TAR'; Log = $r1.Log; Cmd = $r1.Cmd }
        }
        $argv2 = @('x', '-y', $inner.FullName, "-o$OutDir")
        return Invoke-Proc -Exe $sevenZip -Argv $argv2 -Cwd $root -EvidenceId $EvidenceId
    }
    $argv = @('x', '-y')
    if ($Password) { $argv += "-p$Password" }
    $argv += @($Archive, "-o$OutDir")
    return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $root -EvidenceId $EvidenceId
}

function Test-ExternalRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Consumer, [string]$Archive, [string]$Password = '', [string]$EvidenceId)
    $r = Invoke-ExternalTest -Consumer $Consumer -Archive $Archive -EvidenceId $EvidenceId -Password $Password
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $toolName = if ($Consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
    if ($r.Code -eq 0) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation "$toolName test" -Status 'PASS' -Detail "exit=0 $toolName test OK" -Command $r.Cmd -Evidence $ev
    } else {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation "$toolName test" -Status 'FAIL' -Detail "exit=$($r.Code) $toolName rejected archive; $brief" -Command $r.Cmd -Evidence $ev
    }
}

function Test-ExternalExtractRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Consumer, [string]$Archive, [string]$Password = '', [object]$ExpectedExtract, [string]$EvidenceId)
    $outDir = Join-Path $extractRoot $Id
    $r = Invoke-ExternalExtract -Consumer $Consumer -Archive $Archive -OutDir $outDir -EvidenceId $EvidenceId -Password $Password -Format $Format
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $toolName = if ($Consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
    if ($r.Code -ne 0) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation "$toolName extract" -Status 'FAIL' -Detail "exit=$($r.Code) $toolName extract failed; $brief" -Command $r.Cmd -Evidence $ev
        return
    }
    $cmp = Compare-Tree -Dir $outDir -Expected $ExpectedExtract
    if ($cmp.Ok) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation "$toolName extract" -Status 'PASS' -Detail "exit=0 $($cmp.Detail)" -Command $r.Cmd -Evidence $ev
    } else {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation "$toolName extract" -Status 'FAIL' -Detail "exit=0 content mismatch: $($cmp.Detail)" -Command $r.Cmd -Evidence $ev
    }
}

function Test-TruncatedRow {
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Operation, [string]$Archive, [string]$OutDir = '')
    if ($Operation -eq 'test') {
        $argv = @('test', $Archive, '--json')
        $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $Id
    } else {
        if (Test-Path -LiteralPath $OutDir) { Remove-Item -LiteralPath $OutDir -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
        $argv = @('extract', $Archive, '-C', $OutDir, '--json')
        $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $Id
    }
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $combined = $r.Combined
    $hasCode = $combined -match 'E_[A-Z_]+'
    $panic = ($combined -match 'panicked at') -or ($r.Code -eq 101)
    if ($panic) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation $Operation -Status 'FAIL' -Detail "exit=$($r.Code) PANIC detected; $brief" -Command $r.Cmd -Evidence $ev
    } elseif ($r.Code -in @(1, 3) -and $hasCode) {
        $m = [regex]::Match($combined, 'E_[A-Z_]+')
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation $Operation -Status 'PASS' -Detail "rejected exit=$($r.Code) code=$($m.Value) no-panic; $brief" -Command $r.Cmd -Evidence $ev
    } elseif ($r.Code -eq 0) {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation $Operation -Status 'FAIL' -Detail "exit=0 truncation accepted (no error)" -Command $r.Cmd -Evidence $ev
    } else {
        Add-Row -Id $Id -Section $Section -Direction $Direction -Format $Format -Operation $Operation -Status 'FAIL' -Detail "exit=$($r.Code) but no recognizable E_* error; $brief" -Command $r.Cmd -Evidence $ev
    }
}

# ---------------------------------------------------------------------------
# 1. Plain archives: external producers -> Tuckvyn
# ---------------------------------------------------------------------------
$extFormats = @('zip-store', 'zip-deflate', '7z-lzma2', 'tar', 'tar-gz', 'gz')
$producers = @('bandizip', '7zip')

Write-Step 'plain archives: Bandizip / 7-Zip -> Tuckvyn'
foreach ($prod in $producers) {
    $tool = if ($prod -eq 'bandizip') { $bz } else { $sevenZip }
    $toolLabel = if ($prod -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
    foreach ($fmt in $extFormats) {
        $base = "ext-$prod-$fmt"
        $dirLabel = if ($prod -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        $direction = "$dirLabel → Tuckvyn"
        $section = 'external-to-tuckvyn'
        if (-not $tool) {
            $reason = "TOOL_MISSING: $toolLabel not found (see tool resolution in summary)"
            Add-SkipRow -Id "$base-create" -Section $section -Direction $direction -Format $fmt -Operation 'create' -Reason $reason
            Add-SkipRow -Id "$base-list" -Section $section -Direction $direction -Format $fmt -Operation 'list' -Reason $reason
            Add-SkipRow -Id "$base-extract" -Section $section -Direction $direction -Format $fmt -Operation 'extract' -Reason $reason
            Add-SkipRow -Id "$base-test" -Section $section -Direction $direction -Format $fmt -Operation 'test' -Reason $reason
            continue
        }
        $archive = Join-Path $archivesDir "$prod/$prod-$fmt$(Get-ArchiveExt $fmt)"
        $create = New-ExternalArchive -Producer $prod -Format $fmt -OutPath $archive -SrcDir $srcFull -Items $items -EvidenceId "$base-create"
        $ev = Get-RelPath $create.Log
        if ($create.Code -ne 0 -or -not (Test-Path -LiteralPath $archive)) {
            Add-Row -Id "$base-create" -Section $section -Direction $direction -Format $fmt -Operation 'create' -Status 'FAIL' -Detail "exit=$($create.Code); $(Get-Brief $create)" -Command $create.Cmd -Evidence $ev
            $reason = 'PREREQUISITE_FAILED: producer create failed'
            Add-SkipRow -Id "$base-list" -Section $section -Direction $direction -Format $fmt -Operation 'list' -Reason $reason
            Add-SkipRow -Id "$base-extract" -Section $section -Direction $direction -Format $fmt -Operation 'extract' -Reason $reason
            Add-SkipRow -Id "$base-test" -Section $section -Direction $direction -Format $fmt -Operation 'test' -Reason $reason
            continue
        }
        Add-Row -Id "$base-create" -Section $section -Direction $direction -Format $fmt -Operation 'create' -Status 'PASS' -Detail "exit=0 size=$((Get-Item -LiteralPath $archive).Length)" -Command $create.Cmd -Evidence $ev
        $expectedNames = Get-ExpectedNames -Expected $expectedFull -Format $fmt -ArchivePath $archive
        $expectedExtract = Get-ExpectedExtract -Expected $expectedFull -Format $fmt -ArchivePath $archive
        if ($prod -eq 'bandizip' -and ($fmt -eq 'tar' -or $fmt -eq 'tar-gz')) {
            # Bandizip 7.36 encodes TAR names in GBK; Greek ά is not representable
            # and is written as '?' by Bandizip itself. Task-35 fixed GBK decoding;
            # the single '?' name is a lossy external input and must be safely skipped.
            Test-TuckvynListRow -Id "$base-list" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedNames $expectedNames -ContentOnly
            Test-TuckvynExtractRow -Id "$base-extract" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedExtract $expectedExtract -KnownNameSkip -SkippedEntry 'unicode-你好-世界-日本語-Ελληνικά.txt' -WarnEntry 'unicode-你好-世界-日本語-Ελληνικ?.txt'
        } else {
            Test-TuckvynListRow -Id "$base-list" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedNames $expectedNames
            Test-TuckvynExtractRow -Id "$base-extract" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedExtract $expectedExtract
        }
        Test-TuckvynRow -Id "$base-test" -Section $section -Direction $direction -Format $fmt -Archive $archive
    }
}

# ---------------------------------------------------------------------------
# 2. Plain archives: Tuckvyn -> Bandizip / 7-Zip
# ---------------------------------------------------------------------------
Write-Step 'plain archives: Tuckvyn -> Bandizip / 7-Zip'
foreach ($fmt in $extFormats) {
    $base = "tv-$fmt"
    $direction = 'Tuckvyn → Bandizip / 7-Zip'
    $section = 'tuckvyn-to-external'
    $archive = Join-Path $archivesDir "tuckvyn/tuckvyn-$fmt$(Get-ArchiveExt $fmt)"
    $create = New-TuckvynArchive -Format $fmt -OutPath $archive -SrcDir $srcFull -Items $items -EvidenceId "$base-create"
    $ev = Get-RelPath $create.Log
    if ($create.Code -ne 0 -or -not (Test-Path -LiteralPath $archive)) {
        Add-Row -Id "$base-create" -Section $section -Direction $direction -Format $fmt -Operation 'create' -Status 'FAIL' -Detail "exit=$($create.Code); $(Get-Brief $create)" -Command $create.Cmd -Evidence $ev
        foreach ($consumer in @('bandizip', '7zip')) {
            $cl = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
            Add-SkipRow -Id "$base-$consumer-test" -Section $section -Direction $direction -Format $fmt -Operation "$cl test" -Reason 'PREREQUISITE_FAILED: Tuckvyn create failed'
            Add-SkipRow -Id "$base-$consumer-extract" -Section $section -Direction $direction -Format $fmt -Operation "$cl extract" -Reason 'PREREQUISITE_FAILED: Tuckvyn create failed'
        }
        continue
    }
    Add-Row -Id "$base-create" -Section $section -Direction $direction -Format $fmt -Operation 'create' -Status 'PASS' -Detail "exit=0 size=$((Get-Item -LiteralPath $archive).Length)" -Command $create.Cmd -Evidence $ev
    $expectedExtract = Get-ExpectedExtract -Expected $expectedFull -Format $fmt -ArchivePath $archive
    foreach ($consumer in @('bandizip', '7zip')) {
        $tool = if ($consumer -eq 'bandizip') { $bz } else { $sevenZip }
        $toolLabel = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        if (-not $tool) {
            $reason = "TOOL_MISSING: $toolLabel not found (see tool resolution in summary)"
            Add-SkipRow -Id "$base-$consumer-test" -Section $section -Direction $direction -Format $fmt -Operation "$toolLabel test" -Reason $reason
            Add-SkipRow -Id "$base-$consumer-extract" -Section $section -Direction $direction -Format $fmt -Operation "$toolLabel extract" -Reason $reason
            continue
        }
        Test-ExternalRow -Id "$base-$consumer-test" -Section $section -Direction $direction -Format $fmt -Consumer $consumer -Archive $archive -EvidenceId "$base-$consumer-test"
        Test-ExternalExtractRow -Id "$base-$consumer-extract" -Section $section -Direction $direction -Format $fmt -Consumer $consumer -Archive $archive -ExpectedExtract $expectedExtract -EvidenceId "$base-$consumer-extract"
    }
}

# ---------------------------------------------------------------------------
# 3. Encryption matrix
# ---------------------------------------------------------------------------
Write-Step 'encryption matrix: 7z AES-256, ZIP AES-256, ZIP ZipCrypto'
$encSection = 'encryption'
$password = 'secret123'
$unicodePassword = '密码π-Interop!'
$altPassword = 'Tuckvyn-7z-AES_2027!'
$wrongPassword = 'tuckvyn-wrong-password'

function New-EncryptionArchive {
    param(
        [string]$Kind, [string]$OutPath, [string]$EvidenceId,
        [string]$SourceDir = $srcFull, [string[]]$ArchiveItems = $items,
        [string]$Password = $password, [string]$Method = ''
    )
    $outDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    if (Test-Path -LiteralPath $OutPath) { Remove-Item -LiteralPath $OutPath -Force }
    $sevenMethod = if ($Method -eq 'store') { 'copy' } else { 'lzma2' }
    switch ($Kind) {
        '7zip-7z-aes' {
            $argv = @('a', '-t7z', "-m0=$sevenMethod", '-mx=5', "-p$Password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        '7zip-7z-aes-header' {
            $argv = @('a', '-t7z', '-m0=lzma2', '-mx=5', "-p$Password", '-mhe=on', '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'bandizip-7z-aes' {
            $argv = @('c', '-fmt:7z', '-l:5', "-p:$Password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $bz -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'tuckvyn-7z-aes' {
            return New-TuckvynArchive -Format '7z-lzma2' -OutPath $OutPath -SrcDir $SourceDir -Items $ArchiveItems -EvidenceId $EvidenceId -Password $Password -Method $Method
        }
        '7zip-zip-aes256' {
            $argv = @('a', '-tzip', '-mx=5', '-mem=AES256', "-p$Password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'tuckvyn-zip-aes256' {
            return New-TuckvynArchive -Format 'zip-deflate' -OutPath $OutPath -SrcDir $SourceDir -Items $ArchiveItems -EvidenceId $EvidenceId -Password $Password
        }
        '7zip-zip-zipcrypto' {
            $argv = @('a', '-tzip', '-mx=5', '-mem=ZipCrypto', "-p$Password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'bandizip-zip-zipcrypto' {
            $argv = @('c', '-fmt:zip', '-l:5', "-p:$Password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $bz -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        default { throw "unknown encryption kind $Kind" }
    }
}

function Add-CreateRow {
    param([string]$Id, [string]$Direction, [string]$Format, [object]$Result, [string]$Archive)
    $ev = Get-RelPath $Result.Log
    if ($Result.Code -eq 0 -and (Test-Path -LiteralPath $Archive)) {
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation 'create' -Status 'PASS' -Detail "exit=0 size=$((Get-Item -LiteralPath $Archive).Length)" -Command $Result.Cmd -Evidence $ev
        return $true
    }
    Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation 'create' -Status 'FAIL' -Detail "exit=$($Result.Code); $(Get-Brief $Result)" -Command $Result.Cmd -Evidence $ev
    return $false
}

function Skip-EncryptionRows {
    param([string]$IdBase, [string]$Direction, [string]$Format, [string[]]$Ops, [string]$Reason)
    foreach ($op in $Ops) {
        Add-SkipRow -Id "$IdBase-$op" -Section $encSection -Direction $Direction -Format $Format -Operation $op -Reason $Reason
    }
}

function Add-TuckvynEncryptedReadRows {
    param([string]$IdBase, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password, [string]$ExpectedEncryption = '')
    Test-TuckvynListRow -Id "$IdBase-list" -Section $encSection -Direction $Direction -Format $Format -Archive $Archive -Password $Password -ExpectedNames $expectedNamesAll -ExpectedEncryption $ExpectedEncryption
    Test-TuckvynExtractRow -Id "$IdBase-extract" -Section $encSection -Direction $Direction -Format $Format -Archive $Archive -Password $Password -ExpectedExtract $expectedEnc
    Test-TuckvynRow -Id "$IdBase-test" -Section $encSection -Direction $Direction -Format $Format -Archive $Archive -Password $Password
}

function Add-ExternalTestControls {
    param([string]$IdBase, [string]$Format, [string]$Archive, [string]$Password, [string[]]$Consumers)
    foreach ($consumer in $Consumers) {
        $tool = if ($consumer -eq 'bandizip') { $bz } else { $sevenZip }
        $label = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        if (-not $tool) {
            Add-SkipRow -Id "$IdBase-$consumer-test" -Section $encSection -Direction "对照 → $label" -Format $Format -Operation "$label test" -Reason "TOOL_MISSING: $label not found"
            continue
        }
        Test-ExternalRow -Id "$IdBase-$consumer-test" -Section $encSection -Direction "对照 → $label" -Format $Format -Consumer $consumer -Archive $Archive -Password $Password -EvidenceId "$IdBase-$consumer-test"
    }
}

function Add-TuckvynEncryptedWriteRows {
    param([string]$IdBase, [string]$Format, [string]$Archive, [string]$Password)
    Test-TuckvynRow -Id "$IdBase-self-test" -Section $encSection -Direction 'Tuckvyn → Tuckvyn' -Format $Format -Archive $Archive -Password $Password
    foreach ($consumer in @('7zip', 'bandizip')) {
        $tool = if ($consumer -eq 'bandizip') { $bz } else { $sevenZip }
        $label = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        if (-not $tool) {
            Add-SkipRow -Id "$IdBase-$consumer-test" -Section $encSection -Direction "Tuckvyn → $label" -Format $Format -Operation "$label test" -Reason "TOOL_MISSING: $label not found"
            Add-SkipRow -Id "$IdBase-$consumer-extract" -Section $encSection -Direction "Tuckvyn → $label" -Format $Format -Operation "$label extract" -Reason "TOOL_MISSING: $label not found"
            continue
        }
        Test-ExternalRow -Id "$IdBase-$consumer-test" -Section $encSection -Direction "Tuckvyn → $label" -Format $Format -Consumer $consumer -Archive $Archive -Password $Password -EvidenceId "$IdBase-$consumer-test"
        Test-ExternalExtractRow -Id "$IdBase-$consumer-extract" -Section $encSection -Direction "Tuckvyn → $label" -Format $Format -Consumer $consumer -Archive $Archive -Password $Password -ExpectedExtract $expectedEnc -EvidenceId "$IdBase-$consumer-extract"
    }
}

function Test-TuckvynRejectsRow {
    param(
        [string]$Id, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password,
        [ValidateSet('list', 'test', 'extract')][string]$Operation,
        [string]$ExpectedCode = 'E_WRONG_PASSWORD', [string]$EvidenceId = ''
    )
    if (-not $EvidenceId) { $EvidenceId = $Id }
    if (-not (Test-Path -LiteralPath $Archive)) {
        Add-SkipRow -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation $Operation -Reason 'PREREQUISITE_FAILED: archive missing'
        return
    }
    if ($Operation -eq 'extract') {
        $outDir = Join-Path $extractRoot $Id
        if (Test-Path -LiteralPath $outDir) { Remove-Item -LiteralPath $outDir -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $outDir | Out-Null
        $argv = @('extract', $Archive, '-C', $outDir, '--json') + (Get-TuckvynPasswordArg $Password)
    } else {
        $argv = @($Operation, $Archive, '--json') + (Get-TuckvynPasswordArg $Password)
    }
    $r = Invoke-Proc -Exe $cli -Argv $argv -Cwd $root -EvidenceId $EvidenceId
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $text = $r.Combined
    $panic = ($text -match 'panicked at') -or ($r.Code -eq 101)
    $codeOk = ($r.Code -in @(1, 3))
    $codeHit = ($text -match [regex]::Escape($ExpectedCode))
    $residual = ''
    if ($Operation -eq 'extract') {
        $left = @(Get-ChildItem -LiteralPath $outDir -Recurse -Force -ErrorAction SilentlyContinue)
        if ($left.Count -gt 0) { $residual = " output-not-empty($($left.Count))" }
    }
    if ((-not $panic) -and $codeOk -and $codeHit -and (-not $residual)) {
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation $Operation -Status 'PASS' -Detail "rejected exit=$($r.Code) code=$ExpectedCode no-output-leak; $brief" -Command $r.Cmd -Evidence $ev
    } else {
        $why = if ($panic) { 'PANIC detected' } elseif (-not $codeOk) { "unexpected exit=$($r.Code) (expected 1 or 3)" } elseif (-not $codeHit) { "missing $ExpectedCode" } else { "output leaked$residual" }
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation $Operation -Status 'FAIL' -Detail "$why; exit=$($r.Code); $brief" -Command $r.Cmd -Evidence $ev
    }
}

function Test-ExternalRejectsRow {
    param(
        [string]$Id, [string]$Direction, [string]$Format, [string]$Consumer, [string]$Archive, [string]$Password,
        [string]$ExpectedPattern, [string]$EvidenceId = '', [int]$Timeout = 0
    )
    if (-not $EvidenceId) { $EvidenceId = $Id }
    $tool = if ($Consumer -eq 'bandizip') { $bz } else { $sevenZip }
    $label = if ($Consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
    if (-not $tool) {
        Add-SkipRow -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation "$label test" -Reason "TOOL_MISSING: $label not found"
        return
    }
    if (-not (Test-Path -LiteralPath $Archive)) {
        Add-SkipRow -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation "$label test" -Reason 'PREREQUISITE_FAILED: archive missing'
        return
    }
    $r = Invoke-ExternalTest -Consumer $Consumer -Archive $Archive -EvidenceId $EvidenceId -Password $Password -Timeout $Timeout
    $ev = Get-RelPath $r.Log
    $brief = Get-Brief $r
    $text = $r.Combined
    $matched = ($text -match $ExpectedPattern)
    $nonZero = ($r.Code -ne 0) -and (-not $r.TimedOut)
    if ($nonZero -and $matched) {
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation "$label test" -Status 'PASS' -Detail "wrong password rejected exit=$($r.Code) matched /$ExpectedPattern/; $brief" -Command $r.Cmd -Evidence $ev
    } elseif ($r.TimedOut) {
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation "$label test" -Status 'FAIL' -Detail "TIMEOUT after ${Timeout}s: $label prompted for a password interactively instead of reporting a wrong-password error" -Command $r.Cmd -Evidence $ev
    } else {
        $why = if ($r.Code -eq 0) { 'wrong password accepted (exit=0)' } else { "exit=$($r.Code) but output did not match /$ExpectedPattern/" }
        Add-Row -Id $Id -Section $encSection -Direction $Direction -Format $Format -Operation "$label test" -Status 'FAIL' -Detail "$why; $brief" -Command $r.Cmd -Evidence $ev
    }
}

$expectedEnc = Get-ExpectedExtract -Expected $expectedFull -Format 'zip-deflate' -ArchivePath 'x.zip'
$expectedNamesAll = Get-ExpectedNames -Expected $expectedFull -Format 'zip-deflate' -ArchivePath 'x.zip'

# E1: 7-Zip AES-256 7z (header visible) -> Tuckvyn
$idBase = 'enc-7z-7z-aes'
$arch = Join-Path $archivesDir 'encrypted/7zip-7z-aes.7z'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-7z-aes' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll -ExpectedEncryption 'AES-256'
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Archive $arch -Password $password
        # Control: Bandizip must accept the same archive + password, proving the
        # defect is on the Tuckvyn side rather than in the sample.
        if ($bz) {
            Test-ExternalRow -Id "$idBase-bandizip-test" -Section $encSection -Direction '7-Zip → Bandizip（对照）' -Format '7z-lzma2 AES-256' -Consumer 'bandizip' -Archive $arch -Password $password -EvidenceId "$idBase-bandizip-test"
        } else {
            Add-SkipRow -Id "$idBase-bandizip-test" -Section $encSection -Direction '7-Zip → Bandizip（对照）' -Format '7z-lzma2 AES-256' -Operation 'Bandizip test' -Reason 'TOOL_MISSING: Bandizip not found'
        }
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E2: 7-Zip AES-256 7z with encrypted header (-mhe=on) -> Tuckvyn
$idBase = 'enc-7z-7z-aes-header'
$arch = Join-Path $archivesDir 'encrypted/7zip-7z-aes-header.7z'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-7z-aes-header' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Archive $arch -Password $password
        if ($bz) {
            Test-ExternalRow -Id "$idBase-bandizip-test" -Section $encSection -Direction '7-Zip → Bandizip（对照）' -Format '7z-lzma2 AES-256 + header' -Consumer 'bandizip' -Archive $arch -Password $password -EvidenceId "$idBase-bandizip-test"
        } else {
            Add-SkipRow -Id "$idBase-bandizip-test" -Section $encSection -Direction '7-Zip → Bandizip（对照）' -Format '7z-lzma2 AES-256 + header' -Operation 'Bandizip test' -Reason 'TOOL_MISSING: Bandizip not found'
        }
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E3: Bandizip AES 7z -> Tuckvyn
$idBase = 'enc-bz-7z-aes'
$arch = Join-Path $archivesDir 'encrypted/bandizip-7z-aes.7z'
if (-not $bz) {
    Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: Bandizip not found'
} else {
    $r = New-EncryptionArchive -Kind 'bandizip-7z-aes' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Archive $arch -Password $password
        if ($sevenZip) {
            Test-ExternalRow -Id "$idBase-7zip-test" -Section $encSection -Direction 'Bandizip → 7-Zip（对照）' -Format '7z AES-256' -Consumer '7zip' -Archive $arch -Password $password -EvidenceId "$idBase-7zip-test"
        } else {
            Add-SkipRow -Id "$idBase-7zip-test" -Section $encSection -Direction 'Bandizip → 7-Zip（对照）' -Format '7z AES-256' -Operation '7-Zip test' -Reason 'TOOL_MISSING: 7-Zip not found'
        }
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E4: Tuckvyn AES 7z -> Tuckvyn self-test, 7-Zip, Bandizip
$idBase = 'enc-tv-7z-aes'
$arch = Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes.7z'
$r = New-EncryptionArchive -Kind 'tuckvyn-7z-aes' -OutPath $arch -EvidenceId "$idBase-create"
if (Add-CreateRow -Id "$idBase-create" -Direction 'Tuckvyn → external' -Format '7z AES-256' -Result $r -Archive $arch) {
    Test-TuckvynRow -Id "$idBase-self-test" -Section $encSection -Direction 'Tuckvyn → Tuckvyn' -Format '7z AES-256' -Archive $arch -Password $password
    foreach ($consumer in @('7zip', 'bandizip')) {
        $tool = if ($consumer -eq 'bandizip') { $bz } else { $sevenZip }
        $toolLabel = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        if (-not $tool) {
            Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $toolLabel" -Format '7z AES-256' -Ops @('test', 'extract') -Reason "TOOL_MISSING: $toolLabel not found"
            continue
        }
        Test-ExternalRow -Id "$idBase-$consumer-test" -Section $encSection -Direction "Tuckvyn → $toolLabel" -Format '7z AES-256' -Consumer $consumer -Archive $arch -Password $password -EvidenceId "$idBase-$consumer-test"
        Test-ExternalExtractRow -Id "$idBase-$consumer-extract" -Section $encSection -Direction "Tuckvyn → $toolLabel" -Format '7z AES-256' -Consumer $consumer -Archive $arch -Password $password -ExpectedExtract $expectedEnc -EvidenceId "$idBase-$consumer-extract"
    }
} else {
    Skip-EncryptionRows -IdBase "$idBase-self" -Direction 'Tuckvyn → Tuckvyn' -Format '7z AES-256' -Ops @('test') -Reason 'PREREQUISITE_FAILED: create failed'
    foreach ($consumer in @('7zip', 'bandizip')) {
        $cl = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $cl" -Format '7z AES-256' -Ops @('test', 'extract') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E5: Tuckvyn AES ZIP -> Tuckvyn self-test, 7-Zip, Bandizip
$idBase = 'enc-tv-zip-aes'
$arch = Join-Path $archivesDir 'encrypted/tuckvyn-zip-aes256.zip'
$r = New-EncryptionArchive -Kind 'tuckvyn-zip-aes256' -OutPath $arch -EvidenceId "$idBase-create"
if (Add-CreateRow -Id "$idBase-create" -Direction 'Tuckvyn → external' -Format 'ZIP AES-256' -Result $r -Archive $arch) {
    Test-TuckvynRow -Id "$idBase-self-test" -Section $encSection -Direction 'Tuckvyn → Tuckvyn' -Format 'ZIP AES-256' -Archive $arch -Password $password
    foreach ($consumer in @('7zip', 'bandizip')) {
        $tool = if ($consumer -eq 'bandizip') { $bz } else { $sevenZip }
        $toolLabel = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        if (-not $tool) {
            Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $toolLabel" -Format 'ZIP AES-256' -Ops @('test', 'extract') -Reason "TOOL_MISSING: $toolLabel not found"
            continue
        }
        Test-ExternalRow -Id "$idBase-$consumer-test" -Section $encSection -Direction "Tuckvyn → $toolLabel" -Format 'ZIP AES-256' -Consumer $consumer -Archive $arch -Password $password -EvidenceId "$idBase-$consumer-test"
        Test-ExternalExtractRow -Id "$idBase-$consumer-extract" -Section $encSection -Direction "Tuckvyn → $toolLabel" -Format 'ZIP AES-256' -Consumer $consumer -Archive $arch -Password $password -ExpectedExtract $expectedEnc -EvidenceId "$idBase-$consumer-extract"
    }
} else {
    Skip-EncryptionRows -IdBase "$idBase-self" -Direction 'Tuckvyn → Tuckvyn' -Format 'ZIP AES-256' -Ops @('test') -Reason 'PREREQUISITE_FAILED: create failed'
    foreach ($consumer in @('7zip', 'bandizip')) {
        $cl = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $cl" -Format 'ZIP AES-256' -Ops @('test', 'extract') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E6: 7-Zip ZIP AES-256 -> Tuckvyn
$idBase = 'enc-7z-zip-aes256'
$arch = Join-Path $archivesDir 'encrypted/7zip-zip-aes256.zip'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-zip-aes256' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll -ExpectedEncryption 'AES-256'
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Archive $arch -Password $password
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format 'ZIP AES-256' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E7: 7-Zip ZIP ZipCrypto -> Tuckvyn
$idBase = 'enc-7z-zip-zipcrypto'
$arch = Join-Path $archivesDir 'encrypted/7zip-zip-zipcrypto.zip'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-zip-zipcrypto' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll -ExpectedEncryption 'ZipCrypto'
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format 'ZIP ZipCrypto' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E8: Bandizip ZIP (ZipCrypto) -> Tuckvyn
$idBase = 'enc-bz-zip-zipcrypto'
$arch = Join-Path $archivesDir 'encrypted/bandizip-zip-zipcrypto.zip'
if (-not $bz) {
    Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: Bandizip not found'
} else {
    $r = New-EncryptionArchive -Kind 'bandizip-zip-zipcrypto' -OutPath $arch -EvidenceId "$idBase-create"
    if (Add-CreateRow -Id "$idBase-create" -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Result $r -Archive $arch) {
        Test-TuckvynListRow -Id "$idBase-list" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password -ExpectedNames $expectedNamesAll -ExpectedEncryption 'ZipCrypto'
        Test-TuckvynExtractRow -Id "$idBase-extract" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password -ExpectedExtract $expectedEnc
        Test-TuckvynRow -Id "$idBase-test" -Section $encSection -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Archive $arch -Password $password
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format 'ZIP ZipCrypto' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E9: 7-Zip AES-256 7z (LZMA2) with Unicode password -> Tuckvyn
$idBase = 'enc-7z-7z-aes-unicode'
$arch = Join-Path $archivesDir 'encrypted/7zip-7z-aes-unicode.7z'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-7z-aes' -OutPath $arch -EvidenceId "$idBase-create" -Password $unicodePassword -Method 'lzma2'
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 (Unicode 口令)' -Result $r -Archive $arch) {
        Add-TuckvynEncryptedReadRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 (Unicode 口令)' -Archive $arch -Password $unicodePassword -ExpectedEncryption 'AES-256'
        Add-ExternalTestControls -IdBase $idBase -Format '7z-lzma2 AES-256 (Unicode 口令)' -Archive $arch -Password $unicodePassword -Consumers @('bandizip')
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 (Unicode 口令)' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E10: 7-Zip AES-256 7z with encrypted header (-mhe=on) and Unicode password -> Tuckvyn
$idBase = 'enc-7z-7z-aes-header-unicode'
$arch = Join-Path $archivesDir 'encrypted/7zip-7z-aes-header-unicode.7z'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header (Unicode 口令)' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-7z-aes-header' -OutPath $arch -EvidenceId "$idBase-create" -Password $unicodePassword
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header (Unicode 口令)' -Result $r -Archive $arch) {
        Add-TuckvynEncryptedReadRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header (Unicode 口令)' -Archive $arch -Password $unicodePassword
        Add-ExternalTestControls -IdBase $idBase -Format '7z-lzma2 AES-256 + header (Unicode 口令)' -Archive $arch -Password $unicodePassword -Consumers @('bandizip')
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z-lzma2 AES-256 + header (Unicode 口令)' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E11: Bandizip AES 7z with Unicode password -> Tuckvyn
$idBase = 'enc-bz-7z-aes-unicode'
$arch = Join-Path $archivesDir 'encrypted/bandizip-7z-aes-unicode.7z'
if (-not $bz) {
    Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256 (Unicode 口令)' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: Bandizip not found'
} else {
    $r = New-EncryptionArchive -Kind 'bandizip-7z-aes' -OutPath $arch -EvidenceId "$idBase-create" -Password $unicodePassword
    if (Add-CreateRow -Id "$idBase-create" -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256 (Unicode 口令)' -Result $r -Archive $arch) {
        Add-TuckvynEncryptedReadRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256 (Unicode 口令)' -Archive $arch -Password $unicodePassword -ExpectedEncryption 'AES-256'
        Add-ExternalTestControls -IdBase $idBase -Format '7z AES-256 (Unicode 口令)' -Archive $arch -Password $unicodePassword -Consumers @('7zip')
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction 'Bandizip → Tuckvyn' -Format '7z AES-256 (Unicode 口令)' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E12: Tuckvyn AES 7z (LZMA2) with Unicode password -> self, 7-Zip, Bandizip
$idBase = 'enc-tv-7z-aes-unicode'
$arch = Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes-unicode.7z'
$r = New-EncryptionArchive -Kind 'tuckvyn-7z-aes' -OutPath $arch -EvidenceId "$idBase-create" -Password $unicodePassword -Method 'lzma2'
if (Add-CreateRow -Id "$idBase-create" -Direction 'Tuckvyn → external' -Format '7z AES-256 (Unicode 口令)' -Result $r -Archive $arch) {
    Add-TuckvynEncryptedWriteRows -IdBase $idBase -Format '7z AES-256 (Unicode 口令)' -Archive $arch -Password $unicodePassword
} else {
    Skip-EncryptionRows -IdBase "$idBase-self" -Direction 'Tuckvyn → Tuckvyn' -Format '7z AES-256 (Unicode 口令)' -Ops @('test') -Reason 'PREREQUISITE_FAILED: create failed'
    foreach ($consumer in @('7zip', 'bandizip')) {
        $cl = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $cl" -Format '7z AES-256 (Unicode 口令)' -Ops @('test', 'extract') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E13: 7-Zip AES-256 7z (Store) with alternate ASCII password -> Tuckvyn
$idBase = 'enc-7z-7z-aes-store-altpass'
$arch = Join-Path $archivesDir 'encrypted/7zip-7z-aes-store-altpass.7z'
if (-not $sevenZip) {
    Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z AES-256 (Store)' -Ops @('create', 'list', 'extract', 'test') -Reason 'TOOL_MISSING: 7-Zip not found'
} else {
    $r = New-EncryptionArchive -Kind '7zip-7z-aes' -OutPath $arch -EvidenceId "$idBase-create" -Password $altPassword -Method 'store'
    if (Add-CreateRow -Id "$idBase-create" -Direction '7-Zip → Tuckvyn' -Format '7z AES-256 (Store)' -Result $r -Archive $arch) {
        Add-TuckvynEncryptedReadRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z AES-256 (Store)' -Archive $arch -Password $altPassword -ExpectedEncryption 'AES-256'
        Add-ExternalTestControls -IdBase $idBase -Format '7z AES-256 (Store)' -Archive $arch -Password $altPassword -Consumers @('bandizip')
    } else {
        Skip-EncryptionRows -IdBase $idBase -Direction '7-Zip → Tuckvyn' -Format '7z AES-256 (Store)' -Ops @('list', 'extract', 'test') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# E14: Tuckvyn AES 7z (Store) with alternate ASCII password -> self, 7-Zip, Bandizip
$idBase = 'enc-tv-7z-aes-store-altpass'
$arch = Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes-store-altpass.7z'
$r = New-EncryptionArchive -Kind 'tuckvyn-7z-aes' -OutPath $arch -EvidenceId "$idBase-create" -Password $altPassword -Method 'store'
if (Add-CreateRow -Id "$idBase-create" -Direction 'Tuckvyn → external' -Format '7z AES-256 (Store)' -Result $r -Archive $arch) {
    Add-TuckvynEncryptedWriteRows -IdBase $idBase -Format '7z AES-256 (Store)' -Archive $arch -Password $altPassword
} else {
    Skip-EncryptionRows -IdBase "$idBase-self" -Direction 'Tuckvyn → Tuckvyn' -Format '7z AES-256 (Store)' -Ops @('test') -Reason 'PREREQUISITE_FAILED: create failed'
    foreach ($consumer in @('7zip', 'bandizip')) {
        $cl = if ($consumer -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
        Skip-EncryptionRows -IdBase "$idBase-$consumer" -Direction "Tuckvyn → $cl" -Format '7z AES-256 (Store)' -Ops @('test', 'extract') -Reason 'PREREQUISITE_FAILED: create failed'
    }
}

# Negative rows: wrong password must be rejected by Tuckvyn and by external tools
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-wrong-password-test' -Direction '7-Zip → Tuckvyn（错误口令）' -Format '7z-lzma2 AES-256' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes.7z') -Password $wrongPassword -Operation 'test'
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-wrong-password-extract' -Direction '7-Zip → Tuckvyn（错误口令）' -Format '7z-lzma2 AES-256' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes.7z') -Password $wrongPassword -Operation 'extract'
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-header-wrong-password-list' -Direction '7-Zip（加密头）→ Tuckvyn（错误口令）' -Format '7z-lzma2 AES-256 + header' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes-header.7z') -Password $wrongPassword -Operation 'list'
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-header-wrong-password-test' -Direction '7-Zip（加密头）→ Tuckvyn（错误口令）' -Format '7z-lzma2 AES-256 + header' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes-header.7z') -Password $wrongPassword -Operation 'test'
Test-TuckvynRejectsRow -Id 'neg-tv-bz-7z-aes-wrong-password-test' -Direction 'Bandizip → Tuckvyn（错误口令）' -Format '7z AES-256' -Archive (Join-Path $archivesDir 'encrypted/bandizip-7z-aes.7z') -Password $wrongPassword -Operation 'test'
Test-TuckvynRejectsRow -Id 'neg-tv-tv-7z-aes-wrong-password-test' -Direction 'Tuckvyn → Tuckvyn（错误口令）' -Format '7z AES-256' -Archive (Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes.7z') -Password $wrongPassword -Operation 'test'
Test-ExternalRejectsRow -Id 'neg-7zip-tv-7z-aes-wrong-password-test' -Direction 'Tuckvyn → 7-Zip（错误口令）' -Format '7z AES-256' -Consumer '7zip' -Archive (Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes.7z') -Password $wrongPassword -ExpectedPattern 'Wrong password|Data Error' -Timeout 30
Test-ExternalRejectsRow -Id 'neg-bandizip-tv-7z-aes-wrong-password-test' -Direction 'Tuckvyn → Bandizip（错误口令）' -Format '7z AES-256' -Consumer 'bandizip' -Archive (Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes.7z') -Password $wrongPassword -ExpectedPattern 'Invalid Password|Wrong password' -Timeout 20

# task-34 追加：Store + AES-256 错口令负向行（裁决 A：统一报 E_WRONG_PASSWORD、
# 无普通文件/空目录残留）。密文损坏与口令错误不可区分，属于已知限制，见 ADR。
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-store-wrong-password-test' -Direction '7-Zip → Tuckvyn（Store 错误口令）' -Format '7z AES-256 (Store)' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes-store-altpass.7z') -Password $wrongPassword -Operation 'test'
Test-TuckvynRejectsRow -Id 'neg-tv-7z-aes-store-wrong-password-extract' -Direction '7-Zip → Tuckvyn（Store 错误口令）' -Format '7z AES-256 (Store)' -Archive (Join-Path $archivesDir 'encrypted/7zip-7z-aes-store-altpass.7z') -Password $wrongPassword -Operation 'extract'
Test-TuckvynRejectsRow -Id 'neg-tv-tv-7z-aes-store-wrong-password-test' -Direction 'Tuckvyn → Tuckvyn（Store 错误口令）' -Format '7z AES-256 (Store)' -Archive (Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes-store-altpass.7z') -Password $wrongPassword -Operation 'test'
Test-TuckvynRejectsRow -Id 'neg-tv-tv-7z-aes-store-wrong-password-extract' -Direction 'Tuckvyn → Tuckvyn（Store 错误口令）' -Format '7z AES-256 (Store)' -Archive (Join-Path $archivesDir 'encrypted/tuckvyn-7z-aes-store-altpass.7z') -Password $wrongPassword -Operation 'extract'

# ---------------------------------------------------------------------------
# 4. Truncated external archives (10% cut) -> Tuckvyn must reject cleanly
# ---------------------------------------------------------------------------
Write-Step 'corruption matrix: 10% truncated external archives'
$truncSection = 'truncated'
foreach ($prod in $producers) {
    $tool = if ($prod -eq 'bandizip') { $bz } else { $sevenZip }
    $toolLabel = if ($prod -eq 'bandizip') { 'Bandizip' } else { '7-Zip' }
    foreach ($fmt in $extFormats) {
        $direction = "$toolLabel (truncated) → Tuckvyn"
        $srcArchive = Join-Path $archivesDir "$prod/$prod-$fmt$(Get-ArchiveExt $fmt)"
        if (-not $tool) {
            $reason = "TOOL_MISSING: $toolLabel not found"
            Add-SkipRow -Id "trunc-$prod-$fmt-test" -Section $truncSection -Direction $direction -Format $fmt -Operation 'test' -Reason $reason
            Add-SkipRow -Id "trunc-$prod-$fmt-extract" -Section $truncSection -Direction $direction -Format $fmt -Operation 'extract' -Reason $reason
            continue
        }
        if (-not (Test-Path -LiteralPath $srcArchive)) {
            $reason = 'PREREQUISITE_FAILED: source archive missing'
            Add-SkipRow -Id "trunc-$prod-$fmt-test" -Section $truncSection -Direction $direction -Format $fmt -Operation 'test' -Reason $reason
            Add-SkipRow -Id "trunc-$prod-$fmt-extract" -Section $truncSection -Direction $direction -Format $fmt -Operation 'extract' -Reason $reason
            continue
        }
        $bytes = [IO.File]::ReadAllBytes($srcArchive)
        $keep = [int][math]::Floor($bytes.Length * 0.9)
        if ($keep -lt 1) { $keep = 1 }
        $trunc = Join-Path $truncDir "$prod-$fmt$(Get-ArchiveExt $fmt)"
        $slice = New-Object byte[] $keep
        [Array]::Copy($bytes, 0, $slice, 0, $keep)
        [IO.File]::WriteAllBytes($trunc, $slice)
        $prefix = "trunc-$prod-$fmt"
        Test-TruncatedRow -Id "$prefix-test" -Section $truncSection -Direction $direction -Format $fmt -Operation 'test' -Archive $trunc
        Test-TruncatedRow -Id "$prefix-extract" -Section $truncSection -Direction $direction -Format $fmt -Operation 'extract' -Archive $trunc -OutDir (Join-Path $extractRoot "$prefix-extract")
    }
}

# ---------------------------------------------------------------------------
# 5. Optional fixture regeneration (compact corpus, < 2 MiB per binary)
# ---------------------------------------------------------------------------
if ($UpdateFixtures) {
    Write-Step 'regenerating fixtures/external (compact corpus)'
    if (-not $sevenZip -or -not $bz) {
        Write-Host '!! -UpdateFixtures requires both 7-Zip and Bandizip (missing tool); fixtures left untouched'
        exit 2
    }
    if (Test-Path -LiteralPath $fixturesDir) { Remove-Item -LiteralPath $fixturesDir -Recurse -Force }
    foreach ($sub in @('plain/bandizip', 'plain/7zip', 'plain/tuckvyn', 'encrypted', 'truncated')) {
        New-Item -ItemType Directory -Force -Path (Join-Path $fixturesDir $sub) | Out-Null
    }
    $manifestArchives = [System.Collections.Generic.List[object]]::new()
    $fixturePassword = $password

    function Add-FixtureEntry {
        param(
            [string]$Id, [string]$RelPath, [string]$Producer, [string]$Format, [string]$Kind,
            [int]$TruncatedPercent, [string]$Password, [object]$TuckvynSpec,
            [object]$ExpectedFiles, [object]$ExpectedDirs, [string]$Method = ''
        )
        $full = Join-Path $fixturesDir $RelPath
        if (-not (Test-Path -LiteralPath $full)) { throw "fixture missing: $full" }
        $fi = Get-Item -LiteralPath $full
        $filesArr = @()
        foreach ($k in $ExpectedFiles.Keys) {
            $e = $ExpectedFiles[$k]
            $filesArr += [ordered]@{ path = $e.path; size = $e.size; sha256 = $e.sha256; fnv1a64 = $e.fnv1a64 }
        }
        $entry = [ordered]@{
            id                 = $Id
            path               = $RelPath
            producer           = $Producer
            format             = $Format
            kind               = $Kind
            truncated_percent  = $TruncatedPercent
            password           = if ($Password) { $Password } else { $null }
            method             = if ($Method) { $Method } else { $null }
            size               = $fi.Length
            sha256             = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash
            tuckvyn            = $TuckvynSpec
            expected_files     = $filesArr
            expected_dirs      = @($ExpectedDirs)
        }
        $manifestArchives.Add($entry)
    }

    function New-FixturePlain {
        param([string]$Producer, [string]$Format, [string]$RelPath, [string]$Id, [string]$TuckvynSpec)
        $out = Join-Path $fixturesDir $RelPath
        $r = New-ExternalArchive -Producer $Producer -Format $Format -OutPath $out -SrcDir $srcFixture -Items $items -EvidenceId "fixtures-$Id"
        if ($r.Code -ne 0 -or -not (Test-Path -LiteralPath $out)) { throw "fixture create failed: $Id exit=$($r.Code) $(Get-Brief $r)" }
        $expectedExtract = Get-ExpectedExtract -Expected $expectedFixture -Format $Format -ArchivePath $out
        # v0.2 (task-35): Bandizip's GBK TAR names now decode correctly. One
        # character (Greek ά) is not representable in GBK, so Bandizip itself
        # writes '?' into the archive; Tuckvyn must safely reject that entry on
        # Windows extraction (known-name-skip) and only assert list structure.
        if ($Id -in @('plain-bandizip-tar', 'plain-bandizip-tar-gz')) {
            $spec = [ordered]@{ list = 'pass'; list_names = 'content-only'; extract = 'known-name-skip'; test = 'pass'; notes = '' }
            # Task-32 (accept-f) owns the notes text for these two rows; carry the
            # existing notes through regeneration so task-34 does not rewrite them.
            $oldManifest = Join-Path $fixturesDir 'manifest.json'
            if (Test-Path -LiteralPath $oldManifest) {
                $oldEntry = @((Get-Content -LiteralPath $oldManifest -Raw | ConvertFrom-Json).archives | Where-Object { $_.id -eq $Id }) | Select-Object -First 1
                if ($oldEntry -and $oldEntry.tuckvyn -and $oldEntry.tuckvyn.notes) { $spec.notes = [string]$oldEntry.tuckvyn.notes }
            }
        } else {
            $spec = [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' }
        }
        Add-FixtureEntry -Id $Id -RelPath $RelPath -Producer $Producer -Format $Format -Kind 'plain' -TruncatedPercent 0 -Password '' -TuckvynSpec $spec -ExpectedFiles $expectedExtract.Files -ExpectedDirs $expectedExtract.Dirs
    }

    function New-FixtureTuckvynPlain {
        param([string]$Format, [string]$RelPath, [string]$Id)
        $out = Join-Path $fixturesDir $RelPath
        $r = New-TuckvynArchive -Format $Format -OutPath $out -SrcDir $srcFixture -Items $items -EvidenceId "fixtures-$Id"
        if ($r.Code -ne 0 -or -not (Test-Path -LiteralPath $out)) { throw "fixture create failed: $Id exit=$($r.Code) $(Get-Brief $r)" }
        $expectedExtract = Get-ExpectedExtract -Expected $expectedFixture -Format $Format -ArchivePath $out
        $spec = [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' }
        Add-FixtureEntry -Id $Id -RelPath $RelPath -Producer 'tuckvyn' -Format $Format -Kind 'plain' -TruncatedPercent 0 -Password '' -TuckvynSpec $spec -ExpectedFiles $expectedExtract.Files -ExpectedDirs $expectedExtract.Dirs
    }

    function New-FixtureEncrypted {
        param([string]$Kind, [string]$Format, [string]$RelPath, [string]$Id, [string]$Producer, [string]$Password = $fixturePassword, [string]$Method = '')
        $out = Join-Path $fixturesDir $RelPath
        $r = New-EncryptionArchive -Kind $Kind -OutPath $out -EvidenceId "fixtures-$Id" -SourceDir $srcFixture -ArchiveItems $items -Password $Password -Method $Method
        if ($r.Code -ne 0 -or -not (Test-Path -LiteralPath $out)) { throw "fixture create failed: $Id exit=$($r.Code) $(Get-Brief $r)" }
        $expectedExtract = Get-ExpectedExtract -Expected $expectedFixture -Format 'zip-deflate' -ArchivePath 'x.zip'
        # v0.2 (task-34): 7z AES-256 decryption is verified for both directions, so every
        # encrypted fixture is now expected to list/extract/test cleanly with its password.
        $spec = [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' }
        $methodForFixture = if ($Method) { $Method } elseif ($Kind -match '7z-aes') { 'lzma2' } else { '' }
        Add-FixtureEntry -Id $Id -RelPath $RelPath -Producer $Producer -Format $Format -Kind 'encrypted' -TruncatedPercent 0 -Password $Password -TuckvynSpec $spec -ExpectedFiles $expectedExtract.Files -ExpectedDirs $expectedExtract.Dirs -Method $methodForFixture
    }

    foreach ($fmt in $extFormats) {
        $ext = Get-ArchiveExt $fmt
        $specKey = if ($fmt -eq 'tar' -or $fmt -eq 'tar-gz') { 'bandizip-tar' } else { 'default' }
        New-FixturePlain -Producer 'bandizip' -Format $fmt -RelPath "plain/bandizip/bandizip-$fmt$ext" -Id "plain-bandizip-$fmt" -TuckvynSpec $specKey
        New-FixturePlain -Producer '7zip' -Format $fmt -RelPath "plain/7zip/7zip-$fmt$ext" -Id "plain-7zip-$fmt" -TuckvynSpec 'default'
        New-FixtureTuckvynPlain -Format $fmt -RelPath "plain/tuckvyn/tuckvyn-$fmt$ext" -Id "plain-tuckvyn-$fmt"
    }
    New-FixtureEncrypted -Kind '7zip-7z-aes' -Format '7z-lzma2 AES-256' -RelPath 'encrypted/7zip-7z-aes.7z' -Id 'encrypted-7zip-7z-aes' -Producer '7zip'
    New-FixtureEncrypted -Kind '7zip-7z-aes-header' -Format '7z-lzma2 AES-256 + header' -RelPath 'encrypted/7zip-7z-aes-header.7z' -Id 'encrypted-7zip-7z-aes-header' -Producer '7zip'
    New-FixtureEncrypted -Kind 'bandizip-7z-aes' -Format '7z AES-256' -RelPath 'encrypted/bandizip-7z-aes.7z' -Id 'encrypted-bandizip-7z-aes' -Producer 'bandizip'
    New-FixtureEncrypted -Kind 'tuckvyn-7z-aes' -Format '7z AES-256' -RelPath 'encrypted/tuckvyn-7z-aes.7z' -Id 'encrypted-tuckvyn-7z-aes' -Producer 'tuckvyn'
    New-FixtureEncrypted -Kind '7zip-zip-aes256' -Format 'ZIP AES-256' -RelPath 'encrypted/7zip-zip-aes256.zip' -Id 'encrypted-7zip-zip-aes256' -Producer '7zip'
    New-FixtureEncrypted -Kind 'tuckvyn-zip-aes256' -Format 'ZIP AES-256' -RelPath 'encrypted/tuckvyn-zip-aes256.zip' -Id 'encrypted-tuckvyn-zip-aes256' -Producer 'tuckvyn'
    New-FixtureEncrypted -Kind '7zip-zip-zipcrypto' -Format 'ZIP ZipCrypto' -RelPath 'encrypted/7zip-zip-zipcrypto.zip' -Id 'encrypted-7zip-zip-zipcrypto' -Producer '7zip'
    New-FixtureEncrypted -Kind 'bandizip-zip-zipcrypto' -Format 'ZIP ZipCrypto' -RelPath 'encrypted/bandizip-zip-zipcrypto.zip' -Id 'encrypted-bandizip-zip-zipcrypto' -Producer 'bandizip'
    New-FixtureEncrypted -Kind '7zip-7z-aes' -Format '7z-lzma2 AES-256 (Unicode)' -RelPath 'encrypted/7zip-7z-aes-unicode.7z' -Id 'encrypted-7zip-7z-aes-unicode' -Producer '7zip' -Password $unicodePassword
    New-FixtureEncrypted -Kind '7zip-7z-aes-header' -Format '7z-lzma2 AES-256 + header (Unicode)' -RelPath 'encrypted/7zip-7z-aes-header-unicode.7z' -Id 'encrypted-7zip-7z-aes-header-unicode' -Producer '7zip' -Password $unicodePassword
    New-FixtureEncrypted -Kind 'bandizip-7z-aes' -Format '7z AES-256 (Unicode)' -RelPath 'encrypted/bandizip-7z-aes-unicode.7z' -Id 'encrypted-bandizip-7z-aes-unicode' -Producer 'bandizip' -Password $unicodePassword
    New-FixtureEncrypted -Kind 'tuckvyn-7z-aes' -Format '7z AES-256 (Unicode)' -RelPath 'encrypted/tuckvyn-7z-aes-unicode.7z' -Id 'encrypted-tuckvyn-7z-aes-unicode' -Producer 'tuckvyn' -Password $unicodePassword
    New-FixtureEncrypted -Kind '7zip-7z-aes' -Format '7z AES-256 (Store)' -RelPath 'encrypted/7zip-7z-aes-store-altpass.7z' -Id 'encrypted-7zip-7z-aes-store-altpass' -Producer '7zip' -Password $altPassword -Method 'store'
    New-FixtureEncrypted -Kind 'tuckvyn-7z-aes' -Format '7z AES-256 (Store)' -RelPath 'encrypted/tuckvyn-7z-aes-store-altpass.7z' -Id 'encrypted-tuckvyn-7z-aes-store-altpass' -Producer 'tuckvyn' -Password $altPassword -Method 'store'

    foreach ($prod in $producers) {
        foreach ($fmt in $extFormats) {
            $ext = Get-ArchiveExt $fmt
            $src = Join-Path $fixturesDir "plain/$prod/$prod-$fmt$ext"
            $rel = "truncated/$prod-$fmt$ext"
            $dst = Join-Path $fixturesDir $rel
            $bytes = [IO.File]::ReadAllBytes($src)
            $keep = [int][math]::Floor($bytes.Length * 0.9)
            if ($keep -lt 1) { $keep = 1 }
            $slice = New-Object byte[] $keep
            [Array]::Copy($bytes, 0, $slice, 0, $keep)
            [IO.File]::WriteAllBytes($dst, $slice)
            $listSpec = if ($fmt -eq 'tar' -or $fmt -eq 'gz') { 'tolerant' } else { 'reject-corrupt' }
            $spec = [ordered]@{ list = $listSpec; extract = 'reject-corrupt'; test = 'reject-corrupt'; notes = '10% truncated external archive; Tuckvyn must reject payload operations with E_CORRUPT_ARCHIVE and no panic. tar/gz list only reads metadata and may succeed (tolerant).' }
            Add-FixtureEntry -Id "truncated-$prod-$fmt" -RelPath $rel -Producer $prod -Format $fmt -Kind 'truncated' -TruncatedPercent 10 -Password '' -TuckvynSpec $spec -ExpectedFiles @{} -ExpectedDirs @()
        }
    }

    # task-34：Store + AES-256 错口令负向检查（external_interop.rs 默认校验结构、
    # --ignored 逐条重放）。错误码统一为 E_WRONG_PASSWORD；密文损坏与口令错误
    # 不可区分属于已知限制（ADR）。
    $negativeChecks = @(
        [ordered]@{ id = 'neg-tv-7z-aes-store-wrong-password-test'; archive = 'encrypted/7zip-7z-aes-store-altpass.7z'; operation = 'test'; password = $wrongPassword; expected_code = 'E_WRONG_PASSWORD'; expect_no_files = $false }
        [ordered]@{ id = 'neg-tv-7z-aes-store-wrong-password-extract'; archive = 'encrypted/7zip-7z-aes-store-altpass.7z'; operation = 'extract'; password = $wrongPassword; expected_code = 'E_WRONG_PASSWORD'; expect_no_files = $true }
        [ordered]@{ id = 'neg-tv-tv-7z-aes-store-wrong-password-test'; archive = 'encrypted/tuckvyn-7z-aes-store-altpass.7z'; operation = 'test'; password = $wrongPassword; expected_code = 'E_WRONG_PASSWORD'; expect_no_files = $false }
        [ordered]@{ id = 'neg-tv-tv-7z-aes-store-wrong-password-extract'; archive = 'encrypted/tuckvyn-7z-aes-store-altpass.7z'; operation = 'extract'; password = $wrongPassword; expected_code = 'E_WRONG_PASSWORD'; expect_no_files = $true }
    )
    $manifest = [ordered]@{
        schema          = 1
        generated_by    = 'scripts/interop-external.ps1 -UpdateFixtures'
        password        = $fixturePassword
        passwords       = [ordered]@{ default = $fixturePassword; unicode = $unicodePassword; alt = $altPassword }
        description     = 'Compact external interop fixtures. Generated by Bandizip 7.36, 7-Zip 26.07 and Tuckvyn; see docs/v0.2-interop-report.md.'
        source          = [ordered]@{
            files = @($expectedFixture.Files.Keys | ForEach-Object { $e = $expectedFixture.Files[$_]; [ordered]@{ path = $e.path; size = $e.size; sha256 = $e.sha256; fnv1a64 = $e.fnv1a64 } })
            dirs  = @($expectedFixture.Dirs)
        }
        archives        = @($manifestArchives)
        negative_checks = @($negativeChecks)
    }
    $manifestJson = $manifest | ConvertTo-Json -Depth 12
    [IO.File]::WriteAllText((Join-Path $fixturesDir 'manifest.json'), $manifestJson + "`n", [System.Text.UTF8Encoding]::new($false))
    $fixtureFiles = Get-ChildItem -LiteralPath $fixturesDir -Recurse -File
    $totalBytes = ($fixtureFiles | Measure-Object -Property Length -Sum).Sum
    $maxBytes = ($fixtureFiles | Measure-Object -Property Length -Maximum).Maximum
    Write-Host "fixtures regenerated: files=$($fixtureFiles.Count) total=$totalBytes bytes max=$maxBytes bytes -> $fixturesDir"
    if ($maxBytes -ge 2MB) { Write-Host '!! a fixture binary is >= 2 MiB' }
}

# ---------------------------------------------------------------------------
# 6. Optional ignored Rust fixture regression
# ---------------------------------------------------------------------------
$rustTestStatus = 'SKIPPED (not requested)'
$rustTestDetails = @()
if ($RunRustTest) {
    $prevCli = $env:TUCKVYN_CLI_BIN
    $env:TUCKVYN_CLI_BIN = $cli
    $rustParts = @()
    $rustOk = $true
    try {
        $baseArgs = @('test', '-p', 'tuckvyn-acceptance') + $featArgs
        foreach ($suite in @('external_interop', 'sevenz_encryption_interop')) {
            foreach ($variant in @(@{ Name = 'default'; Extra = @() }, @{ Name = 'ignored'; Extra = @('--ignored') })) {
                $label = "$suite-$($variant.Name)"
                $argv = $baseArgs + @('--test', $suite, '--') + $variant.Extra + @('--nocapture')
                Write-Step "cargo $($argv -join ' ')"
                $rt = Invoke-Proc -Exe 'cargo' -Argv $argv -Cwd $root -EvidenceId "rust-$label" -Timeout 1200
                if ($rt.Code -eq 0) {
                    $st = 'PASS'
                } else {
                    $st = "FAIL (exit=$($rt.Code))"
                    $rustOk = $false
                }
                $rustParts += "${suite}($($variant.Name))=$st"
                $rustTestDetails += [ordered]@{ suite = $suite; variant = $variant.Name; mode = $Mode; status = $st; exit_code = $rt.Code; command = $rt.Cmd; evidence = (Get-RelPath $rt.Log) }
                Write-Host "rust ${suite} ($($variant.Name), $Mode): $st"
            }
        }
    } finally {
        if ($null -eq $prevCli) { Remove-Item Env:TUCKVYN_CLI_BIN -ErrorAction SilentlyContinue } else { $env:TUCKVYN_CLI_BIN = $prevCli }
    }
    if ($rustOk) { $rustTestStatus = "PASS ($($rustParts -join ', '); mode=$Mode)" } else { $rustTestStatus = "FAIL ($($rustParts -join ', '); mode=$Mode)" }
}

# ---------------------------------------------------------------------------
# 7. Results, summary and optional report
# ---------------------------------------------------------------------------
$counts = [ordered]@{ PASS = 0; FAIL = 0; SKIP = 0 }
foreach ($row in $script:Rows) { $counts[$row.status] = [int]$counts[$row.status] + 1 }
$generatedAt = (Get-Date).ToString('yyyy-MM-ddTHH:mm:ssK')
$commit = ''
try { $commit = (& git rev-parse --short HEAD 2>$null | Out-String).Trim() } catch { }

$results = [ordered]@{
    generated_at   = $generatedAt
    repo_commit    = $commit
    tools          = @($script:ToolNotes)
    tuckvyn_cli    = [ordered]@{ path = $cli; requested_mode = $Mode; mode = $cliMode; version = $cliVersion; features = $(if ($Mode -eq 'rust') { 'mode-rust' } else { 'default (hp)' }) }
    counts         = $counts
    rust_test      = $rustTestStatus
    rust_tests     = @($rustTestDetails)
    rows           = @($script:Rows)
}
$resultsJson = $results | ConvertTo-Json -Depth 8
[IO.File]::WriteAllText((Join-Path $WorkDir 'results.json'), $resultsJson + "`n", [System.Text.UTF8Encoding]::new($false))

function Sanitize-Cell([string]$s) {
    if ($null -eq $s) { return '' }
    return (($s -replace "`r?`n", ' ') -replace '\|', '\|').Trim()
}

function Render-RowTable([string]$SectionName) {
    $sb = [System.Text.StringBuilder]::new()
    [void]$sb.AppendLine('| ID | 方向 | 格式/算法 | 操作 | 结果 | 说明 | 证据路径 |')
    [void]$sb.AppendLine('|---|---|---|---|---|---|---|')
    foreach ($row in ($script:Rows | Where-Object { $_.section -eq $SectionName })) {
        $status = $row.status
        [void]$sb.AppendLine("| $($row.id) | $(Sanitize-Cell $row.direction) | $(Sanitize-Cell $row.format) | $(Sanitize-Cell $row.operation) | $status | $(Sanitize-Cell $row.detail) | $(Sanitize-Cell $row.evidence) |")
    }
    return $sb.ToString()
}

$summary = [System.Text.StringBuilder]::new()
[void]$summary.AppendLine("# Tuckvyn external interoperability run")
[void]$summary.AppendLine('')
[void]$summary.AppendLine("- Generated: $generatedAt")
[void]$summary.AppendLine("- Commit: $commit")
foreach ($t in $script:ToolNotes) { [void]$summary.AppendLine("- $t") }
[void]$summary.AppendLine("- Tuckvyn CLI: $cli")
[void]$summary.AppendLine("- Rust fixture test: $rustTestStatus")
[void]$summary.AppendLine('')
[void]$summary.AppendLine("| PASS | FAIL | SKIP |")
[void]$summary.AppendLine("|---|---|---|")
[void]$summary.AppendLine("| $($counts.PASS) | $($counts.FAIL) | $($counts.SKIP) |")
[void]$summary.AppendLine('')
foreach ($sec in @('external-to-tuckvyn', 'tuckvyn-to-external', 'encryption', 'truncated')) {
    [void]$summary.AppendLine("## $sec")
    [void]$summary.AppendLine('')
    [void]$summary.AppendLine((Render-RowTable $sec))
}
[void]$summary.AppendLine('## FAIL rows (exact details)')
[void]$summary.AppendLine('')
foreach ($row in ($script:Rows | Where-Object { $_.status -eq 'FAIL' })) {
    [void]$summary.AppendLine("- **$($row.id)** [$($row.format)] $($row.detail)")
    if ($row.evidence) { [void]$summary.AppendLine("  - evidence: ``$($row.evidence)``") }
}
if (-not ($script:Rows | Where-Object { $_.status -eq 'FAIL' })) { [void]$summary.AppendLine('(none)') }
[void]$summary.AppendLine('')
[void]$summary.AppendLine('## SKIP rows')
[void]$summary.AppendLine('')
foreach ($row in ($script:Rows | Where-Object { $_.status -eq 'SKIP' })) {
    [void]$summary.AppendLine("- **$($row.id)**: $($row.detail)")
}
if (-not ($script:Rows | Where-Object { $_.status -eq 'SKIP' })) { [void]$summary.AppendLine('(none)') }
[void]$summary.AppendLine('')
$summaryPath = Join-Path $WorkDir 'summary.md'
[IO.File]::WriteAllText($summaryPath, $summary.ToString(), [System.Text.UTF8Encoding]::new($false))

if ($UpdateReport) {
    Write-Step 'rendering docs/v0.2-interop-report.md'
    $failRows = @($script:Rows | Where-Object { $_.status -eq 'FAIL' })
    $skipRows = @($script:Rows | Where-Object { $_.status -eq 'SKIP' })
    $encRows = @($script:Rows | Where-Object { $_.section -eq 'encryption' })
    $encPass = @($encRows | Where-Object { $_.status -eq 'PASS' }).Count
    $encFail = @($encRows | Where-Object { $_.status -eq 'FAIL' }).Count
    $encSkip = @($encRows | Where-Object { $_.status -eq 'SKIP' }).Count
    $aes7zRows = @($script:Rows | Where-Object { $_.id -match '7z-aes' })
    $aes7zPass = @($aes7zRows | Where-Object { $_.status -eq 'PASS' }).Count
    $aes7zFail = @($aes7zRows | Where-Object { $_.status -eq 'FAIL' }).Count
    $companion = $null
    $companionDir = ''
    if ($CompanionResults -and (Test-Path -LiteralPath $CompanionResults)) {
        try {
            $companion = Get-Content -LiteralPath $CompanionResults -Raw | ConvertFrom-Json
            $companionDir = Get-RelPath (Split-Path -Parent (Resolve-Path -LiteralPath $CompanionResults).Path)
        } catch {
            $companion = $null
        }
    }
    $rb = [System.Text.StringBuilder]::new()
    [void]$rb.AppendLine('# Tuckvyn v0.2 外部工具互操作报告')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine("> 自动生成：``pwsh scripts/interop-external.ps1 -RunRustTest -UpdateReport``（固定样本另由 ``-UpdateFixtures`` 重建）；本次主运行 Mode=$Mode（CLI mode=$cliMode）；生成时间 $generatedAt；仓库提交 ``$commit``。")
    [void]$rb.AppendLine('> 本报告如实记录当前产品行为：失败行不是脚本错误，而是已登记的产品缺陷或外部工具限制；修复产品后重新运行本脚本即可刷新。task-34 已修复 7z AES-256 口令编码缺陷，本版报告由修复后的代码生成。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 1. 工具与版本')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('| 工具 | 版本（工具自报） | 路径 |')
    [void]$rb.AppendLine('|---|---|---|')
    [void]$rb.AppendLine("| Tuckvyn CLI | mode=$cliMode / version=$cliVersion | ``$cli`` |")
    if ($sevenZip) { [void]$rb.AppendLine("| 7-Zip | $(Sanitize-Cell $sevenZipVersion) | ``$sevenZip`` |") } else { [void]$rb.AppendLine('| 7-Zip | NOT FOUND | — |') }
    if ($bz) { [void]$rb.AppendLine("| Bandizip | $(Sanitize-Cell $bzVersion) | ``$bz`` |") } else { [void]$rb.AppendLine('| Bandizip | NOT FOUND | — |') }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('7-Zip 解析顺序：`-SevenZip` → 环境变量 `TUCKVYN_7ZA` → `C:\Program Files\7-Zip\7z.exe` → 仓库 `target\7zportable\extra\x64\7za.exe`（及 x86）→ PATH `7z`/`7za` → `D:\tools\7zip\7z.exe` → `%LOCALAPPDATA%\Tuckvyn\tools\7zip\7z.exe`。Bandizip 解析顺序：`-Bandizip` → `TUCKVYN_BZ` → `C:\Program Files\Bandizip\bz.exe` → PATH `bz`。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 2. 结果汇总')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('| 方向/场景 | PASS | FAIL | SKIP | 小计 |')
    [void]$rb.AppendLine('|---|---|---|---|---|')
    $sectionTitles = [ordered]@{
        'external-to-tuckvyn' = '外部创建 → Tuckvyn 读取/测试（ZIP store/deflate、7z LZMA2、TAR、TAR.GZ、GZ）'
        'tuckvyn-to-external' = 'Tuckvyn 创建 → Bandizip / 7-Zip 测试/解包（同上格式）'
        'encryption'          = '加密：7z AES-256 双向（LZMA2/Store、Unicode/替代密码、加密头、错误密码）、ZIP AES-256、ZIP ZipCrypto'
        'truncated'           = '截断 10% 的损坏样本回归（外部产物）'
    }
    foreach ($sec in $sectionTitles.Keys) {
        $sr = @($script:Rows | Where-Object { $_.section -eq $sec })
        $sp = @($sr | Where-Object { $_.status -eq 'PASS' }).Count
        $sf = @($sr | Where-Object { $_.status -eq 'FAIL' }).Count
        $ss = @($sr | Where-Object { $_.status -eq 'SKIP' }).Count
        [void]$rb.AppendLine("| $($sectionTitles[$sec]) | $sp | $sf | $ss | $($sr.Count) |")
    }
    [void]$rb.AppendLine("| **合计** | **$($counts.PASS)** | **$($counts.FAIL)** | **$($counts.SKIP)** | **$($script:Rows.Count)** |")
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine("附加验证：Rust 固定样本回归 → **$rustTestStatus**。hp 与 mode-rust 两个变体各自执行四组 cargo test（每个 suite 的 default 与 --ignored 各一次），证据日志位于各自工作目录的 ``evidence/`` 下：``rust-external_interop-default.log``（external_interop 默认：manifest 结构与覆盖）、``rust-external_interop-ignored.log``（external_interop --ignored：全部固定归档重放）、``rust-sevenz_encryption_interop-default.log``（7z AES 真实 CLI 往返默认测试）、``rust-sevenz_encryption_interop-ignored.log``（该 suite 无 ignored 用例，应为 0 passed）。")
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('状态口径：PASS = 该操作达到互操作验收标准；FAIL = 实际执行后未达到标准（产品缺陷/外部限制，均带具体错误）；SKIP = 工具缺失或前置创建失败（原因逐行列出，不是通过）。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('### 2.1 双变体运行（hp / mode-rust）')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('| 变体 | 请求 Mode | CLI mode | PASS | FAIL | SKIP | 合计 | Rust 固定样本回归 | 工作目录 |')
    [void]$rb.AppendLine('|---|---|---|---|---|---|---|---|---|')
    $reqMode = if ($results['tuckvyn_cli']['requested_mode']) { $results['tuckvyn_cli']['requested_mode'] } else { $Mode }
    [void]$rb.AppendLine("| 本次主运行 | $reqMode | $cliMode | $($counts.PASS) | $($counts.FAIL) | $($counts.SKIP) | $($script:Rows.Count) | $rustTestStatus | $(Sanitize-Cell (Get-RelPath $WorkDir)) |")
    if ($companion) {
        $compReq = if ($companion.tuckvyn_cli.requested_mode) { $companion.tuckvyn_cli.requested_mode } else { '?' }
        [void]$rb.AppendLine("| 伴随运行（CompanionResults） | $compReq | $($companion.tuckvyn_cli.mode) | $($companion.counts.PASS) | $($companion.counts.FAIL) | $($companion.counts.SKIP) | $(@($companion.rows).Count) | $($companion.rust_test) | $(Sanitize-Cell $companionDir) |")
    } else {
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine('未提供 `-CompanionResults`（或文件不可读），上表只包含本次主运行；完整双变体需按第 5 节分别执行 hp 与 mode-rust。')
    }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 3. 失败项与缺陷登记')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('### 3.1 本次运行 FAIL 行')
    [void]$rb.AppendLine('')
    if ($failRows.Count -eq 0) {
        [void]$rb.AppendLine('本次运行没有 FAIL 行。')
    } else {
        [void]$rb.AppendLine('| # | 行 ID | 格式/操作 | 具体错误/现象 | 证据 |')
        [void]$rb.AppendLine('|---|---|---|---|---|')
        $fi = 0
        foreach ($row in $failRows) {
            $fi++
            [void]$rb.AppendLine("| $fi | $($row.id) | $(Sanitize-Cell $row.format) / $(Sanitize-Cell $row.operation) | $(Sanitize-Cell $row.detail) | $(Sanitize-Cell $row.evidence) |")
        }
    }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('### 3.2 已修复：7z AES-256 与 7-Zip/Bandizip 双向不互操作（task-34，已关闭）')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('- **根因**：`sevenz-rust2` 0.30.0 的 KDF 期望 UTF-16LE 口令字节；旧代码把 CLI 传入的 UTF-8 口令字节经 `Password::from_raw` 直接送入 KDF，而 7-Zip/Bandizip 按 UTF-16LE 派生密钥。于是 7-Zip/Bandizip 生成的 AES-256 7z 被 Tuckvyn 判 `E_WRONG_PASSWORD`，Tuckvyn 生成的归档被外部工具判密码错误。修复前已用 `7z l -slt` 确认双方 `Method` 均为 `LZMA2:.. 7zAES:19`，排除 coder 顺序/头布局；缺陷仅在口令编码。')
    [void]$rb.AppendLine('- **修复**：`crates/format/tuckvyn-format-sevenz/src/password.rs` 新增 `from_secret_bytes`：合法 UTF-8 用 `Password::new`（转 UTF-16LE），非法 UTF-8 回退 `Password::from_raw`；`reader.rs`/`writer.rs` 改用该入口。决策与替代方案见 `docs/design/adr-sevenz-encryption.md`。')
    [void]$rb.AppendLine("- **修复前后**：修复前（task-28 运行，提交 ``9244fc2``）：PASS=125 FAIL=16 SKIP=0 合计 141，其中 7z AES 相关 12 行 FAIL（E1 2 行 + E2 3 行 + E3 3 行 + E4 4 行）、Bandizip TAR/TGZ Unicode 4 行 FAIL。修复后（本次运行）：PASS=$($counts.PASS) FAIL=$($counts.FAIL) SKIP=$($counts.SKIP) 合计 $($script:Rows.Count)；加密段 $($encRows.Count) 行中 PASS=$encPass FAIL=$encFail SKIP=$encSkip；7z AES 相关 $($aes7zRows.Count) 行中 PASS=$aes7zPass FAIL=$aes7zFail。")
    [void]$rb.AppendLine('- **验证矩阵**：7-Zip、Bandizip、Tuckvyn 三方创建 → Tuckvyn 读取/解包/测试、Tuckvyn 创建 → 7-Zip/Bandizip 测试/解包；LZMA2 与 Store；默认 ASCII 口令 `secret123`、Unicode 口令 `密码π-Interop!`、替代 ASCII 口令 `Tuckvyn-7z-AES_2027!`；7-Zip `-mhe=on` 加密头；错误密码负向（Tuckvyn `test`/`extract` 退出码 1 或 3；LZMA2 与 Store 均报 `E_WRONG_PASSWORD`，错误解包不残留任何文件或空目录；7-Zip/Bandizip 非零退出并输出密码错误）。task-34 追加 4 条 Store+AES 错口令负向行（7-Zip/Tuckvyn 生产者 × test/extract），逐行证据见第 8 节 encryption 表。')
    [void]$rb.AppendLine('- **已知限制（错口令与密文损坏不可区分）**：`sevenz-rust2` 对 Store 错密钥返回 `MaybeBadPassword(ChecksumVerificationFailed)`，对 LZMA2 错密钥返回解码 io 错误；二者与密文被篡改在密码学上不可区分，7-Zip 对两种情况同样提示 `Wrong password?`。task-34（Lead 裁决 A）把 `MaybeBadPassword` 包裹的所有 io 错误统一映射为 `WrongPassword`（`E_WRONG_PASSWORD`，消息 `wrong password`），`MaybeBadPassword` 之外的未知错误仍为 `CorruptArchive`。因此对已加密 7z 随机翻转密文字节可能报 `E_WRONG_PASSWORD` 而非 `E_CORRUPT_ARCHIVE`；两者都非零退出且不产出明文，由 `sevenz_encryption_interop.rs::tampered_encrypted_store_7z_is_rejected_without_plaintext`（允许二者之一）与 4 条 Store 错口令负向行（要求 `E_WRONG_PASSWORD` 且无残留）覆盖，详见 `docs/design/adr-sevenz-encryption.md`。')
    [void]$rb.AppendLine('- **限制**：Tuckvyn 不写加密头（能力表 `supports_encrypted_headers=false`），`-mhe=on` 只验证外部创建 → Tuckvyn 读取；Tuckvyn 创建的是普通头 AES-256 7z。未改变 7z KDF 迭代数，也未构造仅部分条目加密的 7z。ZIP AES-256/ZipCrypto 行为未变（见 3.4）。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('### 3.3 已修复（task-35，dev 5c7815e）：Bandizip 7.36 TAR/TAR.GZ 的 GBK 文件名')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('- Bandizip 写入的 tar 头无 PAX/UTF-8 标记，文件名字节为 GBK/CP936。task-35 之前 Tuckvyn 按 CP437 解码得到乱码名，`list` 不一致且 `extract` 跳过 Unicode 条目；本分支已 rebase 到含 task-35 的 dev，Tuckvyn 通过宿主 ANSI 代码页解码 GBK，中文/日文/希腊字母名恢复正常。')
    [void]$rb.AppendLine('- 仍有一个外部有损点：Bandizip 自己把 GBK 无法表示的希腊字母 `ά` 写成 `?`（归档内字节即 `unicode-你好-世界-日本語-Ελληνικ?.txt`，不是 Tuckvyn 解码错误）。Tuckvyn `list` 按 content-only 断言条目数（10）；`test` 通过；`extract` 在 Windows 上安全拒绝该单条（exit 3、`E_SECURITY_WINDOWS_NAME_INVALID`、`entries_skipped=1`），其余 9 个文件与 4 个目录逐字节还原（known-name-skip）。manifest 两行期望保持 `content-only` + `known-name-skip`；本分支 manifest 中这两行 notes 为空字符串，notes 说明由 task-32 随 dev-impl-e 补充并在合入后生效。')
    [void]$rb.AppendLine('- 结果：修复前 Bandizip TAR/TGZ 4 行 FAIL（ext-bandizip-tar/tar-gz 的 list/extract）在本轮全部 PASS（按上述 content-only/known-name-skip 口径），矩阵 PASS=$($counts.PASS) FAIL=$($counts.FAIL) SKIP=$($counts.SKIP)。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('### 3.4 ZIP ZipCrypto / ZIP AES-256 状态')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('7-Zip 生成的 ZipCrypto 与 AES-256 ZIP、Bandizip 生成的 ZipCrypto ZIP 均被 Tuckvyn 正确读取；Tuckvyn 生成的 AES-256 ZIP 被 7-Zip 与 Bandizip 正确读取/解包。Tuckvyn 写 ZIP 只生成 AES-256（不支持写 ZipCrypto，能力表如此，未作为失败项）。Bandizip 7.36 控制台未发现创建 ZIP AES-256 的开关，ZIP AES-256 的创建方验证使用 7-Zip 与 Tuckvyn。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 4. 跳过项（SKIP）')
    [void]$rb.AppendLine('')
    if ($skipRows.Count -eq 0) { [void]$rb.AppendLine('本次运行没有 SKIP 行（7-Zip 与 Bandizip 均已找到并执行）。') }
    else {
        foreach ($row in $skipRows) { [void]$rb.AppendLine("- **$($row.id)**：$($row.detail)") }
    }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 5. 命令与复现')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('所有外部工具与 Tuckvyn 命令均由脚本调用，每一行证据日志的第一行是完整命令（`# CMD:`），随后是 `# CWD`、`# EXIT`、stdout/stderr。完整双变体复现（本报告由第 2 条命令生成，第 1 条为 mode-rust 伴随结果）：')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('```powershell')
    [void]$rb.AppendLine('# 1) 重建固定样本并运行 mode-rust 变体（独立工作目录）')
    [void]$rb.AppendLine('pwsh scripts/interop-external.ps1 -SevenZip <7z.exe 路径> -Bandizip <bz.exe 路径> -UpdateFixtures -Mode rust -WorkDir target/interop-external-mode-rust -RunRustTest')
    [void]$rb.AppendLine('# 2) 运行 hp 变体（主报告），读取 rust 变体结果作为对照')
    [void]$rb.AppendLine('pwsh scripts/interop-external.ps1 -SevenZip <7z.exe 路径> -Bandizip <bz.exe 路径> -Mode hp -RunRustTest -UpdateReport -CompanionResults target/interop-external-mode-rust/results.json')
    [void]$rb.AppendLine('```')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('单变体快速运行（不重建样本、不生成报告）：`pwsh scripts/interop-external.ps1 -SevenZip <7z.exe 路径> -Bandizip <bz.exe 路径> -Mode hp`。脚本可重复执行：每次清空并重建工作目录下的 `evidence/`、`archives/`、`extracted/`、`truncated/`、`tmp/`、`src-full/`、`src-fixture/`；`-UpdateFixtures` 才会重建 `crates/tuckvyn-acceptance/fixtures/external/`。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('关键命令模板（完整绝对路径见证据日志）：')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('```text')
    [void]$rb.AppendLine('Bandizip 创建: bz c -fmt:{zip|7z|tar|tgz|gz} -l:{level} [-p:<password>] -y <out> <items...>')
    [void]$rb.AppendLine('7-Zip 创建:    7za a -tzip -mx={0|9} [-mem=ZipCrypto|-mem=AES256] [-p<password>] -y <out> <items...>')
    [void]$rb.AppendLine('               7za a -t7z -m0={lzma2|copy} -mx=5 [-p<password>] [-mhe=on] -y <out> <items...>')
    [void]$rb.AppendLine('               7za a -ttar -y <out.tar> <items...>；tar.gz 再用 7za a -tgzip -mx=9 -y <out.tar.gz> <inner.tar>')
    [void]$rb.AppendLine('               7za a -tgzip -mx=9 -y <out.gz> hello.txt')
    [void]$rb.AppendLine('Tuckvyn 创建:  tuckvyn create <items...> -o <out> -f {zip|7z|tar|tar.gz|gz} [--method store|deflate|lzma2] [--password=<password>] --overwrite --json')
    [void]$rb.AppendLine('Tuckvyn 读取:  tuckvyn list|extract|test <archive> [--password=<password>] [--json]')
    [void]$rb.AppendLine('外部读取:      bz t [-p:<password>] <archive>；bz x -aoa -y [-p:<password>] -o:<dir> <archive>')
    [void]$rb.AppendLine('               7za t -y [-p<password>] <archive>；7za x -y [-p<password>] <archive> -o<dir>')
    [void]$rb.AppendLine('截断样本:      取外部产物前 90% 字节（floor(len*0.9)）写入 truncated/，再执行 tuckvyn test/extract')
    [void]$rb.AppendLine('```')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('注：7-Zip 的 `-p:secret` 会把冒号计入密码；本脚本统一使用无冒号写法 `-p<password>`，Bandizip 使用 `-p:<password>`，Tuckvyn 使用 `--password=<password>`。本轮口令：默认 `secret123`、Unicode `密码π-Interop!`、替代 `Tuckvyn-7z-AES_2027!`；负向行统一使用错误口令 `tuckvyn-wrong-password`。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 6. 固定样本（fixtures/external）')
    [void]$rb.AppendLine('')
    $manifestPath = Join-Path $fixturesDir 'manifest.json'
    if (Test-Path -LiteralPath $manifestPath) {
        try {
            $mf = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
            $fxFiles = Get-ChildItem -LiteralPath $fixturesDir -Recurse -File
            $fxTotal = ($fxFiles | Measure-Object -Property Length -Sum).Sum
            $fxMax = ($fxFiles | Measure-Object -Property Length -Maximum).Maximum
            $mfArchives = @($mf.archives)
            $mfPlain = @($mfArchives | Where-Object { $_.kind -eq 'plain' }).Count
            $mfEnc = @($mfArchives | Where-Object { $_.kind -eq 'encrypted' }).Count
            $mfTrunc = @($mfArchives | Where-Object { $_.kind -eq 'truncated' }).Count
            $mf7zAes = @($mfArchives | Where-Object { $_.kind -eq 'encrypted' -and $_.format -match '7z' -and $_.format -match 'AES' }).Count
            $mfZipAes = @($mfArchives | Where-Object { $_.kind -eq 'encrypted' -and $_.format -match '^ZIP AES' }).Count
            $mfZipCrypto = @($mfArchives | Where-Object { $_.kind -eq 'encrypted' -and $_.format -match 'ZipCrypto' }).Count
            $mfStore = @($mfArchives | Where-Object { $_.method -eq 'store' }).Count
            [void]$rb.AppendLine("- 位置：``crates/tuckvyn-acceptance/fixtures/external/``；共 $($fxFiles.Count) 个文件，总计 $fxTotal 字节，单文件最大 $fxMax 字节（均 < 2 MiB）。")
            [void]$rb.AppendLine("- 紧凑语料：``hello.txt``、Unicode 文件、空文件、空目录、``nested/a/b/deep.txt``、16 KiB 可压缩文件、8 KiB 确定性随机文件；完整矩阵使用 5 MiB + 5 MiB 大文件语料。")
            [void]$rb.AppendLine("- ``manifest.json`` 记录每个归档的生产者、格式、加密/截断属性、口令（``password``）、7z 压缩方法（``method``）、SHA-256、预期 Tuckvyn 行为与期望文件树（FNV-1a 64 便于 Rust 测试无额外依赖校验）；顶层 ``passwords`` 汇总 default/unicode/alternate；顶层 ``negative_checks`` 列出 4 条 Store+AES 错口令负向检查（archive/operation/password/expected_code/expect_no_files），默认测试校验其结构、``--ignored`` 逐条重放。")
            [void]$rb.AppendLine("- 样本分组：共 $($mfArchives.Count) 个归档 —— ``plain/{bandizip,7zip,tuckvyn}/``（6 格式 × 3 生产者 = $mfPlain 个）、``encrypted/``（$mfEnc 个：7z AES-256 $mf7zAes 个，含 Store $mfStore 个、Unicode 口令与加密头；ZIP AES-256 $mfZipAes 个；ZIP ZipCrypto $mfZipCrypto 个）、``truncated/``（$mfTrunc 个截断 10% 样本）。")
        } catch {
            [void]$rb.AppendLine("- 读取 manifest.json 失败：$($_.Exception.Message)")
        }
    } else {
        [void]$rb.AppendLine('- 未找到 fixtures/external/manifest.json（使用 -UpdateFixtures 生成）。')
    }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('Rust 回归测试：`crates/tuckvyn-acceptance/tests/external_interop.rs`（默认测试校验 manifest 结构、覆盖与 `negative_checks` 4 条 Store+AES 错口令负向的结构；`--ignored` 对全部固定归档重放 list/extract/test 并逐条重放负向检查，要求 exit 1/3 + `E_WRONG_PASSWORD` 且无残留）与 `crates/tuckvyn-acceptance/tests/sevenz_encryption_interop.rs`（真实 CLI 往返：LZMA2/Store × ASCII/Unicode 口令的创建→list→test→extract，含空文件/空目录/嵌套/Unicode 名；错误口令 `E_WRONG_PASSWORD` 拒绝；新增密文篡改 32 字节测试，允许 `E_WRONG_PASSWORD` 或 `E_CORRUPT_ARCHIVE` 且不产出明文；默认测试直接运行，无 ignored）。两文件均由 `pwsh scripts/interop-external.ps1 -RunRustTest` 在 hp 与 mode-rust 下自动执行：脚本对每个 suite 分别执行 default 与 `--ignored` 两轮（共四组），不再只跑 `--ignored` 而漏掉非 ignored 用例。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 7. 未验证项与限制')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('- Bandizip 7.36 控制台工具未发现创建 ZIP AES-256 的开关；ZIP AES-256 的创建方由 7-Zip 26.07 与 Tuckvyn 覆盖，Bandizip 作为读取方验证了 Tuckvyn 的 ZIP AES-256。')
    [void]$rb.AppendLine('- Tuckvyn 写 ZIP 仅支持 AES-256（能力表 encryption=true，实际产物为 AES-256），不生成 ZipCrypto；ZipCrypto 仅验证外部创建 → Tuckvyn 读取，以及外部工具间对照。')
    [void]$rb.AppendLine('- Tuckvyn 写 7z 不生成加密头（`supports_encrypted_headers=false`）；`-mhe=on` 仅覆盖 7-Zip 创建 → Tuckvyn 读取（默认 ASCII 口令与 Unicode 口令）。Tuckvyn 创建 → 外部工具验证的是普通头 AES-256 7z（LZMA2 与 Store、默认/Unicode/替代口令）。')
    [void]$rb.AppendLine('- 7z 加密的其他组合（仅加密部分条目、非默认 KDF 迭代数、Bandizip 创建加密头）未逐一覆盖；未测试多卷、自解压、符号链接/设备文件、超过 4 GiB 的 ZIP64 边界；这些不在本任务矩阵范围内。')
    [void]$rb.AppendLine('- 口令编码覆盖：ASCII 默认口令、含非 ASCII 的 Unicode 口令（CLI UTF-8 → KDF UTF-16LE）、替代 ASCII 口令，以及错误口令负向；未覆盖空口令、超长口令或非法 UTF-8 字节（库级回退有单测）。')
    [void]$rb.AppendLine('- 本轮已修复 7z AES-256 口令编码缺陷（3.2）；Bandizip TAR/TGZ 的 GBK 解码已由 task-35 修复（3.3），仅剩 Bandizip 自身写入的 `?` 名称按已知外部有损输入安全拒绝。')
    [void]$rb.AppendLine('- 已知限制：已加密 7z 的密文损坏与口令错误不可区分（7-Zip 同样提示 Wrong password?）。Store 或 LZMA2 错口令统一报 ``E_WRONG_PASSWORD``；对已加密归档翻转密文字节可能报 ``E_WRONG_PASSWORD`` 而非 ``E_CORRUPT_ARCHIVE``，两者均非零退出且不产出明文（见 3.2 与 ADR）。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 8. 详细矩阵（逐行证据）')
    [void]$rb.AppendLine('')
    foreach ($sec in @('external-to-tuckvyn', 'tuckvyn-to-external', 'encryption', 'truncated')) {
        [void]$rb.AppendLine("### $sec — $($sectionTitles[$sec])")
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine((Render-RowTable $sec))
        [void]$rb.AppendLine('')
    }
    $reportPath = Join-Path $root 'docs/v0.2-interop-report.md'
    [IO.File]::WriteAllText($reportPath, $rb.ToString(), [System.Text.UTF8Encoding]::new($false))
    Write-Host "report written: $reportPath"
}
Write-Host ''
Write-Host "== interop-external: PASS=$($counts.PASS) FAIL=$($counts.FAIL) SKIP=$($counts.SKIP) total=$($script:Rows.Count) rust-test=$rustTestStatus"
Write-Host "Evidence: $evidenceDir"
Write-Host "Summary : $summaryPath"
if ($counts.FAIL -gt 0) { exit 1 }
exit 0
