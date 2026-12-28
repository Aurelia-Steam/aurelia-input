# aurelia-input launcher API

`aurelia-input` is a background service that replaces Steam Input. It reads the controller, runs a layout, and feeds a virtual Xbox pad plus a virtual keyboard and mouse. Launchers such as Heroic control it over a local socket. A launcher can:

- build its own layout editor from a schema the daemon provides,
- save layouts and assign them to games,
- start a session when a game launches,
- listen to live controller input for "press a button to bind".

The launcher never talks to the controller itself.

Protocol version: **1**. Schema version: **1**.

## Connecting

The transport is JSON-RPC 2.0 over a Unix stream socket, one JSON message per line (`\n`-terminated).

| | Path |
|---|---|
| Socket | `$XDG_RUNTIME_DIR/aurelia-input.sock` (override: `$AURELIA_INPUT_SOCKET`) |
| Config store | `$XDG_CONFIG_HOME/aurelia-input/` (override: `$AURELIA_INPUT_HOME`) |
| Socket, Windows | `%LOCALAPPDATA%\aurelia-input\aurelia-input.sock`, an AF_UNIX socket (Windows 10 1803+) |
| Config store, Windows | `%APPDATA%\aurelia-input\` |

The socket is only accessible to the user who runs the daemon.

**Starting the daemon.** Usually it runs as a systemd user service (`dist/aurelia-input.service`). If the socket isn't there, a launcher may start `aurelia-input run` itself and retry the connection for a few seconds. A second copy refuses to start while one is running, so starting it unconditionally is safe.

**First call.** Send `hello` and check `protocol`. Protocol 1 only adds fields and methods; anything that breaks clients bumps the number.

```json
→ {"jsonrpc":"2.0","id":1,"method":"hello"}
← {"jsonrpc":"2.0","id":1,"result":{"name":"aurelia-input","version":"0.1.0","protocol":1,"schema":1,"topics":["mode","controllers","session","layouts","settings","input","state"]}}
```

Replies carry the request's `id`. Events are notifications without an `id` (see [Events](#events)). A client must be ready to receive event lines between replies.

**From a shell**, for trying things out:

```sh
aurelia-input call layouts.list
aurelia-input call layouts.get '{"id":"desktop"}'
aurelia-input watch input mode
```

## Concepts

### Modes

The controller is in one of two modes. Holding ≡ for 1 s switches between them, as does `mode.set` or the tray menu.

| Mode | What runs | Output |
|---|---|---|
| `gamepad` | the gamepad layout (see [Sessions](#games-and-sessions)) | virtual Xbox pad; `passthrough` forwards the controller as-is |
| `desktop` | the desktop layout (`settings.desktop_layout`, default `desktop`) | virtual keyboard and mouse |

### Layouts

A layout says what each **physical source** of the controller does. Each source runs in one **mode** (such as joystick or mouse). Each mode has **inputs** (buttons or directions), and each input has a list of **bindings**.

```json
{
  "name": "Heroic menus",
  "description": "Optional.",
  "sources": {
    "button_diamond": {
      "mode": "four_buttons",
      "inputs": {
        "button_a": [{ "key": "RETURN" }],
        "button_b": [{ "key": "ESCAPE" }, { "on": "long_press", "xinput": "guide" }]
      }
    },
    "right_trackpad": {
      "mode": "absolute_mouse",
      "inputs": { "click": [{ "mouse": "LEFT", "label": "Click" }] },
      "settings": { "sensitivity": 150, "haptic_intensity": 3 }
    }
  }
}
```

A source that isn't listed does nothing in this layout.

**Bindings.** Each binding has exactly one output key:

| Key | Value | Example |
|---|---|---|
| `xinput` | virtual Xbox button | `{"xinput": "a"}` |
| `key` | keyboard key | `{"key": "SPACE"}` |
| `mouse` | mouse button | `{"mouse": "RIGHT"}` |
| `wheel` | `SCROLL_UP` / `SCROLL_DOWN` | `{"wheel": "SCROLL_UP"}` |
| `game_action` | Steam Input API action (future use) | `{"game_action": {"set": "InGame", "action": "jump"}}` |
| `steam` | raw Steam binding string, kept from imports | `{"steam": "controller_action SHOW_KEYBOARD"}` |

Optional fields:

- `on`: when the binding fires. `press` is the default and is left out when writing. The other values are `release`, `long_press`, `double_press` and `start_press`.
- `label`: a display name.

**What a launcher can rely on.** Every valid source, mode, input, setting, trigger and output name comes from `schema.get`; don't hard-code them. In particular:

- An input is valid for a source when it's in its mode's `inputs` or in the source's `extra_inputs` (for example `click` on sticks and trackpads).
- Settings are numbers; `schema.get` gives each one's range, default and labelled choices.

**Ids.** Layout ids are lowercase letters, digits, `.`, `_` and `-`, at most 64 characters, starting with a letter or digit.

**Built-in layouts:**

| Id | What it is |
|---|---|
| `passthrough` | no remapping |
| `desktop` | mouse and keyboard, modelled on Steam's desktop layout |

Saving a layout under a built-in id (other than `passthrough`) overrides it. Deleting that copy brings the built-in back. `layouts.list` reports each layout's `origin`: `builtin`, `user` or `override`.

**Saving is checked.** `layouts.put` refuses a layout with errors, using error code `-32002`, and returns the check result in `error.data`. Warnings don't block saving; they mark parts that are kept but have no effect yet, such as a `long_press` binding. Run `layouts.check` to validate while the user is still editing.

**Steam configs.** `layouts.import_steam` converts a Steam `controller_*.vdf` into a layout. It imports one action set, and reports what it dropped (mode shifts, other sets, chords) as `warnings`.

### Games and sessions

A **game id** is a string the launcher chooses. Keep it stable and namespaced. Two kinds are special because the daemon can recognise them in running processes:

| Id | Recognised by |
|---|---|
| `steam:<appid>` | the process environment (`SteamAppId`, `STEAM_COMPAT_APP_ID`, `SteamGameId`, which Steam and Proton set) |
| `exe:<name>` | the lowercased executable name, including Wine paths like `C:\…\Game.exe` |

Any other id, such as `heroic:legendary:Quail`, only applies through `session.start`.

**Three ways to start a session:**

1. **Detected.** When no session is running, the daemon checks running processes once a second against the `steam:` and `exe:` games in `games.json`, and starts a session for the first match. It ends when that process exits. Stopping such a session by hand keeps it from being detected again until the process ends.
2. **Wrapper.** `aurelia-input launch [--steam APPID | --game ID] [--layout ID] -- CMD…` runs the game, starts a session with its pid and stops it when the game exits. Without flags it takes the app id from Steam's environment, so `aurelia-input launch -- %command%` works as a Steam launch option or a Heroic wrapper. The game still starts if the daemon isn't running.
3. **API.** Call `session.start` with the game id and pid, as described below.

- `games.set` assigns a layout to a game; the assignment is stored in `games.json`.
- `session.start` tells the daemon a game is running. The gamepad layout is then picked in this order:
  1. the session's `layout`,
  2. the game's assigned layout,
  3. for a `steam:<appid>` game with `settings.steam_game_layouts` on (the default), Steam's own layout for it (see below),
  4. `settings.gamepad_layout`,
  5. `passthrough`.

  A missing layout falls back to `passthrough`.

  Steam's layout is looked up per controller type, the way Steam picks one. Each controller then runs its own type's layout. The types and Steam's names for them are `steam_controller` (`controller_triton`), `xbox360` (`controller_xbox360`), `joy_con_left` and `joy_con_right` (`controller_switch_joycon_left`/`_right`), `joy_con_pair` (`controller_switch_pro`) and `other` (`controller_xboxone`). The most recently logged-in account comes first.
  1. Your choice in `configset_<steam name>.vdf`: your own save, a workshop config or a template.
  2. Your saved layout for the game with that `controller_type`.
  3. The game's default from Steam's `appcache/appinfo` files, or `appcache/appinfo.vdf` on older clients (`steamcontrollertemplateindex`):
     - 1 is the developer's workshop config, found in `steamapps/workshop/content/241100`;
     - 13 is the game's own Steam Input manifest;
     - 2 and 12 are `gamepad_fps`, 4 and 5 `gamepad_joystick`, 6 `wasd`, anything else `gamepad+mouse`.

     Templates come from the controller's own family first. The Triton has none, so it uses the Steam Deck family, then Xbox One. A Joy-Con pair uses Switch Pro. This index table comes from community projects, not from Valve.
  4. A saved layout for another controller.

  The file is converted when the session starts and is never written to the store. `status.steam_layout` and `session.steam_layout` show the first controller's pick as a `steam.layouts` row plus `reason`, and `gamepad_layout` is then its id. `steam_layouts` maps every type to its pick.
- Pass the game's `pid` so the session ends by itself when that process exits; the daemon checks once a second. Otherwise call `session.stop`.
- `session.start` switches to gamepad mode unless you pass `mode`.

There is one session at a time. A new `session.start` replaces the old one.

### Binding UI: capture and input events

To let the user press the button they want to remap:

1. Call `subscribe` with the `input` topic. You'll get an `input` event on every press and release, named in layout terms (`source`, `input`), so the result can go straight into a layout.
2. While the editor is open, call `input.capture` with `{"enabled": true}`. The virtual devices then stay neutral, so the presses don't also click around the desktop or reach a game. Capture ends when the client disconnects or sends `{"enabled": false}`.

Each press arrives once, under one name, with the name it has in the source's other mode in `alias`:

- Face buttons arrive as `button_a`…`button_y`, with the D-pad name as alias (`button_y` ↔ `dpad_north`).
- D-pad, stick and trackpad directions arrive as `dpad_*`, with the face name as alias. Sticks count once the deflection passes 0.5; trackpads also need a click, as in Steam.
- Triggers arrive as `click` when fully pulled, alias `edge`.

Use whichever name the source's current mode has in the layout.

For a live controller picture, subscribe to `state` instead. It sends the full pad state at up to 30 Hz.

## Methods

Params are a JSON object; `{}` or omitted when none are needed.

| Method | Params | Result |
|---|---|---|
| `hello` | — | name, version, protocol, schema, topics |
| `steam.layouts` | — | Every layout Steam keeps on disk: `[{kind, title, path, app?, game?, controller?, id}]`. `kind` is `preset` (controller_base/templates), `default` (Steam's own desktop, chord and Big Picture configs), `user` (your saved layouts per game from `Steam Controller Configs/<account>/config/<app>/`) or `workshop` (downloaded configs; `app` comes from your configsets). Files without presets are left out. |
| `steam.layout` | `path`, `set?` | One of those files converted, not saved: `{layout, warnings}`. Only paths inside a Steam install are accepted. |
| `status` | — | `mode`, `desktop_layout`, `gamepad_layout` (resolved ids), `session`, `controllers`, `capture`, `virtual_devices` (shared keyboard and mouse), `virtual_pads` (one per connected controller), `input_backend` (the one running), `pad_output` (Windows pad driver in use), `steam_layout` (Steam's layout applied for the running game, or null), `steam_layouts` (the same per controller type), `held_hidraw` (puck hidraw nodes held open, `steam` backend only), `build` (changes with every rebuild), `store` |
| `schema.get` | — | the [schema](#schema) |
| `controllers.list` | — | `[{id, name, vendor, product, path, touchpads, motion, kind}]`. `kind` is the controller type (see above), from SDL's gamepad type. Trackpad haptics, tones and the LED go to Steam Controllers only; other pads get a short rumble as the mode chime. |
| `layouts.list` | — | `[{id, name, description?, origin}]` |
| `layouts.get` | `{id}` | layout |
| `layouts.check` | `{layout}` | `{errors: [..], warnings: [..]}` |
| `layouts.put` | `{id, layout}` | `{id, check}`; error `-32002` with the check result in `data` |
| `layouts.delete` | `{id}` | `{deleted: bool}` |
| `layouts.import_steam` | `{id, path? \| text?, set?, name?}` | `{id, check, warnings}` |
| `games.list` | — | `{gameId: layoutId}` |
| `games.set` | `{game, layout}`; a `null` layout clears it | `{game, layout}` |
| `processes.list` | `{all?}` | `[{pid, name, command, steam_app, game, likely_game}]`, one row per game id; without `all`, only likely games and Steam apps |
| `presets.list` | — | Steam's stock templates: `[{path, family, label, id}]`, ready for `layouts.import_steam {id, path}` |
| `session.start` | `{game?, layout?, pid?, mode?}` | session |
| `session.stop` | — | `{stopped: bool}` |
| `session.get` | — | session or `null` |
| `mode.get` | — | `{mode}` |
| `mode.set` | `{mode: "gamepad" \| "desktop"}` | `{mode}` |
| `settings.get` | — | settings |
| `settings.set` | partial settings, deep-merged; `null` resets a key | settings; error `-32602` on out-of-range values |
| `settings.reset` | — | default settings |
| `haptics.chime` | `{mode?}` | `{played}`: plays the mode chime |
| `haptics.pulse` | `{side: "left" \| "right", micros}` | `{played}` |
| `haptics.tone` | `{hz, duration_ms?, gain_db?, lfo_hz?, lfo_depth?, side?, sweep_to?, click_micros?, gap_ms?}` | `{played, report}`: one free tone on the trackpad actuators, or a sweep up to `sweep_to`; `side` is `left`, `right`, `both` or a raw side byte; defaults 70 ms, −15 dB, both, no click |
| `haptics.rumble` | `{low?, high?, ms?}` | `{played}`: grip motors (low = left grip, high = right grip), 0 to 1 each, default 300 ms |
| `haptics.command` | `{id, side?, gain_db?}` | `{played, report}`: built-in haptic effect by number (report 0x82) |
| `haptics.script` | `{id, side?, gain_db?}` | `{played, report}`: stored haptic script by id (report 0x85) |
| `subscribe` / `unsubscribe` | `{topics: [..]}` | `{topics}`: this connection's topics |
| `input.capture` | `{enabled}` | `{capture}` |
| `daemon.quit` | — | `{quitting: true}` |

A session object looks like `{game, layout, pid, started, detected}`, where `layout` is the resolved id, `started` is in Unix seconds and `detected` is true when the process scan started it.

### Settings

```json
{
  "tuning": {
    "stick_mouse_deadzone": 0.07,
    "haptic_tick_distance": 0.18,
    "scroll_step_degrees": 15,
    "stick_pixels_per_second": 1200,
    "pad_pixels": 400,
    "mouse_joystick_speed": 4
  },
  "chime": {
    "enabled": true, "click_micros": 20000, "gap_ms": 50,
    "desktop_hz": 988, "gamepad_hz": 1976, "duration_ms": 70,
    "gain_db": -15, "lfo_hz": 988, "lfo_depth": 40
  },
  "click_pulse_micros": 50000,
  "mode_hold_seconds": 1.0,
  "popup": { "enabled": true, "ms": 4000 },
  "start_mode": "gamepad",
  "desktop_layout": "desktop",
  "gamepad_layout": "heroic-menus",
  "input_backend": "sdl"
}
```

`gamepad_layout` is optional (no value means `passthrough`). `steam_game_layouts` (default true) applies Steam's layout to Steam games that have none assigned. `trackpad_tick_gain_db` (`{left, right}`, −40–12 dB, default −7 like Steam) is the gain of the medium movement tick per trackpad, played as the firmware TICK command (report 0x82). Low ticks are 6 dB quieter, high ticks 4 dB louder; −40 turns ticks off. The click pulse is `click_pulse_micros`. `haptic_tick_distance` in `tuning` is per side too (`{left, right}`; a single number sets both). `led_brightness` (0–100, optional) sets the Steam button LED on every controller as it connects; leave it out to keep the controller's own setting. Ranges are checked: for example `stick_mouse_deadzone` must be 0–0.9, `mode_hold_seconds` 0.1–10 and `popup.ms` 500–60000. Hand edits to `settings.json` take effect within a second. `mouse_joystick_speed` (0.1–100) is the swipe speed, in trackpad units per second (the pad spans −1 to 1), that gives full stick deflection in the `mouse_joystick` and trackpad `joystick_camera` modes.

`input_backend` picks how the daemon reads the Steam Controller (2026): `"sdl"` (default), `"evdev"` or `"steam"`; other values are refused. `"steam"` registers the controller the way Steam does: SDL reads it, every puck hidraw interface is held open (so hid-steam drops its own gamepad devices), and each virtual pad is created exactly like Steam's (`Microsoft X-Box 360 pad N`, 28de:11ff, version 1, sticks ±32767). SDL hides 28de:11ff pads unless `SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD=1` is set, so `aurelia-input launch` sets that, and adds the Triton ids to `SDL_GAMECONTROLLER_IGNORE_DEVICES`, whenever the daemon runs this backend. It is read once when the daemon starts, so a change takes effect only after a restart (`status.input_backend` shows the one running).

`pad_output` (Windows only, ignored elsewhere) picks the driver behind the virtual Xbox 360 pads: `"vigem"` (default, ViGEmBus) or `"viiper"` ([VIIPER](https://github.com/Alia5/VIIPER) over [usbip-win2](https://github.com/vadimgrn/usbip-win2)). A change re-plugs every pad at once. With `"viiper"`, the daemon uses a VIIPER already answering on `127.0.0.1:3242`. Otherwise it starts one, bound to localhost, from `$AURELIA_VIIPER`, `viiper.exe` next to the daemon, or `viiper` on `PATH`, and that copy exits with the daemon. A VIIPER pad takes about 2 s to plug in; frames sent before that are dropped.

- `sdl`: SDL3 opens the controller's hidraw node. The kernel's `hid-steam` driver then removes its own gamepad and motion devices, so other programs only see the virtual pad. All haptics work.
- `evdev`: the daemon reads `hid-steam`'s evdev devices ("Wireless Steam Controller" or "Steam Controller", plus "Steam Controller Motion Sensors") and grabs them, so games see only the virtual pad. SDL still reads other controllers but is told to ignore Valve ids 28de:1302–1305. Rumble goes through `hid-steam`'s force feedback. Trackpad haptics, the mode chime, `haptics.pulse`, `haptics.tone`, `haptics.command`, `haptics.script` and `led_brightness` do nothing here (`played: 0`): they need the hidraw node, and opening it, even write-only, makes `hid-steam` remove the evdev devices. Stick, grip and trackpad touch sensors are not reported by `hid-steam`, so those inputs stay off.
  - Turn off `hid-steam`'s lizard mode first: `echo N | sudo tee /sys/module/hid_steam/parameters/lizard_mode` (to keep it, add `options hid_steam lizard_mode=0` to `/etc/modprobe.d/hid-steam.conf`). With lizard mode on, `hid-steam` sends no input until ≡ is held for about half a second, and each further ≡ hold switches back to mouse and keyboard emulation. That cuts across the daemon's own hold-≡ mode switch. The daemon prints a warning at start when lizard mode is on.
  - If another program opens the hidraw node (Steam, or a game using SDL's HIDAPI driver), `hid-steam` removes its evdev devices: the controller disconnects from the daemon and comes back when that program closes it.

### Schema

`schema.get` returns:

- `version`
- `sources`: `[{id, label, modes, extra_inputs}]`
- `modes`: `[{id, label, inputs, settings}]`. Each setting is `{id, label, min, max, default, choices?, sources?}`; a `null` default means "the source's own side", and `sources`, when present, lists the only sources the setting applies to (for example `requires_click` is trackpad-only). D-pad and button modes take `requires_click`, `deadzone` (0–32767, default 16384) and `overlap` (diagonals, Steam's 0/1 or true/false); the scroll wheel takes `scroll_step_degrees` (overrides the global tuning) and `scroll_invert`.
- `triggers`: `[{id, label, supported}]`
- `outputs`: `{xinput, key, mouse, wheel}`

Inputs and outputs come with `{id, label}` where a label is useful.

## Events

Subscribed events arrive as `{"jsonrpc":"2.0","method":"event","params":{"topic":…, …}}`:

| Topic | Params |
|---|---|
| `mode` | `{mode}` |
| `controllers` | `{controllers: [..]}` when one connects or leaves |
| `session` | `{session}`, with `reason: "process detected"` for detected games; `null` plus a `reason` when it ends (`stopped`, `process exited`) |
| `layouts` | `{id, change: "saved" \| "deleted"}` |
| `settings` | `{settings}` |
| `input` | `{controller, source, input, alias, pressed}`; `alias` is `null` or the same press's name in another mode |
| `state` | `{controller, pad: {buttons, left_stick, right_stick, left_trigger, right_trigger, left_pad, right_pad, motion}}` |

## Errors

| Code | Meaning |
|---|---|
| -32700 | line isn't JSON |
| -32600 | not a JSON-RPC 2.0 request |
| -32601 | unknown method |
| -32602 | bad params or a refused value |
| -32000 | failed (I/O and similar) |
| -32001 | not found (layout id) |
| -32002 | layout failed the check; `data` holds `{errors, warnings}` |

## Example: Node / Electron

```js
const net = require('node:net');
const path = require('node:path');

