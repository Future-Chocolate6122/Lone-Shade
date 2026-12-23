# What Windows keeps of the game's video memory in the card, and the card's clocks, every 2 s, while
# dsport runs: whether a GPU gone slow after a level's load has its memory moved to the system's RAM
# (docs/perf/plan-memoria-mapas.md). Start it beside perf-run.ps1; it ends with the game.
#   scripts\gpu-residency.ps1 -Out local-data\residency.csv
param([Parameter(Mandatory)][string]$Out, [int]$WaitSeconds = 120)
$ErrorActionPreference = 'Stop'
$until = (Get-Date).AddSeconds($WaitSeconds)
while (-not ($p = Get-Process dsport -ErrorAction SilentlyContinue | Select-Object -First 1)) {
    if ((Get-Date) -gt $until) { throw 'dsport did not start' }
    Start-Sleep -Milliseconds 500
}
$start = $p.StartTime
'seconds,dedicated_mib,shared_mib,local_mib,nonlocal_mib,card_used_mib,core_mhz,mem_mhz,pstate,watts,celsius,limits' | Out-File $Out -Encoding ascii
while (Get-Process dsport -ErrorAction SilentlyContinue) {
    $sum = @{}
    # (DLSS's separate check is a dsport of its own, before the game's.)
    $ids = @(Get-Process dsport -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    try {
        $rows = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction Stop | Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids -contains [int]$Matches[1] }
        foreach ($n in 'DedicatedUsage', 'SharedUsage', 'LocalUsage', 'NonLocalUsage') {
            $sum[$n] = [int](($rows | Measure-Object -Property $n -Sum).Sum / 1MB)
        }
    } catch { }
    $smi = (& nvidia-smi --query-gpu=memory.used,clocks.gr,clocks.mem,pstate,power.draw,temperature.gpu,clocks_event_reasons.active --format=csv,noheader,nounits) -replace ', ', ','
    "$([math]::Round(((Get-Date) - $start).TotalSeconds, 1).ToString([cultureinfo]::InvariantCulture)),$($sum.DedicatedUsage),$($sum.SharedUsage),$($sum.LocalUsage),$($sum.NonLocalUsage),$smi" | Out-File $Out -Append -Encoding ascii
    Start-Sleep -Milliseconds 1500
}
