# Package a checked build without publishing or signing it. Use a fresh output directory.
[CmdletBinding()]
param([string]$SourceFolder, [string]$Destination)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
$root = Split-Path -Parent $PSScriptRoot
if (!$SourceFolder) { $SourceFolder = Join-Path $root 'dist' }
if (!$Destination) { $Destination = Join-Path $SourceFolder 'release' }
$SourceFolder = (Get-Item -LiteralPath $SourceFolder).FullName
$Destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$info = cargo metadata --no-deps --format-version 1 --manifest-path (Join-Path $root 'Cargo.toml') --locked | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
$version = ($info.packages | Where-Object name -eq 'seeberg-uninstaller').version
$app = 'Seeberg Uninstaller.exe'
foreach ($name in @($app)) {
    $pe = (Get-Item -LiteralPath (Join-Path $SourceFolder $name)).VersionInfo
    if (!$version -or $pe.ProductVersion -ne $version -or $pe.OriginalFilename -ne $name) {
        throw "$name is missing or does not match v$version."
    }
}

# Only these files may be included, even if the build folder contains other files.
$files = [ordered]@{
    $app = Join-Path $SourceFolder $app
    'README.txt' = Join-Path $root 'docs/portable.txt'
}
foreach ($relative in @('LICENSE', 'THIRD-PARTY.txt', 'assets/dm-sans-OFL.txt', 'assets/newsreader-OFL.txt')) {
    $files[$relative] = Join-Path $root $relative
}
foreach ($source in $files.Values) {
    if (!(Test-Path -LiteralPath $source -PathType Leaf)) { throw "Missing $source." }
}
if (Test-Path -LiteralPath $Destination) {
    if (Get-ChildItem -LiteralPath $Destination -Force) { throw 'Choose an empty release directory.' }
} else {
    $null = New-Item -ItemType Directory -Path $Destination
}
$zip = Join-Path $Destination 'Seeberg-Uninstaller-x64.zip'
$stream = [IO.File]::Open($zip, 'CreateNew', 'Write', 'None')
try {
    $archive = [IO.Compression.ZipArchive]::new($stream, 'Create')
    try {
        foreach ($name in $files.Keys) {
            $entry = $archive.CreateEntry($name, 'Optimal')
            $entry.LastWriteTime = [DateTimeOffset]::new(2000,1,1,0,0,0,[TimeSpan]::Zero)
            $out = $entry.Open()
            try {
                $bytes = [IO.File]::ReadAllBytes($files[$name])
                $out.Write($bytes, 0, $bytes.Length)
            } finally { $out.Dispose() }
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }

$sums = foreach ($path in @($zip)) {
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($path))"
}
[IO.File]::WriteAllLines((Join-Path $Destination 'SHA256SUMS.txt'), [string[]]$sums, [Text.Encoding]::ASCII)
$sums
