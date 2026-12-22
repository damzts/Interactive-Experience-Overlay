# Pulse: refactor the overlay and the configuration, and retire the old project

Status: proposal, 2026-12-21. Only `docs/retire-legacy.sh` exists. Work starts when the owner says so.

**What changes for you.** `pulse.toml` shrinks to what you decide: one table for each feature, and no
passes. A mistake in it stops the hub with a clear message that never shows a key. The overlay looks
the same at every canvas size, and you can place Ene and the chat by dragging sources in OBS. The
754 files of the old project leave the branch and stay readable at a tag.

## 1. What we learned

`DESIGN.v2.md` section 2 lists the old project's mistakes in media, trust and tests. This section adds
the overlay and the configuration, and it judges Pulse by the same standard.

### The old project

| | Evidence | Rule |
|---|---|---|
| Right | Config was split from live state, and disk was never read while drawing | Keep |
| Right | Drawing went one way: decide, signal, draw. The overlay got a full snapshot on reconnect | Keep. Pulse has both |
| Right | `LayerErrorBoundary`: one broken widget did not take down the rest | Copy. In Pulse one painter that throws stops every prop after it |
| Right | "The kernel never imports from overlay" | Keep. Nodes say what, the face says where |
| Wrong | 29 database tables and 170 admin files for settings. The two databases on this PC hold 0 automation rules, shows, sequences, config presets and keybinds. The only things clearly made by hand are 1 scene and 1 layout | A setting exists only after someone needed to change it |
| Wrong | `defaults.ts` is the most edited file (82 commits). One feature's settings (`themeDrift`) touch 15 files in 3 packages | A setting has one home, with its default beside it |
| Wrong | Several live copies of the config. Fixes include "`cachedUserConfig` was stale after REST config saves", "wire `config:update` to actually reach ambiance manager" and "eliminate double config broadcast" | The file is read once, at start. No second way to change a setting |
| Wrong | The overlay sent commands back, and only one could connect | Faces only listen, so there can be many |
| Wrong | About 90 transition files, 47 renderers and 21 widgets came before anyone used them | A prop kind needs a stream that uses it |

### Pulse so far

| | Evidence | Rule |
|---|---|---|
| Right | The face has 257 lines and publishes nothing. `reduce` is pure and tested | Keep |
| Right | Closed by default. One node may say each reserved topic | Keep |
| Right | Speech, voice and mic are programs named in the config | Keep |
| Wrong | **Passes are code kept in the user's file.** All 14 passes in the owner's file equal the example. None was ever changed, and each was copied by hand | A built-in node declares its own pass |
| Wrong | **A stale pass fails silently.** With `host.heard` missing from `host-gate`, the hub starts with no warning and voice does nothing. `host.rs` drops the `denied` list that the hub sends | A refused topic stops the hub |
| Wrong | Turning on a feature takes a name in `nodes`, a section and a pass. A `[responder]` section with no entry in `nodes` does nothing and says nothing | One table turns a feature on |
| Wrong | The Twitch pass needs a made-up `key`. It was mistaken for the Twitch stream key | A built-in node needs no key |
| Wrong | **A typo prints the key.** TOML errors quote the line, so a missing quote after `api_key` shows the key in the hub's window | Errors give the line number and field, never the text |
| Wrong | **Four owners for layout:** `chat_wall.rs`, `ambiance.rs`, `lens.rs` and `face.css`. At 720p a long caption covers the last chat lines | The face alone owns places |
| Wrong | Positions are percent but text is pixels. One chat line ends at 47% of a 1440p canvas, 62% at 1080p and 90% at 720p, which is under Ene's picture | All sizes follow the canvas |
| Wrong | Two design files overlap and disagree. `DESIGN.md` still lists `persona.*.speak`, which its own section 10 replaced | One design file |

## 2. Configuration

Three kinds of fact share `pulse.toml` today. Each gets one owner.

| Fact | Owner |
|---|---|
| What a node may say and hear | the node's code |
| What the owner decides, keys included | `pulse.toml` |
| Defaults | the Rust struct of that setting |

The whole file for a typical setup:

```toml
[twitch]
channel = "your_channel"

[persona]                 # host commands, speech and captions
media = "persona"
avatar = { neutral = "ene/Ene_2.webp", excited = "ene/Ene_1.webp" }

[chat]                    # chat on screen
[reader]                  # she reads chat when free
[idle]                    # she talks when it is quiet
[ambiance]
[lens]

[claude]
api_key = ""

[responder]               # costs money
model = "sonnet"
```

