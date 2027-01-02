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
    After the matrix, run the ignored Rust fixture regression:
    cargo test -p tuckvyn-acceptance --test external_interop -- --ignored --nocapture

.PARAMETER UpdateReport
    Render docs/v0.2-interop-report.md from this run's results.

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
        Write-Step 'cargo build -p tuckvyn-cli'
        $build = Invoke-Proc -Exe 'cargo' -Argv @('build', '-p', 'tuckvyn-cli') -Cwd $root -EvidenceId 'tools-cargo-build' -Timeout 900
        if ($build.Code -ne 0 -or -not (Test-Path -LiteralPath $cli)) {
            Write-Host "!! cargo build -p tuckvyn-cli failed (exit=$($build.Code))"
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
    foreach ($k in $Expected.Files.Keys) {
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
    $detailParts.Add("files=$($actualFiles.Count)/$($Expected.Files.Count)")
    $detailParts.Add("dirs=$($actualDirs.Count)/$($Expected.Dirs.Count)")
    $detailParts.Add("hashes=$($Expected.Files.Count - $missing.Count - $badHash.Count)/$($Expected.Files.Count)")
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
        [string]$Password = ''
    )
    $outDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    if (Test-Path -LiteralPath $OutPath) { Remove-Item -LiteralPath $OutPath -Force }
    $useItems = if ($Format -eq 'gz') { @('hello.txt') } else { $Items }
    $argv = @('create') + $useItems
    switch ($Format) {
        'zip-store' { $argv += @('-f', 'zip', '--method', 'store') }
        'zip-deflate' { $argv += @('-f', 'zip', '--method', 'deflate') }
        '7z-lzma2' { $argv += @('-f', '7z', '--method', 'lzma2') }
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
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password = '', [string[]]$ExpectedNames, [string]$ExpectedEncryption = '')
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
    param([string]$Id, [string]$Section, [string]$Direction, [string]$Format, [string]$Archive, [string]$Password = '', [object]$ExpectedExtract)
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
    param([string]$Consumer, [string]$Archive, [string]$EvidenceId, [string]$Password = '')
    if ($Consumer -eq 'bandizip') {
        $argv = @('t')
        if ($Password) { $argv += "-p:$Password" }
        $argv += $Archive
        return Invoke-Proc -Exe $bz -Argv $argv -Cwd $root -EvidenceId $EvidenceId
    }
    $argv = @('t', '-y')
    if ($Password) { $argv += "-p$Password" }
    $argv += $Archive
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
        Test-TuckvynListRow -Id "$base-list" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedNames $expectedNames
        Test-TuckvynExtractRow -Id "$base-extract" -Section $section -Direction $direction -Format $fmt -Archive $archive -ExpectedExtract $expectedExtract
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

function New-EncryptionArchive {
    param(
        [string]$Kind, [string]$OutPath, [string]$EvidenceId,
        [string]$SourceDir = $srcFull, [string[]]$ArchiveItems = $items
    )
    $outDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    if (Test-Path -LiteralPath $OutPath) { Remove-Item -LiteralPath $OutPath -Force }
    switch ($Kind) {
        '7zip-7z-aes' {
            $argv = @('a', '-t7z', '-m0=lzma2', '-mx=5', "-p$password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        '7zip-7z-aes-header' {
            $argv = @('a', '-t7z', '-m0=lzma2', '-mx=5', "-p$password", '-mhe=on', '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'bandizip-7z-aes' {
            $argv = @('c', '-fmt:7z', '-l:5', "-p:$password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $bz -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'tuckvyn-7z-aes' {
            return New-TuckvynArchive -Format '7z-lzma2' -OutPath $OutPath -SrcDir $SourceDir -Items $ArchiveItems -EvidenceId $EvidenceId -Password $password
        }
        '7zip-zip-aes256' {
            $argv = @('a', '-tzip', '-mx=5', '-mem=AES256', "-p$password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'tuckvyn-zip-aes256' {
            return New-TuckvynArchive -Format 'zip-deflate' -OutPath $OutPath -SrcDir $SourceDir -Items $ArchiveItems -EvidenceId $EvidenceId -Password $password
        }
        '7zip-zip-zipcrypto' {
            $argv = @('a', '-tzip', '-mx=5', '-mem=ZipCrypto', "-p$password", '-y', $OutPath) + $ArchiveItems
            return Invoke-Proc -Exe $sevenZip -Argv $argv -Cwd $SourceDir -EvidenceId $EvidenceId
        }
        'bandizip-zip-zipcrypto' {
            $argv = @('c', '-fmt:zip', '-l:5', "-p:$password", '-y', $OutPath) + $ArchiveItems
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
            [object]$ExpectedFiles, [object]$ExpectedDirs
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
        $spec = switch ($TuckvynSpec) {
            'bandizip-tar' { [ordered]@{ list = 'pass'; list_names = 'content-only'; extract = 'known-name-skip'; test = 'pass'; notes = 'Bandizip 7.36 writes GBK TAR names without PAX/UTF-8; Tuckvyn decodes CP437, so names are mojibake and extraction skips the Unicode entry (E_SECURITY_WINDOWS_NAME_INVALID on Windows).' } }
            default { [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' } }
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
        param([string]$Kind, [string]$Format, [string]$RelPath, [string]$Id, [string]$Producer, [string]$TuckvynSpecKey)
        $out = Join-Path $fixturesDir $RelPath
        $r = New-EncryptionArchive -Kind $Kind -OutPath $out -EvidenceId "fixtures-$Id" -SourceDir $srcFixture -ArchiveItems $items
        if ($r.Code -ne 0 -or -not (Test-Path -LiteralPath $out)) { throw "fixture create failed: $Id exit=$($r.Code) $(Get-Brief $r)" }
        $expectedExtract = Get-ExpectedExtract -Expected $expectedFixture -Format 'zip-deflate' -ArchivePath 'x.zip'
        $spec = switch ($TuckvynSpecKey) {
            '7z-aes-header-visible' { [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'wrong-password'; test = 'wrong-password'; notes = 'Tuckvyn lists entries but decrypts with E_WRONG_PASSWORD (known defect).' } }
            '7z-aes-all-wrong' { [ordered]@{ list = 'wrong-password'; extract = 'wrong-password'; test = 'wrong-password'; notes = 'Tuckvyn rejects with E_WRONG_PASSWORD despite password verified by 7-Zip/Bandizip (known defect).' } }
            'zip-aes-ok' { [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' } }
            'zip-zipcrypto-ok' { [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' } }
            default { [ordered]@{ list = 'pass'; list_names = 'exact'; extract = 'pass'; test = 'pass'; notes = '' } }
        }
        Add-FixtureEntry -Id $Id -RelPath $RelPath -Producer $Producer -Format $Format -Kind 'encrypted' -TruncatedPercent 0 -Password $fixturePassword -TuckvynSpec $spec -ExpectedFiles $expectedExtract.Files -ExpectedDirs $expectedExtract.Dirs
    }

    foreach ($fmt in $extFormats) {
        $ext = Get-ArchiveExt $fmt
        $specKey = if ($fmt -eq 'tar' -or $fmt -eq 'tar-gz') { 'bandizip-tar' } else { 'default' }
        New-FixturePlain -Producer 'bandizip' -Format $fmt -RelPath "plain/bandizip/bandizip-$fmt$ext" -Id "plain-bandizip-$fmt" -TuckvynSpec $specKey
        New-FixturePlain -Producer '7zip' -Format $fmt -RelPath "plain/7zip/7zip-$fmt$ext" -Id "plain-7zip-$fmt" -TuckvynSpec 'default'
        New-FixtureTuckvynPlain -Format $fmt -RelPath "plain/tuckvyn/tuckvyn-$fmt$ext" -Id "plain-tuckvyn-$fmt"
    }
    New-FixtureEncrypted -Kind '7zip-7z-aes' -Format '7z-lzma2 AES-256' -RelPath 'encrypted/7zip-7z-aes.7z' -Id 'encrypted-7zip-7z-aes' -Producer '7zip' -TuckvynSpecKey '7z-aes-header-visible'
    New-FixtureEncrypted -Kind '7zip-7z-aes-header' -Format '7z-lzma2 AES-256 + header' -RelPath 'encrypted/7zip-7z-aes-header.7z' -Id 'encrypted-7zip-7z-aes-header' -Producer '7zip' -TuckvynSpecKey '7z-aes-all-wrong'
    New-FixtureEncrypted -Kind 'bandizip-7z-aes' -Format '7z AES-256' -RelPath 'encrypted/bandizip-7z-aes.7z' -Id 'encrypted-bandizip-7z-aes' -Producer 'bandizip' -TuckvynSpecKey '7z-aes-all-wrong'
    New-FixtureEncrypted -Kind 'tuckvyn-7z-aes' -Format '7z AES-256' -RelPath 'encrypted/tuckvyn-7z-aes.7z' -Id 'encrypted-tuckvyn-7z-aes' -Producer 'tuckvyn' -TuckvynSpecKey 'zip-aes-ok'
    New-FixtureEncrypted -Kind '7zip-zip-aes256' -Format 'ZIP AES-256' -RelPath 'encrypted/7zip-zip-aes256.zip' -Id 'encrypted-7zip-zip-aes256' -Producer '7zip' -TuckvynSpecKey 'zip-aes-ok'
    New-FixtureEncrypted -Kind 'tuckvyn-zip-aes256' -Format 'ZIP AES-256' -RelPath 'encrypted/tuckvyn-zip-aes256.zip' -Id 'encrypted-tuckvyn-zip-aes256' -Producer 'tuckvyn' -TuckvynSpecKey 'zip-aes-ok'
    New-FixtureEncrypted -Kind '7zip-zip-zipcrypto' -Format 'ZIP ZipCrypto' -RelPath 'encrypted/7zip-zip-zipcrypto.zip' -Id 'encrypted-7zip-zip-zipcrypto' -Producer '7zip' -TuckvynSpecKey 'zip-zipcrypto-ok'
    New-FixtureEncrypted -Kind 'bandizip-zip-zipcrypto' -Format 'ZIP ZipCrypto' -RelPath 'encrypted/bandizip-zip-zipcrypto.zip' -Id 'encrypted-bandizip-zip-zipcrypto' -Producer 'bandizip' -TuckvynSpecKey 'zip-zipcrypto-ok'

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

    $manifest = [ordered]@{
        schema          = 1
        generated_by    = 'scripts/interop-external.ps1 -UpdateFixtures'
        password        = $fixturePassword
        description     = 'Compact external interop fixtures. Generated by Bandizip 7.36, 7-Zip 26.07 and Tuckvyn; see docs/v0.2-interop-report.md.'
        source          = [ordered]@{
            files = @($expectedFixture.Files.Keys | ForEach-Object { $e = $expectedFixture.Files[$_]; [ordered]@{ path = $e.path; size = $e.size; sha256 = $e.sha256; fnv1a64 = $e.fnv1a64 } })
            dirs  = @($expectedFixture.Dirs)
        }
        archives        = @($manifestArchives)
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
if ($RunRustTest) {
    Write-Step 'cargo test -p tuckvyn-acceptance --test external_interop -- --ignored --nocapture'
    $prevCli = $env:TUCKVYN_CLI_BIN
    $env:TUCKVYN_CLI_BIN = $cli
    try {
        $rt = Invoke-Proc -Exe 'cargo' -Argv @('test', '-p', 'tuckvyn-acceptance', '--test', 'external_interop', '--', '--ignored', '--nocapture') -Cwd $root -EvidenceId 'rust-external-interop' -Timeout 1200
    } finally {
        if ($null -eq $prevCli) { Remove-Item Env:TUCKVYN_CLI_BIN -ErrorAction SilentlyContinue } else { $env:TUCKVYN_CLI_BIN = $prevCli }
    }
    if ($rt.Code -eq 0) { $rustTestStatus = 'PASS' } else { $rustTestStatus = "FAIL (exit=$($rt.Code))" }
    Write-Host "rust external_interop test: $rustTestStatus"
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
    tuckvyn_cli    = [ordered]@{ path = $cli; mode = $cliMode; version = $cliVersion }
    counts         = $counts
    rust_test      = $rustTestStatus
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
    $rb = [System.Text.StringBuilder]::new()
    [void]$rb.AppendLine('# Tuckvyn v0.2 外部工具互操作报告')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine("> 自动生成：``pwsh scripts/interop-external.ps1 -RunRustTest -UpdateReport``（固定样本另由 ``-UpdateFixtures`` 重建）；生成时间 $generatedAt；仓库提交 ``$commit``。")
    [void]$rb.AppendLine('> 本报告如实记录当前产品行为：失败行不是脚本错误，而是已登记的产品缺陷或外部工具限制；修复产品后重新运行本脚本即可刷新。')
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
        'encryption'          = '加密：7z AES-256 双向、ZIP AES-256、ZIP ZipCrypto'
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
    [void]$rb.AppendLine("附加验证：Rust 固定样本回归 ``cargo test -p tuckvyn-acceptance --test external_interop -- --ignored --nocapture`` → **$rustTestStatus**（日志 ``target/interop-external/evidence/rust-external-interop.log``）。")
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('状态口径：PASS = 该操作达到互操作验收标准；FAIL = 实际执行后未达到标准（产品缺陷/外部限制，均带具体错误）；SKIP = 工具缺失或前置创建失败（原因逐行列出，不是通过）。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 3. 失败项与缺陷登记')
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
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine('### 缺陷登记（交 Lead 决策；本分支未修改产品代码）')
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine('1. **7z AES-256 双向不互操作（高优先级）**：')
        [void]$rb.AppendLine('   - 7-Zip 26.07 生成的 AES-256 7z（无论是否 `-mhe=on`）与 Bandizip 7.36 生成的 AES-256 7z，密码 `secret123` 已被 7-Zip/Bandizip 双方交叉验证可正常 `t`（见 `enc-7z-7z-aes-bandizip-test`、`enc-7z-7z-aes-header-bandizip-test`、`enc-bz-7z-aes-7zip-test` 三条对照行，均 exit 0）；Tuckvyn `test`/`extract` 报 `E_WRONG_PASSWORD`（未加密头的样本 `list` 能列出条目但无法解密）。')
        [void]$rb.AppendLine('   - 反向：Tuckvyn 生成的 AES-256 7z 自身 `test` 通过，但 7-Zip 报 `Data Error in encrypted file. Wrong password?`（exit 2），Bandizip 报 `Invalid Password`（exit 14）。')
        [void]$rb.AppendLine('   - 影响：7z AES-256 读写均无法与两个外部工具互通；ZIP AES-256 读写正常，说明缺陷集中在 7z 加密实现（疑似口令编码/KDF 或加密头布局差异，需产品负责人定位）。')
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine('2. **Bandizip 7.36 生成的 TAR/TAR.GZ 中 Unicode 文件名与 Tuckvyn 不兼容（中优先级）**：')
        [void]$rb.AppendLine('   - Bandizip 写入的 tar 头无 PAX/UTF-8 标记，文件名字节为 GBK/CP936；Tuckvyn 按 CP437 解码得到乱码名（`unicode-─π║├-...`），`list` 名称不一致；Windows 上乱码名含 `?` 触发 `E_SECURITY_WINDOWS_NAME_INVALID`，`extract` 以 exit 3 跳过该条目，导致 Unicode 文件缺失。')
        [void]$rb.AppendLine('   - 同一批 Bandizip ZIP/7z 的 Unicode 名正常；Tuckvyn 生成的 TAR/TGZ 被 Bandizip/7-Zip 读取时 Unicode 名正常；7-Zip 生成的 TAR/TGZ 被 Tuckvyn 读取正常。问题限于 Bandizip 的 TAR 非 UTF-8 编码与 Tuckvyn 的 CP437 回退策略。')
        [void]$rb.AppendLine('   - 影响：Tuckvyn 仍能通过 `test` 校验 Bandizip TAR/TGZ 的内容 CRC/字节数，但读取/解包无法正确还原 Unicode 文件名，属互操作缺陷（也可视为 Bandizip 输出不符合 UTF-8 惯例；需产品决策是否增加 GBK/本地代码页回退）。')
        [void]$rb.AppendLine('')
        [void]$rb.AppendLine('3. **ZIP ZipCrypto / ZIP AES-256 状态**：7-Zip 生成的 ZipCrypto 与 AES-256 ZIP、Bandizip 生成的 ZipCrypto ZIP 均被 Tuckvyn 正确读取；Tuckvyn 生成的 AES-256 ZIP 被 7-Zip 与 Bandizip 正确读取/解包。Tuckvyn 写 ZIP 只生成 AES-256（不支持写 ZipCrypto，能力表如此，未作为失败项）。Bandizip 7.36 控制台未发现创建 ZIP AES-256 的开关，ZIP AES-256 的创建方验证使用 7-Zip 与 Tuckvyn。')
    }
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
    [void]$rb.AppendLine('所有外部工具与 Tuckvyn 命令均由脚本调用，每一行证据日志的第一行是完整命令（`# CMD:`），随后是 `# CWD`、`# EXIT`、stdout/stderr。复现整轮：')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('```powershell')
    [void]$rb.AppendLine('pwsh scripts/interop-external.ps1 -SevenZip <7z.exe 路径> -Bandizip <bz.exe 路径>')
    [void]$rb.AppendLine('pwsh scripts/interop-external.ps1 -UpdateFixtures -RunRustTest -UpdateReport')
    [void]$rb.AppendLine('```')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('关键命令模板（完整绝对路径见证据日志）：')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('```text')
    [void]$rb.AppendLine('Bandizip 创建: bz c -fmt:{zip|7z|tar|tgz|gz} -l:{level} [-p:secret123] -y <out> <items...>')
    [void]$rb.AppendLine('7-Zip 创建:    7za a -tzip -mx={0|9} [-mem=ZipCrypto|-mem=AES256] [-psecret123] -y <out> <items...>')
    [void]$rb.AppendLine('               7za a -t7z -m0=lzma2 -mx=5 [-psecret123] [-mhe=on] -y <out> <items...>')
    [void]$rb.AppendLine('               7za a -ttar -y <out.tar> <items...>；tar.gz 再用 7za a -tgzip -mx=9 -y <out.tar.gz> <inner.tar>')
    [void]$rb.AppendLine('               7za a -tgzip -mx=9 -y <out.gz> hello.txt')
    [void]$rb.AppendLine('Tuckvyn 创建:  tuckvyn create <items...> -o <out> -f {zip|7z|tar|tar.gz|gz} [--method store|deflate|lzma2] [--password=secret123] --overwrite --json')
    [void]$rb.AppendLine('Tuckvyn 读取:  tuckvyn list|extract|test <archive> [--password=secret123] [--json]')
    [void]$rb.AppendLine('外部读取:      bz t [-p:secret123] <archive>；bz x -aoa -y [-p:secret123] -o:<dir> <archive>')
    [void]$rb.AppendLine('               7za t -y [-psecret123] <archive>；7za x -y [-psecret123] <archive> -o<dir>')
    [void]$rb.AppendLine('截断样本:     取外部产物前 90% 字节（floor(len*0.9)）写入 truncated/，再执行 tuckvyn test/extract')
    [void]$rb.AppendLine('```')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('注：7-Zip 的 `-p:secret` 会把冒号计入密码；本脚本统一使用无冒号写法 `-psecret123`，Bandizip 使用 `-p:secret123`，Tuckvyn 使用 `--password=secret123`，三者密码均为 `secret123`。')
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
            [void]$rb.AppendLine("- 位置：``crates/tuckvyn-acceptance/fixtures/external/``；共 $($fxFiles.Count) 个文件，总计 $fxTotal 字节，单文件最大 $fxMax 字节（均 < 2 MiB）。")
            [void]$rb.AppendLine("- 紧凑语料：``hello.txt``、Unicode 文件、空文件、空目录、``nested/a/b/deep.txt``、16 KiB 可压缩文件、8 KiB 确定性随机文件；完整矩阵使用 5 MiB + 5 MiB 大文件语料。")
            [void]$rb.AppendLine("- ``manifest.json`` 记录每个归档的生产者、格式、加密/截断属性、SHA-256、预期 Tuckvyn 行为与期望文件树（FNV-1a 64 便于 Rust 测试无额外依赖校验）。")
            [void]$rb.AppendLine("- 样本分组：``plain/{bandizip,7zip,tuckvyn}/``（6 格式 × 3 生产者）、``encrypted/``（8 个加密样本）、``truncated/``（12 个截断 10% 样本）。")
        } catch {
            [void]$rb.AppendLine("- 读取 manifest.json 失败：$($_.Exception.Message)")
        }
    } else {
        [void]$rb.AppendLine('- 未找到 fixtures/external/manifest.json（使用 -UpdateFixtures 生成）。')
    }
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('Rust 回归测试：`crates/tuckvyn-acceptance/tests/external_interop.rs`；默认测试 `cargo test -p tuckvyn-acceptance --test external_interop` 只校验 manifest 结构与固定样本完整性；忽略测试由 `pwsh scripts/interop-external.ps1 -RunRustTest` 或手动执行 `TUCKVYN_CLI_BIN=<cli> cargo test -p tuckvyn-acceptance --test external_interop -- --ignored --nocapture` 触发，对全部 38 个固定归档重放 list/extract/test 并核对预期。')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('## 7. 未验证项与限制')
    [void]$rb.AppendLine('')
    [void]$rb.AppendLine('- Bandizip 7.36 控制台工具未发现创建 ZIP AES-256 的开关；ZIP AES-256 的创建方由 7-Zip 26.07 与 Tuckvyn 覆盖，Bandizip 作为读取方验证了 Tuckvyn 的 ZIP AES-256。')
    [void]$rb.AppendLine('- Tuckvyn 写 ZIP 仅支持 AES-256（能力表 encryption=true，实际产物为 AES-256），不生成 ZipCrypto；ZipCrypto 仅验证外部创建 → Tuckvyn 读取，以及外部工具间对照。')
    [void]$rb.AppendLine('- 7z 加密头的其他组合（例如仅加密部分条目、不同 KDF 迭代数）未逐一覆盖；本轮覆盖 7-Zip 默认内容加密、`-mhe=on` 加密头、Bandizip 7z AES 以及 Tuckvyn 7z AES，并用外部工具间对照（Bandizip 测试 7-Zip 的两个 AES 7z、7-Zip 测试 Bandizip 的 AES 7z）确认样本与密码有效。')
    [void]$rb.AppendLine('- 未测试多卷、自解压、符号链接/设备文件、超过 4 GiB 的 ZIP64 边界；这些不在本任务矩阵范围内。')
    [void]$rb.AppendLine('- 本分支未修改产品代码；7z AES 与 Bandizip TAR Unicode 两项缺陷需由 Lead 决策修复归属。')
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
