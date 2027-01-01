# Changelog

## 2.1.4

### Fixed
- **MooDeX moves between screens again.** Dragged to a second screen with a different scale, the window jumped back to the first one. Now it stays where you drop it, at the right size.

## 2.1.3

### Fixed
- **Adding a PC game you already have links it.** Pick a game's program and choose a game from your library: the program goes to that game, with its playtime, rating and notes kept. Before, it stopped with "another game is already linked to that RAWG entry".

## 2.1.2

### Fixed
- **No RivaTuner overlay on MooDeX.** The CPU, GPU and FPS readout from RivaTuner or MSI Afterburner no longer covers the MooDeX window. It still shows in your games.

## 2.1.1

### Added
- **Removed games leave My PC Games by themselves.** Delete or uninstall a game and it drops off the list within seconds, also when it goes to the Recycle Bin or its drive is unplugged. It stays in My Library with its playtime, and comes back on its own if you install it again.

### Fixed
- **Start minimized works again.** Started with Windows, MooDeX now stays in the tray instead of opening its window.
- **Game folders moved in from the same drive are found.** Before, only copied or installed games were noticed while MooDeX was running.
- **No duplicates without a connection.** A game found in a folder is linked to the one already in your library by name when it cannot be looked up online.

## 2.1.0

### Added
- **A new MooDeX, drawn in Rust.** The whole app is now native: no browser runs inside it and WebView2 is no longer needed. Your library, playtime, covers and settings carry over as they are.
- **Marquee, a cinematic look.** Your last game fills the top of the dashboard and your G.O.A.T. gets its own stage. Prefer the earlier look? Choose Original in Settings > Appearance.
- **One search for everything.** Press Ctrl+K on any page. The bar filters My Library, My PC Games and Discover directly, and opens a quick finder on the Dashboard and in Settings.
- **New Add game window.** Search online, pick a game's program from this PC, or type it in by hand, with a preview before you add it.

### Changed
- **The dashboard fits one window.** Everything is visible at once, with no scrolling.
- **Calmer updates.** Download & install now shows its progress in Settings > Updates, and MooDeX closes only after you allow the installer to run.

## 2.0.11

### Changed
- **Signed releases.** MooDeX.exe and both installers are now Authenticode-signed and timestamped. Windows shows the signature in the file's properties; SmartScreen may still warn until the project moves to a certificate from a public certificate authority. See CODE_SIGNING.md for how to verify a download.

## 2.0.10

### Added
- **Game icons in the tray menu.** Every game in the tray's right-click menu now shows its icon: the game's own icon taken from its .exe (the same logo Windows shows for it), or a small rounded tile of its cover art, or a colourful letter tile when neither is available. A game that is running gets a green "playing" dot. "Show MooDeX" carries the MooDeX icon.

### Changed
- **Left-click the tray icon to open or close MooDeX.** One click opens the window; clicking again while it is open in front hides it to the tray. If the window is open but behind other windows, a click brings it to the front instead of hiding it.

## 2.0.9

### Added
- **Play from the tray.** Right-click the MooDeX tray icon to launch a game directly, like Steam: your most recently played installed games are at the top, and every installed game is in the "Installed games" submenu. Games launched this way are tracked exactly like the Play button. A game that is already running is marked "(playing)".

### Changed
- **Installs to Program Files.** MooDeX now installs for the whole PC into `C:\Program Files\MooDeX`, like other desktop software, so installing and updating asks for administrator permission. Updating from an older version moves MooDeX there automatically: the old copy and its shortcuts are removed, and your library, settings and "Launch at startup" carry over unchanged.

### Fixed
- **Taskbar icon.** Because MooDeX now runs from a new location, Windows shows the new app icon on the taskbar instead of a cached old one.

## 2.0.8

### Added
- **Themes.** Settings > Appearance has six themes, each shown as a live preview: Classic (the original look), Dark (layered slate surfaces with soft status-card glows), Black (true black for OLED), Grey, Light, and System (follows Windows light or dark mode). Your choice applies straight away, and the window title bar follows it.

### Changed
- **New app icon.** The app, taskbar and tray icon now use the new light MooDeX icon.
- **Settings use the whole window.** Sections now sit in two or three columns, depending on how wide the window is, instead of one narrow strip.

## 2.0.7

### Added
- **Smooth navigation.** The sidebar highlight now glides to the page you pick. Each page slides in from the direction you moved in the sidebar: pages further down rise from below, pages further up drop from above.
- **Dashboard intro.** On the first visit, the dashboard's sections settle in one after another, the counters tick up to their values, and the status and playtime bars grow into place.
- **Livelier library.** The first screen of game cards fades in with a short stagger, cards lift slightly on hover, and pressing Play sends a ring out from the button.
- **Polished details.** Buttons and filter chips respond to presses, toggles spring, game dialogs open and close smoothly, and toasts slide in and out instead of popping.

### Notes
- Animations use only transform and opacity, so they stay smooth on any PC. If Windows has "Animation effects" turned off, MooDeX turns them off too.

