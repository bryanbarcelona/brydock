# brydock

BryDock is the launcher and hub of BryGroup: a storefront for its divisions.

## Run locally

    npx wrangler dev                             # the download site
    uv run python -m http.server -d public 8788  # the store, in a browser

## Add or update content

Edit `public/catalog.json`: `brands` are the divisions (navigation and shelves),
`titles` are what they offer. A title with `"url": null` shows as "Coming soon".
Artwork is optional and lives in `public/img/covers/`: `cover` is the vertical
image for the tile (ideally 3:4), `banner` the 16:9 image for the featured slot.
Without a banner the cover is shown there; without either, the drawn art is used. `action` replaces the "Coming soon"
button label, and `""` removes the button.

The installed app fetches `/catalog.json` from the download site when it starts,
so a new or changed title needs no new BryDock, only:

```powershell
uv run python scripts/site_files.py
npx wrangler deploy
```

The first copies the catalogue and every image it names into `site/`. Offline,
BryDock uses the last copy it fetched, and has none before it was first online. Pictures come from
the site too; the copies a build carries are used only when it cannot be reached.
A new division's look, or a new way of installing, still needs a new BryDock.
A fetched catalogue may only install releases from `bryanbarcelona` repositories
and link to `https` addresses.

To test a build against a local site, set `BRYDOCK_SITE` (for example
`http://127.0.0.1:8790`) while compiling.

## Brands

| Lockup (`brand/logos/`) | Name | Role |
|---|---|---|
| `brygroup-holding.svg` | BryGroup | parent holding company |
| `brydock-launcher.svg` | BryDock | launcher and hub (this app) |
| `brypulse-game-studios.svg` | BryPulse | games |
| `brybytes-software.svg` | BryBytes | software |
| `brycast-streaming.svg` | BryCast+ | streaming; a later music service stays under BryCast |
| `bryvory-pictures.svg` | BryVory | film |
| `brypy-python-packages.svg` | BryPy | Python packages |

`brand/` holds the master artwork and is self-contained, so it can move to a
shared asset location later. The site uses symbols extracted from the lockups
(`uv run python brand/build_marks.py` writes `public/img/marks/`) and sets the
wordmarks as live text, because the lockups' `<text>` depends on installed fonts.

## Design

A quiet, dark launcher layout: neutral greys and white actions, one header for
the brand, search and window buttons, and slow ambient light tinted by the
division in view. Movement also comes from the cover art (`public/art.js`, one motif per division), the featured
carousel and the tilting tiles. Reduced-motion settings stop the movement.

## Intro

`public/intro.js` is a Three.js scene of the BryDock mark that plays once per
browser session, as a loading screen: in the app it waits for the update check.
It cannot be skipped. `?intro` plays it again, and `?debug` adds Skip, Escape
and "Replay intro". Three.js and the
Inter font load from jsDelivr, so both need a network connection.

## Product pages

`#title/<name>` shows a title's own page. It uses the optional catalogue fields
`price`, `about` (paragraphs), `features` (list) and `screenshots`
(`src`, `caption`; files in `public/img/shots`).

Python packages use `install` (`label` and `command`, each a bar that copies
itself), optionally `skill` (`note` and `commands`), `links` (opened in
the browser) and `"featured": false` to stay out of the banner.

## Launcher

`src-tauri/` wraps the same `public/` pages in a Windows app with its own title
bar that can install, update, start and uninstall titles. Build it and its
installer from PowerShell (the resource compiler fails under Git Bash):

```powershell
uvx --from commitizen cz bump
uv run python scripts/build.py
gh release create (git describe --tags --abbrev=0) dist/BryDock-setup.exe dist/latest.json --generate-notes
```

The first tags the next version, the second builds the signed installer and
`latest.json` into `dist/` with that version, and the third publishes both (push
the commit and tag first). `--generate-notes` lists what changed.

### Self-update

BryDock reads `latest.json` from the newest GitHub release at start and every
three hours. The gear in the header opens Settings (`#settings`), which has the
update button, the "Update automatically" switch and the uninstall option; a dot
on the gear marks a waiting update. Releases are signed with the key in
`~/.tauri/brydock.key` (no password, not in git). **Back it up:** installed
copies only accept updates signed with it.

