param(
    [Parameter(Mandatory=$true)][string]$Directory,
    [switch]$Scan,
    [switch]$RequireSigned
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Directory).Path
$files = @('IsleCue.exe','PresentMon.exe','onnxruntime.dll','onnxruntime_providers_shared.dll')
$known = @{
    'PresentMon.exe' = '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a'
    'onnxruntime.dll' = '579b636403983254346a5c1d80bd28f1519cd1e284cd204f8d4ff41f8d711559'
    'onnxruntime_providers_shared.dll' = 'ba00ea1ef846c9b909c7854bc56c51051a20f9773b3e1153dda118d4b85d0b93'
}
$failed = $false
foreach ($name in $files) {
    $path = Join-Path $root $name
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { Write-Warning "Missing: $name"; $failed = $true; continue }
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    $sig = Get-AuthenticodeSignature -LiteralPath $path
    [PSCustomObject]@{ File=$name; SHA256=$hash; Signature=$sig.Status; Publisher=$sig.SignerCertificate.Subject }
    if ($known.ContainsKey($name) -and $hash -ne $known[$name]) { Write-Warning "Hash mismatch: $name"; $failed = $true }
    if (($name -ne 'IsleCue.exe' -or $RequireSigned) -and $sig.Status -ne 'Valid') { $failed = $true }
}
if ($Scan) {
    # Scan only the selected release directory. Do not change Defender policy or exclusions.
    Get-MpComputerStatus | Select-Object AntivirusEnabled,RealTimeProtectionEnabled,AntivirusSignatureLastUpdated
    Start-MpScan -ScanType CustomScan -ScanPath $root
    Write-Host 'Scan requested. Review Windows Security > Protection history for this directory.'
}
if ($failed) { throw 'Release verification did not pass.' }
