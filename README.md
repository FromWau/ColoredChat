# Colored Chat

Type color tags in the normal chat box and they're sent as real ANSI escape codes, so **every Northstar player sees the color while only you run this**. A client-side native plugin that detours the engine's `ClientSayText`, rewriting your message *before* it leaves your client.

## Features

- Works from the **normal chat box** (and `say` / `say_team` / console / scripts) — color goes out on the wire, visible to everyone running Northstar
- **Named colors**: `%red %green %yellow %blue %magenta %cyan %white %black`, bright `%bred %bgreen %byellow %bblue %bmagenta %bcyan %bwhite %bblack`, and `%reset`
- **Server-Utilities semantic tokens** (parity with `FSU_FormatString`, default theme): `%F` header, `%H` highlight, `%T` text, `%A` admin, `%O` owner, `%E` error, `%S` success, `%N` announce, `%0` reset
- **24-bit hex**: `#rrggbb` (each channel capped at 245 — a value of 255 renders white)
- Foreground only by design — background/attribute SGR codes are never emitted (they don't render and crash the TF2 chat renderer)
- Untouched text passes through unchanged (`50% off`, `#3`, unknown `%z` stay literal)

## Usage

In chat:

```
%red[FromWau]%reset hello %bluefriend
%H[tag]%T mixing FSU + #ff8000 hex
```

## Install

It's a Thunderstore-layout package — drop the folder into `<profile>/packages/` so it becomes `packages/FromWau-ColoredChat-1.0.0/plugins/coloredchat_plugin.dll`. Restart the game (plugins load at startup).

## Build

Cross-compiles Linux → Windows. Requires the Rust target and mingw:

```
rustup target add x86_64-pc-windows-gnu
sudo pacman -S mingw-w64-gcc   # or your distro's mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
# -> target/x86_64-pc-windows-gnu/release/coloredchat_plugin.dll
```

To package for Thunderstore, stage `manifest.json` + `icon.png` + `README.md` + `LICENSE` + `plugins/coloredchat_plugin.dll` and zip them with the files at the **zip root**.

Pure formatting logic lives in `crates/coloredchat-core` (host-testable: `cargo test`); the thin `crates/coloredchat-plugin` is the rrplug + `retour` glue that installs the detour.

## Any Issues? / Not working

Open an issue here: https://github.com/FromWau/ColoredChat/issues

## Changelog

### 1.0.0

- Initial release
- Native `ClientSayText` detour (engine.dll+0x54780) — colorizes outgoing chat on send
- Named colors, Server-Utilities `%`-tokens, and `#rrggbb` hex
- Foreground-only (background/attribute codes intentionally excluded)
