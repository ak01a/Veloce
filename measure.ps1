param([int]$Seconds = 15)
$ErrorActionPreference = "Stop"
$app = Get-Process -Name veloce -ErrorAction Stop
if (@($app).Count -ne 1) { throw 'Open exactly one instance of Veloce.' }
$rows = for ($i=0; $i -lt $Seconds; $i++) {
    $ids = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($app.Id) AND Name = 'soloist.exe'" | Select-Object -ExpandProperty ProcessId)
    $group = @(Get-Process -Id (@($app.Id) + $ids))
    $bytes = ($group | Measure-Object WorkingSet64 -Sum).Sum
    [pscustomobject]@{
        Seconds = $i
        Processes = $group.Count
        WorkingSetMB = [math]::Round($bytes / 1000000, 2)
        PrivateCommitMB = [math]::Round(($group | Measure-Object PrivateMemorySize64 -Sum).Sum / 1000000, 2)
        Below50MB = $bytes -lt 50000000
    }
    Start-Sleep -Seconds 1
}
$rows
"Maximum sampled combined working set (decimal MB) = $(($rows | Measure-Object WorkingSetMB -Maximum).Maximum)"
