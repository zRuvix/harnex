# The API

All of it is under `/api`, on this computer only. The app sends a cookie that it gets from the address Harnex opens. A program can send `Authorization: Bearer <key>` instead. Bodies and answers are JSON. An error is `{"error": "a sentence for the person"}`. All times are milliseconds since 1970.

## Harnex

| | |
| --- | --- |
| `GET /hello` | version, agents it knows, whether there is a browser, and all projects |
| `GET /folders?path=` | folders in a folder, to choose a project |
| `PUT /settings` | `zone` in minutes from Greenwich, `stopAtLimit`, `mainApp`, `atOnce`, `browserWindow` |
| `GET /harnesses` | the programs with their settings, the providers it knows, and the shared one. Keys are never in it |
| `PUT /harnesses/{app}` | any of `program`, `args`, `env`, `knobs`, `options`, `helpers`, `shared` |
| `POST /harnesses/{app}/check` | starts it once and says whether it is ready, and what can be chosen |
| `POST /harnesses/{app}/terminal` | `install`. Opens a terminal with the command in it |
| `PUT /provider` | `id`, `model`, `key`, and for one of your own `name` and `doors`. `null` takes it out |
| `GET /projects` | every project in short, without opening it |
| `POST /projects` | `path`, and optionally `name`, `about`, `agents`, `canvas` |

## One project: `/projects/{id}`

| | |
| --- | --- |
| `GET /` | everything in it. Opens it, so its agents go on |
| `DELETE /` | takes it off the list. The folder stays |
| `POST /pause` | `paused` |
| `PUT /canvas` | `nodes`, `wires` |
| `POST /agents` | `id`, `name`, `app`, and optionally `title`, `rules`, `may`, `options`, `most`, `icon`, `color` |
| `PATCH /agents/{id}`, `DELETE /agents/{id}` | any of these, and `held` to pause it |
| `POST /agents/{id}/stop` | ends what it is doing |
| `POST /agents/{id}/bring` | `from`. Gives it what another one has changed so far |
| `POST /tasks` | `title`, and optionally `owner`, `note`, `steps`, `files`, `first` |
| `PATCH /tasks/{id}`, `DELETE /tasks/{id}` | `owner: null` takes it back |
| `POST /tasks/{id}/give`, `POST /tasks/{id}/done` | `to` |
| `POST /tell` | `to`, `text`, `files` |
| `POST /asks/{id}` | `"yes"`, `"always"`, `"no"` or `{"words": "…"}` |
| `GET /changes` | what waits for a review, with its lines |
| `POST /changes/{id}` | `{"do":"keep","undo":["part"]}`, `{"do":"back","text":"…"}` or `{"do":"drop"}` |
| `POST /files?name=` | the file itself as the body, 32 MB at the most |
| `GET /files/{id}`, `DELETE /files/{id}` | |
| `POST /files/{id}/give` | `to`, `text` |
| `PUT /facts` | `key`, `text`. An empty text takes it out |
| `GET /usage?every=&steps=&until=` | tokens of each agent, in even steps |
| `GET /tabs` | open pages |
| `POST /tabs/{agent}` | `{"do":"open"}`, `{"do":"go","url":"…"}`, or `do` with `"back"`, `"forward"`, `"reload"`, `"take"`, `"give"` |
| `DELETE /tabs/{agent}` | closes the page |

## Live

`/events` is a WebSocket. Each message is a list of what happened within 16 milliseconds. Each entry is `{"seq", "project", "type", "data"}` with one of these types: `project`, `projectGone`, `agent`, `agentGone`, `mood`, `turn`, `log`, `words`, `plan`, `helper`, `task`, `taskGone`, `talk`, `file`, `fileGone`, `canvas`, `fact`, `changes`, `usage`, `tabs`, `trouble`. `{"type":"again"}` means that some were missed: ask for the project once more.

`/live/{agent}` is a WebSocket with the agent's page as JPEG pictures, 1280 by 800. While the person has the mouse, these can be sent back:

```json
{"do": "move", "x": 10, "y": 20}
{"do": "down", "x": 10, "y": 20}
{"do": "up", "x": 10, "y": 20}
{"do": "wheel", "x": 10, "y": 20, "dx": 0, "dy": 120}
{"do": "text", "text": "hello"}
{"do": "key", "key": "Shift+Tab"}
```

## For agents

`POST /mcp` speaks the Model Context Protocol. Each agent gets a key of its own at every start, and it opens nothing but its tools.
