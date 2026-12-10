# Build script for Nexus Game Hub Windows .exe (Rust + Tauri v2 with xwin + lld-link + llvm-rc)
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$RustBin = "$env:USERPROFILE\.cargo\bin"
$LlvmBin = "$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin\gcc-ld"
$MingwBin = "H:\dev-tools\llvm-mingw\bin"

$env:PATH = "$RustBin;$LlvmBin;$MingwBin;$env:PATH"
$env:CC = "$MingwBin\clang-cl.exe"
$env:CXX = "$MingwBin\clang-cl.exe"
$env:AR = "$MingwBin\llvm-lib.exe"
$env:RC = "$MingwBin\llvm-rc.exe"
$env:CL = "/imsvc H:\dev-tools\xwin\crt\include /imsvc H:\dev-tools\xwin\sdk\include\ucrt /imsvc H:\dev-tools\xwin\sdk\include\um /imsvc H:\dev-tools\xwin\sdk\include\shared"
$env:LIB = "H:\dev-tools\xwin\crt\lib\x86_64;H:\dev-tools\xwin\sdk\lib\ucrt\x86_64;H:\dev-tools\xwin\sdk\lib\um\x86_64"
$env:INCLUDE = "H:\dev-tools\xwin\crt\include;H:\dev-tools\xwin\sdk\include\ucrt;H:\dev-tools\xwin\sdk\include\um;H:\dev-tools\xwin\sdk\include\shared"

Set-Location $ProjectRoot
Write-Host "==> 1/3 Building React + TypeScript Liquid Glass frontend..." -ForegroundColor Cyan
npm.cmd run build

Write-Host "==> 2/3 Compiling Rust + Tauri v2 release binary (nexus-game-hub.exe)..." -ForegroundColor Cyan
Set-Location "$ProjectRoot\src-tauri"
cargo build --release --features custom-protocol

Write-Host "==> 3/3 Copying standalone NexusGameHub.exe to release folder..." -ForegroundColor Cyan
Get-Process -Name "NexusGameHub" -ErrorAction SilentlyContinue | ForEach-Object {
    cmd /c "taskkill /T /F /PID $($_.Id) >nul 2>&1"
}
Start-Sleep -Milliseconds 500
$OutDir = "$ProjectRoot\release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item -Force "H:\nexus-game-hub-target\release\nexus-game-hub.exe" "$OutDir\NexusGameHub.exe"

$exe = Get-Item "$OutDir\NexusGameHub.exe"
Write-Host ("Done! Built standalone executable: {0} ({1:N2} MB)" -f $exe.FullName, ($exe.Length / 1MB)) -ForegroundColor Green
