param([Parameter(Mandatory=$true)][string]$Version)

$beta = $Version.Contains('-beta.')
$pattern = if ($beta) {
    '\A(0|[1-9][0-9]{0,2})\.([013579])\.0-beta\.([1-9][0-9]{0,4})\z'
} else {
    '\A([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,5})\z'
}
if ($Version -cnotmatch $pattern) {
    throw "Invalid MSI release identity: $Version"
}
$major = [int]$Matches[1]
$minor = [int]$Matches[2]
$build = [int]$Matches[3]
$rollover = $beta -and $minor -eq 0
if ($major -gt 255 -or $minor -gt 255 -or $build -gt 65535 -or ($rollover -and $major -eq 0)) {
    throw "Invalid MSI release identity: $Version"
}
if ($rollover) {
    # At rollover use the first spare minor of the previous major, below the stable release.
    $major--
    $minor = 10
}
return "$major.$minor.$build"
