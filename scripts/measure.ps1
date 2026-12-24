# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Cold start and idle memory of the release build, on a data folder of its own.
$root = Split-Path $PSScriptRoot
$data = Join-Path $root '.fixtures/measure'
New-Item -ItemType Directory -Force $data | Out-Null
$env:KERFLINE_DATA_DIR = $data
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root '.fixtures/webview-measure'
foreach ($n in 1..4) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process (Join-Path $root 'src-tauri/target/release/kerfline.exe') -PassThru
  while ($p.MainWindowHandle -eq 0 -and $t.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 10; $p.Refresh() }
  $ms = $t.ElapsedMilliseconds
  Start-Sleep 8
  $all = @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId)
  $ids = @($p.Id); do { $c = $ids.Count; $ids += $all | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids } | ForEach-Object ProcessId } while ($ids.Count -gt $c)
  $ps = Get-Process -Id $ids -ErrorAction SilentlyContinue
  $priv = ($ps | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
  $own = (Get-Process -Id $p.Id).PrivateMemorySize64 / 1MB
  "run ${n}: window after $ms ms, idle private memory {0:N0} MB in $($ps.Count) processes ({1:N0} MB the app itself)" -f $priv, $own
  [void]$p.CloseMainWindow()
  if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id }
  Start-Sleep 1
}
