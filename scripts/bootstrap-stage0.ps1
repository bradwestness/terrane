<#
.SYNOPSIS
Self-hosted Stage-0 -> Stage-1 == Stage-2 fixed-point bootstrap for Terrane (Windows x86-64).

.DESCRIPTION
Downloads the pinned GitHub Release native 5-tool archive (`vN-1`, verified against
`scripts/stage0-toolchain.lock`), OR accepts `-Stage0Dir <dir>` for local/airgapped
verification. Builds all 5 capability-scoped tool executables in Stage 1 and Stage 2
(`--no-cache`), verifies bit-exact SHA-256 equality across all 5 executables, and runs
`terrane.exe bootstrap --check` to verify the compact `.wasm` compiler seeds.
#>
[CmdletBinding()]
param(
    [string]$OutDir = "",
    [string]$Stage0Dir = "",
    [string]$LockFile = "",
    [switch]$SkipWasmCheck
)

$ErrorActionPreference = 'Stop'

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ([string]::IsNullOrEmpty($OutDir)) {
    $OutDir = Join-Path $RootDir ".terrane\bootstrap"
}
if ([string]::IsNullOrEmpty($LockFile)) {
    $LockFile = Join-Path $RootDir "scripts\stage0-toolchain.lock"
}

$Stage1Dir = Join-Path $OutDir "stage1"
$Stage2Dir = Join-Path $OutDir "stage2"
$Stage3Dir = Join-Path $OutDir "stage3"
$BinDir = Join-Path $OutDir "bin"
New-Item -ItemType Directory -Force -Path $Stage1Dir, $Stage2Dir, $Stage3Dir, $BinDir | Out-Null

if ([string]::IsNullOrEmpty($Stage0Dir)) {
    if (-not (Test-Path $LockFile)) {
        throw "Missing lockfile: $LockFile"
    }
    $Lock = @{}
    foreach ($line in Get-Content $LockFile) {
        $trimmed = $line.Trim()
        if ([string]::IsNullOrEmpty($trimmed) -or $trimmed.StartsWith("#")) { continue }
        $idx = $trimmed.IndexOf("=")
        if ($idx -gt 0) {
            $Lock[$trimmed.Substring(0, $idx)] = $trimmed.Substring($idx + 1)
        }
    }
    $Ver = $Lock["STAGE0_VERSION"]
    $Repo = $Lock["STAGE0_REPO"]
    $ExpectedSha = $Lock["SHA256_x86_64_pc_windows_msvc"]
    if ([string]::IsNullOrEmpty($ExpectedSha) -or ($ExpectedSha -notmatch '^[0-9a-f]{64}$')) {
        throw "Stage-0 SHA-256 for x86_64-pc-windows-msvc is not pinned in $LockFile (got '$ExpectedSha'). Cut v$Ver or pass -Stage0Dir."
    }
    $Archive = "terrane-native-x86_64-pc-windows-msvc.zip"
    $BaseUrl = if ($env:TERRANE_RELEASE_URL) { $env:TERRANE_RELEASE_URL } else { "https://github.com/$Repo/releases/download/v$Ver" }
    $Stage0Dir = Join-Path $OutDir "stage0"
    New-Item -ItemType Directory -Force -Path $Stage0Dir | Out-Null
    $DlPath = Join-Path $OutDir $Archive
    Write-Host "==> Downloading Stage-0 v$Ver (x86_64-pc-windows-msvc) from $BaseUrl/$Archive"
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $DlPath
    $ActualSha = (Get-FileHash $DlPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualSha -ne $ExpectedSha.ToLowerInvariant()) {
        Remove-Item -Force $DlPath -ErrorAction SilentlyContinue
        throw "Stage-0 SHA-256 mismatch for ${Archive}: expected $ExpectedSha, got $ActualSha"
    }
    Expand-Archive -Path $DlPath -DestinationPath $Stage0Dir -Force
    Remove-Item -Force $DlPath
}

$Stage0Cli = Join-Path $Stage0Dir "terrane.exe"
if (-not (Test-Path $Stage0Cli)) {
    throw "Stage-0 terrane.exe not found at $Stage0Cli"
}

