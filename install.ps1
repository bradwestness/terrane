# Terrane installer for Windows x86-64 (PowerShell).
# Usage:
#   irm https://raw.githubusercontent.com/bradwestness/terrane/main/install.ps1 | iex
#
# Optional environment variables:
#   TERRANE_HOME       Install root (default: "$env:LOCALAPPDATA\terrane")
#   TERRANE_VERSION    Specific version to install (e.g. "0.6.0"; default: latest release)
#   TERRANE_BASE_URL   Custom release base URL (default: GitHub Releases)
#   TERRANE_WITH_Z3=1  Also install a pinned sibling z3.exe into toolchains\<ver>\bin\z3.exe

$ErrorActionPreference = 'Stop'

$OsArch = try { [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() } catch { $env:PROCESSOR_ARCHITECTURE }
if ($OsArch -notin @('X64', 'AMD64')) {
    throw "Unsupported Windows architecture '$OsArch': pre-built binaries are published for Windows x86-64 only (see docs/Compatibility-Policy.md)."
}

$Repo = 'bradwestness/terrane'
$Z3Version = '4.14.1'
$Triple = 'x86_64-pc-windows-msvc'
$Archive = "terrane-native-$Triple.zip"
$TerraneHome = if ($env:TERRANE_HOME) { $env:TERRANE_HOME } else { Join-Path $env:LOCALAPPDATA 'terrane' }
$RequestedVer = if ($env:TERRANE_VERSION) { $env:TERRANE_VERSION.TrimStart('v') } else { '' }
$BaseUrl = if ($env:TERRANE_BASE_URL) { $env:TERRANE_BASE_URL.TrimEnd('/') } else { '' }
$WithZ3 = ($env:TERRANE_WITH_Z3 -eq '1')

function Resolve-TerraneVersion {
    if ($RequestedVer) {
        return $RequestedVer
    }
    if ($BaseUrl) {
        $apiUrl = "$BaseUrl/latest.json"
        $resp = Invoke-RestMethod -Uri $apiUrl -Headers @{ 'User-Agent' = 'terrane-installer' }
        if (-not $resp.tag_name) {
            throw "Failed to resolve latest Terrane release version from $apiUrl"
        }
        return ([string]$resp.tag_name).TrimStart('v')
    }
    # Resolve via GitHub's /releases/latest HTTP redirect first so shared CI runners
    # never hit api.github.com's unauthenticated IP rate limit.
    try {
        $head = Invoke-WebRequest -Method Head -Uri "https://github.com/$Repo/releases/latest" -Headers @{ 'User-Agent' = 'terrane-installer' } -UseBasicParsing
        $finalUri = if ($head.BaseResponse.RequestMessage -and $head.BaseResponse.RequestMessage.RequestUri) {
            $head.BaseResponse.RequestMessage.RequestUri.AbsoluteUri
        } elseif ($head.BaseResponse.ResponseUri) {
            $head.BaseResponse.ResponseUri.AbsoluteUri
        } else {
            ''
        }
        if ($finalUri -match '/releases/tag/v?([^/?#]+)') {
            return $Matches[1]
        }
    } catch {
        # Fall back to the GitHub Releases API below.
    }
    $apiUrl = "https://api.github.com/repos/$Repo/releases/latest"
    $resp = Invoke-RestMethod -Uri $apiUrl -Headers @{ 'User-Agent' = 'terrane-installer' }
    if (-not $resp.tag_name) {
        throw "Failed to resolve latest Terrane release version from $apiUrl"
    }
    return ([string]$resp.tag_name).TrimStart('v')
}

function Assert-SafeVersion([string]$Ver) {
    if ([string]::IsNullOrWhiteSpace($Ver) -or $Ver.StartsWith('.') -or $Ver.Contains('..') -or $Ver.Contains('/') -or $Ver.Contains('\')) {
        throw "Unsafe version string: '$Ver'"
    }
}

$Ver = Resolve-TerraneVersion
Assert-SafeVersion $Ver

$DownloadBase = if ($BaseUrl) { "$BaseUrl/v$Ver" } else { "https://github.com/$Repo/releases/download/v$Ver" }
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("terrane-install-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    Write-Host "Downloading Terrane v$Ver ($Triple)..."
    $SumsPath = Join-Path $TmpDir 'SHA256SUMS.txt'
    $ArchivePath = Join-Path $TmpDir $Archive
    Invoke-WebRequest -Uri "$DownloadBase/SHA256SUMS.txt" -OutFile $SumsPath -Headers @{ 'User-Agent' = 'terrane-installer' }
    Invoke-WebRequest -Uri "$DownloadBase/$Archive" -OutFile $ArchivePath -Headers @{ 'User-Agent' = 'terrane-installer' }

    $ExpectedHash = $null
    foreach ($line in Get-Content -Path $SumsPath) {
        if ($line -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            if ($Matches[2].Trim() -eq $Archive) {
                $ExpectedHash = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $ExpectedHash) {
        throw "$Archive not found in SHA256SUMS.txt"
    }

    $ActualHash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualHash -ne $ExpectedHash) {
        throw "SHA-256 mismatch for ${Archive}: expected $ExpectedHash, got $ActualHash"
    }
    Write-Host "Verified SHA-256: $ActualHash"

    $DestBin = Join-Path $TerraneHome "toolchains\$Ver\bin"
    $ShimDir = Join-Path $TerraneHome 'bin'
    New-Item -ItemType Directory -Force -Path $DestBin, $ShimDir | Out-Null

    Expand-Archive -Path $ArchivePath -DestinationPath $DestBin -Force

    $CurrentFile = Join-Path $TerraneHome 'current'
    $PrevFile = Join-Path $TerraneHome 'previous'
    $OldVer = if (Test-Path $CurrentFile) { (Get-Content -Path $CurrentFile -Raw).Trim() } else { '' }

    if ($WithZ3) {
        $Z3Pkg = "z3-$Z3Version-x64-win"
        $Z3Url = "https://github.com/Z3Prover/z3/releases/download/z3-$Z3Version/$Z3Pkg.zip"
        $Z3Zip = Join-Path $TmpDir 'z3.zip'
        $Z3Extract = Join-Path $TmpDir 'z3_out'
        Write-Host "Installing pinned Z3 $Z3Version into $DestBin\z3.exe..."
        Invoke-WebRequest -Uri $Z3Url -OutFile $Z3Zip -Headers @{ 'User-Agent' = 'terrane-installer' }
        Expand-Archive -Path $Z3Zip -DestinationPath $Z3Extract -Force
        Copy-Item (Join-Path $Z3Extract "$Z3Pkg\bin\z3.exe") (Join-Path $DestBin 'z3.exe') -Force
    } elseif ($OldVer) {
        $OldZ3 = Join-Path $TerraneHome "toolchains\$OldVer\bin\z3.exe"
        $NewZ3 = Join-Path $DestBin 'z3.exe'
        if ((Test-Path $OldZ3) -and -not (Test-Path $NewZ3)) {
            Copy-Item $OldZ3 $NewZ3 -Force
        }
    }

    if ($OldVer -and ($OldVer -ne $Ver)) {
        Set-Content -Path $PrevFile -Value $OldVer -NoNewline -Encoding ASCII
    }

    $ShimExe = Join-Path $ShimDir 'terrane.exe'
    $SrcShim = Join-Path $DestBin 'terrane.exe'
    if (Test-Path $SrcShim) {
        try {
            Copy-Item $SrcShim $ShimExe -Force
        } catch {
            if (-not (Test-Path $ShimExe)) { throw }
            Write-Host "Keeping active shim $ShimExe (current pointer will dispatch to $Ver)."
        }
    }

    Set-Content -Path $CurrentFile -Value $Ver -NoNewline -Encoding ASCII

    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $PathParts = if ($UserPath) { $UserPath.Split(';') } else { @() }
    if (-not ($PathParts -contains $ShimDir)) {
        $NewUserPath = if ($UserPath) { "$UserPath;$ShimDir" } else { $ShimDir }
        [Environment]::SetEnvironmentVariable('Path', $NewUserPath, 'User')
        $env:Path = "$env:Path;$ShimDir"
        Write-Host "Added $ShimDir to User PATH."
    }

    Write-Host "Installed Terrane $Ver -> $DestBin"
    Write-Host "Shim active at $ShimExe"
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $TmpDir
}
