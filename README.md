# Clicko

Clicko is a native Windows auto clicker and key presser written in Rust. Set up clicks, timed key holds, and sequences, then control them with global shortcuts.

![Clicko's mouse controls and live run panel](assets/clicko.png)

[Download Clicko for Windows](https://github.com/bahrawyX/clicko/releases/latest)

Clicko runs on Windows 10 and Windows 11. The download is a single `clicko.exe` with no installer.

## Administrator prompt

Clicko asks for administrator rights when it opens. Windows blocks input from a program without them to a game that runs as administrator, so without the prompt Clicko could not click or type in those games. Clicko does not change any system settings.

## Features

- Tap or hold a key or a shortcut such as Ctrl + Shift + S, for up to 24 hours.
- Click with the left, right, middle, back, or forward mouse button, single or double, at the cursor or at a fixed point.
- Build sequences of key presses and clicks, reorder them, and run them once or until stopped.
- Set the pause between actions from 1 ms to 24 hours and repeat a fixed number of times or until stopped.
- Start, stop, and toggle the overlay with global shortcuts that work while another window has focus.
- See the run status in a click-through overlay at the top right of the screen with the active window.
- Held keys and buttons are released when a run stops, finishes, or fails.
- Settings and sequences are saved automatically.

## Hold W for 30 seconds

1. Open the **Keyboard** tab. The starting configuration is **W**, **Hold down**, **30 s**, and a fixed count of **1**.
2. Focus the target window and press **F8**. Clicko holds W for 30 seconds and then releases it.
3. Press **F9** to stop early. **F8** toggles the run, and **F7** toggles the click-through overlay.

The **Start run** button waits for the start delay, 3 seconds by default, so you can switch windows first. The **F8** shortcut starts at once. Clicko sends standard Windows input to the foreground window. The overlay appears above games in windowed or borderless windowed mode, but not above exclusive fullscreen. Compatibility varies by game.

## Controls

| Tab | Controls |
| --- | --- |
| Keyboard | Capture a key or chord, add modifiers, tap or hold, and set the interval and repeat count. |
| Mouse | Choose a button, single or double clicks, and cursor-following or fixed positioning. Set a fixed point by entering coordinates or using **Pick point**, which reads the cursor position after three seconds. |
| Sequence | Add key or mouse steps. Drag a grip, use the move buttons, or focus the grip and press **Ctrl + Up / Down**. Set the step interval and run once or until stopped. |
| Hotkeys | Customize the start/toggle, stop, and overlay shortcuts. |

| Default shortcut | Action |
| --- | --- |
| **F8** | Start the selected mode now, or stop the current run |
| **F9** | Stop the current run |
| **F7** | Show or hide the overlay |

The interval is the pause after an action completes. A tap holds the key for 30 ms and a click holds the button for 18 ms. Settings are saved in `%APPDATA%\Clicko\data\app.ron`.

## Build from source

On Windows, install Rust 1.95 or later and the Visual Studio C++ build tools with the Windows SDK.

```powershell
cargo build --release --locked
.\target\release\clicko.exe
cargo test
```

The executable embeds [assets/clicko.manifest](assets/clicko.manifest), which requests administrator rights, so Windows shows the prompt when you run it. The tests are built without the manifest and run without the prompt.

## Licence

The Clicko source does not include a licence yet, so the author keeps all rights to it. The bundled Inter font is under the [SIL Open Font License 1.1](assets/LICENSE-Inter.txt). The repository also includes the [editable logo](assets/logo.svg) and [Windows icon](assets/favicon.ico).
