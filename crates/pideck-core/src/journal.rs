//! Record of every change, written before the change happens.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::setting::Source;
use crate::{Error, Result, Setting, now_ms};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Written, but not finished yet. Seen after a restart it means that the
    /// change was interrupted.
    Pending,
    Applied,
    Failed,
    Interrupted,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Applied => "applied",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }

    fn parse(name: &str) -> Self {
        match name {
            "pending" => Self::Pending,
            "applied" => Self::Applied,
            "failed" => Self::Failed,
            _ => Self::Interrupted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: i64,
    pub time: u64,
    pub source: String,
    pub before: Setting,
    pub after: Setting,
    pub status: Status,
    pub error: Option<String>,
    /// This entry takes back another one.
    pub undo_of: Option<i64>,
    /// This entry was taken back by another one.
    pub undone_by: Option<i64>,
}

pub struct Journal {
    db: Connection,
}

const COLUMNS: &str = "id, time, source, before, after, status, error, undo_of, \
     (SELECT u.id FROM entries u WHERE u.undo_of = e.id AND u.status = 'applied' \
      ORDER BY u.id DESC LIMIT 1)";

impl Journal {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        // FULL makes SQLite wait until the entry is really on the disk.
        db.execute_batch(
            "PRAGMA journal_mode = DELETE;
             PRAGMA synchronous = FULL;
             CREATE TABLE IF NOT EXISTS entries (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 time INTEGER NOT NULL,
                 source TEXT NOT NULL,
                 uid INTEGER,
                 before TEXT NOT NULL,
                 after TEXT NOT NULL,
                 status TEXT NOT NULL,
                 error TEXT,
                 undo_of INTEGER REFERENCES entries(id)
             );
             CREATE INDEX IF NOT EXISTS entries_undo ON entries(undo_of);
             PRAGMA user_version = 1;",
        )?;
        Ok(Self { db })
    }

    /// The file is not damaged.
    pub fn is_sound(&self) -> bool {
        self.db
            .query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))
            .is_ok_and(|answer| answer == "ok")
    }

    pub fn begin(
        &mut self,
        source: Source,
        uid: Option<u32>,
        before: &Setting,
        after: &Setting,
        undo_of: Option<i64>,
    ) -> Result<i64> {
        self.db.execute(
            "INSERT INTO entries (time, source, uid, before, after, status, undo_of)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6)",
            params![
                now_ms() as i64,
                source.name(),
                uid,
                serde_json::to_string(before)?,
                serde_json::to_string(after)?,
                undo_of
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn finish(&mut self, id: i64, status: Status, error: Option<&str>) -> Result<()> {
        self.db.execute(
            "UPDATE entries SET status = ?2, error = ?3 WHERE id = ?1",
            params![id, status.name(), error],
        )?;
        Ok(())
    }

    pub fn get(&self, id: i64) -> Result<Entry> {
        self.db
            .query_row(
                &format!("SELECT {COLUMNS} FROM entries e WHERE id = ?1"),
                [id],
                |row| Ok(decode(row)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("no journal entry {id}")))?
    }

    /// Newest entries first.
    pub fn list(&self, limit: u32) -> Result<Vec<Entry>> {
        self.collect(
            &format!("SELECT {COLUMNS} FROM entries e ORDER BY id DESC LIMIT ?1"),
            [limit],
        )
    }

    pub fn pending(&self) -> Result<Vec<Entry>> {
        self.collect(
            &format!("SELECT {COLUMNS} FROM entries e WHERE status = 'pending' ORDER BY id DESC"),
            [],
        )
    }

    fn collect(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Entry>> {
        let mut statement = self.db.prepare(sql)?;
        let rows = statement.query_map(args, |row| Ok(decode(row)))?;
        let mut entries = Vec::new();
        for row in rows {
            match row? {
                Ok(entry) => entries.push(entry),
                // Written by a newer version. Better a gap than no journal.
                Err(e) => tracing::warn!("skipping unreadable journal entry: {e}"),
            }
        }
        Ok(entries)
    }
}

fn decode(row: &Row) -> Result<Entry> {
    let before: String = row.get(3)?;
    let after: String = row.get(4)?;
    let status: String = row.get(5)?;
    Ok(Entry {
        id: row.get(0)?,
        time: row.get::<_, i64>(1)? as u64,
        source: row.get(2)?,
        before: serde_json::from_str(&before)?,
        after: serde_json::from_str(&after)?,
        status: Status::parse(&status),
        error: row.get(6)?,
        undo_of: row.get(7)?,
        undone_by: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    const QUIET: Setting = Setting::Profile(Profile::Quiet);
    const TURBO: Setting = Setting::Profile(Profile::Turbo);

    #[test]
    fn keeps_entries_across_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("journal.db");
        let id = Journal::open(&path)
            .unwrap()
            .begin(Source::Ui, Some(1000), &QUIET, &TURBO, None)
            .unwrap();
        let journal = Journal::open(&path).unwrap();
        let entry = &journal.pending().unwrap()[0];
        assert_eq!((entry.id, entry.status), (id, Status::Pending));
        assert_eq!((&entry.before, &entry.after), (&QUIET, &TURBO));
    }

    #[test]
    fn links_an_undo_only_once_it_worked() {
        let mut j = Journal::in_memory().unwrap();
        let first = j.begin(Source::Cli, None, &QUIET, &TURBO, None).unwrap();
        j.finish(first, Status::Applied, None).unwrap();
        let undo = j
            .begin(Source::Cli, None, &TURBO, &QUIET, Some(first))
            .unwrap();
        assert_eq!(j.get(first).unwrap().undone_by, None);
        j.finish(undo, Status::Applied, None).unwrap();
        assert_eq!(j.get(first).unwrap().undone_by, Some(undo));
        assert_eq!(j.get(undo).unwrap().undo_of, Some(first));
        assert_eq!(j.list(1).unwrap()[0].id, undo);
        assert!(matches!(j.get(99), Err(Error::NotFound(_))));
    }

    #[test]
    fn skips_entries_from_the_future() {
        let mut j = Journal::in_memory().unwrap();
        j.begin(Source::Cli, None, &QUIET, &TURBO, None).unwrap();
        j.db.execute(
            "INSERT INTO entries (time, source, before, after, status)
             VALUES (1, 'ui', '{\"key\":\"warp\"}', '{\"key\":\"warp\"}', 'applied')",
            [],
        )
        .unwrap();
        assert_eq!(j.list(10).unwrap().len(), 1);
    }
}