Rules:

1. A table turns its feature on. Remove it to turn the feature off. `nodes` goes away.
2. `Node` gets `pass()` in place of `hears()`. It returns what the node says, hears and peeks at. The hub
   builds the passes of its own nodes from it, and the same start-up lint runs on the result.
3. `[[pass]]` stays only for programs outside the hub, which do need a key. Naming a built-in node there
   is an error that says to delete it.
4. A table that needs another names it: `[responder]` without a key stops the hub with "`[responder]`
   needs `api_key` under `[claude]`". Today it logs one line and stays quiet.
5. Keys have the type `Secret`, whose `Debug` prints `***`. They stay in `pulse.toml`, as the owner asked.
6. Changes need a restart, which the overlay already survives.

Rejected:

- **An admin page or a database.** The old one had 170 files for settings that nobody changed.
- **Live reload.** It makes a second copy of the config, which was the old project's most repeated bug.
- **A separate secrets file.** The owner wants one place to paste keys.
- **Keeping optional passes as overrides.** Nobody used them, and they are how passes go stale.

## 3. Overlay

A prop says which **area** it belongs to. The face decides where that area is.

| Area | Holds | Filled by |
|---|---|---|
| `world` | motes, pulses. Always at the back | `ambiance`, `lens` |
| `chat` | lines in a column, newest at the bottom, wrapped | `chat-wall` |
| `persona` | the avatar | `presenter` |
| `caption` | what she is saying | `presenter` |

Rules:

1. `area` is a new optional field of `stage.put`. An unknown area is refused. `x`, `y`, `w` and `h` become
   percent of the area. Only `world` props need them.
2. `chat-wall` sends no coordinates. Each message gets a new id, and the oldest is removed at the limit.
   Reused ids would keep their old place in the column.
3. `face.css` places the four areas, and every size is in `vh`.
4. `/?area=chat` shows one area. Add one Browser Source for each area and arrange them in OBS, which is
   already a good layout editor. The plain address still shows everything.
5. Only a page that shows `persona` plays sound. Otherwise two sources would speak at once.
6. An optional `look.css` beside `pulse.toml` loads after `face.css`, for fonts and colours.
7. A painter that throws loses its own prop, not the others.

Rejected:

- **Scenes and transitions.** OBS has both.
- **Coordinates in `pulse.toml`.** The hub would have to know about layout.
- **OBS's Custom CSS box for looks.** The page's security policy blocked an injected style in Chrome, and
  a look kept in OBS would be outside this folder.
- **A framework or widget system.** 257 lines do the job.

## 4. What leaves with the old project

These exist only there: scenes, transitions and effects, desktop widgets, follow, sub and raid alerts, the
OBS connection, camera and screen sharing, online rooms, shows, automation rules, the admin page and the
desktop app. None is planned for Pulse. If you miss one, alerts are the best first candidate: a new
sense that publishes a fact, and a line for Ene.

Checked before removal:

- Pulse's code uses nothing from the old project. The two persona pictures are identical copies.
- With the old files gone, the checks in section 5, PR 2, pass.
- `ci.yml` and `publish-shared.yml` go too. The second publishes `@ieomlabs/shared`, whose README names two
  other repositories, `ieom-api` and `ieom-front`. Published versions stay, but there would be no new ones.
- Not touched: the other branches on GitHub (`fix/electron-desktop-packaging` has 7 commits that are not in `develop`), the clones in
  `C:\projects\ieom` and `C:\projects\og`, and the old app's data in `%APPDATA%\@ieom`.

## 5. Plan

| PR | Waits for |
|---|---|
| 1 land Pulse on `develop` | the owner |
| 2 retire the old project | 1 and the owner |
| 3 one design file | 2 |
| 4 no keys in errors | 1 |
| 5 configuration | 3, 4 |
| 6 sizes follow the canvas | 1 |
| 7 areas | 5, 6 |
| 8 `look.css` | 7 |

Removal comes before the refactor, so the refactor starts from the smaller repository. Every PR also needs
`fmt`, `clippy`, `cargo test` and `node --test` green. CI cannot run while the GitHub account is locked, so
run them locally. PRs 5, 7 and 8 change what the owner sees and wait for their review.

### PR 1: land Pulse on `develop`

