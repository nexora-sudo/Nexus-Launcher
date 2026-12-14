# Live E2E Verification for Nexus Game Hub v1.3.0 Auto-Updater (Production + Debug builds)
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ProdExe = Join-Path $ProjectRoot "release\NexusGameHub.exe"
$DebugExe = Join-Path $ProjectRoot "release\NexusGameHub-Debug.exe"
$ShotDir = "C:\Users\bruno\.gemini\antigravity\brain\d4212179-9bf2-4fce-9827-91e0a58d6349\scratch\screenshots-v13"
New-Item -ItemType Directory -Force -Path $ShotDir | Out-Null

if (-not (Test-Path $ProdExe)) { throw "Falta $ProdExe" }
if (-not (Test-Path $DebugExe)) { throw "Falta $DebugExe" }

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Drawing;

public static class WinCaptureV13 {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(IntPtr lpClassName, string lpWindowName);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();

    public static bool CaptureWindow(IntPtr hwnd, string path) {
        SetProcessDPIAware();
        RECT r;
        if (!GetWindowRect(hwnd, out r)) return false;
        int w = r.Right - r.Left;
        int h = r.Bottom - r.Top;
        if (w <= 0 || h <= 0) return false;
        using (var bmp = new Bitmap(w, h)) {
            using (var g = Graphics.FromImage(bmp)) {
                IntPtr hdc = g.GetHdc();
                bool ok = PrintWindow(hwnd, hdc, 2);
                g.ReleaseHdc(hdc);
                if (!ok) g.CopyFromScreen(r.Left, r.Top, 0, 0, new Size(w, h));
            }
            bmp.Save(path, System.Drawing.Imaging.ImageFormat.Png);
            return true;
        }
    }

    public static string GetBounds(IntPtr hwnd) {
        SetProcessDPIAware();
        RECT r;
        if (!GetWindowRect(hwnd, out r)) return "0x0";
        return (r.Right - r.Left) + "x" + (r.Bottom - r.Top);
    }
}
"@ -ReferencedAssemblies System.Drawing

function Read-Utf8($path) { [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8) }
function Write-Utf8NoBom($path, $text) {
    $enc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($path, $text, $enc)
}

function Stop-AllNexus() {
    Get-Process -Name "NexusGameHub","NexusGameHub-Debug","nexus-game-hub-rust" -ErrorAction SilentlyContinue | ForEach-Object {
        cmd /c "taskkill /T /F /PID $($_.Id) >nul 2>&1"
    }
    Start-Sleep -Milliseconds 500
}

function Wait-ForWindow($proc, $timeoutSec = 25) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $proc.Refresh()
        if ($proc.HasExited) { throw "Processo encerrou com codigo $($proc.ExitCode)" }
        $h = [WinCaptureV13]::FindWindow([IntPtr]::Zero, "Nexus Game Hub")
        if ($h -ne [IntPtr]::Zero -and [WinCaptureV13]::IsWindowVisible($h)) {
            $b = [WinCaptureV13]::GetBounds($h)
            if ($b -match "^(\d+)x(\d+)$" -and [int]$Matches[1] -ge 900) { return $h }
        }
        Start-Sleep -Milliseconds 250
    }
    throw "Timeout aguardando janela 'Nexus Game Hub'"
}

$TestDataDir = Join-Path $env:TEMP ("nexus_v13_e2e_" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force -Path $TestDataDir | Out-Null

try {
    Stop-AllNexus
    $env:NEXUS_DATA_DIR = $TestDataDir

    # 1. Debug build (Dark) with NEXUS_SIMULATE_UPDATE=1
    Write-Host "=== FASE 1: Debug Build — Janela de Atualizacao Simulada (Tema Escuro) ===" -ForegroundColor Cyan
    $env:NEXUS_SIMULATE_UPDATE = "1"
    $env:NEXUS_INITIAL_TAB = "home"
    $p1 = Start-Process -FilePath $DebugExe -PassThru
    $h1 = Wait-ForWindow $p1 25
    Start-Sleep -Seconds 6
    [WinCaptureV13]::CaptureWindow($h1, (Join-Path $ShotDir "v13-01-debug-update-modal-dark.png")) | Out-Null
    Stop-AllNexus

    # Verify 24h GitHub check timestamp persisted automatically!
    $libPath = Join-Path $TestDataDir "library.json"
    $data = Read-Utf8 $libPath | ConvertFrom-Json
    if (-not $data.settings.last_update_check_at) {
        throw "FALHA: last_update_check_at nao foi gravado apos checagem de 24h!"
    }
    Write-Host ("Checagem automatica 24h gravada: last_update_check_at=" + $data.settings.last_update_check_at) -ForegroundColor Green

    # 2. Debug build (Light) with NEXUS_SIMULATE_UPDATE=1
    Write-Host "=== FASE 2: Debug Build — Janela de Atualizacao Simulada (Tema Claro) ===" -ForegroundColor Cyan
    $data.settings.theme = "light"
    $data.settings.interface.theme_mode = "light"
    Write-Utf8NoBom $libPath ($data | ConvertTo-Json -Depth 10)
    $env:NEXUS_SIMULATE_UPDATE = "1"
    $env:NEXUS_INITIAL_TAB = "home"
    $p2 = Start-Process -FilePath $DebugExe -PassThru
    $h2 = Wait-ForWindow $p2 25
    Start-Sleep -Seconds 6
    [WinCaptureV13]::CaptureWindow($h2, (Join-Path $ShotDir "v13-02-debug-update-modal-light.png")) | Out-Null
    Stop-AllNexus

    # 3. Production build (Dark) — must NEVER show Simular Update button or simulated modal even with env set
    Write-Host "=== FASE 3: Production Build (GitHub) — Sem controles Debug ===" -ForegroundColor Cyan
    $data.settings.theme = "dark"
    $data.settings.interface.theme_mode = "dark"
    $data.settings.last_update_check_at = $null
    Write-Utf8NoBom $libPath ($data | ConvertTo-Json -Depth 10)
    $env:NEXUS_SIMULATE_UPDATE = "1"
    $env:NEXUS_INITIAL_TAB = "settings"
    $p3 = Start-Process -FilePath $ProdExe -PassThru
    $h3 = Wait-ForWindow $p3 25
    Start-Sleep -Seconds 6
    [WinCaptureV13]::CaptureWindow($h3, (Join-Path $ShotDir "v13-03-prod-clean-github-build.png")) | Out-Null
    Stop-AllNexus

    $dataAfterProd = Read-Utf8 $libPath | ConvertFrom-Json
    if (-not $dataAfterProd.settings.last_update_check_at) {
        throw "FALHA: Build de producao nao gravou last_update_check_at!"
    }
    Write-Host ("Build Producao OK! Checagem GitHub gravada: " + $dataAfterProd.settings.last_update_check_at) -ForegroundColor Green
    Write-Host "TODOS OS TESTES E2E v1.3.0 PASSARAM!" -ForegroundColor Green
}
finally {
    Stop-AllNexus
    Remove-Item Env:\NEXUS_DATA_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\NEXUS_SIMULATE_UPDATE -ErrorAction SilentlyContinue
    Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $TestDataDir -ErrorAction SilentlyContinue
}