### Installing apps

A title is installable when `catalog.json` gives it
`"app": { "repo": "owner/name", "product": "Name" }`. The repository must be
public, and its latest release needs a `*_x64-setup.exe` asset: an NSIS
installer that installs per user, as Tauri builds them. BryDock downloads it,
checks GitHub's SHA-256 digest and runs it with `/S`; uninstalling runs the
app's `uninstall.exe /S`, then removes its `data` folders. `product` is the name
Windows lists it under.

`cargo test -- --ignored` (in `src-tauri/`) downloads the real release and
checks it.

Before handing the launcher to anyone: it still loads Three.js and Inter from
jsDelivr (bundle both).

### Installing games

Games too large for an installer come from R2 in pieces. A catalogue entry names
the manifest, the name Windows lists, the game's folders in local app data and
which files in them are saves (at most one `*` per pattern):

```json
"game": {
  "manifest": "https://downloads.bryanbarcelona.com/protocol-halcyon/manifest.json",
  "product": "Protocol Halcyon",
  "data": ["ProtocolHalcyon"],
  "saves": []
}
```

Cut a build into pieces, then upload what the bucket (`brydock-games`) lacks:

```powershell
uv run --with fastcdc python scripts/pack_game.py BUILD.zip protocol-halcyon D:/Coding/axiom/protocol-halcyon
uv run --with boto3 python scripts/upload_game.py protocol-halcyon --prune
```

The upload reads its key from `~/.brydock-r2.txt` (`access_key_id=`,
`secret_access_key=`, `endpoint=`), never kept in the repository.

- A piece is named by its checksum, so an update downloads only what changed, and
  an interrupted download resumes.
- The game goes to `%LOCALAPPDATA%\Programs\<product>` and carries its own
  uninstaller (a copy of BryDock), so Windows' Settings can remove it too.
- Uninstalling removes the game, its shortcuts, its Windows entry and its `data`
  folders. "Keep save games" spares only the files listed in `saves`.
- The Visual C++ runtime in the build is run if the PC lacks it, and never removed.
- Only `downloads.bryanbarcelona.com` is accepted. Test builds set
  `BRYDOCK_GAMES` (and `BRYDOCK_SITE`) while compiling.

### Sizes

Inside BryDock, sizes are not typed by hand. An app's download is the size of the setup file on its latest GitHub release. A game's download and installed sizes are added up from its manifest. `size` in `catalog.json` only stands in until those are known.

The version shown is the newest release's, and it sets the label: below 1.0 reads **Beta**, from 1.0 there is none.

## Data and removal

BryDock keeps its data in `%LOCALAPPDATA%\BryGroup\BryDock`, and uninstalling it
removes that folder (`src-tauri/hooks.nsh`). Uninstalling a title removes its
`data` folders too, unless the player chooses to keep saves or settings.

## Windows, macOS and Linux

`.github/workflows/build.yml` tests BryDock on all three and builds the Mac and
Linux downloads on GitHub. It never holds the update key, so those builds are
unsigned for updates until signed on the release PC: after pushing the tag and
creating the release with the Windows files, run
`uv run python scripts/add_platforms.py`.

- What differs when installing an app is in `src-tauri/src/system/`. A release
  is offered on a system if it carries `_x64-setup.exe`, a `.dmg` or an
  `.AppImage`; name images with `universal`, or `aarch64` / `x64` on macOS and
  `amd64` on Linux.
- Games install on Windows only. The catalogue's `game.systems` defaults to that.
- The Mac build has no Apple Developer signature, so macOS asks before first
  opening it (System Settings, Privacy & Security, Open Anyway).

## Download site

`site/` is the public website and the only thing `wrangler.jsonc` deploys: one
page linking to the newest installer on GitHub, plus the catalogue and art the
app fetches. `public/` is the launcher's interface. `site/img/launcher.jpg` is a
screenshot of the launcher and is replaced by hand when the look changes.
