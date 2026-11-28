<#
.SYNOPSIS
  Полная сборка VORDA: интерфейс → ядро → установщик → dist\VORDA-Setup.exe.

.DESCRIPTION
  1. app:            npm ci, npm run build            (интерфейс Svelte, если есть app\package.json)
  2. app\src-tauri:  cargo build --release --features tauri/custom-protocol
                     (без custom-protocol Tauri собирает dev-режим и ищет интерфейс на 127.0.0.1:1420)
  3. installer:      cargo build --release (заготовка установщика), затем vorda-pack упаковывает
                     лаунчер (zstd) внутрь → installer\target\release\VORDA-Setup.exe → dist\VORDA-Setup.exe

  Пока лаунчер не собирается, установщик собирается с заглушкой (installer\dummy-launcher) — с явным предупреждением.

.PARAMETER UseDummy
  Не собирать лаунчер, упаковать заглушку (для проверки установщика).
.PARAMETER SkipApp
  Не пересобирать интерфейс и ядро, взять уже собранный app\src-tauri\target\release\vorda-launcher.exe.
.PARAMETER Test
  Перед упаковкой прогнать cargo test и cargo clippy установщика.
.PARAMETER Level
  Уровень zstd (1…22, по умолчанию 19).
.PARAMETER MsaClientId
  Client ID приложения VORDA в Azure (вход Microsoft). То же, что переменная VORDA_MSA_CLIENT_ID. Без него в лаунчере
  «Вход Microsoft скоро».

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\build-all.ps1
  powershell -ExecutionPolicy Bypass -File .\build-all.ps1 -UseDummy -Test
#>
[CmdletBinding()]
param(
  [switch]$UseDummy,
  [switch]$SkipApp,
  [switch]$Test,
  [ValidateRange(1, 22)][int]$Level = 19,
  [ValidatePattern('^[0-9A-Fa-f-]{8,64}$')][string]$MsaClientId
)

$ErrorActionPreference = 'Stop'
$Root = $PSScriptRoot
$App = Join-Path $Root 'app'
$Core = Join-Path $App 'src-tauri'
$Installer = Join-Path $Root 'installer'
$Dist = Join-Path $Root 'dist'
$Payload = Join-Path $Installer 'target\payload'
$Started = Get-Date

# ── Публичная сборка без внутренних функций ─────────────────────────────────────────────
# Кинолента, Музей, «Смотреть друга», Пульс и Путеводитель включаются только при сборке: VORDA_* для ядра (option_env!)
# и VITE_VORDA_* для интерфейса (import.meta.env). Если внутренняя сборка шла в этом же окне PowerShell, флаги остались
# бы в окружении и ушли в публичный установщик. Поэтому всё VORDA_* / VITE_VORDA_* убирается, кроме явно публичных.
$PublicBuildVars = @('VORDA_MSA_CLIENT_ID')
$dropped = Get-ChildItem Env: | Where-Object { $_.Name -match '^(VITE_)?VORDA_' -and $PublicBuildVars -notcontains $_.Name }
foreach ($v in $dropped) { Remove-Item "Env:$($v.Name)" }
if ($dropped) { Write-Host "!! Убраны внутренние переменные сборки: $(($dropped | ForEach-Object Name) -join ', ')" -ForegroundColor Yellow }
# Вход Microsoft: client ID вшивается в ядро при сборке (option_env!). Без него — честное «Вход Microsoft скоро».
if ($MsaClientId) { $env:VORDA_MSA_CLIENT_ID = $MsaClientId }
if ($env:VORDA_MSA_CLIENT_ID) { Write-Host "Вход Microsoft: включён (client ID задан)" -ForegroundColor Green }
else { Write-Host "!! Вход Microsoft: временный публичный клиент (своего VORDA_MSA_CLIENT_ID нет)" -ForegroundColor Yellow }

# Строки, которых не должно быть в публичном бандле интерфейса: IPC и код внутренних функций.
$SecretMarkers = 'museum_local|clips_status|getDisplayMedia|watch_inbox|PulseCard|guide_get|guide_save'
function Assert-PublicBundle($dir) {
  $leak = Select-String -Path (Join-Path $dir 'assets\*.js') -Pattern $SecretMarkers -List -ErrorAction SilentlyContinue
  if ($leak) {
    $found = ($leak | ForEach-Object { '{0} ({1})' -f $_.Filename, $_.Matches[0].Value }) -join ', '
    throw "В публичный бандл попал код внутренних функций: $found. Флаг включён без условия?"
  }
}

function Step($text) { Write-Host ''; Write-Host "== $text" -ForegroundColor Cyan }
function Warn($text) { Write-Host "!! $text" -ForegroundColor Yellow }
function Run($exe, [string[]]$arguments, $where) {
  Push-Location $where
  try {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { throw "$exe $($arguments -join ' ') завершился с кодом $LASTEXITCODE (папка $where)" }
  } finally { Pop-Location }
}

# cargo из rustup может не быть в PATH у свежей консоли.
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if ((Test-Path $cargoBin) -and -not ($env:Path -split ';' -contains $cargoBin)) { $env:Path = "$cargoBin;$env:Path" }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Не найден cargo. Установите Rust (rustup) с MSVC.' }

