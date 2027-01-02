# AXI Live Wallpaper

Animated wallpapers for Windows. They draw in real time behind your desktop icons and the program stays out of the way in the system tray.

![The wave](docs/wallpaper.png)

![Deriva](docs/deriva.png)

![Ciudad de datos](docs/ciudad.png)

## Install

Download `AxiLiveWallpaper-<version>-Setup.exe` from [the latest release](https://github.com/CerealKillerjs/AxiLiveWallpaper/releases/latest) and run it. It installs for your user only and does not need administrator rights. You can also install and update it from Centauri Launcher.

The installer is not signed, so Windows SmartScreen may warn you the first time.

**Requirements:** Windows 10 or 11 (64-bit). Nothing else: since 0.3 it is a single native program written in Rust that draws with Direct3D 11.

## Use

- Choose the background: **Onda**, the wave, **Túnel**, a slow flight inside of that wave, with threads of light that run towards you, **Deriva**, a slow fall through fog between bars of glass that bump into each other, or **Ciudad de datos**, a flight over a city of glass blocks in fog, with data in the walls and lights along the streets.
- **Cambio automático** turns one background into the next every 15 or 30 minutes, every hour or every 3 hours, without cuts: the wave curls up into the tunnel, its threads of light gather into the bars of Deriva, the bars land and raise the city, and the roofs of the city swell until they are the wave again. The preview changes every 10 seconds, to see it.
- For the wave, choose its colour (the one of each month, or the petrol blue of Deriva), mood and particles. The mood also sets the day and the night of the city; **Automático** follows the clock. In Deriva, **Marcar la hora con las barras** turns the bars into a clock.
- **Mostrar CPU, GPU y RAM** adds three small frames in the top right corner with the load of the processor, the graphics card and the memory. They are off at first. They do not show the temperature of the processor, because Windows does not give it to normal programs.
- **Llevar los colores a los LED** takes the colours of the wallpaper, as they move, to the lights of the computer. Keyboards and other devices that work with the Dynamic Lighting of Windows are found by themselves. Logitech ones need G HUB running. Motherboards, strips, fans and graphics cards need an OpenRGB server on this computer, and L-Connect of Lian Li brings one. Memory lights are left alone. While it is on, Armoury Crate of ASUS gives up the control of the lights, and gets it back some 15 seconds after you stop the wallpaper. It is off at first.
- Choose the frame rate (30, 60 or your screen's own rate) and screen. The tunnel, Deriva and the city draw with less detail when the graphics card is slow.
- **Vista previa** shows a preview. **Aplicar al escritorio** puts the background behind your icons.
- Closing the window hides it in the tray. Use the tray icon to pause, stop or exit.
- **Inicio de Windows** turns starting with Windows on or off.

The interface is in Spanish.

## Privacy

Everything runs on your computer. The program does not use the network. The lights option only talks to programs on the same computer.

## Known limits

Placing a window behind the desktop icons depends on the Windows version. If Explorer restarts or rebuilds its layers, the wallpaper closes and you have to apply it again. Several screens with different scaling have not been tested.

## Build

On Linux or WSL, with Rust, MinGW-w64 and NSIS installed:

```sh
rustup target add x86_64-pc-windows-gnu
./build.sh
```

The program and its installer are created in `dist`. The compiled shaders are in the repository; run `shaders/build.sh` after changing `shaders/wave.hlsl`, `shaders/tunnel.hlsl`, `shaders/drift.hlsl`, `shaders/city.hlsl` or `shaders/change.hlsl`.

`original/` is the TypeScript renderer that versions up to 0.2 ran in a browser. `cargo test` checks that the Rust code gives the same numbers, using values that `tests/fixtures/make.mjs` took from the 0.2.1 release. `examples/capture.rs` draws frames at fixed moments to compare them as images. `examples/drift.rs` measures Deriva and the city on each graphics card. `examples/lights.rs` sends moving colours to the lights, and `examples/player.rs` measures a background with and without them. `examples/cycle.rs` draws a whole round of changes on each card and reports how long each part takes and any jump between frames.

## Credits

The shaders and particles are adapted from [linkev/PlayStation-3-XMB](https://github.com/linkev/PlayStation-3-XMB) (MIT, see `THIRD-PARTY-NOTICES.txt`).

The wave imitates the look of the PlayStation 3 menu. In `original/wave-params-ps3.json`, the colours are approximations, but several numeric settings (such as tension, thickness, brightness and field of view) are values from PlayStation 3 firmware 4.76 as documented on psdevwiki. No licence is claimed for them. This project is not affiliated with or endorsed by Sony Interactive Entertainment. PlayStation is a trademark of Sony Interactive Entertainment Inc.
