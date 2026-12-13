# End-to-End Live Verification Script for 100% Pure Rust NexusGameHub.exe (Dioxus Desktop)
$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ExePath = Join-Path $ProjectRoot "release\NexusGameHub.exe"
$ShotDir = "C:\Users\bruno\.gemini\antigravity\brain\d4212179-9bf2-4fce-9827-91e0a58d6349\scratch\screenshots-rust"
New-Item -ItemType Directory -Force -Path $ShotDir | Out-Null

if (-not (Test-Path $ExePath)) {
    throw "Executavel nao encontrado: $ExePath"
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Drawing;

public static class WinCaptureRust {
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
        $h = [WinCaptureRust]::FindWindow([IntPtr]::Zero, "Nexus Game Hub")
        if ($h -ne [IntPtr]::Zero -and [WinCaptureRust]::IsWindowVisible($h)) {
            $b = [WinCaptureRust]::GetBounds($h)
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
    Get-Process -Name "NexusGameHub","nexus-game-hub","nexus-game-hub-rust" -ErrorAction SilentlyContinue | ForEach-Object {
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
        [WinCaptureRust]::CaptureWindow($h, (Join-Path $ShotDir $outFile)) | Out-Null
    } finally {
        Stop-NexusClean $p
        Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    }
}

$TestDataDir = Join-Path $env:TEMP ("nexus_rust_e2e_" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force -Path $TestDataDir | Out-Null
$TestExePath = Join-Path $TestDataDir "nexus_rust_direct_sim.exe"
Copy-Item -Force "C:\Windows\System32\PING.EXE" $TestExePath

$proc = $null
try {
    Stop-NexusClean $null
    $env:NEXUS_DATA_DIR = $TestDataDir

    Write-Host "=== FASE 1: Boot Pure Rust .exe + Instancia Unica + Scanner + Capas HD ===" -ForegroundColor Cyan
    $env:NEXUS_INITIAL_TAB = "library"
    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 25
    $bounds = [WinCaptureRust]::GetBounds($hwnd)
    Write-Host "Janela nativa Pure Rust: PID=$($proc.Id) | Dimensoes=$bounds" -ForegroundColor Green

    $second = Start-Process -FilePath $ExePath -PassThru
    $second.WaitForExit(8000) | Out-Null
    if ($second.ExitCode -ne 0) { throw "FALHA instancia unica: $($second.ExitCode)" }
    Write-Host "Instancia unica: OK (ExitCode=0)" -ForegroundColor Green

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

    [WinCaptureRust]::CaptureWindow($hwnd, (Join-Path $ShotDir "rust-01-dark-biblioteca.png")) | Out-Null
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
    if ($hiresCount -lt 7) { throw "FALHA: Apenas $hiresCount capas >= 600x900" }
    Write-Host "Capas HD verificadas: $hiresCount / $($libData.games.Count)" -ForegroundColor Green

    $cacheFiles = Get-ChildItem $cacheDir -File | Where-Object { $_.Name -ne "index.json" }
    $firstCacheTime = ($cacheFiles | Select-Object -First 1).LastWriteTimeUtc

    Write-Host "`n=== FASE 2: Inicio + Interface Studio (Escuro) + Cache Reuse ===" -ForegroundColor Cyan
    Capture-Tab "home" "rust-02-dark-inicio.png" 4
    Capture-Tab "settings:interface" "rust-03-dark-interface-studio.png" 4

    $afterCacheTime = (Get-ChildItem $cacheDir -File | Where-Object { $_.Name -ne "index.json" } | Select-Object -First 1).LastWriteTimeUtc
    if ($afterCacheTime -ne $firstCacheTime) { throw "FALHA: Cache foi redownloadado!" }
    Write-Host "Cache local reutilizado sem redownload: OK" -ForegroundColor Green

    Write-Host "`n=== FASE 3: Personalizacao Completa (Claro Glacial #0891b2 + 3:4 + 20px + 106% + 206px) ===" -ForegroundColor Cyan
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
    Capture-Tab "settings:interface" "rust-04-light-custom-studio.png" 4
    Capture-Tab "library" "rust-05-light-custom-biblioteca.png" 4

    Write-Host "`n=== FASE 4: Regressao Contador de Horas Abertura Direta ===" -ForegroundColor Cyan
    $playJson = Read-Utf8 $libPath | ConvertFrom-Json
    $playJson.settings.theme = "dark"
    $playJson.settings.interface.theme_mode = "dark"
    $playJson.settings.process_poll_interval_secs = 1
    $playJson.settings.auto_fetch_covers = $false
    $directGameObj = [PSCustomObject]@{
        id = "manual:rust-e2e-direct"
        title = "Teste Abertura Direta Rust"
        executable_path = $TestExePath
        executable_name = "nexus_rust_direct_sim.exe"
        match_executables = @("nexus_rust_direct_sim.exe")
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
    $playJson.games = @($directGameObj) + @($playJson.games)
    Write-Utf8NoBom $libPath ($playJson | ConvertTo-Json -Depth 10)

    $env:NEXUS_INITIAL_TAB = "home"
    $proc = Start-Process -FilePath $ExePath -PassThru
    $hwnd = Wait-ForNexusWindow $proc 25
    Start-Sleep -Seconds 2
    $directProc = Start-Process -FilePath $TestExePath -ArgumentList "127.0.0.1 -n 7" -WindowStyle Hidden -PassThru
    Start-Sleep -Seconds 4
    [WinCaptureRust]::CaptureWindow($hwnd, (Join-Path $ShotDir "rust-06-live-tracking.png")) | Out-Null
    if (-not $directProc.HasExited) { Stop-Process -Id $directProc.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 3

    $afterLib = Read-Utf8 $libPath | ConvertFrom-Json
    $tracked = $afterLib.games | Where-Object { $_.id -eq "manual:rust-e2e-direct" }
    Write-Host ("Contador de horas ao vivo: playtime_seconds={0}s | last_played={1}" -f $tracked.playtime_seconds, $tracked.last_played) -ForegroundColor Green
    if ($null -eq $tracked -or $tracked.playtime_seconds -lt 2) {
        throw "FALHA REGRESSAO: Contador de horas nao incrementou!"
    }

    Stop-NexusClean $proc
    $proc = $null
    Write-Host "`nTODOS OS TESTES E2E PURE RUST PASSARAM COM SUCESSO!" -ForegroundColor Green
}
finally {
    Stop-NexusClean $proc
    Remove-Item Env:\NEXUS_DATA_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\NEXUS_INITIAL_TAB -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $TestDataDir -ErrorAction SilentlyContinue
}
