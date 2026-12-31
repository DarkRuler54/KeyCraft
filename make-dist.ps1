# Windows distribution. Only explicitly listed project files go into the archives.
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$version = (Select-String -LiteralPath "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$stem = "KeyCraft-$version"
$dist = Join-Path $root 'dist'
Push-Location -LiteralPath $root
$savedFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Keep local account and project paths out of compiled diagnostics. Encoded flags preserve spaces.
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','target-feature=+crt-static',"--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$root=/keycraft") -join [char]31
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $savedFlags
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $dist | Out-Null
$exe = Join-Path $root 'target\release\KeyCraft.exe'
$setup = Join-Path $dist "$stem-Setup.exe"
Copy-Item -LiteralPath $exe -Destination $setup -Force
$portable = Join-Path $dist $stem
New-Item -ItemType Directory -Force -Path $portable | Out-Null
$portableFiles = @('KeyCraft.exe', 'LIESMICH.txt', 'DATENSCHUTZ.md', 'LICENSE')
foreach ($name in $portableFiles) {
    $from = if ($name -eq 'KeyCraft.exe') { $exe } else { Join-Path $root $name }
    Copy-Item -LiteralPath $from -Destination (Join-Path $portable $name) -Force
}

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Write-KeyCraftArchive([string]$Base, [string]$Destination, [string[]]$Names) {
    $stream = [System.IO.File]::Create($Destination)
    try {
        $archive = [System.IO.Compression.ZipArchive]::new($stream, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($name in $Names) {
                $path = Join-Path $Base $name
                [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $path, $name) | Out-Null
            }
        } finally { $archive.Dispose() }
    } finally { $stream.Dispose() }
}
$portableZip = Join-Path $dist "$stem-Windows-x64.zip"
Write-KeyCraftArchive $portable $portableZip $portableFiles
$sourceFiles = @(
    'src/main.rs', 'src/model.rs', 'src/engine.rs', 'src/shared.rs', 'src/ui.rs',
    'src/macros.rs', 'src/forms.rs', 'src/icon.rs', 'src/setup.rs',
    'build.rs', 'Cargo.toml', 'Cargo.lock', '.cargo/config.toml', '.github/workflows/build.yml',
    '.gitignore', 'README.md', 'README.en.md', 'LICENSE', 'LIESMICH.txt', 'CHANGELOG.md', 'make-dist.ps1',
    'DATENSCHUTZ.md', 'docs/keycraft.png'
)
$sourceZip = Join-Path $dist "$stem-source.zip"
Write-KeyCraftArchive $root $sourceZip $sourceFiles
$checksums = foreach ($file in @($setup, $portableZip, $sourceZip)) {
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($file))"
}
$checksums | Set-Content -LiteralPath (Join-Path $dist "$stem-SHA256.txt") -Encoding ASCII
$checksums
