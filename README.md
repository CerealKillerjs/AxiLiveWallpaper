# AXI Live Wallpaper

An animated wave wallpaper for Windows. It draws in real time behind your desktop icons and stays out of the way in the system tray.

![AXI Live Wallpaper](docs/wallpaper.png)

## Install

Download `AxiLiveWallpaper-<version>-Setup.exe` from [the latest release](https://github.com/CerealKillerjs/AxiLiveWallpaper/releases/latest) and run it. It installs for your user only and does not need administrator rights. You can also install and update it from Centauri Launcher.

The installer is not signed, so Windows SmartScreen may warn you the first time.

**Requirements:** Windows 10 or 11 (64-bit), .NET Framework 4.8 and the Microsoft Edge WebView2 runtime.

## Use

- Choose the month, mood, particles, frame rate (30, 60 or your screen's own rate) and screen.
- **Vista previa** shows a preview. **Aplicar al escritorio** puts the wave behind your icons.
- Closing the window hides it in the tray. Use the tray icon to pause, stop or exit.
- **Inicio de Windows** turns starting with Windows on or off.

The interface is in Spanish.

## Privacy

Everything runs on your computer. The wallpaper loads only its own local files and blocks requests to other hosts.

## Known limits

Placing a window behind the desktop icons depends on the Windows version. If Explorer restarts or rebuilds its layers, the wallpaper closes and you have to apply it again. Several screens with different scaling have not been tested.

## Build

You need Windows, Node 24 and Visual Studio Build Tools 2022.

1. Download [Microsoft.Web.WebView2 1.0.4402.50](https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.4402.50/microsoft.web.webview2.1.0.4402.50.nupkg) as `deps/Microsoft.Web.WebView2.1.0.4402.50.nupkg` and extract it into `deps/WebView2`.
2. Run `Build.ps1`. The program is created in `dist`.
3. To create the installer, run `installer/build.sh <version> dist <output folder>` on Linux or WSL with NSIS installed.

## Credits

The shaders and particles are adapted from [linkev/PlayStation-3-XMB](https://github.com/linkev/PlayStation-3-XMB) (MIT, see `THIRD-PARTY-NOTICES.txt`).

The wave imitates the look of the PlayStation 3 menu. In `original/wave-params-ps3.json`, the colours are approximations, but several numeric settings (such as tension, thickness, brightness and field of view) are values from PlayStation 3 firmware 4.76 as documented on psdevwiki. No licence is claimed for them. This project is not affiliated with or endorsed by Sony Interactive Entertainment. PlayStation is a trademark of Sony Interactive Entertainment Inc.
