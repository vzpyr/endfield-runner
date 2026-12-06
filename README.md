# endfield-runner

Arknights: Endfield Launcher that doesn't require GRYPHLINK

## How it works

- Resolves `Endfield.exe` from `--game` and the latest versioned `Games.exe` from `--launcher`.
- Starts `Games.exe` suspended, then starts `Endfield.exe` suspended with `Games.exe` as its parent.
- Forwards remaining arguments, resumes the game, waits for its window, then kills the suspended launcher and logs the result (`--silent` mutes console output).

## Installation

You can download endfield-runner from the [Releases](https://github.com/vzpyr/endfield-runner/releases).

## Usage

```bat
endfield-runner.exe --game <game-dir> --launcher <launcher-dir> [game args...]
```

- `--game`: directory containing `Endfield.exe`
- `--launcher`: directory containing `Launcher.exe`
- `--silent`: hide the console window

Close the official launcher before running. Other arguments are passed to the game.

Example:

```bat
endfield-runner.exe --game "C:\Program Files\GRYPHLINK\games\Arknights Endfield" --launcher "C:\Program Files\GRYPHLINK" -dx11
```

## Build

You need `rustup` and `mingw-w64-gcc`.

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

The binary will land in `target/x86_64-pc-windows-gnu/release`.

## Uninstallation

Delete `endfield-runner.exe`. Optionally delete `%LOCALAPPDATA%\endfield-runner`.

## License

[MIT](LICENSE)
