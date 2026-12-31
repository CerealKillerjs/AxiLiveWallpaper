$ErrorActionPreference='Stop'
$root=Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location -LiteralPath $root
$pkg=Join-Path $root 'deps\Microsoft.Web.WebView2.1.0.4402.50.nupkg'
$hash=(Get-FileHash -LiteralPath $pkg -Algorithm SHA256).Hash
if($hash -ne 'CE932A5FC2E49A050839434EEC3D31F8FF0B7CB8E2FFCC79CB541B256F4B1F2B'){throw 'Hash del paquete WebView2 distinto del revisado'}
$dep=Join-Path $root 'deps\WebView2'
$core=Join-Path $dep 'lib\net462\Microsoft.Web.WebView2.Core.dll'
$forms=Join-Path $dep 'lib\net462\Microsoft.Web.WebView2.WinForms.dll'
$loader=Join-Path $dep 'runtimes\win-x64\native\WebView2Loader.dll'
foreach($dll in @($core,$forms,$loader)){
  $sig=Get-AuthenticodeSignature -FilePath $dll
  if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike '*Microsoft Corporation*'){throw "Firma no válida: $dll"}
}
node build-web.cjs
if($LASTEXITCODE -ne 0){throw 'Falló la preparación web'}
Get-ChildItem -LiteralPath (Join-Path $root 'dist\content\xmb') -Filter '*.js' | ForEach-Object {node --check $_.FullName; if($LASTEXITCODE -ne 0){throw "JS inválido: $($_.Name)"}}
node --check (Join-Path $root 'dist\content\wallpaper.js')
if($LASTEXITCODE -ne 0){throw 'Adaptador JS inválido'}
$csc='C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\Roslyn\csc.exe'
if(!(Test-Path -LiteralPath $csc)){throw 'Falta el compilador de Visual Studio Build Tools Roslyn'}
$out=Join-Path $root 'dist\AxiLiveWallpaper.exe'
$staging=Join-Path $root ('build-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $staging | Out-Null
$built=Join-Path $staging 'AxiLiveWallpaper.exe'
& $csc /nologo /target:winexe /platform:x64 /optimize+ /utf8output "/win32manifest:$root\app.manifest" "/win32icon:$root\axi.ico" "/resource:$root\axi.ico,axi.ico" "/out:$built" "/reference:$core" "/reference:$forms" /reference:System.dll /reference:System.Core.dll /reference:System.Drawing.dll /reference:System.Windows.Forms.dll /reference:System.Web.Extensions.dll "$root\src\NativeDesktop.cs" "$root\src\WallpaperForm.cs" "$root\src\Program.cs" "$root\src\StartupSettings.cs" "$root\src\AssemblyInfo.cs"
if($LASTEXITCODE -ne 0){throw 'Falló la compilación Windows'}
Copy-Item -LiteralPath $built -Destination $out -Force
if((Get-FileHash -LiteralPath $built -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash){throw 'No coincide la copia del binario'}
foreach($dll in @($core,$forms,$loader)){
  $to=Join-Path (Join-Path $root 'dist') (Split-Path -Leaf $dll)
  if(!(Test-Path -LiteralPath $to) -or (Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $to -Algorithm SHA256).Hash){Copy-Item -LiteralPath $dll -Destination $to -Force}
}
Copy-Item -LiteralPath (Join-Path $dep 'LICENSE.txt') -Destination (Join-Path $root 'dist\WebView2-LICENSE.txt') -Force
Copy-Item -LiteralPath (Join-Path $dep 'NOTICE.txt') -Destination (Join-Path $root 'dist\WebView2-NOTICE.txt') -Force
foreach($f in @('AxiLiveWallpaper.exe.config','THIRD-PARTY-NOTICES.txt')){Copy-Item -LiteralPath (Join-Path $root $f) -Destination (Join-Path $root 'dist') -Force}
Get-Item -LiteralPath $out | Format-List FullName,Length
Get-FileHash -LiteralPath $out -Algorithm SHA256 | Format-List Hash
