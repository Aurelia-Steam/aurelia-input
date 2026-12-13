# aurelia-input

![Controls page of the aurelia-input GUI](docs/images/controls.png)

aurelia-input is an open replacement for Steam Input that runs without the Steam client.
It reads the Steam Controller (2026) and turns sticks, trackpads, gyro and buttons into a virtual gamepad, keyboard and mouse.
Layouts can be built in the GUI by pressing a control and binding it, or imported from Steam's presets, your own Steam layouts and workshop configs.
When a Steam game starts, it applies your Steam layout for that game, or Steam's default if you have none.
A small daemon does the work and is controlled over JSON-RPC, documented in [docs/api.md](docs/api.md).

## Windows

Windows 10 or 11 works too.
The virtual Xbox 360 pad needs one of two drivers. Choose it under Settings → Virtual pad, which switches live:

- [ViGEmBus](https://github.com/nefarius/ViGEmBus/releases), the default. It's retired upstream, but signed and still working.
- [VIIPER](https://github.com/Alia5/VIIPER) with [usbip-win2](https://github.com/vadimgrn/usbip-win2). Install usbip-win2 and reboot, then put `viiper.exe` next to `aurelia-input.exe` (or set `AURELIA_VIIPER`). The daemon starts VIIPER on localhost when it needs it.
Keyboard and mouse output use SendInput, so they need no driver.

```powershell
powershell -ExecutionPolicy Bypass -File tools\fetch-sdl3.ps1   # SDL3 into vendor\SDL3
cargo build --release --workspace --features daemon
target\release\aurelia-input-gui.exe                          # or: aurelia-input.exe run
```

`build.rs` links `vendor\SDL3\lib\<arch>\SDL3.lib` and copies `SDL3.dll` next to the exes; set `AURELIA_SDL3_DIR` to use another SDL3 3.4 or newer.
Quit Steam first, or turn off Steam Input for the controller, so that only one program reads it.

The differences from Linux:

- Input is always SDL; the `evdev` and `steam` backends are Linux-only and fall back to SDL.
- The daemon's SDL reads only HIDAPI devices, so it never reads back its own XInput pad. Xbox pads aren't remapped.
- The API socket is `%LOCALAPPDATA%\aurelia-input\aurelia-input.sock` (AF_UNIX), and settings live in `%APPDATA%\aurelia-input`.
- Steam is found through the registry. A Steam game is recognized by its folder under `steamapps\common`, because Windows doesn't expose `SteamAppId` from other processes.
- Input can't reach a window running as administrator unless aurelia-input runs elevated too.
- There's no tray icon yet.
