# Harnex

`backend/` is the server in Rust, `frontend/` the app in React, `desktop/` the window around it. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

Run `npm run check` and `npm test` before a change is done.

## Frontend

### No scrollbars, anywhere

The app never shows a scrollbar. Everything still scrolls by wheel, touch and keys.

- One rule near the top of `frontend/src/styles/app.css` hides them all, for every element there is and every one added later. Do not remove or weaken it.
- Do not write `scrollbar-width`, `scrollbar-color`, `scrollbar-gutter` or `::-webkit-scrollbar` anywhere else. A new box that scrolls only needs its `overflow`.
- Page CSS does not reach into an `<iframe>` or a shadow root. If you add one that scrolls, put the same rule inside it.
- A library that draws its own bar out of elements, as xterm does, needs that element hidden too. See `.drawer-screen .scrollbar` in `terms.css`.
- After a change to the interface, look at it with enough text in it to scroll, text fields included. This should print only `app.css` and the one line in `terms.css`:

  ```
  grep -rn "scrollbar" frontend/src
  ```

### Tooltips

- Give an element a `title`. `frontend/src/parts/Tips.tsx` shows it in our own bubble, for everything there is and everything added later. Do not build another tooltip and do not add a library for it.
- Keys go at the end in brackets, as in `Find anything (Ctrl K)`. They are shown apart from the words.
- The edges between panels (`Edge.tsx`, `.drawer-edge`) show no line under the mouse, only a grey one for the keyboard.

### Descriptions

- What a thing is for does not stand on the page. Put it in `Info` from `frontend/src/parts/Ui.tsx`, beside its name: a small sign that opens the words when it is pressed. `about` of a `Row` does this.
- How things stand right now, like an error or a version, does show: `says` of a `Row`.

### Showing that something takes time

- Harnex itself is getting something: `Loading` for an empty place, `Logo` beside words, both in `frontend/src/parts/Loading.tsx`.
- An agent is at work: `Nine`. Do not mix the two.
- `frontend/public/loading.svg` is made by `node scripts/loading.mjs` (in `frontend/`) out of `desktop/icons/icon-animated.svg`. Do not edit it by hand.
