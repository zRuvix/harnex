# The app

React and TypeScript, built with Vite. The backend serves what is in `dist`.

```sh
npm ci
npm run build    # for the backend
npm run dev      # with changes shown at once, see ../docs/DEVELOPMENT.md
npm run sample   # one HTML file with a made-up project, for showing it to somebody
```

- `src/store.ts` holds everything that is on the screen.
- `src/story.ts` is what agents do and what you tell them. `src/live` sends it to Harnex, `src/sample` plays it out.
- `src/live/sync.ts` sends what you change. `src/live/hear.ts` takes in what happens.
- `src/canvas/board.ts` draws the dots, the wires and what moves along them.

The icons are from [Reicon](https://reicon.dev), the logos from [@lobehub/icons](https://github.com/lobehub/lobe-icons), the letters are Onest and Geist Mono.
