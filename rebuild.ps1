# Optional developer helper. The published executable runs without this script.
$ErrorActionPreference = 'Stop'
$oldPath = $env:Path
$oldHome = $env:CARGO_HOME
$oldTarget = $env:CARGO_TARGET_DIR
$oldLinker = $env:CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    $toolsRoot = Join-Path $env:LOCALAPPDATA 'LessonForge\tools'
    $llvm = Join-Path $toolsRoot 'llvm-mingw-20261215-ucrt-aarch64\bin'
    if ((Test-Path -LiteralPath "$toolsRoot\rust\bin\cargo.exe") -and
        (Test-Path -LiteralPath "$llvm\aarch64-w64-mingw32-clang.exe")) {
        $env:Path = "$toolsRoot\rust\bin;$llvm;$env:Path"
        $env:CARGO_HOME = Join-Path $toolsRoot 'cargo'
        $env:CARGO_TARGET_DIR = Join-Path $toolsRoot 'target'
        $env:CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER = 'aarch64-w64-mingw32-clang'
    } elseif (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'Rebuilding requires Rust. The included lessonforge.exe is ready to use.'
    }
    # Keep local user and workspace paths out of compiler diagnostics in published binaries.
    if (-not $oldFlags -and -not $env:RUSTFLAGS) {
        $flags = @("--remap-path-prefix=$PSScriptRoot=/lessonforge")
        if ($env:USERPROFILE) { $flags += "--remap-path-prefix=$env:USERPROFILE=/user" }
        if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    }
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
    $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    Copy-Item -LiteralPath (Join-Path $target 'release\lessonforge.exe') -Destination "$PSScriptRoot\lessonforge.exe" -Force
    & "$PSScriptRoot\lessonforge.exe" --version
} finally {
    $env:Path = $oldPath
    $env:CARGO_HOME = $oldHome
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER = $oldLinker
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
