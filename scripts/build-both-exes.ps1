# Builds BOTH v1.4.0 Pure Rust executables:
#   1. release\NexusGameHub.exe        -> Production build (for GitHub, real 24h GitHub updater, no simulation button)
#   2. release\NexusGameHub-Debug.exe  -> Debug build (--features debug-updater, includes "Simular Update" button)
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
$env:CARGO_TERM_COLOR = "never"

$OutDir = Join-Path $ProjectRoot "release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Get-Process -Name "NexusGameHub","NexusGameHub-Debug","nexus-game-hub-rust" -ErrorAction SilentlyContinue | ForEach-Object {
    cmd /c "taskkill /T /F /PID $($_.Id) >nul 2>&1"
}
Start-Sleep -Milliseconds 500

Set-Location $ProjectRoot

Write-Host "==> 1/2 Compiling PRODUCTION build (NexusGameHub.exe — v1.4.0 for GitHub)..." -ForegroundColor Cyan
cmd /c "cargo build --release 2>&1"
if ($LASTEXITCODE -ne 0) { throw "Production build failed ($LASTEXITCODE)" }
Copy-Item -Force "H:\nexus-game-hub-rust-target\release\nexus-game-hub-rust.exe" "$OutDir\NexusGameHub.exe"

Write-Host "==> 2/2 Compiling DEBUG build (NexusGameHub-Debug.exe — v1.4.0 with update simulation)..." -ForegroundColor Cyan
cmd /c "cargo build --release --features debug-updater 2>&1"
if ($LASTEXITCODE -ne 0) { throw "Debug build failed ($LASTEXITCODE)" }
Copy-Item -Force "H:\nexus-game-hub-rust-target\release\nexus-game-hub-rust.exe" "$OutDir\NexusGameHub-Debug.exe"

$prod = Get-Item "$OutDir\NexusGameHub.exe"
$dbg = Get-Item "$OutDir\NexusGameHub-Debug.exe"
Write-Host ("PROD : {0} ({1:N2} MB)" -f $prod.FullName, ($prod.Length / 1MB)) -ForegroundColor Green
Write-Host ("DEBUG: {0} ({1:N2} MB)" -f $dbg.FullName, ($dbg.Length / 1MB)) -ForegroundColor Yellow
