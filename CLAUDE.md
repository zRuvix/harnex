# Harnex

`backend/` is the engine in Rust, `native/` the app in Rust, drawn by Rune. There is no web page. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

Run `npm run check` and `npm test` before a change is done.

## The app

### Where things go

- A page is a file in `native/src/pages`, or a folder once it has parts. What is around the pages is in `shell/`, what several pages use in `ui/`.
- Pages only draw `State`. What talks to the backend is in `engine/`, what is heard from it in `state/hear.rs`.
- Every page and every state of it that looks different has a scene in `sample/`. After a change, draw it with `--snap` and look at it, with enough text in it to scroll.

### Look

- Sizes go through `p()`, corners through `r()`, text through `words` and `line`, colors through `hex`. Small numbers stay as they are.
- No outlines. What is chosen or in focus lies on another color.
- No scrollbars. Everything still scrolls by wheel, touch and keys.

### Motion

- Springs and ways in and out stand in `ui/motion.rs` (`MOVES`, `QUICK`, `LEAVES`, `rises`, `opens`, `slides`, `turns`). Use them, no times of your own.
- What is chosen moves to the next one with `.matched(..)`. What closes has a way out.
- Motion never holds up a press, and `calm` in the settings turns it off.

### Hints and descriptions

- `.help(..)` gives an element its hint. Keys go at the end in brackets, as in `Find anything (Ctrl K)`.
- What a thing is for does not stand on the page. It goes behind the small sign beside its name, as `about` of a `setting`. How things stand right now, like an error or a version, does show.

### Showing that something takes time

- Harnex itself is getting something: `loading`, or `turning` beside words.
- An agent is at work: `nine`. Do not mix the two.
