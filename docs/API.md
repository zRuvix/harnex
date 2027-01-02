# The API

All of it is under `/api`, on this computer only. `harnex` without a window (`cargo run -p harnex-server` in `backend/`) shows the address and the key when it starts. Send it as `Authorization: Bearer <key>`. Bodies and answers are JSON. An error is `{"error": "a sentence for the person"}`. All times are milliseconds since 1970.

## Harnex

| | |
| --- | --- |
| `GET /hello` | version, agents it knows, whether there is a browser, and all projects |
| `GET /folders?path=` | whether a folder is there: its whole `path`, the one it is in as `up`, and `home` |
| `GET /folders/near` | projects it finds on this computer, the last used first |
| `POST /folders/choose` | `from`. Opens the system's own window to choose a folder, and answers with `path` when it is closed. `null` when nothing was chosen |
| `POST /folders/show` | `path`. Shows the folder in Explorer, Finder or what the system has |
| `PUT /settings` | `zone` in minutes from Greenwich, `stopAtLimit`, `updates`, `keepAll` (what agents change is kept without asking), `inFolder` (new agents work right in the folder), `mainApp`, `atOnce`, `browserWindow`, `folded` (projects whose chats are put away in the list), `sizes` (how wide the side panels are and how high the terminals, by name), `tell` with `outside`, `ask`, `done`, `change`, `discord` with `on` and `project` (whether Discord shows its name), `sounds` with `on`, `volume`, `style`, `away`, `each` |
| `GET /update` | whether there is a newer Harnex: `latest`, `notes`, `page`, `can` (whether it can replace itself), `step` (`rest`, `loading`, `ready`, `starting`) and `part`. Asks GitHub at most every six hours, and not at all without the setting `updates` |
| `POST /update/look` | asks GitHub now |
| `POST /update/load` | gets the installer and checks it |
| `POST /update/start` | ends Harnex, installs it and opens Harnex again |
| `PUT /here` | `doing`, `project`, `agent`: where the person is in the app. Only used for Discord |
| `GET /harnesses` | the programs with their settings, the providers it knows, the shared one, and `endpoints`. Keys are never in it |
| `PUT /harnesses/{app}` | any of `program`, `args`, `env`, `knobs`, `options`, `helpers`, `shared`, `off`. While it is `off` nothing starts it, and its agents keep what they have to do |
| `POST /harnesses/{app}/look` | asks it for its version and who is signed in, and looks whether there is a newer one |
| `POST /harnesses/{app}/update` | gets the newest version of this one program. Not while one of its agents is at work |
| `POST /harnesses/{app}/limits` | asks it how much of the plan is used, and when it starts again. At most once a minute. Claude Code, Codex, Grok and Antigravity can say |
| `POST /harnesses/{app}/account` | `name`. Adds an account. It gets an id like `codex-1f03`, which goes wherever `{app}` does |
| `PUT /harnesses/{app}/account` | `name`. Gives the account another name |
| `DELETE /harnesses/{app}` | takes an added account out, with its sign-in. Not while an agent uses it |
| `POST /harnesses/{app}/warm` | starts it ahead of a new chat. Without one it ends after four minutes |
| `POST /harnesses/{app}/check` | starts it once and says whether it is ready, and what can be chosen |
| `POST /harnesses/{app}/terminal` | `install`. Opens a terminal in Harnex with the command in it |
| `GET /terminals` | all that are open, and the shells of this computer |
| `POST /terminals` | `project`, `agent` for the copy it works in, `shell`, `cols`, `rows` |
| `DELETE /terminals/{id}` | closes it, with everything that runs in it |
| `GET /servers` | the servers of the person |
| `POST /servers` | adds one: `host`, and when needed `name`, `user`, `port`, `key` (a file), `folder`. Answers with all of them |
| `PUT /servers/{id}`, `DELETE /servers/{id}` | changes it or takes it out, and answers with all of them |
| `POST /servers/check` | looks whether one lets Harnex in: `ok`, `system`, `cores`, `has`, or `why` and `fix` (`know` or `key`) |
| `POST /servers/{id}/terminal` | a terminal on it. With `{"key": true}` it puts your key there |
| `PUT /provider` | `id`, `model`, `key`, and for one of your own `name` and `doors`. `null` takes it out |
| `POST /endpoints` | `name`, `format` (`chat`, `responses`, `anthropic`, `google`), `url`, `key`, and `models` with `id`, `name`, `context`, `output`. Adds one for HarneX Agent and gives back all of them, each with `hasKey` instead of its key |
| `PUT /endpoints/{id}` | the same. Without a `key` it keeps the one it has, unless `url` or `format` is another |
| `DELETE /endpoints/{id}` | takes it out |
| `POST /endpoints/models` | `format`, `url`, `key`, or the `id` of a saved one to use its key. Which models are there |
| `GET /projects` | every project in short, without opening it |
| `POST /projects` | `path`, and optionally `name`, `about`, `agents`, `canvas` |

## One project: `/projects/{id}`

