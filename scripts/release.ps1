# Publish a new version of MY CONTROL CENTER on GitHub.
# Installed copies find it through releases/latest/download/latest.json and update themselves.
#
#   .\scripts\release.ps1 -Version 0.3.0 -Notes "Ce qui change"
#   .\scripts\release.ps1 -Version 0.3.0 -Notes "..." -NoPublish   (build only)
#
# Needs: the signing key %USERPROFILE%\.tauri\my-control-center.key (never commit it, keep a backup:
# without it installed copies can no longer be updated) and the GitHub CLI logged in.
param(
  [Parameter(Mandatory)] [string] $Version,
  [string] $Notes = "",
  [string] $Repo = "Tauwni/my-control-center",
  [switch] $NoPublish
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version attendue : X.Y.Z" }
$key = Join-Path $env:USERPROFILE ".tauri\my-control-center.key"
if (-not (Test-Path $key)) { throw "Clé de signature absente : $key" }

# 1. version everywhere
$utf8 = New-Object System.Text.UTF8Encoding($false)   # no BOM: npm and tauri refuse it
function Set-Version([string] $file, [string] $pattern, [string] $value) {
  $p = Join-Path $root $file
  $t = [IO.File]::ReadAllText($p)
  [IO.File]::WriteAllText($p, ([regex]::new($pattern, "Multiline")).Replace($t, $value, 1), $utf8)
}
Set-Version "src-tauri\tauri.conf.json" '"version": "[^"]+"' "`"version`": `"$Version`""
Set-Version "package.json" '"version": "[^"]+"' "`"version`": `"$Version`""
Set-Version "src-tauri\Cargo.toml" '^version = "[^"]+"' "version = `"$Version`""

# 2. signed build
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
# Rust writes source paths into the exe: without this the Windows user name of the builder would be published
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~ --remap-path-prefix=$root=."
$ErrorActionPreference = "Continue"   # npx writes progress to stderr
npx tauri build
$code = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($code -ne 0) { throw "Échec du build" }

# 3. assets (no spaces: GitHub renames them)
$nsis = "src-tauri\target\release\bundle\nsis"
$setup = Get-ChildItem $nsis -Filter "*_${Version}_x64-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "Installateur introuvable dans $nsis" }
$exe = Join-Path $root "src-tauri\target\release\my-control-center.exe"
if ([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe)) -match [regex]::Escape("\Users\$env:USERNAME")) { throw "Le nom d'utilisateur Windows est resté dans l'exe" }
$out = Join-Path $root "release\v$Version"
New-Item -ItemType Directory -Force $out | Out-Null
$asset = "MyControlCenter_${Version}_x64-setup.exe"
Copy-Item $setup.FullName (Join-Path $out $asset) -Force
Copy-Item $setup.FullName (Join-Path $out "MyControlCenter-Setup.exe") -Force
$sig = Get-Content "$($setup.FullName).sig" -Raw
$latest = [ordered]@{
  version   = $Version
  notes     = $Notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{ signature = $sig.Trim(); url = "https://github.com/$Repo/releases/download/v$Version/$asset" }
  }
}
[IO.File]::WriteAllText((Join-Path $out "latest.json"), ($latest | ConvertTo-Json -Depth 5), $utf8)
Write-Host "Fichiers prêts dans $out"

if ($NoPublish) { return }

# 4. GitHub release (latest.json must stay an asset of the latest release)
$gh = "C:\Program Files\GitHub CLI\gh.exe"
if (-not (Test-Path $gh)) { $gh = "gh" }
$notesFile = Join-Path $out "notes.md"
Set-Content $notesFile ($(if ($Notes) { $Notes } else { "MY CONTROL CENTER $Version" })) -Encoding utf8
$ErrorActionPreference = "Continue"
& $gh release create "v$Version" (Join-Path $out $asset) (Join-Path $out "MyControlCenter-Setup.exe") (Join-Path $out "latest.json") --repo $Repo --title "MY CONTROL CENTER $Version" --notes-file $notesFile
if ($LASTEXITCODE -ne 0) { throw "Échec de la publication GitHub" }
Write-Host "Publié : https://github.com/$Repo/releases/tag/v$Version"