## 2.0.6

### Changed
- **About card.** Settings ends with an About card instead of Diagnostics: the app's identity and version, "Crafted by MoOdY69", and links to the source code, release notes, website and issue tracker. "Open logs" is still there for troubleshooting.

### Fixed
- **Update button.** "Download & install" now only appears when an update is actually available.
- **"Start minimized" kept.** Your "Start minimized" choice was sometimes dropped at startup, depending on the order settings were loaded in.
- **No stray icon.** A stray icon (the hidden duplicates button) no longer shows beside the search box in My PC Games.

## 2.0.4

### Added
- **In-app updates.** Go to Settings > Updates and click **Check for updates**. If a newer version is out, click **Download & install**: MooDeX downloads it from GitHub Releases, checks its signature, closes any running play sessions cleanly, installs it and restarts. MooDeX also checks quietly at startup; you can turn that off.

## 2.0.3

### Changed
- **New logo.** New MooDeX logo for the app icon (corners are now transparent) and the sidebar wordmark.
- **Last played in the sidebar.** When no game is running, the sidebar shows your last played game instead of "Nothing running".
- **Artwork is never cropped.** The game and Discover dialogs show the whole picture over a blurred copy of itself, instead of cutting it to a thin strip.

## 2.0.2

### Added
- **Auto-detect games.** In Settings > Auto-detect games, add the folders your games install into (Steam libraries included). MooDeX finds each game's exe, matches a RAWG cover, and keeps watching the folders so new installs appear on their own. A game you delete is not re-added.
- **Play from the card.** Installed games have a Play button right on their card, so there's no need to open the game first.

### Changed
- **Status names.** "Backlog" is now **Want to Play** and "Dropped" is now **Stopped**.
- **Game details fit on one screen.** The title sits on a shorter artwork banner, with the last 3 sessions shown and a "Show all" button for the rest.
- **v1 import moved.** It is now in Settings and no longer appears as a banner on the Dashboard.
- **Faster covers.** Thumbnails come from RAWG's pre-resized copies and are compressed more, so they are much smaller to download. Thumbnails no longer wait for the large artwork.

### Fixed
- Discover card titles were covered.
- Long game names in the sidebar's "Playing now" spilled outside the sidebar.

## 2.0.1

### Changed
- Redesigned Dashboard: colour-coded status cards (click to open the filtered library) with a library-mix bar, Total Games and Playtime cards with icon chips, a G.O.A.T. card drawn over the game's artwork, a ranked Most Played podium (gold, silver, bronze) showing each game's share of all playtime, a live "Playing now" strip and a Recently Played row.
- Status colours: Playing green, Completed gold, Backlog purple, Dropped red.
- PC game titles now come from the folder when it spells out an abbreviated exe name (OnimushaWotS.exe -> "Onimusha Way of the Sword").

## 2.0.0

This is a full rewrite of MooDeX in Rust with Tauri 2. It replaces v1.3, which was built on C#, WPF and .NET.

### Added
- **Accurate playtime.** Playtime is now the sum of individual play sessions, and you can see each session in a game's history. When a game is started by Steam, Epic or Ubisoft, MooDeX tracks the real game rather than the launcher that opens it.
- **Correct game detection.** A game counts as running only when its full executable path matches. In v1, part of a name was enough, so Steam's overlay or Game Bar could add playtime to the wrong game.
- **Sleep and crash recovery.** If the PC sleeps, the time asleep is not counted. If MooDeX crashes, the open session ends at the last moment the game was known to be running.
- **Safer library storage.** Your library is a SQLite database that survives power cuts. MooDeX also keeps a daily backup for seven days and can export and import your library as JSON.
- **Duplicate suggestions.** MooDeX suggests games that may be duplicates. It never merges anything unless you choose to.
- **v1 import.** MooDeX shows you the import plan before applying anything. It backs up your v1 file first and asks you to confirm each merge.
- **Faster covers.** Covers are cached in memory and on disk as WebP files. At most six downloads run at once, and covers load only as they scroll into view.
- **Discover works offline.** Discover shows cached results immediately and refreshes them in the background, so it works without a connection. Searches are cancelled as you keep typing.
- **Smoother large libraries.** The game grid only draws the cards on screen and updates individual cards in place, so it no longer flickers when the library changes.
- **Diagnostics pane.** Settings shows the version, build, and data and log folders, plus the last 10 warnings or errors. Logs are kept for seven days.

### Security
- **No key in the app.** The RAWG API key is no longer built into the app. Discover uses a proxy that holds the key on the server, or your own key stored in Windows Credential Manager. The v1 key (`3e485ee2...`) must be revoked.

### Changed
- **One game list.** v1 kept separate "games" and "local_games" lists. They are now one list, and "My PC Games" is a filter on it.
- **Ratings use 1-5 stars.** Ratings imported from v1's 10-point scale are converted.
- **Separate data folder.** Data is stored in `%LOCALAPPDATA%\MooDeX\v2`. The v1 files next to it are only read, never changed.
