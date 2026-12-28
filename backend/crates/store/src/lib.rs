//! Everything Harnex remembers: one SQLite file, and a shelf of files beside it.
//!
//! The calls are short and block, so they run where they are called. One lock guards the
//! connection: Harnex has one person, not a thousand.

mod shelf;

pub use shelf::{Kept, Shelf};

use harnex_core::{Agent, Canvas, ChangeSet, Fact, File, Line, Project, Right, Talk, Task, Usage, now};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, path::Path, sync::Mutex};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The database said: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Something in the database cannot be read: {0}")]
    Format(#[from] serde_json::Error),
    #[error("{0}")]
    Disk(#[from] std::io::Error),
    #[error("Files can be at most {} MB", harnex_core::rules::MOST_BYTES / 1024 / 1024)]
    TooLarge,
}
pub type Result<T> = std::result::Result<T, Error>;

/// Each is run once, in this order. Never change one that was released: add another.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_start.sql"), include_str!("../migrations/0002_said.sql")];
const LOG_LINES: usize = 200;

pub struct Store {
    db: Mutex<Connection>,
    pub shelf: Shelf,
}

impl Store {
    pub fn open(folder: &Path) -> Result<Self> {
        std::fs::create_dir_all(folder)?;
        let db = Connection::open(folder.join("harnex.db"))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 4000;")?;
        let version: usize = db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
            db.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", i + 1))?;
        }
        Ok(Self { db: Mutex::new(db), shelf: Shelf::open(folder.join("shelf"))? })
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn all<T: DeserializeOwned>(&self, sql: &str, project: &str) -> Result<Vec<T>> {
        let db = self.db();
        let mut query = db.prepare_cached(sql)?;
        let rows = query.query_map([project], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }

    // Projects ------------------------------------------------------------------

    pub fn projects(&self) -> Result<Vec<Project>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT id, name, path, about, paused, at FROM projects ORDER BY at DESC")?;
        let rows = query.query_map([], |row| Ok(Project { id: row.get(0)?, name: row.get(1)?, path: row.get(2)?, about: row.get(3)?, paused: row.get(4)?, when: row.get(5)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn save_project(&self, project: &Project) -> Result<()> {
        self.db().execute(
            "INSERT INTO projects (id, name, path, about, paused, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = ?2, path = ?3, about = ?4, paused = ?5, at = ?6",
            params![project.id, project.name, project.path, project.about, project.paused, project.when],
        )?;
        Ok(())
    }

    /// Takes it off the list with all that was said in it. The folder itself is not touched.
    pub fn drop_project(&self, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM allowed WHERE agent IN (SELECT id FROM agents WHERE project = ?1)", [id])?;
        self.db().execute("DELETE FROM projects WHERE id = ?1", [id])?;
        self.sweep()
    }

    pub fn canvas(&self, project: &str) -> Result<Canvas> {
        let body: Option<String> = self.db().query_row("SELECT canvas FROM projects WHERE id = ?1", [project], |row| row.get(0)).optional()?;
        Ok(body.map(|body| serde_json::from_str(&body)).transpose()?.unwrap_or_default())
    }

    pub fn save_canvas(&self, project: &str, canvas: &Canvas) -> Result<()> {
        self.db().execute("UPDATE projects SET canvas = ?2 WHERE id = ?1", params![project, serde_json::to_string(canvas)?])?;
        Ok(())
    }

    // Agents --------------------------------------------------------------------

    pub fn agents(&self, project: &str) -> Result<Vec<Agent>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT body, session FROM agents WHERE project = ?1 ORDER BY place")?;
        let rows = query.query_map([project], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)))?;
        rows.map(|row| {
            let (body, session) = row?;
            let mut agent: Agent = serde_json::from_str(&body)?;
            agent.session = session;
            Ok(agent)
        })
        .collect()
    }

    pub fn save_agent(&self, project: &str, agent: &Agent) -> Result<()> {
        self.db().execute(
            "INSERT INTO agents (id, project, place, session, body) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO UPDATE SET session = ?4, body = ?5",
            params![agent.id, project, now(), agent.session, serde_json::to_string(agent)?],
        )?;
        Ok(())
    }

    pub fn drop_agent(&self, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM agents WHERE id = ?1", [id])?;
        self.db().execute("DELETE FROM allowed WHERE agent = ?1", [id])?;
        Ok(())
    }

    /// What this agent may do because the person once said "always".
    pub fn allowed(&self, agent: &str) -> Result<Vec<Right>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT right FROM allowed WHERE agent = ?1")?;
        let rows = query.query_map([agent], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_value(serde_json::Value::String(row?))?)).collect()
    }

    pub fn allow(&self, agent: &str, right: Right) -> Result<()> {
        let right = serde_json::to_value(right)?;
        self.db().execute("INSERT OR REPLACE INTO allowed (agent, right, at) VALUES (?1, ?2, ?3)", params![agent, right.as_str(), now()])?;
        Ok(())
    }

    pub fn forbid_again(&self, agent: &str) -> Result<()> {
        self.db().execute("DELETE FROM allowed WHERE agent = ?1", [agent])?;
        Ok(())
    }

    // Tasks ---------------------------------------------------------------------

    pub fn tasks(&self, project: &str) -> Result<Vec<Task>> {
        self.all("SELECT body FROM tasks WHERE project = ?1 ORDER BY id", project)
    }

    /// Saves it. One without a number gets the next one.
    pub fn save_task(&self, project: &str, task: &mut Task) -> Result<()> {
        self.save_numbered("tasks", project, task, |task| &mut task.id)
    }

    pub fn drop_task(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }

    fn save_numbered<T: Serialize>(&self, table: &str, project: &str, what: &mut T, id: impl Fn(&mut T) -> &mut i64) -> Result<()> {
        let mut db = self.db();
        let at = db.transaction()?;
        if *id(what) == 0 {
            at.execute(&format!("INSERT INTO {table} (project, body) VALUES (?1, '')"), [project])?;
            *id(what) = at.last_insert_rowid();
        }
        let number = *id(what);
        at.execute(&format!("UPDATE {table} SET body = ?2 WHERE id = ?1"), params![number, serde_json::to_string(what)?])?;
        at.commit()?;
        Ok(())
    }

    // Changes -------------------------------------------------------------------

    pub fn changes(&self, project: &str) -> Result<Vec<ChangeSet>> {
        self.all("SELECT body FROM changes WHERE project = ?1 ORDER BY id", project)
    }

    pub fn save_change(&self, project: &str, change: &mut ChangeSet) -> Result<()> {
        self.save_numbered("changes", project, change, |change| &mut change.id)
    }

    // Talk ----------------------------------------------------------------------

    pub fn talk(&self, project: &str, most: u32) -> Result<Vec<Talk>> {
        let mut talk: Vec<Talk> = self.all(&format!("SELECT body FROM talk WHERE project = ?1 ORDER BY id DESC LIMIT {most}"), project)?;
        talk.reverse();
        Ok(talk)
    }

    pub fn save_talk(&self, project: &str, talk: &mut Talk) -> Result<()> {
        let db = self.db();
        if talk.id == 0 {
            db.execute("INSERT INTO talk (project, at, body) VALUES (?1, ?2, '')", params![project, talk.at])?;
            talk.id = db.last_insert_rowid();
        }
        db.execute("UPDATE talk SET body = ?2 WHERE id = ?1", params![talk.id, serde_json::to_string(talk)?])?;
        Ok(())
    }

    // Files ---------------------------------------------------------------------

    pub fn files(&self, project: &str) -> Result<Vec<File>> {
        self.all("SELECT body FROM files WHERE project = ?1 ORDER BY id", project)
    }

    pub fn save_file(&self, project: &str, file: &mut File) -> Result<()> {
        let db = self.db();
        if file.id == 0 {
            db.execute("INSERT INTO files (project, hash, body) VALUES (?1, ?2, '')", params![project, file.hash])?;
            file.id = db.last_insert_rowid();
        }
        db.execute("UPDATE files SET body = ?2 WHERE id = ?1", params![file.id, serde_json::to_string(file)?])?;
        Ok(())
    }

    pub fn drop_file(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM files WHERE id = ?1", [id])?;
        self.sweep()
    }

    /// Takes what nobody points at any more off the shelf.
    fn sweep(&self) -> Result<()> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT 1 FROM files WHERE hash = ?1")?;
        self.shelf.keep_only(|hash| query.exists([hash]).unwrap_or(true))
    }

    // Logs, usage, facts and settings --------------------------------------------

    pub fn log(&self, project: &str, agent: &str, line: &Line) -> Result<()> {
        self.db().execute("INSERT INTO logs (project, agent, at, line, said) VALUES (?1, ?2, ?3, ?4, ?5)", params![project, agent, line.at, line.text, line.said])?;
        Ok(())
    }

    pub fn logs(&self, project: &str) -> Result<BTreeMap<String, Vec<Line>>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT agent, at, line, said FROM logs WHERE project = ?1 ORDER BY id DESC LIMIT 2000")?;
        let mut logs = BTreeMap::<String, Vec<Line>>::new();
        for row in query.query_map([project], |row| Ok((row.get(0)?, Line { at: row.get(1)?, text: row.get(2)?, said: row.get(3)? })))? {
            let (agent, line) = row?;
            let lines = logs.entry(agent).or_default();
            if lines.len() < LOG_LINES {
                lines.push(line);
            }
        }
        logs.values_mut().for_each(|lines| lines.reverse());
        Ok(logs)
    }

    pub fn use_up(&self, project: &str, agent: &str, usage: Usage) -> Result<()> {
        self.db().execute("INSERT INTO usage (project, agent, at, input, output, cost) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![project, agent, now(), usage.input as i64, usage.output as i64, usage.cost])?;
        Ok(())
    }

    pub fn used_since(&self, agent: &str, at: i64) -> Result<Usage> {
        Ok(self.db().query_row("SELECT COALESCE(SUM(input), 0), COALESCE(SUM(output), 0), COALESCE(SUM(cost), 0) FROM usage WHERE agent = ?1 AND at >= ?2", params![agent, at], |row| {
            Ok(Usage { input: row.get::<_, i64>(0)? as u64, output: row.get::<_, i64>(1)? as u64, cost: row.get(2)? })
        })?)
    }

    /// Tokens for each agent in steps of `every` milliseconds, from `from` on.
    pub fn usage(&self, project: &str, from: i64, every: i64, steps: usize) -> Result<BTreeMap<String, Vec<u64>>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT agent, (at - ?2) / ?3, SUM(input + output) FROM usage WHERE project = ?1 AND at >= ?2 GROUP BY 1, 2")?;
        let mut all = BTreeMap::<String, Vec<u64>>::new();
        for row in query.query_map(params![project, from, every], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?)))? {
            let (agent, step, tokens) = row?;
            if let Some(slot) = all.entry(agent).or_insert_with(|| vec![0; steps]).get_mut(step as usize) {
                *slot = tokens as u64;
            }
        }
        Ok(all)
    }

    pub fn facts(&self, project: &str) -> Result<Vec<Fact>> {
        let db = self.db();
        let mut query = db.prepare_cached("SELECT key, text, by, at FROM facts WHERE project = ?1 ORDER BY at")?;
        let rows = query.query_map([project], |row| Ok(Fact { key: row.get(0)?, text: row.get(1)?, by: row.get(2)?, at: row.get(3)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Writes a fact down. An empty text takes it out.
    pub fn save_fact(&self, project: &str, fact: &Fact) -> Result<()> {
        if fact.text.trim().is_empty() {
            self.db().execute("DELETE FROM facts WHERE project = ?1 AND key = ?2", params![project, fact.key])?;
        } else {
            self.db().execute("INSERT OR REPLACE INTO facts (project, key, text, by, at) VALUES (?1, ?2, ?3, ?4, ?5)", params![project, fact.key, fact.text, fact.by, fact.at])?;
        }
        Ok(())
    }

    pub fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let body: Option<String> = self.db().query_row("SELECT body FROM settings WHERE key = ?1", [key], |row| row.get(0)).optional()?;
        Ok(body.map(|body| serde_json::from_str(&body)).transpose()?)
    }

    pub fn save_setting(&self, key: &str, value: &impl Serialize) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO settings (key, body) VALUES (?1, ?2)", params![key, serde_json::to_string(value)?])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harnex_core::{Said, YOU};

    fn store() -> (tempfile::TempDir, Store) {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        store.save_project(&Project { id: "p".into(), name: "Shop".into(), path: "/shop".into(), about: String::new(), paused: false, when: 5 }).unwrap();
        (folder, store)
    }

    #[test]
    fn everything_is_there_after_a_restart() {
        let (folder, store) = store();
        let mut agent: Agent = serde_json::from_str(r#"{"id":"a","name":"Builder","app":"codex"}"#).unwrap();
        agent.session = Some("s1".into());
        store.save_agent("p", &agent).unwrap();
        let mut task: Task = serde_json::from_str(r#"{"id":0,"title":"Build"}"#).unwrap();
        store.save_task("p", &mut task).unwrap();
        assert!(task.id > 0);
        task.give(YOU, "a", 1);
        store.save_task("p", &mut task).unwrap();
        let mut talk = Talk { id: 0, at: 9, from: YOU.into(), to: "a".into(), model: None, what: Said::Say { text: "Hello".into(), typing: false } };
        store.save_talk("p", &mut talk).unwrap();
        drop(store);

        let store = Store::open(folder.path()).unwrap();
        assert_eq!(store.agents("p").unwrap(), [agent]);
        assert_eq!(store.tasks("p").unwrap(), [task]);
        assert_eq!(store.talk("p", 10).unwrap(), [talk]);
    }

    #[test]
    fn a_project_takes_all_of_its_own_with_it() {
        let (_folder, store) = store();
        let kept = store.shelf.put(b"hello", "a.txt").unwrap();
        let mut file = File { id: 0, name: "a.txt".into(), mime: kept.mime.clone(), size: 5, hash: kept.hash.clone(), by: "a".into(), to: vec![], at: 1, note: String::new(), task: None, w: None, h: None };
        store.save_file("p", &mut file).unwrap();
        store.drop_project("p").unwrap();
        assert!(store.files("p").unwrap().is_empty());
        assert!(store.shelf.read(&kept.hash).is_err());
    }

    #[test]
    fn usage_is_counted_in_steps() {
        let (_folder, store) = store();
        store.use_up("p", "a", Usage { input: 10, output: 5, cost: 0.1 }).unwrap();
        store.use_up("p", "a", Usage { input: 1, output: 1, cost: 0.0 }).unwrap();
        let hour = 3_600_000;
        let all = store.usage("p", now() - hour * 3 + 60_000, hour, 3).unwrap();
        assert_eq!(all["a"], [0, 0, 17]);
        assert_eq!(store.used_since("a", 0).unwrap().all(), 17);
    }

    #[test]
    fn an_empty_fact_is_taken_out() {
        let (_folder, store) = store();
        let mut fact = Fact { key: "port".into(), text: "3000".into(), by: "a".into(), at: 1 };
        store.save_fact("p", &fact).unwrap();
        assert_eq!(store.facts("p").unwrap(), [fact.clone()]);
        fact.text = " ".into();
        store.save_fact("p", &fact).unwrap();
        assert!(store.facts("p").unwrap().is_empty());
    }
}
