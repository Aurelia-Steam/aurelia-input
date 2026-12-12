# aurelia-input

![Controls page of the aurelia-input GUI](docs/images/controls.png)

aurelia-input is an open replacement for Steam Input that runs without the Steam client.
It reads the Steam Controller (2026) and turns sticks, trackpads, gyro and buttons into a virtual gamepad, keyboard and mouse.
Layouts can be built in the GUI by pressing a control and binding it, or imported from Steam's presets, your own Steam layouts and workshop configs.
When a Steam game starts, it applies your Steam layout for that game, or Steam's default if you have none.
A small daemon does the work and is controlled over JSON-RPC, documented in [docs/api.md](docs/api.md).
