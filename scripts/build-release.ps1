# Run from a Windows SDK / Visual Studio developer prompt.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$flags = @("--remap-path-prefix=$root=.", "--remap-path-prefix=$cargoHome\registry\src=/cargo/registry/src")
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
try {
    Push-Location $root
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed.' }
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
