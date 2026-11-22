<#
  Build the IEOM C++ kernel.

  The MSVC toolchain, CMake, Ninja and vcpkg all ship inside the VS Build
  Tools install and are NOT on PATH, so this script locates them, imports the
  MSVC developer environment (vcvars64), then configures + builds with CMake
  using the vcpkg manifest toolchain.

  Usage:
    pwsh ./scripts/build.ps1               # configure + build (Debug)
    pwsh ./scripts/build.ps1 -Tests        # also build + run unit tests
    pwsh ./scripts/build.ps1 -Config Release
    pwsh ./scripts/build.ps1 -Clean        # wipe build dir first
#>
[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')]
    [string]$Config = 'Debug',
    [switch]$Tests,
    [switch]$Clean
)

$ErrorActionPreference = 'Stop'

# ── Locate the VS Build Tools install (VC++ x64 capable) ──────────────
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw "vswhere.exe not found; is Visual Studio / Build Tools installed?" }
$bt = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
if (-not $bt) { throw "No VC++ x64 toolset found. Install the 'Desktop development with C++' workload." }
Write-Host "VS Build Tools : $bt"

$vcvars    = Join-Path $bt 'VC\Auxiliary\Build\vcvars64.bat'
$cmake     = Join-Path $bt 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
$ninja     = Join-Path $bt 'Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja\ninja.exe'
$toolchain = Join-Path $bt 'VC\vcpkg\scripts\buildsystems\vcpkg.cmake'
foreach ($p in @($vcvars, $cmake, $ninja, $toolchain)) {
    if (-not (Test-Path $p)) { throw "Required tool missing: $p" }
}

# ── Import the MSVC developer environment into this session ───────────
Write-Host "Importing MSVC environment (vcvars64)..."
cmd /c "`"$vcvars`" > nul 2>&1 && set" | ForEach-Object {
    if ($_ -match '^([^=]+)=(.*)$') { Set-Item -Path "env:$($matches[1])" -Value $matches[2] }
}

# ── Paths ─────────────────────────────────────────────────────────────
$root  = Split-Path -Parent $PSScriptRoot        # packages/kernel
$build = Join-Path $root 'build'
if ($Clean -and (Test-Path $build)) {
    Write-Host "Cleaning $build"
    Remove-Item -Recurse -Force $build
}

$testsFlag = if ($Tests) { 'ON' } else { 'OFF' }

# ── Configure ─────────────────────────────────────────────────────────
# Build the arg list as an array of double-quoted strings so PowerShell
# reliably expands $Config / $testsFlag / paths before handing them to CMake.
Write-Host "Configuring ($Config, tests=$testsFlag)..."
$cmakeArgs = @(
    '-S', $root, '-B', $build, '-G', 'Ninja',
    "-DCMAKE_MAKE_PROGRAM=$ninja",
    "-DCMAKE_BUILD_TYPE=$Config",
    "-DCMAKE_TOOLCHAIN_FILE=$toolchain",
    '-DVCPKG_TARGET_TRIPLET=x64-windows',
    "-DIEOM_BUILD_TESTS=$testsFlag"
)
& $cmake @cmakeArgs
if ($LASTEXITCODE -ne 0) { throw "CMake configure failed ($LASTEXITCODE)" }

# ── Build ─────────────────────────────────────────────────────────────
Write-Host "Building..."
& $cmake --build $build
if ($LASTEXITCODE -ne 0) { throw "Build failed ($LASTEXITCODE)" }

# ── Test ──────────────────────────────────────────────────────────────
if ($Tests) {
    Write-Host "Running tests..."
    $ctest = Join-Path $bt 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\ctest.exe'
    Push-Location $build
    try { & $ctest --output-on-failure }
    finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "Tests failed ($LASTEXITCODE)" }
}

Write-Host "`nBuild complete: $build\ieom_kernel.exe" -ForegroundColor Green
