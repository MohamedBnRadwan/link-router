<#
.SYNOPSIS
  Builds the setup .exe for downloads outside the Microsoft Store.

.DESCRIPTION
  The installer shows the terms, installs LinkRouter for the current user (no
  admin rights), adds it to the Start menu, registers it as a browser, and adds
  an uninstaller to Settings > Apps. Needs Rust with the MSVC toolchain and
  Node.js. The output goes to target\<target>\release\bundle\nsis.

  The installer is not signed, so Windows SmartScreen may warn about it.
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'x86', 'arm64')]
    [string[]] $Arch = @('x64')
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$triples = @{
    x64   = 'x86_64-pc-windows-msvc'
    x86   = 'i686-pc-windows-msvc'
    arm64 = 'aarch64-pc-windows-msvc'
}

$previous = $env:RUSTFLAGS
Push-Location (Join-Path $repo 'src-tauri')
try {
    # Link the C runtime into the exe, so the app doesn't depend on the Visual
    # C++ redistributable being installed.
    $env:RUSTFLAGS = "$previous -C target-feature=+crt-static".Trim()
    foreach ($a in $Arch) {
        npx --yes '@tauri-apps/cli@2' build --bundles nsis --target $triples[$a]
        if ($LASTEXITCODE -ne 0) { throw "The $a installer failed to build." }
    }
}
finally {
    $env:RUSTFLAGS = $previous
    Pop-Location
}
