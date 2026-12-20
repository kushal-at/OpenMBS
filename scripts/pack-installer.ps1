<#
.SYNOPSIS
  Stages the 64-bit Windows release of OpenMBS and packs:
    1. dist/openmbs-v<version>-windows-x64/ (portable folder + install-openmbs.ps1)
    2. dist/openmbs-v<version>-windows-x64.zip
    3. dist/OpenMBS-v<version>-windows-x64-setup.exe (via Inno Setup 6 ISCC.exe if installed)
#>
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [string]$Version = '0.2.2',
    [string]$ReleaseDir
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    if (-not $SkipBuild) {
        & (Join-Path $PSScriptRoot 'build-windows.ps1')
    }

    if (-not $ReleaseDir) {
        $ReleaseDir = Join-Path $repoRoot 'target\release'
    }
    $desktopExe = Join-Path $ReleaseDir 'openmbs-desktop.exe'
    $cliExe = Join-Path $ReleaseDir 'openmbs.exe'
    if (-not (Test-Path $desktopExe) -or -not (Test-Path $cliExe)) {
        throw "Release binaries not found in '$ReleaseDir'. Run without -SkipBuild or pass -ReleaseDir."
    }

    $stageName = "openmbs-v$Version-windows-x64"
    $stageDir = Join-Path $repoRoot "dist\$stageName"
    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
    New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

    Copy-Item $desktopExe, $cliExe -Destination $stageDir -Force
    Copy-Item (Join-Path $repoRoot 'LICENSE'), (Join-Path $repoRoot 'README.md') -Destination $stageDir -Force
    Copy-Item (Join-Path $repoRoot 'crates\desktop\assets\openmbs-logo.ico') -Destination $stageDir -Force
    Copy-Item (Join-Path $repoRoot 'examples') -Destination (Join-Path $stageDir 'examples') -Recurse -Force
    Copy-Item (Join-Path $PSScriptRoot 'install-openmbs.ps1') -Destination $stageDir -Force

    $zipPath = Join-Path $repoRoot "dist\$stageName.zip"
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path "$stageDir\*" -DestinationPath $zipPath -Force
    Write-Host "Portable bundle: $zipPath" -ForegroundColor Green

    $isccCandidates = @(
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
        "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }

    $iscc = $isccCandidates | Select-Object -First 1
    if ($iscc) {
        $iss = Join-Path $PSScriptRoot 'openmbs.iss'
        & $iscc "/DAppVersion=$Version" "/DStageDir=$stageDir" "/DOutputDir=$(Join-Path $repoRoot 'dist')" $iss
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed with exit code $LASTEXITCODE" }
        Write-Host "Installer created: $(Join-Path $repoRoot "dist\OpenMBS-v$Version-windows-x64-setup.exe")" -ForegroundColor Green
    } else {
        Write-Warning "Inno Setup 6 (ISCC.exe) not found. Install it with: winget install JRSoftware.InnoSetup"
        Write-Host "Then re-run: .\scripts\pack-installer.ps1 -SkipBuild -Version $Version"
    }
} finally {
    Pop-Location
}
