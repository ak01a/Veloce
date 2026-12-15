param(
    [ValidateRange(1,86400)][int]$Seconds = 15,
    [int]$PlayerId = 0
)
$ErrorActionPreference = 'Stop'
if ($PlayerId) {
    $app = Get-Process -Id $PlayerId
} else {
    $app = @(Get-Process -Name 'Veloce','Veloce-alpha2' -ErrorAction SilentlyContinue)
    if ($app.Count -ne 1) { throw 'Open one Veloce instance or pass -PlayerId with its process ID.' }
    $app = $app[0]
}
$peak = 0
for ($i = 0; $i -lt $Seconds; $i++) {
    $app.Refresh()
    if ($app.HasExited) { break }
    # Include descendants such as Soloist helpers and transient library requests.
    # Only collect process identifiers. Command lines may contain credentials.
    $tree = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($app.Id)
    do {
        $count = $ids.Count
        foreach ($node in $tree) {
            if ($ids.Contains([int]$node.ParentProcessId)) { [void]$ids.Add([int]$node.ProcessId) }
        }
    } while ($ids.Count -gt $count)
    $group = @(Get-Process -Id ([int[]]$ids) -ErrorAction SilentlyContinue)
    if (!$group.Count) { break }
    $bytes = ($group | Measure-Object WorkingSet64 -Sum).Sum
    $soloist = ($group | Where-Object ProcessName -eq 'soloist' | Measure-Object WorkingSet64 -Sum).Sum
    $peak = [math]::Max([double]$peak,[double]$bytes)
    [pscustomobject]@{
        Time = Get-Date -Format HH:mm:ss
        Processes = $group.Count
        VeloceMB = [math]::Round($app.WorkingSet64 / 1000000,2)
        SoloistMB = [math]::Round($soloist / 1000000,2)
        CombinedMB = [math]::Round($bytes / 1000000,2)
        Below50MB = $bytes -lt 50000000
    }
    if ($i + 1 -lt $Seconds) { Start-Sleep -Seconds 1 }
}
"Peak sampled working set = $([math]::Round($peak / 1000000,2)) MB"
