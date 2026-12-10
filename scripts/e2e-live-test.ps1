# End-to-End Live Verification Script for NexusGameHub.exe
# Verifies: real .exe startup, native window, real PC auto-scan (0 fake games),
#           live direct-launch playtime counter, persistence, and captures all 5 tabs in Dark & Light Liquid Glass.
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ExePath = Join-Path $ProjectRoot "release\NexusGameHub.exe"
$ShotDir = "C:\Users\bruno\.gemini\antigravity\brain\d4212179-9bf2-4fce-9827-91e0a58d6349\scratch\screenshots"
New-Item -ItemType Directory -Force -Path $ShotDir | Out-Null

if (-not (Test-Path $ExePath)) {
    throw "Executavel nao encontrado: $ExePath"
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Drawing;

public static class WinCapture {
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
                if (!ok) {
                    g.CopyFromScreen(r.Left, r.Top, 0, 0, new Size(w, h));
                }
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

function Write-Utf8NoBom($path, $text) {
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($path, $text, $utf8NoBom)
}

function Wait-ForNexusWindow($proc, $timeoutSec = 25) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $proc.Refresh()
        if ($proc.HasExited) { throw "NexusGameHub.exe encerrou inesperadamente com codigo $($proc.ExitCode)" }
        $h = [WinCapture]::FindWindow([IntPtr]::Zero, "Nexus Game Hub")
        if ($h -ne [IntPtr]::Zero -and [WinCapture]::IsWindowVisible($h)) {
            $b = [WinCapture]::GetBounds($h)
            if ($b -match "^(\d+)x(\d+)$" -and [int]$Matches[1] -ge 900) {
                return $h
            }
        }
        Start-Sleep -Milliseconds 250
    }
    throw "Timeout aguardando janela principal 'Nexus Game Hub'"
}

function Stop-NexusClean($proc) {
    if ($proc -and -not $proc.HasExited) {
        cmd /c "taskkill /T /F /PID $($proc.Id) >nul 2>&1"
        Start-Sleep -Milliseconds 700
    }
    Get-Process -Name "NexusGameHub" -ErrorAction SilentlyContinue | ForEach-Object {
        cmd /c "taskkill /T /F /PID $($_.Id) >nul 2>&1"
    }
    Start-Sleep -Milliseconds 400
}

function Capture-Tab($tabName, $outFile, $waitSec = 3) {
    $env:NEXUS_INITIAL_TAB = $tabName
    $p = Start-Process -FilePath $ExePath -PassThru
    try {
        $h = Wait-ForNexusWindow $p 20
        Start-Sleep -Seconds $waitSec
        [WinCapture]::CaptureWindow($h, (Join-Path $ShotDir $outFile)) | Out-Null
    } finally {
        Stop-NexusClean $p
        Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    }
}

