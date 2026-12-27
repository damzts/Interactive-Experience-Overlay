# Views

## Arrange them

Open `http://127.0.0.1:7777/edit` in your browser while Pulse runs. Each change is saved in `world.toml` and is on screen at once, also in OBS.

- **Add:** click a component at the left. Point at one to see it first.
- **Move and resize** with the mouse. A box stops at the edges and in the middle of the canvas and of the others. Hold `Alt` to stop that, and `Shift` to change whether a corner keeps the shape.
- **Keys:** the arrows move by a pixel, with `Shift` by ten. `Delete` removes, and `Ctrl+Z` undoes.
- **Another shape:** `New view` makes one, empty or as a copy. Its settings have the address for OBS.
- **Show me** plays made-up events, and only in the editor. The picture behind it is only there too, and stays on your PC.

Your comments in the file stay, and what you wrote by hand is kept in `world.toml.bak`. Only a browser on this PC can save.

## In the file

A **view** is one canvas: which components are on it, where, and how large. Have as many as you like, such as one for each shape of your stream. `world.toml` has them all:

```toml
[views.wide]
canvas = [1920, 1080]
chat = { x = 4, y = 8, width = 56, height = 66 }
persona = { x = 76, y = 42, width = 24, height = 58 }

[views.phone]
canvas = [1080, 1920]
chat = { x = 4, y = 12, width = 92, height = 42, text = 1.4 }
```

- **In OBS,** each view is one Browser Source with the size of its canvas. The first is at `http://127.0.0.1:7777`, and `phone` at `http://127.0.0.1:7777/?view=phone`.
- **A component is on** in each view that has a line for it. A later line is in front.
- **Places and sizes** are in percent of the canvas. Without them, a component is in the middle, in its own size.
- **In a larger box** a component is larger, with all that is in it. Chat, the caption, `now-card`, `ticker` and `street` keep the size of their letters and have room for more. `text` makes letters larger or smaller.
- **A saved change** is on screen at once, also in OBS. Only the views and the theme are. For the rest of the file, restart the hub. If the file has a mistake, the screen stays as it is, and the hub's window says why.
- **Voices** come only from the first view, so that you do not hear them twice. `sound = true` or `false` in a view changes that.

There is no `world.toml` at first. Then `world.example.toml` counts. The editor writes your own, or copy it to `world.toml`.
