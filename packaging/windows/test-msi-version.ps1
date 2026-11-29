$ErrorActionPreference = 'Stop'
$mapper = Join-Path $PSScriptRoot 'msi-version.ps1'
$expected = [ordered]@{
    '0.1.54'           = '0.1.54'
    '0.2.0'            = '0.2.0'
    '0.3.0-beta.1'     = '0.3.1'
    '0.3.0-beta.2'     = '0.3.2'
    '0.3.0-beta.65535' = '0.3.65535'
    '0.4.0'            = '0.4.0'
    '0.8.99'           = '0.8.99'
    '0.9.0-beta.1'     = '0.9.1'
    '1.0.0-beta.1'     = '0.10.1'
    '1.0.0-beta.2'     = '0.10.2'
    '1.0.0'            = '1.0.0'
    '255.255.65535'    = '255.255.65535'
}
$previous = [version]'0.0.0'
foreach ($release in $expected.Keys) {
    $product = & $mapper -Version $release
    if ($product -cne $expected[$release] -or [version]$product -le $previous) {
        throw "Incorrect MSI upgrade order or mapping: $release -> $product"
    }
    $previous = [version]$product
}

$invalid = @(
    '256.0.0', '255.256.0', '255.255.65536', '256.0.0-beta.1', '256.1.0-beta.1',
    '0.0.0-beta.1', '0.2.0-beta.1', '0.3.0-beta.0', '0.3.0-beta.01',
    '0.3.0-beta.65536', '0.3.0-beta.999999999999999999999'
)
foreach ($release in $invalid) {
    try {
        $product = & $mapper -Version $release
    } catch {
        if ($_.Exception.Message -notlike 'Invalid MSI release identity:*') { throw }
        continue
    }
    throw "Invalid MSI release identity accepted: $release -> $product"
}
Write-Output 'MSI version mapping and upgrade order passed'