$Stage0WarmTools = @(
    @("terrane", "terrane.exe"),
    @("terrane_verify", "terrane-verify.exe")
)
$Stage0BuildTools = @(
    ,@("terrane_build", "terrane-build.exe")
)
$Tools = @(
    @("terrane", "terrane.exe"),
    @("terrane_verify", "terrane-verify.exe"),
    @("terrane_build", "terrane-build.exe"),
    @("terrane_net", "terrane-net.exe"),
    @("terrane_mcp", "terrane-mcp.exe")
)

function Invoke-ParallelBuild {
    param([string]$Cli, [string]$OutSub, [bool]$NoCache, [bool]$NoVerify, [array]$ToolList)
    $procs = @()
    foreach ($t in $ToolList) {
        $dst = Join-Path $OutSub $t[1]
        $args = @("build", "plates/tools/$($t[0])", "--native")
        if ($NoCache) { $args += "--no-cache" }
        if ($NoVerify) { $args += "--no-verify" }
        $args += @("-o", $dst)
        $proc = Start-Process -FilePath $Cli -ArgumentList $args -NoNewWindow -PassThru
        $procs += @{ Name = $t[0]; Proc = $proc }
    }
    foreach ($item in $procs) {
        $item.Proc.WaitForExit()
        if ($item.Proc.ExitCode -ne 0) { throw "Build failed for $($item.Name) in $OutSub ($($item.Proc.ExitCode))" }
    }
}

Push-Location $RootDir
try {
    New-Item -ItemType Directory -Force -Path ".terrane\cache\trno", ".terrane\cache\artifacts" | Out-Null

    Write-Host "==> Stage 0 -> Stage 1a (terrane + terrane-verify to warm .terrane/cache/trno using $Stage0Cli, --no-verify)"
    Invoke-ParallelBuild -Cli $Stage0Cli -OutSub $Stage1Dir -NoCache $false -NoVerify $true -ToolList $Stage0WarmTools

    Write-Host "==> Stage 0 -> Stage 1b (terrane-build using warmed .trno cache, --no-verify)"
    Invoke-ParallelBuild -Cli $Stage0Cli -OutSub $Stage1Dir -NoCache $false -NoVerify $true -ToolList $Stage0BuildTools

    Write-Host "==> Stage 1 -> Stage 2 (5 tools in parallel, --no-cache --no-verify)"
    $Stage1Cli = Join-Path $Stage1Dir "terrane.exe"
    Invoke-ParallelBuild -Cli $Stage1Cli -OutSub $Stage2Dir -NoCache $true -NoVerify $true -ToolList $Tools

    Write-Host "==> Stage 2 -> Stage 3 (5 tools in parallel, --no-cache --no-verify, bit-exact fixed-point verification)"
    $Stage2Cli = Join-Path $Stage2Dir "terrane.exe"
    Invoke-ParallelBuild -Cli $Stage2Cli -OutSub $Stage3Dir -NoCache $true -NoVerify $true -ToolList $Tools

    foreach ($t in $Tools) {
        $p2 = Join-Path $Stage2Dir $t[1]
        $p3 = Join-Path $Stage3Dir $t[1]
        $h2 = (Get-FileHash $p2 -Algorithm SHA256).Hash.ToLowerInvariant()
        $h3 = (Get-FileHash $p3 -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($h2 -ne $h3) { throw "Stage 2 ($h2) != Stage 3 ($h3) for $($t[1])" }
        Copy-Item -Force $p3 (Join-Path $BinDir $t[1])
        Write-Host "  [OK] $($t[1]) Stage 2 == Stage 3 ($($h3.Substring(0, 16))...)"
    }

    if (-not $SkipWasmCheck) {
        Write-Host "==> Verifying compact .wasm compiler seeds (architecture-neutral fallback)"
        & (Join-Path $BinDir "terrane.exe") bootstrap --check
        if ($LASTEXITCODE -ne 0) { throw "bootstrap --check failed ($LASTEXITCODE)" }
    }
    Write-Host "bootstrap-stage0 ok: 5/5 native tools verified in $BinDir"
} finally {
    Pop-Location
}
