$ErrorActionPreference = 'Stop'
try {
    $outlook = [Runtime.InteropServices.Marshal]::GetActiveObject('Outlook.Application')
} catch {
    exit 2
}
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $namespace = $outlook.GetNamespace('MAPI')
    $default = $namespace.GetDefaultFolder(9)
    if ($env:GAZEOFF_CALENDAR_MODE -eq 'folders') {
        $folders = [ordered]@{}
        $defaultKey = "$($default.StoreID)|$($default.EntryID)"
        $folders[$defaultKey] = @{id=$defaultKey; name=$default.Name; is_default=$true}
        $explorer = $outlook.ActiveExplorer()
        if ($null -ne $explorer) {
            $module = $explorer.NavigationPane.Modules.GetNavigationModule(1)
            foreach ($group in $module.NavigationGroups) {
                foreach ($nav in $group.NavigationFolders) {
                    try {
                        $folder = $nav.Folder
                        $key = "$($folder.StoreID)|$($folder.EntryID)"
                        if ($folder.DefaultItemType -eq 1 -and !$folders.Contains($key)) {
                            $folders[$key] = @{id=$key; name=$nav.DisplayName; is_default=$false}
                        }
                    } catch {}
                }
            }
        }
        ConvertTo-Json -Compress -InputObject @($folders.Values | ForEach-Object { $_ })
        return
    }
    $rows = [System.Collections.Generic.List[string]]::new()
    $folders = [System.Collections.Generic.List[object]]::new()
    if (!$env:GAZEOFF_CALENDAR_IDS -or $env:GAZEOFF_CALENDAR_IDS -eq 'null') {
        $folders.Add($default)
    } else {
        foreach ($key in (ConvertFrom-Json $env:GAZEOFF_CALENDAR_IDS)) {
            $pair = $key.Split('|',2)
            if ($pair.Count -eq 2) {
                try { $folder = $namespace.GetFolderFromID($pair[1],$pair[0]); if($folder.DefaultItemType -eq 1){$folders.Add($folder)} } catch {}
            }
        }
    }
    foreach ($folder in $folders) {
    $items = $folder.Items
    $items.Sort('[Start]')
    $items.IncludeRecurrences = $true
    $now = Get-Date
    $from = $now.AddMinutes(-1).ToString('g').Replace("'", "''")
    $until = $now.AddMinutes(3).ToString('g').Replace("'", "''")
    $appointments = $items.Restrict("[Start] < '$until' AND [End] > '$from'")
    $item = $appointments.GetFirst()
    while ($null -ne $item) {
        $accepted = $item.MeetingStatus -eq 0 -or $item.ResponseStatus -in 1,3
        if ($item.Class -eq 26 -and $item.BusyStatus -in 2,3 -and $item.MeetingStatus -notin 5,7 -and $item.ResponseStatus -ne 4 -and ($env:GAZEOFF_CALENDAR_ACCEPTED -ne '1' -or $accepted)) {
            $start = [DateTimeOffset][DateTime]::SpecifyKind($item.StartUTC, 'Utc')
            $end = [DateTimeOffset][DateTime]::SpecifyKind($item.EndUTC, 'Utc')
            $allDay = [int][bool]$item.AllDayEvent
            $rows.Add(('{0} {1} {2}' -f $start.ToUnixTimeSeconds(), $end.ToUnixTimeSeconds(), $allDay))
        }
        $item = $appointments.GetNext()
    }
    }
    Write-Output 'ready'
    $rows
} catch {
    exit 3
}
