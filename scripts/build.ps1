# Run in a Windows PowerShell or pwsh session with Rust (MSVC) and the Windows SDK.
[CmdletBinding()]
param([string]$Destination)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$previous = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $root
try {
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $flags = @('-C','target-feature=+crt-static','-C','link-arg=/Brepro',
        "--remap-path-prefix=$root=.", "--remap-path-prefix=$cargoHome=/cargo",
        "--remap-path-prefix=$HOME=/home")
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $info = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
    $inputExe = Join-Path $info.target_directory 'x86_64-pc-windows-msvc\release\seeberg-uninstaller.exe'
    if (!$Destination) { $Destination = Join-Path $root 'dist' }
    $null = New-Item -ItemType Directory -Force -Path $Destination
    $result = Join-Path $Destination 'Seeberg Uninstaller.exe'
    Copy-Item -LiteralPath $inputExe -Destination $result -Force
    Get-FileHash -LiteralPath $result -Algorithm SHA256
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
    Pop-Location
}