$version = '0.0.0'
$conf = Join-Path $Core 'tauri.conf.json'
if (Test-Path $conf) { $version = (Get-Content $conf -Raw -Encoding UTF8 | ConvertFrom-Json).version }

# ── 1–2. Лаунчер ───────────────────────────────────────────────
$launcherDir = Join-Path $Core 'target\release'
$launcherExe = Join-Path $launcherDir 'vorda-launcher.exe'
$dummy = $UseDummy
if (-not $UseDummy -and -not $SkipApp) {
  if (Test-Path (Join-Path $App 'package.json')) {
    Step 'Интерфейс: npm ci, npm run build'
    if (-not (Get-Command npm -ErrorAction SilentlyContinue)) { throw 'Не найден npm. Установите Node.js LTS.' }
    if (Test-Path (Join-Path $App 'package-lock.json')) { Run 'npm.cmd' @('ci') $App } else { Warn 'Нет package-lock.json — npm install вместо npm ci'; Run 'npm.cmd' @('install') $App }
    Run 'npm.cmd' @('run', 'build') $App
    Assert-PublicBundle (Join-Path $App 'dist')
  } else {
    Warn 'В app\ нет package.json — интерфейс пока не собран, пропускаю npm.'
  }
  if (Test-Path (Join-Path $Core 'Cargo.toml')) {
    Step 'Ядро: cargo build --release (custom-protocol — интерфейс внутри exe)'
    try { Run 'cargo' @('build', '--release', '--features', 'tauri/custom-protocol') $Core }
    catch { Warn "Ядро не собралось: $($_.Exception.Message)"; $dummy = $true }
  } else {
    Warn 'Нет app\src-tauri\Cargo.toml.'; $dummy = $true
  }
}
if (-not $dummy -and -not (Test-Path $launcherExe)) { Warn "Нет $launcherExe."; $dummy = $true }

# ── 3. Установщик ──────────────────────────────────────────────
if ($Test) {
  Step 'Установщик: cargo test и cargo clippy'
  Run 'cargo' @('test', '--workspace') $Installer
  Run 'cargo' @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') $Installer
}
Step 'Установщик: cargo build --release'
Run 'cargo' @('build', '--release', '--workspace') $Installer
$rel = Join-Path $Installer 'target\release'

Step 'Полезная нагрузка'
if (Test-Path $Payload) { Remove-Item $Payload -Recurse -Force }
New-Item -ItemType Directory -Force $Payload | Out-Null
if ($dummy) {
  Warn 'ВНИМАНИЕ: упаковывается ЗАГЛУШКА лаунчера, а не настоящий VORDA. Такой установщик — только для проверки.'
  Copy-Item (Join-Path $rel 'vorda-launcher.exe') $Payload
  if ($version -eq '0.0.0') { $version = '2.0.0' }
} else {
  Copy-Item $launcherExe $Payload
  # Tauri кладёт bundle.resources и нужные DLL рядом с exe.
  Get-ChildItem $launcherDir -Filter *.dll -ErrorAction SilentlyContinue | Copy-Item -Destination $Payload
  foreach ($dir in 'resources', 'locales') {
    $src = Join-Path $launcherDir $dir
    if (Test-Path $src) { Copy-Item $src (Join-Path $Payload $dir) -Recurse }
  }
}
# Профили оптимизации сборок: ядро в release ищет их в <app>\resources\.
$profiles = Join-Path $Root 'packs\optimization-profiles.json'
$profilesDst = Join-Path $Payload 'resources\optimization-profiles.json'
if ((Test-Path $profiles) -and -not (Test-Path $profilesDst)) {
  New-Item -ItemType Directory -Force (Split-Path $profilesDst) | Out-Null
  Copy-Item $profiles $profilesDst
}
Get-ChildItem $Payload -Recurse -File | ForEach-Object { '   {0,-40} {1,8:N0} КБ' -f $_.FullName.Substring($Payload.Length + 1), ($_.Length / 1KB) }

Step "Упаковка VORDA-Setup.exe (версия $version, zstd $Level)"
$setup = Join-Path $rel 'VORDA-Setup.exe'
Run (Join-Path $rel 'vorda-pack.exe') @('--stub', (Join-Path $rel 'vorda-setup-stub.exe'), '--app-dir', $Payload, '--version', $version, '--out', $setup, '--level', "$Level") $Root

New-Item -ItemType Directory -Force $Dist | Out-Null
$final = Join-Path $Dist 'VORDA-Setup.exe'
Copy-Item $setup $final -Force
$stubSize = (Get-Item (Join-Path $rel 'vorda-setup-stub.exe')).Length
$size = (Get-Item $final).Length
$hash = (Get-FileHash $final -Algorithm SHA256).Hash.ToLower()
Step 'Готово'
'   {0}' -f $final
'   размер: {0:N2} МБ (сам установщик без лаунчера: {1:N2} МБ)' -f ($size / 1MB), ($stubSize / 1MB)
'   SHA-256: {0}' -f $hash
'   время сборки: {0:N0} с' -f ((Get-Date) - $Started).TotalSeconds
if ($stubSize -gt 5MB) { Warn 'Установщик без нагрузки больше 5 МБ — бюджет превышен.' }
if ($dummy) { Warn 'Внутри заглушка лаунчера. Для настоящей сборки дождитесь ядра и запустите build-all.ps1 без -UseDummy.' }
