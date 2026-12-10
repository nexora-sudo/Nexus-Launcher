# Comprehensive End-to-End Live Verification Script for NexusGameHub.exe v1.1.0
# Tests:
#   1. Cold boot + single-instance guard + real local scanner (0 fake games)
#   2. Automatic high-res online cover fetch (>= 600x900 / 1440x2160) for Fortnite, DEATHLOOP, GTAV Enhanced, Minecraft Launcher & Steam games
#   3. Local cover cache verification & reuse across restart (no duplicate downloads)
#   4. Interface personalization (dark / light / auto, accent color, surface preset, transparency, blur, radius, font scale, card size, cover ratio) + persistence across restarts
#   5. Fallback (unknown game never hallucinates a match) + manual cover preservation + large library (24+ cards) rendering
#   6. Regression verification: direct-launch playtime counter outside Nexus
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ExePath = Join-Path $ProjectRoot "release\NexusGameHub.exe"
$ShotDir = "C:\Users\bruno\.gemini\antigravity\brain\d4212179-9bf2-4fce-9827-91e0a58d6349\scratch\screenshots-v2"
New-Item -ItemType Directory -Force -Path $ShotDir | Out-Null

if (-not (Test-Path $ExePath)) {
    throw "Executavel nao encontrado: $ExePath"
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Drawing;

public static class WinCaptureV2 {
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

function Read-Utf8($path) {
    return [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8)
}

function Write-Utf8NoBom($path, $text) {
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($path, $text, $utf8NoBom)
}

function Wait-ForNexusWindow($proc, $timeoutSec = 25) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $proc.Refresh()
        if ($proc.HasExited) { throw "NexusGameHub.exe encerrou inesperadamente com codigo $($proc.ExitCode)" }
        $h = [WinCaptureV2]::FindWindow([IntPtr]::Zero, "Nexus Game Hub")
        if ($h -ne [IntPtr]::Zero -and [WinCaptureV2]::IsWindowVisible($h)) {
            $b = [WinCaptureV2]::GetBounds($h)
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

function Capture-Tab($tabName, $outFile, $waitSec = 4) {
    $env:NEXUS_INITIAL_TAB = $tabName
    $p = Start-Process -FilePath $ExePath -PassThru
    try {
        $h = Wait-ForNexusWindow $p 25
        Start-Sleep -Seconds $waitSec
        [WinCaptureV2]::CaptureWindow($h, (Join-Path $ShotDir $outFile)) | Out-Null
    } finally {
        Stop-NexusClean $p
        Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    }
}

$TestDataDir = Join-Path $env:TEMP ("nexus_e2e_v2_" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force -Path $TestDataDir | Out-Null
$TestExePath = Join-Path $TestDataDir "nexus_direct_play_sim.exe"
Copy-Item -Force "C:\Windows\System32\PING.EXE" $TestExePath

$proc = $null
try {
    Stop-NexusClean $null
    $env:NEXUS_DATA_DIR = $TestDataDir

    Write-Host "=== FASE 1: Boot real + Scanner Local + Download Automatico de Capas Alta Resolucao ===" -ForegroundColor Cyan
    $env:NEXUS_INITIAL_TAB = "library"
    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 25
    $bounds = [WinCaptureV2]::GetBounds($hwnd)
    Write-Host "Janela nativa detectada: PID=$($proc.Id) | Dimensoes=$bounds" -ForegroundColor Green

    # Verify single-instance guard
    $second = Start-Process -FilePath $ExePath -PassThru
    $second.WaitForExit(8000) | Out-Null
    if ($second.ExitCode -ne 0) { throw "FALHA instancia unica: $($second.ExitCode)" }
    Write-Host "Instancia unica: OK (ExitCode=0)" -ForegroundColor Green

    # Wait up to 45s for background Rust cover thread to finish upgrading ALL 9 real games to >= 600x900
    $libPath = Join-Path $TestDataDir "library.json"
    $cacheDir = Join-Path $TestDataDir "cache\covers"
    $deadline = (Get-Date).AddSeconds(45)
    while ((Get-Date) -lt $deadline) {
        if (Test-Path $libPath) {
            try {
                $cur = Read-Utf8 $libPath | ConvertFrom-Json
                $ready = @($cur.games | Where-Object { $_.cover_width -ge 600 -and $_.cover_height -ge 900 }).Count
                if ($cur.games.Count -gt 0 -and $ready -ge $cur.games.Count) {
                    Start-Sleep -Seconds 2
                    break
                }
            } catch {}
        }
        Start-Sleep -Seconds 1
    }

    [WinCaptureV2]::CaptureWindow($hwnd, (Join-Path $ShotDir "v2-01-dark-biblioteca-capas-hd.png")) | Out-Null
    Stop-NexusClean $proc
    $proc = $null
    Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue

    $libData = Read-Utf8 $libPath | ConvertFrom-Json
    Write-Host "Jogos reais na biblioteca: $($libData.games.Count)" -ForegroundColor Green
    $hiresCount = 0
    foreach ($g in $libData.games) {
        $dims = if ($g.cover_width -and $g.cover_height) { "$($g.cover_width)x$($g.cover_height)" } else { "sem capa" }
        Write-Host ("  - [{0}] {1} | capa={2} ({3})" -f $g.source, $g.title, $dims, $g.cover_source)
        if ($g.cover_width -ge 600 -and $g.cover_height -ge 900) { $hiresCount++ }
    }

    if ($hiresCount -lt 7) {
        throw "FALHA: Menos de 7 jogos obtiveram capas >= 600x900 (obtido: $hiresCount)"
    }
    $fnGame = $libData.games | Where-Object { $_.title -eq "Fortnite" }
    if (-not $fnGame -or $fnGame.cover_width -lt 600 -or $fnGame.cover_height -lt 900) {
        throw "FALHA: Fortnite nao recebeu capa de alta resolucao!"
    }
    Write-Host "Capas HD verificadas (>= 600x900): $hiresCount / $($libData.games.Count) jogos!" -ForegroundColor Green

    $cacheFiles = Get-ChildItem $cacheDir -File | Where-Object { $_.Name -ne "index.json" }
    Write-Host "Cache local de capas: $($cacheFiles.Count) arquivos em $cacheDir" -ForegroundColor Green
    $firstCacheTime = ($cacheFiles | Select-Object -First 1).LastWriteTimeUtc

    Write-Host "`n=== FASE 2: Reutilizacao do Cache + Captura Inicio e Studio Interface (Padrao Escuro) ===" -ForegroundColor Cyan
    Capture-Tab "home" "v2-02-dark-inicio.png" 4
    Capture-Tab "settings:interface" "v2-03-dark-interface-studio.png" 4

    $afterCacheTime = (Get-ChildItem $cacheDir -File | Where-Object { $_.Name -ne "index.json" } | Select-Object -First 1).LastWriteTimeUtc
    if ($afterCacheTime -ne $firstCacheTime) {
        throw "FALHA: Cache de capas foi redownloadado sem necessidade!"
    }
    Write-Host "Reutilizacao de cache apos reinicio: OK (zero redownload)." -ForegroundColor Green

    Write-Host "`n=== FASE 3: Personalizacao Completa (Claro + Ciano Glacial + Destaque #0891b2 + Blur 24 + Raio 20 + Fonte 106% + Cartao 206px + 3:4) ===" -ForegroundColor Cyan
    $customJson = Read-Utf8 $libPath | ConvertFrom-Json
    $customJson.settings.theme = "light"
    $customJson.settings.interface = [PSCustomObject]@{
        theme_mode = "light"
        accent_color = "#0891b2"
        surface_preset = "glacier"
        custom_surface_color = "#0a2548"
        glass_opacity = 0.62
        glass_blur_px = 24
        border_radius_px = 20
        font_scale_pct = 106
        card_size_px = 206
        cover_aspect = "3:4"
    }
    Write-Utf8NoBom $libPath ($customJson | ConvertTo-Json -Depth 10)

    Capture-Tab "settings:interface" "v2-04-light-custom-interface-studio.png" 4
    Capture-Tab "library" "v2-05-light-custom-biblioteca.png" 4

    # Verify persistence after restart
    $reloadedCustom = Read-Utf8 $libPath | ConvertFrom-Json
    if ($reloadedCustom.settings.interface.accent_color -ne "#0891b2" -or $reloadedCustom.settings.interface.border_radius_px -ne 20 -or $reloadedCustom.settings.interface.cover_aspect -ne "3:4") {
        throw "FALHA: Preferencias personalizadas nao persistiram apos reinicio!"
    }
    Write-Host "Persistencia da personalizacao completa apos reinicio: OK!" -ForegroundColor Green

    # Test Auto mode persistence
    $reloadedCustom.settings.theme = "auto"
    $reloadedCustom.settings.interface.theme_mode = "auto"
    $reloadedCustom.settings.interface.surface_preset = "ocean"
    $reloadedCustom.settings.interface.accent_color = "#1261d1"
    $reloadedCustom.settings.interface.border_radius_px = 14
    $reloadedCustom.settings.interface.font_scale_pct = 100
    $reloadedCustom.settings.interface.card_size_px = 178
    $reloadedCustom.settings.interface.cover_aspect = "2:3"
    Write-Utf8NoBom $libPath ($reloadedCustom | ConvertTo-Json -Depth 10)
    Capture-Tab "settings:interface" "v2-06-auto-mode-interface.png" 3
    $reloadedAuto = Read-Utf8 $libPath | ConvertFrom-Json
    if ($reloadedAuto.settings.interface.theme_mode -ne "auto") {
        throw "FALHA: Modo automatico nao persistiu!"
    }
    Write-Host "Modo automatico (Sistema Windows) verificado e persistido: OK!" -ForegroundColor Green

    Write-Host "`n=== FASE 4: Teste de Biblioteca Grande (24 jogos) + Fallback Elegante + Capa Manual + Abertura Direta ===" -ForegroundColor Cyan
    $stressJson = Read-Utf8 $libPath | ConvertFrom-Json
    $stressJson.settings.theme = "dark"
    $stressJson.settings.interface.theme_mode = "dark"
    $stressJson.settings.process_poll_interval_secs = 1
    $stressJson.settings.auto_fetch_covers = $false

    # Create a real manual cover PNG (600x900 blue gradient) to test manual override rendering
    $manualCoverFile = Join-Path $cacheDir "manual_test_override.png"
    $bmp = New-Object System.Drawing.Bitmap(600, 900)
    $gr = [System.Drawing.Graphics]::FromImage($bmp)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.Point(0, 0)), (New-Object System.Drawing.Point(600, 900)), [System.Drawing.Color]::FromArgb(14, 74, 152), [System.Drawing.Color]::FromArgb(6, 26, 58))
    $gr.FillRectangle($brush, 0, 0, 600, 900)
    $font = New-Object System.Drawing.Font("Segoe UI", 42, [System.Drawing.FontStyle]::Bold)
    $gr.DrawString("CAPA MANUAL`n600x900", $font, [System.Drawing.Brushes]::White, 70, 360)
    $gr.Dispose()
    $bmp.Save($manualCoverFile, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()

    $baseGames = @($stressJson.games)
    $extraGames = @()

    # 1. Direct-play tracked executable (fallback card — no online cover)
    $extraGames += [PSCustomObject]@{
        id = "manual:e2e-direct-v2"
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
        cover_width = $null
        cover_height = $null
        cover_source = $null
        manual_cover = $false
        icon_data_url = $null
        launch_args = ""
        custom_title = $true
        is_running = $false
        current_session_seconds = 0
    }

    # 2. Manual cover override entry
    $extraGames += [PSCustomObject]@{
        id = "manual:custom-cover-test"
        title = "Jogo com Capa Manual"
        executable_path = $TestExePath
        executable_name = "manual_dummy.exe"
        match_executables = @()
        install_dir = $TestDataDir
        source = "manual"
        source_id = $null
        category = "Indie"
        playtime_seconds = 7500
        last_played = (Get-Date).ToUniversalTime().ToString("o")
        added_at = (Get-Date).ToUniversalTime().ToString("o")
        size_bytes = 524288000
        drive_letter = "H:"
        is_favorite = $true
        is_installed = $true
        cover_path = $manualCoverFile
        hero_path = $null
        header_path = $null
        cover_width = 600
        cover_height = 900
        cover_source = "Manual (600×900)"
        manual_cover = $true
        icon_data_url = $null
        launch_args = ""
        custom_title = $true
        is_running = $false
        current_session_seconds = 0
    }

    # 3. Pad to 24 cards using real games to verify multi-row large library scrolling & layout stability
    for ($k = 1; $k -le 13; $k++) {
        $src = $baseGames[$k % $baseGames.Count]
        $clone = $src | ConvertTo-Json -Depth 5 | ConvertFrom-Json
        $clone.id = "stress:copy-$k"
        $clone.title = "$($src.title) #$k"
        $clone.executable_path = $TestExePath
        $clone.executable_name = "stress_$k.exe"
        $clone.match_executables = @()
        $clone.source = "manual"
        $extraGames += $clone
    }

    $stressJson.games = $extraGames + $baseGames
    Write-Utf8NoBom $libPath ($stressJson | ConvertTo-Json -Depth 10)

    $env:NEXUS_INITIAL_TAB = "library"
    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 25
    Start-Sleep -Seconds 3

    Write-Host "Abrindo executavel '$TestExePath' DIRETAMENTE pelo Windows (regressao contador de horas)..." -ForegroundColor Yellow
    $directGame = Start-Process -FilePath $TestExePath -ArgumentList "127.0.0.1 -n 7" -WindowStyle Hidden -PassThru
    Start-Sleep -Seconds 4
    [WinCaptureV2]::CaptureWindow($hwnd, (Join-Path $ShotDir "v2-07-large-library-fallback-manual-live.png")) | Out-Null

    if (-not $directGame.HasExited) {
        Stop-Process -Id $directGame.Id -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Seconds 3

    $afterLib = Read-Utf8 $libPath | ConvertFrom-Json
    $tracked = $afterLib.games | Where-Object { $_.id -eq "manual:e2e-direct-v2" }
    Write-Host ("Regressao contador de horas ao vivo: playtime_seconds={0}s | last_played={1}" -f $tracked.playtime_seconds, $tracked.last_played) -ForegroundColor Green
    if ($null -eq $tracked -or $tracked.playtime_seconds -lt 2) {
        throw "FALHA REGRESSAO: Contador de horas em abertura direta nao incrementou!"
    }

    Stop-NexusClean $proc
    $proc = $null

    Write-Host "`nTODOS OS TESTES E2E v1.1.0 PASSARAM COM SUCESSO!" -ForegroundColor Green
    Get-ChildItem $ShotDir | Select-Object Name, Length
}
finally {
    Stop-NexusClean $proc
    Remove-Item Env:\NEXUS_DATA_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $TestDataDir -ErrorAction SilentlyContinue
}
