param(
  [string]$Python = "python",
  [string]$Output = "src-tauri/resources/ai/bin/muxflow-translator"
)

$ErrorActionPreference = "Stop"
$translator = Join-Path $PSScriptRoot "muxflow-translator/main.py"
$requirements = Join-Path $PSScriptRoot "muxflow-translator/requirements.txt"
$dist = Join-Path $env:TEMP "muxflow-translator-dist"

& $Python -m pip install --upgrade --requirement $requirements
& $Python -m PyInstaller --noconfirm --clean --onedir --name muxflow-translator --distpath $dist --workpath (Join-Path $env:TEMP "muxflow-pyinstaller") --exclude-module torch --exclude-module tensorflow --exclude-module keras --exclude-module jax $translator
New-Item -ItemType Directory -Force $Output | Out-Null
& robocopy (Join-Path $dist "muxflow-translator") $Output /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -gt 7) { throw "robocopy failed with exit code $LASTEXITCODE" }

Write-Host "Built standalone translator runtime at $Output"
