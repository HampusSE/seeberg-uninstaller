# Run in a non-elevated terminal. The native window tests count process-wide handles.
[CmdletBinding()]
param([switch]$Quick)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed.' }
    cargo clippy --locked --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy failed.' }
    if ($Quick) {
        cargo test --locked -- --test-threads=1
    } else {
        cargo test --locked -- --include-ignored --test-threads=1
    }
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
} finally {
    Pop-Location
}
