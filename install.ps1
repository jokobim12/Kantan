# Installer Otomatis Kantan untuk Windows
# Cara pakai: powershell -c "irm https://raw.githubusercontent.com/jokobim12/Kantan/main/install.ps1 | iex"

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$InstallDir = "$env:USERPROFILE\.kantan\bin"
$ExePath = "$InstallDir\kantan.exe"
$TailwindPath = "$InstallDir\tailwindcss.exe"
$ReleaseUrl = "https://github.com/jokobim12/Kantan/releases/latest/download/kantan.exe"
$TailwindUrl = "https://github.com/tailwindlabs/tailwindcss/releases/latest/download/tailwindcss-windows-x64.exe"

function Download-File($Url, $OutFile) {
    if (Get-Command curl.exe -ErrorAction SilentlyContinue) {
        & curl.exe -fSL --retry 3 -o $OutFile $Url
        if ($LASTEXITCODE -ne 0) {
            throw "Gagal mengunduh dari $Url (kode: $LASTEXITCODE)"
        }
    } else {
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $OutFile
    }
}

Write-Host ""
Write-Host "  KANTAN FRAMEWORK" -ForegroundColor DarkYellow
Write-Host ""

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Hentikan proses kantan.exe yang masih berjalan agar file bisa diperbarui
Stop-Process -Name "kantan" -Force -ErrorAction SilentlyContinue
Stop-Process -Name "tailwindcss" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if (Test-Path ".\target\release\kantan.exe") {
    Write-Host "  [1/4] Manyiapakan kantan.exe..."
    Copy-Item -Force ".\target\release\kantan.exe" $ExePath
} else {
    Write-Host "  [1/4] Maambil kantan.exe..."
    Download-File $ReleaseUrl $ExePath
}

if (-not (Test-Path $TailwindPath)) {
    Write-Host "  [2/4] Maambil Tailwind CSS offline..."
    Download-File $TailwindUrl $TailwindPath
} else {
    Write-Host "  [2/4] Tailwind CSS offline sudah tersedia."
}

Write-Host "  [3/4] Manyambungakan Kantan ka sistem..."
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$InstallDir;$UserPath", "User")
}
$env:Path = "$InstallDir;$env:Path"

Write-Host "  [4/4] Mamasang dukungan editor..."
try {
    & $ExePath pasang-editor | Out-Null
} catch {
    # Lanjut walau editor belum terpasang
}

$Ver = (& $ExePath --versi).Trim()
Write-Host ""
Write-Host "  Tuntung! $Ver sudah siap dipakai (Tailwind Offline aktif)." -ForegroundColor Green
Write-Host "  Dokumentasi : https://github.com/jokobim12/Kantan#readme" -ForegroundColor Cyan
Write-Host "  Waja Sampai Kaputing." -ForegroundColor DarkGray
Write-Host ""