function connect() {
  const sock = net.createConnection(
    process.env.AURELIA_INPUT_SOCKET ??
      path.join(process.env.XDG_RUNTIME_DIR, 'aurelia-input.sock'));
  let nextId = 1, buffer = '';
  const pending = new Map();
  const listeners = new Set();
  sock.on('data', chunk => {
    buffer += chunk;
    let nl;
    while ((nl = buffer.indexOf('\n')) >= 0) {
      const msg = JSON.parse(buffer.slice(0, nl));
      buffer = buffer.slice(nl + 1);
      if (msg.id != null && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id);
        pending.delete(msg.id);
        msg.error ? reject(msg.error) : resolve(msg.result);
      } else if (msg.method === 'event') {
        listeners.forEach(fn => fn(msg.params));
      }
    }
  });
  const call = (method, params = {}) => new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    sock.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  });
  return { call, onEvent: fn => listeners.add(fn), close: () => sock.end() };
}

// On game launch:
const input = connect();
await input.call('session.start', { game: 'heroic:legendary:Quail', pid: child.pid });

// "Press a button" in a layout editor:
await input.call('subscribe', { topics: ['input'] });
await input.call('input.capture', { enabled: true });
input.onEvent(e => {
  if (e.topic === 'input' && e.pressed) bindTo(e.source, e.input);
});
```

## Current limits (protocol 1)

- Only `press` bindings run. The other triggers are stored and reported as warnings.
- No gyro, flick stick, mode shifts or chords yet.
- All controllers share one virtual pad and one virtual desktop device.
- Linux: SDL3 or hid-steam for input, uinput for output. Windows: SDL3 (HIDAPI) for input, ViGEmBus and SendInput for output.
- On Windows, `steam:` games are recognized by their `steamapps\common` folder, not their environment.
