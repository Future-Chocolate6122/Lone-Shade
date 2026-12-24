<#
.SYNOPSIS
Starts the game for a measured session and records how it was started.

.DESCRIPTION
Runs target\<profile>\dsport.exe with DS_GPU=1 (in a development checkout the GPU stays off
without it) and any diagnosis variables given, then writes perf-run.json into the session's
run folder (local-data\runs\<time>): the variables, arguments, build, PC settings, display
settings and the PC's state when it started (free memory, page file, video memory in use,
the largest other processes).

By default it starts dsport.exe directly with a control file (`--control`) and asks the game
for a `frametimes` line every -FrameWindow seconds, so the log has each window's frame-time
statistics (mean, p50, p90, p99, max, the worst frames). With -ViaLauncher it starts
regaliant-launcher.exe instead (the player's path; no frametimes lines then).

scripts\perf-report.py reads the run folder afterwards.

.EXAMPLE
scripts\perf-run.ps1 -Label base
.EXAMPLE
scripts\perf-run.ps1 -Label vram-sim -Env @{ DS_NATIVE_VRAM_SIM = '6000'; DS_NATIVE_PRESSURE_VRAM_PCT = '85' }
.EXAMPLE
scripts\perf-run.ps1 -Label smoke -Seconds 120 -Silent
.EXAMPLE
scripts\perf-run.ps1 -SaveSnapshot recorrido1
Copies the saves as they are now to local-data\perf-saves\recorrido1 (no game).
.EXAMPLE
scripts\perf-run.ps1 -Label base -Save recorrido1
Puts that copy back as the saves before the game starts (the saves there before go to
local-data\perf-saves\_before-<time> first), so every session starts from the same point
although the game saves as it goes.
.EXAMPLE
scripts\perf-run.ps1 -Label ruta -Save recorrido1 -Route 1-1 -RouteMinutes 8
The game plays the way in and the route itself (scripts\perf-route.py): the logos skipped,
Cross through the menus, the save continued, then level 1-1 loaded and walked in a fixed
pattern with a named frame window every 10 s; it quits at the route's end.
#>
param(
    # A short name for the session (recorded; shown by perf-report.py).
    [string]$Label = '',
    # Free text: what this session tries (recorded).
    [string]$Note = '',
    # Extra environment variables for the game (DS_*, DS_NATIVE_*, ...).
    [hashtable]$Env = @{},
    # Cargo profile whose build runs: release (default), release-lto, release-pgo.
    [string]$Profile = 'release',
    # Seconds between frametimes requests (0: none).
    [int]$FrameWindow = 10,
    # Stop the game after this many seconds (dsport --seconds; 0: play until closed).
    [int]$Seconds = 0,
    # No sound (DS_SILENT=1).
    [switch]$Silent,
    # Start through regaliant-launcher.exe (no control file, no frametimes lines).
    [switch]$ViaLauncher,
    # More arguments for dsport.exe.
    [string[]]$GameArgs = @(),
    # Restore local-data\perf-saves\<name> as the saves before starting.
    [string]$Save = '',
    # Copy the saves to local-data\perf-saves\<name> and exit.
    [string]$SaveSnapshot = '',
    # Play a route by itself: the levels to load and walk, e.g. '1-1' or '1-1,2-1' (perf-route.py).
    [string]$Route = '',
    # The route's minutes of walking, over all its levels.
    [double]$RouteMinutes = 8,
    # Screenshots along the route (in the run folder).
    [switch]$RouteShots,
    # A GPU profile of one flip at each level's middle (`native gpuprofile`).
    [switch]$RouteGpuProfile,
    # The route as fixed views instead of a walk: the free camera at each of the game's own
    # screenshot positions, a 600-frame window and (with -RouteShots) a screenshot each; the same
    # pictures every session.
    [switch]$RouteViews,
    # With -RouteViews: every one of the level's views, not perf-route.py's pick of 7.
    [switch]$RouteAllViews,
    # With -RouteViews: only this view (its number in the game's list), and each view's window in
    # seconds (10 by default): one view held long enough for -Ngfx's fixed start time to fall in it.
    # (Or several: '1,6,10'.)
    [string]$RouteView = '',
    [double]$RouteDwell = 0,
    # With -RouteViews: the game's own options compared at each view with the game's values, as
    # '<name>=<value>[+<name>=<value>],...' (scripts\options-ab.py reads them). Those the port does
    # not know are read from the file of DS_CONVAR_FILE.
    [string]$RouteOptions = '',
    # Control commands along the route: '<segment>:<command>' after that segment of each level,
    # e.g. '6:profile reset','18:profile report'.
    [string[]]$RouteControl = @(),
    # With -RouteViews: the glitch check (scripts\glitch-check.py): at each view, still pictures and
    # a camera turn in each of these forms of DS_NATIVE_FORMS ('1,2') or with these switches of
    # `native set` ('copyahead=0/1': the value, then the control's) and, before and after, in the
    # control's.
    [string]$RouteAbShots = '',
    # Run the game under Nsight Systems and trace '<delay>:<duration>' seconds from its start
    # (Vulkan calls and each command buffer's GPU time; the game goes on afterwards). The report
    # goes to the run folder. nsys.exe: $env:NSYS_EXE, else the newest under Program Files.
    [string]$Nsys = '',
    # PC settings for this session only, e.g. @{ Setting_PC_UpscaleMode = '4' } (DLSS Ultra
    # Performance): local-data\pcsettings.txt changed before the game starts and put back after.
    [hashtable]$PcSettings = @{},
    # With -Nsys as administrator: the CPU's samples and thread switches and Windows' GPU queues
    # too (they slow the game's CPU side: v06 from 24.7 to 19.7 fps). Without it, as
    # administrator: the GPU's metrics (its units' activity) instead.
    [switch]$NsysCpu,
    # With -NsysCpu: the samples' call stacks, `auto` (by frame pointers on Windows: a build made
    # with -Cforce-frame-pointers, the profile release-fp) or `none`.
    [string]$NsysBacktrace = 'none',
    # Run the game under Nsight Graphics' GPU Trace Profiler and trace '<delay_ms>:<frames>' (a
    # trace of that many frames starting that long after the game's start), with the real-time
    # shader profiler (each shader's cost by line). The trace (.ngfx-gputrace) goes to the run
    # folder. ngfx.exe: $env:NGFX_EXE, else the newest under Program Files.
    [string]$Ngfx = ''
)

$ErrorActionPreference = 'Stop'
# (perf-route.py reads the view only with --views: without -RouteViews it was silently ignored.)
if ($RouteView -and -not $RouteViews) { throw '-RouteView needs -RouteViews (and -Route)' }
$root = Split-Path -Parent $PSScriptRoot
$runs = Join-Path $root 'local-data\runs'
$perfSaves = Join-Path $root 'local-data\perf-saves'
$saveFolderFile = Join-Path $root 'local-data\save-folder.txt'
$saves = if (Test-Path $saveFolderFile) { (Get-Content $saveFolderFile -TotalCount 1).Trim() } else { Join-Path $root 'local-data\saves' }

function Copy-Tree($from, $to) {
    # (robocopy /MIR: the destination becomes the source's copy; exit codes under 8 are success.)
    & robocopy.exe $from $to /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy $from -> $to failed ($LASTEXITCODE)" }
}

if ($SaveSnapshot) {
    if (Get-Process -Name dsport -ErrorAction SilentlyContinue) { throw 'the game is running: close it first' }
    $dest = Join-Path $perfSaves $SaveSnapshot
    Copy-Tree $saves $dest
    Write-Host "perf-run: the saves ($saves) copied to $dest"
    exit 0
}
if ($Save) {
    $src = Join-Path $perfSaves $Save
    if (-not (Test-Path $src)) { throw "$src not found (make it with -SaveSnapshot $Save)" }
    if (Get-Process -Name dsport -ErrorAction SilentlyContinue) { throw 'the game is running: close it first' }
    $keep = Join-Path $perfSaves ("_before-" + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    Copy-Tree $saves $keep
    Copy-Tree $src $saves
    Write-Host "perf-run: saves restored from $src (the previous ones kept in $keep)"
}
$bin = Join-Path $root "target\$Profile"
$exe = Join-Path $bin ($(if ($ViaLauncher) { 'regaliant-launcher.exe' } else { 'dsport.exe' }))
if (-not (Test-Path $exe)) { throw "$exe not found: build it first (scripts\cargo.ps1 build --profile $Profile)" }
if (-not (Test-Path $runs)) { New-Item -ItemType Directory -Force $runs | Out-Null }

$python = (Get-Command python.exe -ErrorAction SilentlyContinue).Source
$routeTool = Join-Path $PSScriptRoot 'perf-route.py'
if ($Route) {
    if ($ViaLauncher) { throw '-Route needs the control file: not with -ViaLauncher' }
    if (-not $python) { throw '-Route needs python.exe on the PATH' }
    # (The route's own named windows replace the timed ones: both would reset the same window.)
    $FrameWindow = 0
}

$vars = [ordered]@{ DS_GPU = '1' }
if ($Silent) { $vars['DS_SILENT'] = '1' }
if ($Route) { $vars['DS_TEXT_HOOK'] = '86d2ee:r13+8*:r13+10*' }
foreach ($k in ($Env.Keys | Sort-Object)) { $vars[[string]$k] = [string]$Env[$k] }

function Get-PcState {
    $os = Get-CimInstance Win32_OperatingSystem
    $pf = @(Get-CimInstance Win32_PageFileUsage -ErrorAction SilentlyContinue | ForEach-Object { [ordered]@{ path = $_.Name; allocated_mib = $_.AllocatedBaseSize; used_mib = $_.CurrentUsage; peak_mib = $_.PeakUsage } })
    $auto = (Get-CimInstance Win32_ComputerSystem).AutomaticManagedPagefile
    $gpu = $null
    $smi = Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue
    if ($smi) {
        $q = & $smi.Source --query-gpu=name,driver_version,memory.total,memory.used,pcie.link.gen.current,pcie.link.width.current --format=csv,noheader,nounits 2>$null | Select-Object -First 1
        if ($q) {
            $f = $q -split ',\s*'
            $gpu = [ordered]@{ name = $f[0]; driver = $f[1]; vram_total_mib = [int]$f[2]; vram_used_mib = [int]$f[3]; pcie = "gen$($f[4]) x$($f[5])" }
        }
    }
    $top = @(Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 12 | ForEach-Object { [ordered]@{ name = $_.ProcessName; working_set_mib = [int]($_.WorkingSet64 / 1MB) } })
    [ordered]@{
        time = (Get-Date).ToString('s')
        ram_total_mib = [int]($os.TotalVisibleMemorySize / 1KB)
        ram_free_mib = [int]($os.FreePhysicalMemory / 1KB)
        commit_limit_mib = [int]($os.TotalVirtualMemorySize / 1KB)
        commit_free_mib = [int]($os.FreeVirtualMemory / 1KB)
        pagefile_automatic = $auto
        pagefiles = $pf
        gpu = $gpu
        largest_processes = $top
    }
}

function Get-Build {
    $git = { param($a) (& git -C $root @a 2>$null) -join "`n" }
    $item = Get-Item $exe
    [ordered]@{
        profile = $Profile
        exe = $exe
        exe_size = $item.Length
        exe_time = $item.LastWriteTime.ToString('s')
        branch = & $git @('rev-parse', '--abbrev-ref', 'HEAD')
        commit = & $git @('rev-parse', '--short=12', 'HEAD')
        dirty_files = @((& $git @('status', '--porcelain', '--untracked-files=no')) -split "`n" | Where-Object { $_ })
    }
}

function Read-Settings($name) {
    $p = Join-Path $root "local-data\$name"
    # ([string]: Get-Content's lines carry PSPath and other properties ConvertTo-Json would write.)
    if (Test-Path $p) { @(Get-Content $p | Where-Object { $_ -and -not $_.StartsWith('#') } | ForEach-Object { [string]$_ }) } else { @() }
}

$before = @{}
Get-ChildItem $runs -Directory | ForEach-Object { $before[$_.Name] = $true }
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$control = Join-Path $runs "perf-control-$stamp.txt"

$argv = @()
if (-not $ViaLauncher) {
    Set-Content -Path $control -Value '# perf-run.ps1 control file' -Encoding ascii
    $argv += @('--control', $control)
    if ($Seconds -gt 0) { $argv += @('--seconds', "$Seconds") }
    $argv += $GameArgs
}

$meta = [ordered]@{
    tool = 'perf-run.ps1'
    label = $Label
    note = $Note
    save = $Save
    route = $(if ($Route) { [ordered]@{ levels = $Route; minutes = $RouteMinutes; shots = [bool]$RouteShots; views = [bool]$RouteViews; view = $RouteView; dwell = $RouteDwell; options = $RouteOptions } } else { $null })
    started = (Get-Date).ToString('s')
    via = $(if ($ViaLauncher) { 'launcher' } else { 'dsport' })
    env = $vars
    args = $argv
    frame_window_s = $(if ($ViaLauncher) { 0 } else { $FrameWindow })
    build = Get-Build
    pcsettings = Read-Settings 'pcsettings.txt'
    display = Read-Settings 'display.txt'
    pc_at_start = Get-PcState
}

if ($Route) {
    $prep = @('prepare', '--root', $root, '--levels', $Route, '--minutes', "$RouteMinutes")
    if ($RouteShots) { $prep += '--shots' }
    if ($RouteGpuProfile) { $prep += '--gpuprofile' }
    if ($RouteViews) { $prep += '--views' }
    if ($RouteAllViews) { $prep += '--all-views' }
    if ($RouteView) { $prep += @('--view', "$RouteView") }
    if ($RouteDwell -gt 0) { $prep += @('--dwell', "$RouteDwell") }
    if ($RouteAbShots) { $prep += @('--ab-shots', $RouteAbShots) }
    if ($RouteOptions) { $prep += @('--options', $RouteOptions) }
    foreach ($c in $RouteControl) { $prep += @('--ctl', $c) }
    & $python $routeTool @prep
    if ($LASTEXITCODE -ne 0) { throw 'perf-route.py prepare failed' }
}
# (The variables are set in this PowerShell's own environment, which the game inherits: those
# there before are put back at the end, so a second session in the same window does not take this
# one's. DS_* variables already there and not given here are recorded and reported.)
$inherited = [ordered]@{}
Get-ChildItem Env: | Where-Object { $_.Name -like 'DS_*' -and -not $vars.Contains($_.Name) } | Sort-Object Name | ForEach-Object { $inherited[$_.Name] = $_.Value }
if ($inherited.Count) {
    Write-Warning "perf-run: DS_* variables inherited from this window (the game takes them too): $(($inherited.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ')"
}
$meta['env_inherited'] = $inherited
$pcPath = Join-Path $root 'local-data\pcsettings.txt'
$pcBefore = $null
if ($PcSettings.Count) {
    $pcBefore = if (Test-Path $pcPath) { [IO.File]::ReadAllText($pcPath) } else { '' }
    $lines = @($pcBefore -split "`r?`n" | Where-Object { $_ -ne '' })
    foreach ($k in $PcSettings.Keys) {
        $set = "$k = $($PcSettings[$k])"
        $i = [Array]::FindIndex([string[]]$lines, [Predicate[string]]{ param($l) $l -match "^\s*$([regex]::Escape($k))\s*=" })
        if ($i -ge 0) { $lines[$i] = $set } else { $lines += $set }
    }
    [IO.File]::WriteAllText($pcPath, ($lines -join "`r`n") + "`r`n")
}
$meta['pcsettings'] = Read-Settings 'pcsettings.txt'
$previous = @{}
foreach ($k in $vars.Keys) { $previous[$k] = [Environment]::GetEnvironmentVariable($k, 'Process') }
try {
foreach ($k in $vars.Keys) { Set-Item -Path "Env:$k" -Value $vars[$k] }
Write-Host "perf-run: $exe $($argv -join ' ')"
Write-Host "perf-run: env $(($vars.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ')"
$launch, $launchArgs = $exe, $argv
if ($Nsys) {
    $delay, $span = $Nsys -split ':'
    $nsysExe = if ($env:NSYS_EXE) { $env:NSYS_EXE } else { Get-ChildItem "$env:ProgramFiles\NVIDIA Corporation" -Directory -Filter 'Nsight Systems*' | Sort-Object Name | Select-Object -Last 1 | ForEach-Object { Join-Path $_.FullName 'target-windows-x64\nsys.exe' } }
    if (-not $nsysExe -or -not (Test-Path $nsysExe)) { throw '-Nsys: nsys.exe not found (set NSYS_EXE)' }
    $nsysOut = Join-Path $runs "nsys-$stamp"
    $launch = $nsysExe
    $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $what = if ($admin -and $NsysCpu) { @('--trace=vulkan,wddm', '--sample=process-tree', '--cpuctxsw=process-tree', "--backtrace=$NsysBacktrace") }
            elseif ($admin) { @('--trace=vulkan', '--sample=none', '--cpuctxsw=none', '--gpu-metrics-devices=0', '--gpu-metrics-frequency=10000') }
            else { @('--trace=vulkan', '--sample=none', '--cpuctxsw=none') }
    $launchArgs = @('profile', '-o', "`"$nsysOut`"") + $what + @('--vulkan-gpu-workload=individual', '--kill=false', '--delay', $delay, '--duration', $span, "`"$exe`"") + $argv
    $meta['nsys'] = [ordered]@{ exe = $nsysExe; delay_s = $delay; duration_s = $span; args = $what }
}
if ($Ngfx) {
    if ($Nsys) { throw '-Ngfx and -Nsys: one at a time' }
    $delayMs, $frames, $ngfxMode = $Ngfx -split ':'
    if (-not $frames) { $frames = '1' }
    # ('<delay_ms>:<frames>:noshader' leaves out the real-time shader profiler's flag: its sample
    # buffer (4000 MB) ran the PC's commit out before the pagefile grew, 2026-12-17. With
    # Nsight Graphics 2026.4.1 the traces still had it (REPRO_INFO "Enabled", also with a
    # per-architecture settings file turning it off, 2026-12-18): their PCIe TX is mostly its
    # samples, ~3.7 GB/s.)
    $shaderProfiler = $(if ($ngfxMode -eq 'noshader') { @() } else { @('--real-time-shader-profiler') })
    $ngfxExe = if ($env:NGFX_EXE) { $env:NGFX_EXE } else { Get-ChildItem "$env:ProgramFiles\NVIDIA Corporation" -Directory -Filter 'Nsight Graphics*' | Sort-Object Name | Select-Object -Last 1 | ForEach-Object { Join-Path $_.FullName 'host\windows-desktop-nomad-x64\ngfx.exe' } }
    if (-not $ngfxExe -or -not (Test-Path $ngfxExe)) { throw '-Ngfx: ngfx.exe not found (set NGFX_EXE)' }
    $ngfxOut = Join-Path $runs "ngfx-$stamp"
    New-Item -ItemType Directory -Force $ngfxOut | Out-Null
    # (The game is launched by Nsight's own service: the variables go by --env, not by inheritance.)
    $envArg = ($vars.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join '; '
    $launch = $ngfxExe
    # (No --platform: Qt takes it as its own platform plugin's name and ngfx fails to start.)
    $launchArgs = @('--activity', '"GPU Trace Profiler"', '--exe', "`"$exe`"", '--dir', "`"$bin`"",
        '--args', "`"$($argv -join ' ')`"", '--env', "`"$envArg;`"", '--output-dir', "`"$ngfxOut`"", '--no-timeout',
        '--start-after-ms', $delayMs, '--limit-to-frames', $frames, '--max-duration-ms', '5000', '--auto-export', '--verbose',
        # (A trace started 200 s in never came, 2026-12-18; one at 90 s did. The 240 s default
        # timeout is taken to count the wait before the start: raised.)
        '--trace-timeout', '900') + $shaderProfiler
    $meta['ngfx'] = [ordered]@{ exe = $ngfxExe; delay_ms = $delayMs; frames = $frames; out = $ngfxOut }
}
# (ngfx.exe starts in its own folder: elsewhere its Qt platform plugin fails to load and it waits
# on an error box; the game's folder goes by --dir.)
$launchDir = if ($Ngfx) { Split-Path -Parent $ngfxExe } else { $bin }
if ($Ngfx) {
    # (Nsight's own messages, why it ended a session among them, kept beside its trace.)
    $proc = Start-Process -FilePath $launch -ArgumentList $launchArgs -WorkingDirectory $launchDir -PassThru -NoNewWindow `
        -RedirectStandardOutput (Join-Path $ngfxOut 'ngfx-stdout.txt') -RedirectStandardError (Join-Path $ngfxOut 'ngfx-stderr.txt')
} else {
    $proc = Start-Process -FilePath $launch -ArgumentList $launchArgs -WorkingDirectory $launchDir -PassThru
}
# (Holding the handle keeps ExitCode readable once the process has exited.)
$null = $proc.Handle

# The session's run folder: the first new dated folder in local-data\runs.
$runDir = $null
$deadline = (Get-Date).AddSeconds(120)
while (-not $runDir -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $new = Get-ChildItem $runs -Directory | Where-Object { -not $before.ContainsKey($_.Name) -and $_.Name -match '^\d{8}-\d{6}' } | Sort-Object Name
    if ($new) { $runDir = $new[-1].FullName }
}
$metaPath = $null
if ($runDir) {
    $metaPath = Join-Path $runDir 'perf-run.json'
    $meta['run_dir'] = $runDir
    $meta | ConvertTo-Json -Depth 6 | Set-Content -Path $metaPath -Encoding utf8
    Write-Host "perf-run: run folder $runDir"
} else {
    Write-Warning 'perf-run: no new run folder within 120 s; the metadata is written next to the runs instead'
}

$driver = $null
if ($Route -and $runDir) {
    $timeout = [int]($RouteMinutes * 60 * 4 + 1200)
    $driver = Start-Process -FilePath $python -NoNewWindow -PassThru -ArgumentList @("`"$routeTool`"", 'drive', '--root', "`"$root`"", '--log', "`"$(Join-Path $runDir 'dsport.log')`"", '--control', "`"$control`"", '--timeout', "$timeout", '--minutes', "$RouteMinutes")
    $null = $driver.Handle
}

# The frame-time windows (the game's process ends the loop).
$windows = 0
$next = (Get-Date).AddSeconds([Math]::Max($FrameWindow, 1))
$gameSeen = $false
$gameGoneAt = $null
while (-not $proc.HasExited) {
    Start-Sleep -Milliseconds 250
    if ($Ngfx) {
        # (Nsight stayed up after the game ended without a trace, 2026-12-18: once the game has
        # been gone 60 s with no trace written, its session has nothing left to trace and is
        # ended. With a trace written it is left to export its tables, which can take longer.)
        if (Get-Process -Name dsport -ErrorAction SilentlyContinue) { $gameSeen = $true; $gameGoneAt = $null }
        elseif ($gameSeen -and -not (Get-ChildItem $ngfxOut -Filter '*.ngfx-gputrace' -ErrorAction SilentlyContinue)) {
            if (-not $gameGoneAt) { $gameGoneAt = Get-Date }
            elseif (((Get-Date) - $gameGoneAt).TotalSeconds -gt 60) {
                Write-Warning 'perf-run: the game ended 60 s ago and Nsight is still up: ending Nsight'
                Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            }
        }
    }
    if (-not $ViaLauncher -and $FrameWindow -gt 0 -and (Get-Date) -ge $next) {
        Add-Content -Path $control -Value 'frametimes' -Encoding ascii
        $windows++
        $next = $next.AddSeconds($FrameWindow)
    }
}
if ($ViaLauncher -or $Ngfx) {
    # The launcher (or Nsight Graphics, once its trace is written) may end while the game runs:
    # wait for the game too.
    while (Get-Process -Name dsport -ErrorAction SilentlyContinue) { Start-Sleep -Seconds 1 }
}

} finally {
    foreach ($k in $previous.Keys) { [Environment]::SetEnvironmentVariable($k, $previous[$k], 'Process') }
    if ($null -ne $pcBefore) { [IO.File]::WriteAllText($pcPath, $pcBefore) }
    if ($Route) { & $python $routeTool restore --root $root }
}
if ($driver) {
    $driver.WaitForExit(10000) | Out-Null
    $meta['route_result'] = $(if ($driver.HasExited) { $driver.ExitCode } else { 'still running' })
}
$meta['ended'] = (Get-Date).ToString('s')
$meta['exit_code'] = $proc.ExitCode
$meta['frametimes_requests'] = $windows
$meta['pc_at_end'] = Get-PcState
if (-not $metaPath) { $metaPath = Join-Path $runs "perf-run-$stamp.json" }
$meta | ConvertTo-Json -Depth 6 | Set-Content -Path $metaPath -Encoding utf8
if ($runDir -and (Test-Path $control)) { Move-Item $control (Join-Path $runDir 'perf-control.txt') -Force }
if ($Nsys -and $runDir) { Get-ChildItem $runs -Filter "nsys-$stamp.*" | Move-Item -Destination $runDir -Force }
if ($Ngfx -and $runDir -and (Test-Path $ngfxOut)) { Move-Item $ngfxOut (Join-Path $runDir 'ngfx') -Force }
Write-Host "perf-run: game exited ($($proc.ExitCode)); metadata in $metaPath"
if ($runDir) { Write-Host "perf-run: python scripts\perf-report.py `"$runDir`"" }
exit $proc.ExitCode
