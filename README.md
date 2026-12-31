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

## Credits

The shaders and particles are adapted from [linkev/PlayStation-3-XMB](https://github.com/linkev/PlayStation-3-XMB) (MIT, see `THIRD-PARTY-NOTICES.txt`).

The wave imitates the look of the PlayStation 3 menu. Its colours are approximations. Some of its numeric settings follow values documented publicly for that console, and no licence is claimed for them. This project is not affiliated with or endorsed by Sony Interactive Entertainment. PlayStation is a trademark of Sony Interactive Entertainment Inc.
