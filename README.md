# Warframe Farming Tracker

Pick what you want to build in Warframe, and this app tells you what you still need, how much of
each material to keep, and where to farm the rest. It also draws overlays over the game: prices on
the relic reward screen, which relic to take, and grades for rivens while you cycle them.

It runs on Windows and Linux as a single program with its own window. No Overwolf, no browser tab.

It is built on [Warframe-App](https://github.com/Diskutabell/Warframe-App) by Diskutabell, who made
the engine, the overlays and much of the interface; see [Credits](#credits).

> [!CAUTION]
> **Use at your own risk.** Digital Extremes does not endorse third-party tools. This app reads the
> game's log file and takes screenshots of the game to read text from. If you turn them on, it can
> also read the game's memory and, on Windows, listen to the log messages the game sends out. Any of this may be against Warframe's Terms of Service or EULA and could in
> theory get an account warned, suspended or banned. The [memory scan](#memory-scan) is the riskiest
> part, and it is off by default.
>
> Most of the code was written with AI tools. Expect bugs. It comes without warranty of any kind
> (see [LICENSE](LICENSE)). This is a fan project, not affiliated with Digital Extremes.

**Contents:** [Features](#features) · [Windows](#windows) · [Linux](#linux) ·
[Getting started](#getting-started) · [Memory scan](#memory-scan) · [Data sources](#data-sources) ·
[Files](#files) · [Troubleshooting](#troubleshooting) · [Development](#development) ·
[Credits](#credits)

## Features

### Plan what to farm

- **Farming board:** add the equipment, mods, arcanes, resources and syndicate ranks you are after.
  A card is red while parts are missing, yellow when only resources or credits are, and green when
  it is done or ready to build.
- **Materials for everything:** all tasks added up into one list, with how much of each material to
  keep, how much is spare and how much is still to find. Crafted ingredients count too.
- **What to farm next:** the places that bring the board closest to done, and the tasks closest to
  done. Planets come from the game's own descriptions, which give no drop rates, so the list says
  where to go but not how long it takes.
- **Relics to run:** every relic that drops a part the board misses, most likely first.
- **Crafting trees:** the whole recipe of equipment whose ingredients are crafted themselves, with
  what you hold on each line.
- **Foundry:** what is building, what you could build and what is missing.
- **Standing:** rank progress, rank-up costs and daily limits for every syndicate, who each one is
  and how to find it.

### Over the game

- **Relic rewards:** a panel at each card shows its platinum and ducat value, how many you own,
  whether you still need it, and which pick is worth the most.
- **Relics to take:** when the game asks for a relic, a panel lists the ones you hold for that tier
  with the platinum and ducats one opening gives on average.
- **Riven cycling:** each new roll is graded, compared with the one before it and priced from
  warframe.market listings with the same positives.
- **Farming board:** what your closest tasks still miss and where to go next, without leaving the
  game.

Clicks go through the overlays to the game.

### Your collection

- **Inventory:** everything the memory scan or an imported file holds, sorted by name, count or
  market value, with a mark on what is safe to sell.
- **Mastery, prime sets and relics:** what you have, what is left, where it drops, and what your
  relics are worth.
- **Builds:** import a mod build from Overframe, or put one together by name, and see which mods,
  arcanes and archon shards you still need and where they come from.
- **Rivens:** the rivens you own with every stat graded, a form to check any other, and what each
  weapon's rivens sell for.
- **Helminth:** which Warframes you have fed it, which are left, and what each takes.
- **History:** platinum, credits, Endo, Ducats and more over time, and your trades as you make them
  (with the game in English). An AlecaFrame statistics export fills in the past.
- **Several accounts:** each account that logs in on the machine gets its own data.

### The world right now

- **Fissures and world:** live fissures with the best relic you own for each, open-world cycles,
  Baro Ki'Teer, sortie, archon hunt, bounties, invasions and Nightwave.
- **Arbitrations, Duviri and Archimedea:** the coming 24 hours of arbitrations with community tiers,
  what Duviri offers you, and this week's Deep and Temporal Archimedea.
- **Search and notifications:** Ctrl+K finds any item, relic, mod, resource or page. Notifications
  for watched fissures, Baro and finished builds are off by default.

### Copying builds from Overframe

The app never contacts Overframe itself. Install
[`userscripts/overframe-build-export.user.js`](userscripts/overframe-build-export.user.js) in the
Violentmonkey browser extension: it adds an **Export build** button to Overframe's build pages. Press
it, then paste on the Builds page. Copying the whole page by hand works too.

## Windows

There is no release to download from this repository yet, so you build the app yourself:

1. Install [Rust](https://rustup.rs) (with the Visual Studio C++ build tools it asks for),
   [Node.js 22](https://nodejs.org) and Git.
2. Install the program that reads text from screenshots:
   `winget install UB-Mannheim.TesseractOCR`
3. In PowerShell:

   ```powershell
   git clone https://github.com/dev-asya/Warframe-Farming-Tracker.git
   cd Warframe-Farming-Tracker\web
   npm ci
   npm run build
   cd ..
   cargo build --release
   ```

4. Run `target\release\warframe-farming-tracker.exe`, then Warframe. Set the game to **borderless
   fullscreen** or windowed: overlays can't draw over exclusive fullscreen, and screenshots of it
   come out black.

To leave the [memory scan](#memory-scan) out entirely, build with
`cargo build --release --no-default-features`.

The window uses the Microsoft Edge WebView2 Runtime that comes with Windows 10 and 11. Windows may
warn that the exe isn't signed ("More info", then "Run anyway").

## Linux

### Requirements

- Linux on Wayland (Hyprland, Sway, KDE, GNOME) or X11
- Warframe through Steam/Proton, Lutris, Heroic, umu or a plain Wine prefix
- GTK 3, WebKitGTK 4.1, gtk-layer-shell
- `tesseract` with English data, and a screenshot tool:

  | Desktop | Screenshot tool |
  |---|---|
  | Hyprland, Sway | `grim` |
  | KDE | `spectacle` (captures the monitor in use) |
  | GNOME | `gnome-screenshot` |
  | X11 | `maim`, `scrot` or ImageMagick `import` |

- Optional: `notify-send` for notifications

### NixOS / Nix

```sh
git clone https://github.com/dev-asya/Warframe-Farming-Tracker.git
cd Warframe-Farming-Tracker
nix-env -f . -i
```

Or try it without installing: `nix-build && ./result/bin/warframe-farming-tracker`. On NixOS you can
also add `(pkgs.callPackage /path/to/Warframe-Farming-Tracker { })` to `environment.systemPackages`.
To leave out the memory scan, add `--arg memscan false`, or pass `{ memscan = false; }` to
`callPackage`.

### Other distributions

Install Rust, Node.js 22, the development packages for GTK 3, WebKitGTK 4.1 and gtk-layer-shell,
tesseract and a screenshot tool, then:

```sh
git clone https://github.com/dev-asya/Warframe-Farming-Tracker.git
cd Warframe-Farming-Tracker
./run.sh
```

The first start builds the app, which takes a few minutes. `./run.sh --detach` gives you the
terminal back and `./run.sh quit` closes the app. To add it to your app launcher:

```sh
sed "s|/path/to/warframeproject|$PWD|" warframeproject.desktop > ~/.local/share/applications/warframeproject.desktop
```

## Getting started

1. Start the app, then Warframe. The app finds `EE.log` on its own.
2. Link your account for mastery data (see below).
3. Install the hotkeys under Settings → Hotkeys (Hyprland, Sway and KDE Plasma; on other desktops
   bind the commands below yourself; on Windows they are already active).
4. Optional: turn on the memory scan or import an `inventory.json` to fill in what you own. Without
   either, type the counts in yourself.
5. Add what you want to build to the Farming page.

Keys: **Ctrl+K** or **/** to search, **1-9** and **0** to switch pages, **Esc** to close.

### Hotkeys

| Key | Does | Command |
|---|---|---|
| F9 | Scan the relic reward screen | `curl -s -X POST http://127.0.0.1:8642/api/rewards/scan` |
| F10 | Grade the riven card on screen | `curl -s -X POST http://127.0.0.1:8642/api/riven/scan` |
| F8 | Show or hide the app's window | `curl -s -X POST http://127.0.0.1:8642/api/window/toggle` |
| Ctrl+F9 | Show or hide the relics to take | `curl -s -X POST http://127.0.0.1:8642/api/relics/toggle` |
| Ctrl+F7 | Show or hide the farming board over the game | `curl -s -X POST http://127.0.0.1:8642/api/pinned/toggle` |

The reward screen is also read automatically. The game's log says when one opens, and the app
then watches the screen until the cards turn over: the log itself reaches the disk in batches,
often seconds late. The prices go as soon as the cards leave the screen. F9 scans whenever you
press it.

The riven cycling screen works the same way: the log says it opened, and the card is read until it
is gone. If the panel is slow to come up, F10 starts it at once.

On Windows, **Notice the cycling screen sooner** in Settings → Overlays shortens that wait. It is
**off by default**. With it on, the app listens to the log messages Warframe sends out while it runs,
instead of waiting for them to reach the log file. Nothing in the game is opened or changed, but it is
at your own risk like the rest. Only one program gets these messages, so if AlecaFrame or WFInfo
listens already, that one goes first.

`warframe-farming-tracker trigger` and `warframe-farming-tracker riven` do the same from a terminal.

On KDE Plasma the keys become global shortcuts of the app: they are listed under System Settings →
Keyboard → Shortcuts and work while the app runs. Change them in the app's Settings and press
Install again.

On Hyprland, Sway and KDE the overlays sit on the compositor's overlay layer, above fullscreen
games. On GNOME and X11 they are popup windows, and on Windows always-on-top windows that never
take focus. Settings has a button to show a test overlay.

On Hyprland and Sway the window floats at its own size instead of being tiled: the app adds a
window rule to the running compositor each time it starts, without writing to your config.

## Linking your account

Mastery data comes from DE's public profile, which needs your 24-character account id (something
like `5f1e2d3c4b5a69788796a5b4`). The app picks it up from `EE.log` when it can, for example after
a relic mission in a squad where you are not the host. Otherwise you can choose from the ids it
found or paste yours in Settings.

The app never guesses ids against DE's servers and asks for a profile at most once every 5
minutes, also across restarts; after the service refuses a request it is left alone for an hour.
DE rate-limits that service, and too many requests can get your IP blocked from logging in for a
while.

## Memory scan

There's no public API for your inventory, so tools that keep it up to date automatically read
it from the game's memory. Here that is optional and **off by default** (and left out altogether
of the Nix package built with `--arg memscan false` and any build made with
`--no-default-features`):

- Read-only, through `/proc/<pid>/mem` on Linux and `ReadProcessMemory` on Windows. Nothing is
  written to or injected into the game.
- Runs by itself at a login and at loading screens (into a mission, back to the ship, a relay, a
  dojo) and at no other time: not when it is switched on, never on a timer.
- The switch is on the Farming and Inventory pages and in Settings.
- Only known inventory fields are kept. Your session token is in the same memory and is thrown
  away without being read.
- If the system doesn't allow the read, Settings tells you. The app never changes system settings.

This is the part most likely to be against the ToS. See the warning at the top.

## Data sources

The prepared game data comes from the
[`catalog` release](https://github.com/Diskutabell/Warframe-App/releases/tag/catalog) of the original
Warframe-App, which rebuilds it once a day. The app downloads that one file (about 2 MB, checked
against its SHA-256) when it changes, and asks the sources themselves only when it can't be had.

- [WFCD warframe-items](https://github.com/WFCD/warframe-items) and its
  [drop data](https://drops.warframestat.us): items, parts, relics, drop tables
- [warframe-public-export-plus](https://github.com/calamity-inc/warframe-public-export-plus):
  star chart mastery XP, syndicates, relic drops, recipes
- DE's Public Export (`content.warframe.com/PublicExport`): current recipes, once a day
- [api.warframestat.us](https://api.warframestat.us): fissures, world timers, riven prices
- [warframe.market](https://warframe.market): prices and item art (at most 3 requests a second)
- [browse.wf](https://browse.wf): the game's own interface art, the arbitration schedule and the
  [arbi.guide](https://arbi.guide) tiers
- GitHub: the prepared game data, and once at startup whether this repository has a newer release
- DE's public profile: mastery XP, star chart, intrinsics, standing
- `EE.log`: logins, loading screens, the screens the overlays wait for, and the trades you make
- On Windows, the game's live log messages, only if you [turn that on](#hotkeys)
- Text read from screenshots, your own counts, an imported inventory or AlecaFrame export, or the
  memory scan

Nothing else is sent anywhere.

## Files

The app used to be called `warframeproject`, and its folders keep that name so that existing
settings and data carry over.

| What | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\warframeproject` | `~/.config/warframeproject/` |
| Accounts, inventories, farming board, builds, history | `%LOCALAPPDATA%\warframeproject` | `~/.local/share/warframeproject/` |
| Game data, prices, art | `%LOCALAPPDATA%\warframeproject\cache` | `~/.cache/warframeproject/` |
| The last 12 scans (screenshot, text read, result) | `frames` in the cache folder | `frames` in the cache folder |

## Troubleshooting

| Problem | Fix |
|---|---|
| A scan read the wrong items | Replay the frame: `warframe-farming-tracker replay ~/.cache/warframeproject/frames/reward-....png` (`--riven` for rivens) and attach that PNG to the bug report. |
| The reward screen is not read at all | The cards are found by the bar under each of them, at the interface scale the game saved in `EE.cfg` (other scales are tried too). Press F9 with the cards on screen and replay the saved frame as above. |
| A dock starts an old version after updating | It saved the full `/nix/store/...` path. Point it at `warframe-farming-tracker` or pin the app again. |
| The window stays empty | Start it from a terminal and read the output. `WARFRAMEPROJECT_DEBUG=1` turns on the web inspector. |
| The overlay is behind the game | Settings → *Keep overlays above the game with*: try the other option, then restart. Run the game fullscreen or borderless through the compositor. |
| "Port 8642 is in use" | Change `"port"` in settings.json or pass `--port`, then install the hotkeys again. |
| No account detected | Play a relic mission in a squad (not as host), or paste your id in Settings. |
| Windows: no overlay, or the scan reads nothing | Switch the game to borderless fullscreen. Exclusive fullscreen hides everything else and screenshots of it are black. |
| Windows: "tesseract missing" | Install it with `winget install UB-Mannheim.TesseractOCR`. |

## Development

```sh
nix-shell                                        # toolchain, Node, libraries, tesseract, grim
(cd web && npm ci && npm run build)              # the interface, embedded by the engine
cargo test                                       # also writes web/src/types (the API's types)
cargo run -- --headless --offline --port 8650    # engine only, no network
(cd web && WFP_PORT=8650 npm run dev)            # the interface with live reload, against that engine
```

The engine is Rust (`src/`), the interface Svelte 5 and TypeScript (`web/`). Debug builds read
`web/dist` from disk, release builds embed it. Every answer of the engine's API is a Rust type whose
TypeScript twin `cargo test` writes to `web/src/types`, and `npm run check` checks the interface
against them. The code that talks to the desktop is split per system: `src/compositor.rs` and
`src/desktop/` on Linux, `src/windows/` on Windows. `--browser` opens the interface in your web
browser instead of a window.

`.github/workflows/windows.yml` builds two Windows exes, with and without the memory scan, each
carrying its own copy of Tesseract (`--features bundled-tesseract`). It checks that the one without
the scan can't read other processes, has both read a reward screen, and attaches them to a release
when one is published.

Known limitations:

- What you own has to be typed in, imported or read by the memory scan; there is no public API for it.
- The reward reader has been checked on the Fortuna and Stalker interface themes, 1080p to 4K at
  70-100% interface scale. Others may read less well.
- The relic and riven panels open on lines in the game's log, so a game update can stop them. If one
  doesn't come up, press Ctrl+F9 or F10.
- Trades are read from the log only with the game in English. A sale from a real log was read
  correctly; purchases, swaps and relics have only been tried with made-up lines. Trades made while
  the app was closed are found as long as the game has not been started again since.
- The X11 overlays haven't been tested on a real X11 session.

## Credits

- [Warframe-App](https://github.com/Diskutabell/Warframe-App) by Diskutabell, which this is a fork
  of. It also publishes the game data this app downloads.
- [AlecaFrame](https://alecaframe.com) and [WFInfo](https://wfinfo.warframestat.us) for the ideas.
- [Tesseract](https://github.com/tesseract-ocr/tesseract) (Apache 2.0) reads the text on screen. The
  exes that carry it also unpack the license texts of everything included, into `licenses/` in its
  folder under `%LOCALAPPDATA%\warframeproject\cache`.

## License

[MIT](LICENSE), copyright Diskutabell for the original work. Warframe and its art belong to Digital
Extremes.
