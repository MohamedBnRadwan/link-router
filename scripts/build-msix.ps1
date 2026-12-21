<#
.SYNOPSIS
  Builds LinkRouter's MSIX packages and the .msixbundle for the Microsoft Store.

.DESCRIPTION
  Works in Windows PowerShell 5.1 and PowerShell 7. Needs Rust with the MSVC
  toolchain (C++ build tools for each architecture) and the Windows SDK.
  Missing Rust targets are added with rustup. The output goes to target\msix.

  The Store signs the packages itself, so they are not signed unless you pass
  -CertificateThumbprint. To install a package on your own PC it must be signed
  with a certificate that the PC trusts and whose subject equals "publisher" in
  msix\identity.json.

.EXAMPLE
  .\scripts\build-msix.ps1
  Builds x64, x86 and arm64, and one bundle with all three.

.EXAMPLE
  .\scripts\build-msix.ps1 -Arch x64 -CertificateThumbprint 0123ABCD...
  Builds and signs only x64, for testing on this PC.
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'x86', 'arm64')]
    [string[]] $Arch = @('x64', 'x86', 'arm64'),

    # Use existing executables, <folder>\<arch>\linkrouter.exe, instead of
    # running cargo.
    [string] $ExeFolder,

    # Sign with this certificate from the current user's store.
    [string] $CertificateThumbprint
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$out = Join-Path $repo 'target\msix'
$triples = @{
    x64   = 'x86_64-pc-windows-msvc'
    x86   = 'i686-pc-windows-msvc'
    arm64 = 'aarch64-pc-windows-msvc'
}

function Invoke-Tool([string] $Exe, [string[]] $Arguments) {
    # Windows PowerShell turns stderr of a native program into errors when it
    # is redirected, so judge only by the exit code.
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & $Exe @Arguments | Out-Host } finally { $ErrorActionPreference = $previous }
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path -Leaf $Exe) failed with exit code $LASTEXITCODE" }
}

function Find-SdkTool([string] $Name) {
    $kits = (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows Kits\Installed Roots').KitsRoot10
    $tool = Get-ChildItem (Join-Path $kits 'bin\10.*') -Directory |
        Sort-Object { [version] $_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$Name" } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (-not $tool) { throw "$Name was not found. Install the Windows SDK." }
    $tool
}

$makeappx = Find-SdkTool 'makeappx.exe'
$makepri = Find-SdkTool 'makepri.exe'
$signtool = Find-SdkTool 'signtool.exe'

$identity = Get-Content (Join-Path $repo 'msix\identity.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if ($identity.publisher -like '*REPLACE-WITH*') {
    Write-Warning 'msix\identity.json still has the placeholder publisher. Partner Center will reject this package until you paste your real identity there.'
}

$cargo = Get-Content (Join-Path $repo 'Cargo.toml') -Raw
if ($cargo -notmatch '(?ms)^\[workspace\.package\].*?^version = "(\d+\.\d+\.\d+)"') {
    throw 'Could not read the version from Cargo.toml.'
}
# The Store requires the fourth part of the version to be 0.
$version = "$($Matches[1]).0"

function Build-Exe([string] $Architecture) {
    if ($ExeFolder) { return Join-Path (Resolve-Path $ExeFolder) "$Architecture\linkrouter.exe" }
    $triple = $triples[$Architecture]
    if (Get-Command rustup -ErrorAction SilentlyContinue) {
        Invoke-Tool 'rustup' @('target', 'add', $triple)
    }
    $previous = $env:RUSTFLAGS
    try {
        # Link the C runtime into the exe, so the package doesn't depend on the
        # Visual C++ redistributable being installed.
        $env:RUSTFLAGS = "$previous -C target-feature=+crt-static".Trim()
        Invoke-Tool 'cargo' @('build', '--release', '--locked', '-p', 'linkrouter',
            '--target', $triple, '--manifest-path', (Join-Path $repo 'Cargo.toml'))
    }
    finally { $env:RUSTFLAGS = $previous }
    Join-Path $repo "target\$triple\release\linkrouter.exe"
}

function Write-Manifest([string] $Architecture, [string] $Path) {
    $values = @{
        NAME                   = $identity.name
        PUBLISHER              = $identity.publisher
        PUBLISHER_DISPLAY_NAME = $identity.publisherDisplayName
        DISPLAY_NAME           = $identity.displayName
        VERSION                = $version
        ARCH                   = $Architecture
    }
    $text = Get-Content (Join-Path $repo 'msix\AppxManifest.xml') -Raw -Encoding UTF8
    foreach ($key in $values.Keys) {
        $text = $text.Replace("{$key}", [Security.SecurityElement]::Escape($values[$key]))
    }
    [IO.File]::WriteAllText($Path, $text)
}

function Sign-Package([string] $Path) {
    if ($CertificateThumbprint) {
        Invoke-Tool $signtool @('sign', '/fd', 'SHA256', '/sha1', $CertificateThumbprint, $Path)
    }
}

# Start clean, so a package never contains files from an earlier build.
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
$packages = Join-Path $out 'packages'
New-Item $packages -ItemType Directory -Force | Out-Null

# Index the scaled icons. The <packaging> section would split them into
# separate resource packages, which this app doesn't use.
$priConfig = Join-Path $out 'priconfig.xml'
Invoke-Tool $makepri @('createconfig', '/cf', $priConfig, '/dq', 'en-US', '/pv', '10.0.0', '/o')
$config = New-Object Xml.XmlDocument
$config.Load($priConfig)
$packaging = $config.SelectSingleNode('/resources/packaging')
if ($packaging) { [void] $packaging.ParentNode.RemoveChild($packaging) }
$config.Save($priConfig)

foreach ($a in $Arch) {
    Write-Host "== $a ==" -ForegroundColor Cyan
    $exe = Build-Exe $a
    $layout = Join-Path $out "layout\$a"
    New-Item $layout -ItemType Directory -Force | Out-Null
    Copy-Item $exe $layout
    Copy-Item (Join-Path $repo 'msix\Assets') $layout -Recurse
    $manifest = Join-Path $layout 'AppxManifest.xml'
    Write-Manifest $a $manifest
    Invoke-Tool $makepri @('new', '/pr', $layout, '/cf', $priConfig, '/mn', $manifest,
        '/of', (Join-Path $layout 'resources.pri'), '/o')

    $package = Join-Path $packages "LinkRouter_${version}_$a.msix"
    Invoke-Tool $makeappx @('pack', '/d', $layout, '/p', $package, '/o')
    Sign-Package $package
}

$bundle = Join-Path $out "LinkRouter_$version.msixbundle"
Invoke-Tool $makeappx @('bundle', '/d', $packages, '/p', $bundle, '/bv', $version, '/o')
Sign-Package $bundle

Write-Host "`nReady: $bundle" -ForegroundColor Green