| | |
| --- | --- |
| `GET /` | everything in it. Opens it, so its agents go on |
| `DELETE /` | takes it off the list. The folder stays |
| `POST /pause` | `paused` |
| `PUT /canvas` | `nodes`, `wires` |
| `POST /agents` | `id`, `name`, `app`, and optionally `title`, `rules`, `may`, `options`, `most`, `icon`, `color`, `server` (its id), `race` (the same word for all that try the same), `here` (right in the folder of the project, not in a copy) |
| `GET /old` | chats with Claude Code and Codex in this folder that are not here yet: `app`, `id`, `title`, `at` |
| `POST /old` | `chat` (its `id`) and `agent` (as for `POST /agents`). Lets it go on in here, right in the folder |
| `PATCH /agents/{id}`, `DELETE /agents/{id}` | any of these, and `held` to pause it. Of `options` only those that are given change, and `null` makes one what is usual again |
| `POST /agents/{id}/stop` | ends what it is doing |
| `POST /agents/{id}/fresh` | ends what it is doing and begins a new conversation in the same chat. What it changed stays, and it is told what was said last |
| `POST /agents/{id}/warm` | starts its program now, because the person is about to write to it |
| `POST /agents/{id}/bring` | `from`. Gives it what another one has changed so far |
| `POST /tasks` | `title`, and optionally `owner`, `note`, `steps`, `files`, `first` |
| `PATCH /tasks/{id}`, `DELETE /tasks/{id}` | `owner: null` takes it back |
| `POST /tasks/{id}/give`, `POST /tasks/{id}/done` | `to` |
| `POST /tell` | `to`, `text`, `files` |
| `POST /asks/{id}` | `"yes"`, `"always"`, `"no"` or `{"words": "…"}` |
| `GET /changes` | what waits for a review, with its lines |
| `POST /changes/{id}` | `{"do":"keep","undo":["part"]}` (with `"best": true` what others in the same race have open is dropped), `{"do":"back","text":"…"}` or `{"do":"drop"}`. For one that was kept `{"do":"undo"}`, and `{"do":"again"}` to put it back in |
| `POST /changes/{id}/look` | `app` and `options`: that program reads it. `looking` says that it does, `look` what it thought |
| `GET /changes/{id}` | the lines of a change that was kept or undone, to read them again |
| `GET /tree` | `{"files":[{"path","size"}],"more"}`: every file of the project, without what tools install or build. `more` when there are over 20 000 |
| `GET /tree/file?path=&by=` | one of these files. With `by` the one in the copy of that agent comes first. Pictures, films and sounds come as what they are and answer to `Range`, everything else as plain text or bytes |
| `GET /git` | the branch, what is not committed, what is not pushed, and which kept changes are in it |
| `GET /git/file?path=` | what is different in one file since the last commit |
| `POST /git/commit` | `message`, `files`, `branch` for a new one. Only these files get in |
| `POST /git/words` | `agent`, `files`. The agent writes the message, and nothing is committed yet |
| `POST /git/push` | the branch, never by force |
| `GET /git/pull`, `POST /git/pull` | the pull request with its checks and comments. `title`, `body`, `draft` open one |
| `POST /git/pull/fix` | `to`. Gives the failed checks and the comments to an agent |
| `POST /files?name=` | the file itself as the body, 32 MB at the most |
| `GET /files/{id}`, `DELETE /files/{id}` | |
| `POST /files/{id}/give` | `to`, `text` |
| `PUT /facts` | `key`, `text`. An empty text takes it out |
| `GET /usage?every=&steps=&until=` | tokens of each agent, in even steps |
| `GET /tabs` | open pages. Each has an `id` like `ann:2`, and `front` for the one its agent uses |
| `POST /tabs/{tab}` | the id of a tab, or an agent for the one it uses. `{"do":"open"}`, `{"do":"new"}` for one more, `{"do":"go","url":"…"}`, or `do` with `"back"`, `"forward"`, `"reload"`, `"take"`, `"give"` |
| `DELETE /tabs/{tab}` | closes the page, or all pages of an agent |

## Live

`/events` is a WebSocket. Each message is a list of what happened within 16 milliseconds. Each entry is `{"seq", "project", "type", "data"}` with one of these types: `project`, `projectGone`, `agent`, `agentGone`, `mood`, `turn`, `log`, `words`, `plan`, `helper`, `task`, `taskGone`, `talk`, `file`, `fileGone`, `canvas`, `fact`, `changes`, `usage`, `seen`, `tabs`, `terminals`, `alert`, `trouble`. `{"type":"again"}` means that some were missed: ask for the project once more.

`/terminals/{id}/live` is a WebSocket with what a terminal says, as bytes. First comes a text, `first` or `again`, and then what was said before. After `again` nothing may answer to those bytes: the programs in it have their answers already. `over` is the end. What is typed goes back as bytes, and `{"cols", "rows"}` as a text.

`/live/{tab}` is a WebSocket with the page as JPEG pictures, 1280 by 800. While the person has the mouse, these can be sent back:

```json
{"do": "move", "x": 10, "y": 20, "held": 1}
{"do": "down", "x": 10, "y": 20, "button": 0, "count": 1}
{"do": "up", "x": 10, "y": 20, "button": 0, "count": 1}
{"do": "wheel", "x": 10, "y": 20, "dx": 0, "dy": 120}
{"do": "text", "text": "hello"}
{"do": "key", "key": "Shift+Tab"}
{"do": "held", "key": "w", "down": true}
```

`button` is 0 for left, 1 for right and 2 for the middle. `held` counts the buttons that are down like a page does.

## For agents

`POST /mcp` speaks the Model Context Protocol. Each agent gets a key of its own at every start, and it opens nothing but its tools.
