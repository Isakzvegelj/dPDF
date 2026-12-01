param([Parameter(Mandatory=$true)][string]$Version)

if ($Version -match '^\d+\.\d+\.\d+$') { return $Version }
if ($Version -notmatch '^(0|[1-9]\d*)\.([013579])\.0-beta\.([1-9]\d*)$' -or
    [uint64]$Matches[3] -gt 65535) {
    throw "Invalid MSI release identity: $Version"
}
$major = [int]$Matches[1]
$minor = [int]$Matches[2]
$serial = $Matches[3]
if ($minor -eq 0) {
    if ($major -eq 0) { throw "Invalid MSI release identity: $Version" }
    # At rollover use the first spare minor of the previous major, below the stable release.
    $major--
    $minor = 10
}
return "$major.$minor.$serial"
