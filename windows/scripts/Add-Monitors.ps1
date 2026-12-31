# Adds three virtual monitors to a machine that is thrown away afterwards. Never run it on a computer that somebody uses: it
# installs a driver.
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:RUNNER_TEMP 'monitors'
New-Item -ItemType Directory $folder | Out-Null
function Get-Checked($address, $file, $sum) {
    Invoke-WebRequest $address -OutFile $file
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $sum) { throw "wrong checksum of $address" }
}
Get-Checked 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDisplayDriver-x64.Driver.Only.zip' "$folder\driver.zip" '9238068c6288e05445381e7bfb111d71e1a554d44f5f9293d5156d181c83c066'
Get-Checked 'https://github.com/nefarius/nefcon/releases/download/v1.21.1/nefcon_v1.21.1.zip' "$folder\tool.zip" '28292f4b1417484db6ad23c47ffc18ea99d3de3bdb3bbbe60c8ed11703a3780a'
Expand-Archive "$folder\driver.zip" $folder
Expand-Archive "$folder\tool.zip" "$folder\tool"
# Otherwise Windows would ask whether to trust the driver.
$certificates = [Security.Cryptography.X509Certificates.X509Certificate2Collection]::new()
$certificates.Import([IO.File]::ReadAllBytes("$folder\MttVDD.cat"))
foreach ($certificate in $certificates) {
    [IO.File]::WriteAllBytes("$folder\one.cer", $certificate.Export('Cert'))
    Import-Certificate "$folder\one.cer" -CertStoreLocation Cert:\LocalMachine\TrustedPublisher | Out-Null
}
New-Item -ItemType Directory C:\VirtualDisplayDriver -Force | Out-Null
(Get-Content "$folder\vdd_settings.xml" -Raw) -replace '<count>\d+</count>', '<count>3</count>' | Set-Content C:\VirtualDisplayDriver\vdd_settings.xml
& "$folder\tool\x64\nefconc.exe" install "$folder\MttVDD.inf" 'Root\MttVDD'
if ($LASTEXITCODE) { throw "the driver was not installed: $LASTEXITCODE" }
Start-Sleep 8
