param([string]$NativeWorkDirectory)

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

if (!$NativeWorkDirectory) { return }
if (!$IsWindows) { throw 'Native MSI qualification requires Windows' }

[xml]$authoring = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'dpdf.wxs')
$upgradeCode = ([guid]$authoring.Wix.Package.UpgradeCode).ToString('B').ToUpperInvariant()
$getProperty = [Reflection.BindingFlags]::GetProperty
function Get-DpdfProduct {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $type = $installer.GetType()
    $related = $type.InvokeMember('RelatedProducts', $getProperty, $null, $installer, @($upgradeCode))
    if ($null -eq $related) { return }
    $list = $related.GetType()
    $count = $list.InvokeMember('Count', $getProperty, $null, $related, $null)
    for ($index = 0; $index -lt $count; $index++) {
        $product = $list.InvokeMember('Item', $getProperty, $null, $related, @($index))
        [pscustomobject]@{
            Code = $product
            Version = $type.InvokeMember('ProductInfo', $getProperty, $null, $installer, @($product, 'VersionString'))
        }
    }
}

$install = Join-Path $env:LOCALAPPDATA 'Programs/dPDF'
$classes = 'HKCU:\Software\Classes\net.dpdf.dPDF'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'dPDF.lnk'
if ((Test-Path $install) -or (Test-Path $classes) -or (Test-Path $shortcut) -or @(Get-DpdfProduct).Count) {
    throw 'Native MSI qualification requires an account without dPDF installed'
}

$work = [IO.Path]::GetFullPath($NativeWorkDirectory)
if (Test-Path -LiteralPath $work) { throw 'Choose a new directory for native MSI qualification' }
New-Item -ItemType Directory -Path $work | Out-Null
$stage = Join-Path $work 'stage'
$icon = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'ui/assets/dpdf.ico'
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item -LiteralPath $icon -Destination (Join-Path $stage 'dpdf.ico')

# Give the production WiX builder the same file layout as a staged runtime.
# The synthetic executable and libraries are never started or uploaded.
foreach ($file in @('dpdf.exe', 'pdfium.dll', 'qpdf.exe', 'qpdf30.dll', 'vcruntime140.dll',
                    'LICENSE', 'NOTICE', 'licenses/pdfium/LICENSE', 'licenses/qpdf/NOTICE.md')) {
    $path = Join-Path $stage $file
    New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
    [IO.File]::WriteAllText($path, 'dPDF native installer test fixture')
}

function Invoke-TestMsi([string]$Action, [string]$Package, [string]$LogName) {
    $log = Join-Path $work ($LogName + '.log')
    $arguments = @($Action, ('"{0}"' -f $Package), 'MSIINSTALLPERUSER=1',
                   '/qn', '/norestart', '/l*v', ('"{0}"' -f $log))
    return (Start-Process msiexec.exe -ArgumentList $arguments -Wait -PassThru).ExitCode
}

function Assert-InstalledVersion([string]$Identity) {
    $products = @(Get-DpdfProduct)
    $marker = Join-Path $install 'installer-version-fixture.txt'
    if ($products.Count -ne 1) { throw "Expected one $Identity product, found $($products.Count)" }
    if ($products[0].Version -cne $expected[$Identity]) {
        throw "Installed $Identity reported MSI version $($products[0].Version)"
    }
    if (!(Test-Path -LiteralPath $marker -PathType Leaf) -or
        (Get-Content -Raw -LiteralPath $marker) -cne $Identity) { throw "Installed payload is not $Identity" }
}

$sequence = @('0.2.0', '0.3.0-beta.1', '0.3.0-beta.2', '0.4.0',
              '0.9.0-beta.1', '1.0.0-beta.1', '1.0.0')
$downgrades = @{ '0.3.0-beta.2' = '0.3.0-beta.1'; '0.4.0' = '0.3.0-beta.2'; '1.0.0' = '1.0.0-beta.1' }
$packages = @{}
$results = @(
    foreach ($release in $sequence) {
        [IO.File]::WriteAllText((Join-Path $stage 'installer-version-fixture.txt'), $release)
        $msi = Join-Path $work "fixture-$release.msi"
        & (Join-Path $PSScriptRoot 'build-msi.ps1') -StageDirectory $stage -Version $release -Output $msi | Out-Host
        $packages[$release] = $msi
        $installCode = Invoke-TestMsi '/i' $msi "install-$release"
        if ($installCode -ne 0) { throw "Native installation of $release returned $installCode" }
        Assert-InstalledVersion $release
        $older = $downgrades[$release]
        $downgradeCode = $null
        if ($older) {
            $downgradeCode = Invoke-TestMsi '/i' $packages[$older] "downgrade-$release"
            $log = Join-Path $work "downgrade-$release.log"
            if ($downgradeCode -eq 0 -or !(Select-String -LiteralPath $log -Quiet -SimpleMatch 'A newer version of dPDF is already installed.')) {
                throw "Native downgrade from $release to $older was not rejected by MajorUpgrade"
            }
            Assert-InstalledVersion $release
        }
        [ordered]@{ release = $release; product_version = $expected[$release]; installer_exit = $installCode
                    package_sha256 = (Get-FileHash -LiteralPath $msi -Algorithm SHA256).Hash.ToLowerInvariant()
                    rejected_downgrade = $older; downgrade_exit = $downgradeCode }
    }
)
$removeCode = Invoke-TestMsi '/x' $packages[$sequence[-1]] 'uninstall'
if ($removeCode -ne 0 -or @(Get-DpdfProduct).Count -or (Test-Path $install) -or
    (Test-Path $classes) -or (Test-Path $shortcut)) {
    throw "Native uninstall left installer state. Exit code $removeCode"
}
[ordered]@{ status = 'PASS'; scope = 'native Windows Installer with synthetic payloads'
            source = (git rev-parse HEAD); cases = $results; uninstall_exit = $removeCode } |
    ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $work 'report.json') -Encoding utf8
Write-Output 'Native Windows Installer upgrade, downgrade rejection and uninstall passed'
