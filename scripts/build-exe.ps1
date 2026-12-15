# Build script for Nexus Game Hub — 100% Pure Rust Windows .exe (Dioxus Desktop + Win32)
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$RustBin = "$env:USERPROFILE\.cargo\bin"
$RustLibBin = "$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin"
$LlvmBin = "$RustLibBin\gcc-ld"
$MingwBin = "H:\dev-tools\llvm-mingw\bin"

$env:PATH = "$RustBin;$RustLibBin;$LlvmBin;$MingwBin;$env:PATH"
$env:CC = "$MingwBin\clang-cl.exe"
$env:CXX = "$MingwBin\clang-cl.exe"
$env:AR = "$MingwBin\llvm-lib.exe"
$env:RC = "$MingwBin\llvm-rc.exe"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$RustLibBin\rust-lld.exe"
$env:CARGO_TARGET_DIR = "H:\nexus-game-hub-rust-target"
$env:CL = "/imsvc H:\dev-tools\xwin\crt\include /imsvc H:\dev-tools\xwin\sdk\include\ucrt /imsvc H:\dev-tools\xwin\sdk\include\um /imsvc H:\dev-tools\xwin\sdk\include\shared"
$env:LIB = "H:\dev-tools\xwin\crt\lib\x86_64;H:\dev-tools\xwin\sdk\lib\ucrt\x86_64;H:\dev-tools\xwin\sdk\lib\um\x86_64"
$env:INCLUDE = "H:\dev-tools\xwin\crt\include;H:\dev-tools\xwin\sdk\include\ucrt;H:\dev-tools\xwin\sdk\include\um;H:\dev-tools\xwin\sdk\include\shared"
$env:CARGO_HTTP_MULTIPLEXING = "false"

Set-Location $ProjectRoot
Write-Host "==> 1/2 Compiling 100% Pure Rust release binary (nexus-game-hub-rust.exe)..." -ForegroundColor Cyan
cmd /c "cargo build --release 2>&1"
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release falhou com codigo $LASTEXITCODE"
}

Write-Host "==> 2/2 Copying standalone NexusGameHub.exe to release folder..." -ForegroundColor Cyan
Get-Process -Name "NexusGameHub","nexus-game-hub-rust" -ErrorAction SilentlyContinue | ForEach-Object {
    cmd /c "taskkill /T /F /PID $($_.Id) >nul 2>&1"
}
Start-Sleep -Milliseconds 500

$OutDir = Join-Path $ProjectRoot "release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item -Force "H:\nexus-game-hub-rust-target\release\nexus-game-hub-rust.exe" "$OutDir\NexusGameHub.exe"

$exe = Get-Item "$OutDir\NexusGameHub.exe"
Write-Host ("Done! Built 100% Pure Rust executable: {0} ({1:N2} MB)" -f $exe.FullName, ($exe.Length / 1MB)) -ForegroundColor Green
