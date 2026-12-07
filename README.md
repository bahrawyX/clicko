# Clicko

Clicko is a native Windows auto clicker and key presser written in Rust. Set up clicks, timed key holds, and sequences, then control them with global shortcuts.

![Clicko's mouse controls and live run panel](assets/clicko.png)

[Download Clicko for Windows](https://github.com/bahrawyX/clicko/releases/latest)

## Hold W for 30 seconds

1. Open the **Keyboard** tab. The starting configuration is **W**, **Hold down**, **30 s**, and a fixed count of **1**.
2. Focus the target window and press **F8**. Clicko holds W for 30 seconds and then releases it.
3. Press **F9** to stop early. **F8** toggles the run, and **F7** toggles the click-through overlay.

The **Start run** button uses the configured delay so you can switch windows first. Clicko sends standard Windows input to the foreground window. Borderless windowed mode lets the desktop overlay appear above games that support it. Compatibility varies by game.

Clicko asks for administrator rights when it opens. Windows blocks input from a program without them to a game that runs as administrator.

## Controls

| Tab | Controls |
| --- | --- |
| Keyboard | Capture a key or chord, add modifiers, tap or hold, and set the interval and repeat count. |
| Mouse | Choose a button, single or double clicks, and cursor-following or fixed positioning. Set a fixed point by entering coordinates or using **Pick point**. |
| Sequence | Add key or mouse steps. Drag a grip, use the move buttons, or focus the grip and press **Ctrl + Up / Down**. Set the step interval and run once or until stopped. |
| Hotkeys | Customize the start/toggle, stop, and overlay shortcuts. |

The interval is the pause after an action completes. Settings and sequences are saved locally.

## Build from source

On Windows, install Rust 1.95 or later and the Visual Studio C++ build tools with the Windows SDK.

```powershell
cargo build --release --locked
.\target\release\clicko.exe
```

Clicko includes the [Inter font license](assets/LICENSE-Inter.txt), [editable logo](assets/logo.svg), and [Windows icon](assets/favicon.ico).
