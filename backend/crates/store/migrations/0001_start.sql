CREATE TABLE projects (
  id     TEXT PRIMARY KEY,
  name   TEXT NOT NULL,
  path   TEXT NOT NULL,
  about  TEXT NOT NULL DEFAULT '',
  paused INTEGER NOT NULL DEFAULT 0,
  at     INTEGER NOT NULL,
  canvas TEXT NOT NULL DEFAULT '{}'
);

-- Agents and tasks are read and written whole, so each is one document.
CREATE TABLE agents (
  id      TEXT PRIMARY KEY,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  place   INTEGER NOT NULL,
  session TEXT,
  body    TEXT NOT NULL
);
CREATE INDEX agents_project ON agents(project, place);

CREATE TABLE tasks (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  body    TEXT NOT NULL
);
CREATE INDEX tasks_project ON tasks(project);

CREATE TABLE talk (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  at      INTEGER NOT NULL,
  body    TEXT NOT NULL
);
CREATE INDEX talk_project ON talk(project, id);

CREATE TABLE files (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  hash    TEXT NOT NULL,
  body    TEXT NOT NULL
);
CREATE INDEX files_project ON files(project, id);
CREATE INDEX files_hash ON files(hash);

CREATE TABLE logs (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  agent   TEXT NOT NULL,
  at      INTEGER NOT NULL,
  line    TEXT NOT NULL
);
CREATE INDEX logs_agent ON logs(agent, id);

CREATE TABLE usage (
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  agent   TEXT NOT NULL,
  at      INTEGER NOT NULL,
  input   INTEGER NOT NULL,
  output  INTEGER NOT NULL,
  cost    REAL NOT NULL
);
CREATE INDEX usage_agent ON usage(agent, at);

CREATE TABLE facts (
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  key     TEXT NOT NULL,
  text    TEXT NOT NULL,
  by      TEXT NOT NULL,
  at      INTEGER NOT NULL,
  PRIMARY KEY (project, key)
);

-- What agents changed. The lines themselves lie in the project's own copy, see harnex-work.
CREATE TABLE changes (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  body    TEXT NOT NULL
);
CREATE INDEX changes_project ON changes(project);

-- What the person said yes to for good.
CREATE TABLE allowed (
  agent  TEXT NOT NULL,
  right  TEXT NOT NULL,
  at     INTEGER NOT NULL,
  PRIMARY KEY (agent, right)
);

CREATE TABLE settings (
  key  TEXT PRIMARY KEY,
  body TEXT NOT NULL
);
