# Builds the release package: target\package\SlyyWriter-<version>-windows-x64.zip (Writer.exe, the brand fonts and
# their licences, the licence and a read-me in one folder) and SHA256SUMS.txt beside it. The zip depends only on
# what goes into it: entries in a fixed order, every one dated to the last commit (or SOURCE_DATE_EPOCH), and text
# files with Windows line ends whatever the checkout used. -NoBuild packages the Writer.exe already built.
param([switch]$NoBuild)
$here = $PSScriptRoot
$version = (Select-String -LiteralPath "$here\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if (-not $NoBuild) {
    Push-Location $here
    try {
        cargo build --release --locked
        if ($LASTEXITCODE) { throw 'cargo build failed' }
    } finally { Pop-Location }
}
# Only now: Windows PowerShell would stop at cargo's progress lines, which go to stderr.
$ErrorActionPreference = 'Stop'
$epoch = if ($env:SOURCE_DATE_EPOCH) { $env:SOURCE_DATE_EPOCH } else { git -C $here log -1 --format=%ct }
$time = [DateTimeOffset]::FromUnixTimeSeconds([long]$epoch)

# In the zip as "Slyy Writer\...", from these files; text files are marked.
$fonts = "$here\..\App\Resources\Fonts"
$items = @(
    @('Writer.exe', "$here\target\release\Writer.exe", $false),
    @('README.txt', "$here\package\README.txt", $true),
    @('LICENSE.txt', "$here\..\LICENSE", $true)
)
foreach ($f in Get-ChildItem -LiteralPath $fonts -Filter *.ttf | Sort-Object Name) {
    $items += , @("Fonts/$($f.Name)", $f.FullName, $false)
}
foreach ($f in Get-ChildItem -LiteralPath "$here\package" -Filter OFL-*.txt | Sort-Object Name) {
    $items += , @("Fonts/$($f.Name)", $f.FullName, $true)
}

Add-Type -AssemblyName System.IO.Compression
$out = "$here\target\package"
New-Item -ItemType Directory -Force $out | Out-Null
$zip = "$out\SlyyWriter-$version-windows-x64.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
$unpacked = 0
$stream = [IO.File]::Open($zip, [IO.FileMode]::CreateNew)
try {
    $archive = New-Object IO.Compression.ZipArchive($stream, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($item in $items) {
            $bytes = [IO.File]::ReadAllBytes($item[1])
            if ($item[2]) {
                $text = [Text.Encoding]::UTF8.GetString($bytes).Replace("`r`n", "`n").Replace("`n", "`r`n")
                $bytes = (New-Object Text.UTF8Encoding $false).GetBytes($text)
            }
            $entry = $archive.CreateEntry("Slyy Writer/$($item[0])", [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $time
            $w = $entry.Open()
            try { $w.Write($bytes, 0, $bytes.Length) } finally { $w.Dispose() }
            $unpacked += $bytes.Length
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }

$exe = Get-Item -LiteralPath "$here\target\release\Writer.exe"
$sums = foreach ($f in @((Get-Item -LiteralPath $zip), $exe)) {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLower(), $f.Name
}
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($sums -join "`r`n") + "`r`n")
'{0}: {1:N0} B ({2} files, {3:N0} B unpacked); Writer.exe {4:N0} B' -f (Split-Path $zip -Leaf), (Get-Item $zip).Length,
    $items.Count, $unpacked, $exe.Length
$sums