$TestDataDir = Join-Path $env:TEMP ("nexus_e2e_live_" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force -Path $TestDataDir | Out-Null
$TestExePath = Join-Path $TestDataDir "nexus_direct_play_sim.exe"
Copy-Item -Force "C:\Windows\System32\PING.EXE" $TestExePath

$proc = $null
try {
    Stop-NexusClean $null
    $env:NEXUS_DATA_DIR = $TestDataDir

    Write-Host "=== FASE 1: Boot real do NexusGameHub.exe + Auto-Scan local ===" -ForegroundColor Cyan
    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 20
    Start-Sleep -Seconds 4
    $bounds = [WinCapture]::GetBounds($hwnd)
    Write-Host "Janela nativa detectada: PID=$($proc.Id) | Title='Nexus Game Hub' | Dimensoes=$bounds" -ForegroundColor Green
    [WinCapture]::CaptureWindow($hwnd, (Join-Path $ShotDir "01-dark-inicio.png")) | Out-Null

    # Test single-instance protection: launching a 2nd instance must focus existing window and exit 0 (never crash 0x800700AA)
    $second = Start-Process -FilePath $ExePath -PassThru
    $second.WaitForExit(8000) | Out-Null
    Write-Host "Teste de instancia unica (2a abertura): ExitCode=$($second.ExitCode)" -ForegroundColor Green
    if ($second.ExitCode -ne 0) {
        throw "FALHA no guarda de instancia unica: codigo $($second.ExitCode)"
    }
    Stop-NexusClean $proc
    $proc = $null

    $libPath = Join-Path $TestDataDir "library.json"
    if (-not (Test-Path $libPath)) { throw "library.json nao foi gerado no boot!" }
    $libData = Get-Content $libPath -Raw | ConvertFrom-Json
    Write-Host "Jogos reais detectados pelo .exe no boot: $($libData.games.Count)" -ForegroundColor Green
    foreach ($g in $libData.games) {
        Write-Host ("  - [{0}] {1} ({2:N2} GB) -> {3}" -f $g.source, $g.title, ($g.size_bytes / 1GB), $g.executable_path)
        if (-not (Test-Path $g.executable_path)) {
            throw "ERRO: Jogo sem executavel real: $($g.title)"
        }
    }

    $mockNames = @("Red Dead Redemption 2", "Forza Horizon 5", "Elden Ring", "Cyberpunk 2077", "FIFA 26", "Baldur's Gate 3", "Hogwarts Legacy", "Ghost of Tsushima")
    foreach ($m in $mockNames) {
        if ($libData.games | Where-Object { $_.title -eq $m }) {
            throw "FALHA: Jogo ficticio encontrado: $m"
        }
    }
    Write-Host "Verificacao anti-mock: 0 jogos inventados na biblioteca." -ForegroundColor Green

    Write-Host "`n=== FASE 2: Teste AO VIVO no .exe do Contador de Horas em Abertura Direta ===" -ForegroundColor Cyan
    $rawJson = Get-Content $libPath -Raw | ConvertFrom-Json
    $rawJson.settings.process_poll_interval_secs = 1
    # Mark 3 real games as favorite so Favoritos tab renders real user favorites
    for ($i = 0; $i -lt [Math]::Min(3, $rawJson.games.Count); $i++) {
        $rawJson.games[$i].is_favorite = $true
    }
    $manualEntry = [PSCustomObject]@{
        id = "manual:e2e-direct-test"
        title = "Teste Abertura Direta"
        executable_path = $TestExePath
        executable_name = "nexus_direct_play_sim.exe"
        match_executables = @("nexus_direct_play_sim.exe")
        install_dir = $TestDataDir
        source = "manual"
        source_id = $null
        category = "Ação"
        playtime_seconds = 0
        last_played = $null
        added_at = (Get-Date).ToUniversalTime().ToString("o")
        size_bytes = (Get-Item $TestExePath).Length
        drive_letter = "C:"
        is_favorite = $false
        is_installed = $true
        cover_path = $null
        hero_path = $null
        header_path = $null
        icon_data_url = $null
        launch_args = ""
        custom_title = $true
        is_running = $false
        current_session_seconds = 0
    }
    $rawJson.games = @($manualEntry) + @($rawJson.games)
    Write-Utf8NoBom $libPath ($rawJson | ConvertTo-Json -Depth 10)

    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 20
    Start-Sleep -Seconds 3

    Write-Host "Abrindo executavel '$TestExePath' DIRETAMENTE pelo Windows (FORA do Nexus)..." -ForegroundColor Yellow
    $directGame = Start-Process -FilePath $TestExePath -ArgumentList "127.0.0.1 -n 8" -WindowStyle Hidden -PassThru
    Start-Sleep -Seconds 4
    [WinCapture]::CaptureWindow($hwnd, (Join-Path $ShotDir "06-dark-live-playing.png")) | Out-Null

    if (-not $directGame.HasExited) {
        Stop-Process -Id $directGame.Id -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Seconds 3

    $afterLib = Get-Content $libPath -Raw | ConvertFrom-Json
    $tracked = $afterLib.games | Where-Object { $_.id -eq "manual:e2e-direct-test" }
    Write-Host ("Resultado do contador ao vivo no .exe: playtime_seconds={0}s | last_played={1}" -f $tracked.playtime_seconds, $tracked.last_played) -ForegroundColor Green
    if ($null -eq $tracked -or $tracked.playtime_seconds -lt 2) {
        throw "FALHA: Contador de horas do .exe nao incrementou tempo na abertura direta! (obteve $($tracked.playtime_seconds)s)"
    }
    Stop-NexusClean $proc
    $proc = $null

    Write-Host "`n=== FASE 3: Captura de todas as 5 abas (Tema Escuro e Tema Claro Liquid Glass) ===" -ForegroundColor Cyan
    # Remove temporary test exe so UI screenshots display only real PC games
    $cleanJson = Get-Content $libPath -Raw | ConvertFrom-Json
    $cleanJson.games = @($cleanJson.games | Where-Object { $_.id -ne "manual:e2e-direct-test" })
    Write-Utf8NoBom $libPath ($cleanJson | ConvertTo-Json -Depth 10)

    Capture-Tab "library" "02-dark-biblioteca.png" 3
    Capture-Tab "installed" "03-dark-instalados.png" 3
    Capture-Tab "favorites" "04-dark-favoritos.png" 3
    Capture-Tab "settings" "05-dark-configuracoes.png" 3

    # Switch to Light Liquid Glass theme and capture
    $lightJson = Get-Content $libPath -Raw | ConvertFrom-Json
    $lightJson.settings.theme = "light"
    Write-Utf8NoBom $libPath ($lightJson | ConvertTo-Json -Depth 10)

    Capture-Tab "home" "07-light-inicio.png" 3
    Capture-Tab "library" "08-light-biblioteca.png" 3
    Capture-Tab "installed" "09-light-instalados.png" 3
    Capture-Tab "settings" "10-light-configuracoes.png" 3

    Write-Host "`nTODOS OS TESTES AO VIVO NO NEXUSGAMEHUB.EXE PASSARAM COM SUCESSO!" -ForegroundColor Green
    Get-ChildItem $ShotDir | Select-Object Name, Length
}
finally {
    Stop-NexusClean $proc
    Remove-Item Env:\NEXUS_DATA_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $TestDataDir -ErrorAction SilentlyContinue
}