- [ ] Owner approves.
- [ ] Fast-forward `develop` to `pulse/m9`. It has every commit of `develop`, so there is no merge to resolve.
- [ ] Set `base = "develop"` under `[errand]` in the owner's `pulse.toml`.
- [ ] Live: a fresh clone of `develop` builds and serves the overlay.

### PR 2: retire the old project

Files: everything outside `pulse/`, plus `HANDOFF.md`, `DESIGN.v2.md`.

- [ ] Owner approves the list in section 4.
- [ ] Run `bash pulse/docs/retire-legacy.sh`, read the list, then run it with `--apply`.
- [ ] Remove the lines about the old project from `HANDOFF.md`. Point `DESIGN.v2.md` section 2 at the tag.
- [ ] Delete the script. Push the branch and the tag `legacy-final`.
- [ ] Live: the hub runs from the owner's folder with their `pulse.toml`, `cache/` and `whisper/` untouched.
- [ ] Size: 754 files fewer.

### PR 3: one design file

Files: `DESIGN.md`, `DESIGN.v2.md`, `PLAN.md`, `HANDOFF.md`, `docs/ASSUMPTIONS.md`, `design_drift.rs`.

- [ ] Merge the two designs into `DESIGN.md`. Delete `DESIGN.v2.md` and the finished `PLAN.md`.
- [ ] Unit: the drift test reads the merged file and still fails on a wrong tag.

### PR 4: no keys in errors

Files: `core/src/config.rs`, `hub/src/main.rs`.

- [ ] Unit: for a missing quote and for a misspelled field, the error has the line number and not the value.
- [ ] Unit: `{:?}` of the whole config contains no key or token.
- [ ] Live: start the hub on a broken file that holds a fake key. The window does not show it.

### PR 5: configuration

Files: `link/src/node.rs`, every node, `core/src/config.rs`, `core/src/lint.rs`, `hub/src/host.rs`,
`hub/src/main.rs`, `pulse.example.toml`, `README.md`, `docs/CHECKS.md`, `design_drift.rs`.

- [ ] First record what each pass grants today. After the change, the built-in passes must be equal to it.
- [ ] Move passes into the nodes, then replace `nodes` with tables. Delete the old form in the same PR.
- [ ] Unit: a denied topic, an unknown table, a missing `api_key` and a `[[pass]]` for a built-in node each
      stop the hub and name the fix.
- [ ] Unit: the drift test compares `Publishes` and `Subscribes` in `DESIGN.md` with the code.
- [ ] Back up the owner's `pulse.toml`, convert it, and check that the same nodes start.
- [ ] Live: from a clean clone, `[twitch]`, `[persona]` and `[chat]` alone put chat on the overlay.
- [ ] Size: `pulse.example.toml` is 80 lines or fewer (157 today).

### PR 6: sizes follow the canvas

Files: `face/face.css`, `face/kinds/*.js`.

- [ ] Replace `px` sizes with `vh`. A prototype gave the same percentages at 720p, 1080p and 1440p.
- [ ] Live: replay one recording at the three sizes. Every edge is within 1% of the canvas.

### PR 7: areas

Files: `wire/src/stage.rs`, `core/src/stage.rs`, `fixtures/*`, `face/*`, `chat_wall.rs`, `presenter.rs`,
`world/src/*`.

- [ ] Add `area`, move all four producers to it, and delete their coordinates in the same PR.
- [ ] Unit: golden frames carry `area`. A painter that throws leaves the other props on screen.
- [ ] Live: with eight long messages and a three-line caption, no chat line overlaps the caption at 720p.
- [ ] Live: two pages, `?area=chat` and `?area=persona`, split the picture, and one of them has sound.
- [ ] Size: the face stays under its limit of 1,000 lines.
- [ ] Owner: check it in OBS.

### PR 8: `look.css`

Files: `hub/src/gate.rs`, `hub/src/main.rs`, `face/index.html`, `README.md`.

- [ ] Unit: with no file the page gets an empty stylesheet. A path outside the folder is refused.
- [ ] Live: change a colour, refresh the source, and see it.
- [ ] Skip this PR if PR 7 already gives you the look you want.

## 6. Not proven yet

- The column of chat lines and `?area=` are designed, not prototyped.
- The Custom CSS result comes from Chrome with an injected style, not from OBS itself.
- Nothing has run on Linux. The two-hour stream in `docs/CHECKS.md` is still open. It does not block
  PR 2, because the old project is not a fallback that Pulse uses.
