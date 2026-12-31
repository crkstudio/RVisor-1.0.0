$ErrorActionPreference='Stop'
Copy-Item -Path "fonts/*.txt" -Destination "licencias" -Force
$meta=(cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc --locked | ConvertFrom-Json)
$results=[System.Text.StringBuilder]::new()
foreach ($pkg in ($meta.packages|Sort-Object name)){
 if ($pkg.name -eq 'visor'){continue}
 [void]$results.AppendLine("`n=== $($pkg.name) $($pkg.version) | $($pkg.license) | https://crates.io/crates/$($pkg.name)/$($pkg.version) ===")
 $dir=Split-Path $pkg.manifest_path
 $files=Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE|UNLICENSE)'
 foreach ($f in $files){[void]$results.AppendLine([IO.File]::ReadAllText($f.FullName))}
}
[IO.File]::WriteAllText("$PWD\licencias\Rust.txt",$results.ToString())
foreach ($pkg in ($meta.packages | Where-Object { $_.name -in 'rawler','avif-parse','rav1d' })) {
    $from=Split-Path $pkg.manifest_path
    $name=$pkg.name
    $license=if ($name -eq 'rav1d'){'COPYING'}else{'LICENSE'}
    Copy-Item "$from\$license" "licencias\$name.txt"
    if($name -ne 'rav1d'){
        $crate="$name-$($pkg.version).crate"
        $cache=($from -replace '\\registry\\src\\','\registry\cache\')+'.crate'
        if((Get-FileHash $cache).Hash -ne $pkg.checksum -and $pkg.checksum){throw "Hash incorrecto $name"}
        Copy-Item $cache "licencias\$crate"
    }
}
