use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::{params, Connection, Row};
use serde::Serialize;

pub struct Db(Mutex<Connection>);

#[derive(Serialize, Clone, Debug)]
pub struct Dictation { pub id: i64, pub ts: i64, pub text: String, pub status: String, pub words: i64, pub ms: i64, pub latency: i64, pub app: String, pub flagged: bool, pub audio: bool }
#[derive(Serialize)]
pub struct Note { pub id: i64, pub ts: i64, pub title: String, pub body: String, pub ms: i64 }
#[derive(Serialize)]
pub struct Pair { pub id: i64, pub a: String, pub b: String }

const COLS: &str = "id,ts,text,status,words,ms,latency,app,flagged,audio";
fn dictation(r: &Row) -> rusqlite::Result<Dictation> {
    Ok(Dictation { id: r.get(0)?, ts: r.get(1)?, text: r.get(2)?, status: r.get(3)?, words: r.get(4)?, ms: r.get(5)?, latency: r.get(6)?, app: r.get(7)?, flagged: r.get(8)?, audio: r.get(9)? })
}
/// Table names come from this fixed list, never from the caller's string.
fn pair_table(kind: &str) -> &'static str { if kind == "snippets" { "snippets" } else { "dictionary" } }
fn note_table(kind: &str) -> &'static str { if kind == "scratch" { "scratch" } else { "notes" } }

impl Db {
    pub fn open(p: &std::path::Path) -> Result<Db> {
        let c = Connection::open(p)?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA secure_delete=ON;
          CREATE TABLE IF NOT EXISTS dictations(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, text TEXT NOT NULL, status TEXT NOT NULL, words INTEGER NOT NULL, ms INTEGER NOT NULL, latency INTEGER NOT NULL, app TEXT NOT NULL, flagged INTEGER NOT NULL DEFAULT 0, audio INTEGER NOT NULL DEFAULT 0);
          CREATE INDEX IF NOT EXISTS dictations_ts ON dictations(ts);
          CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, ms INTEGER NOT NULL DEFAULT 0);
          CREATE TABLE IF NOT EXISTS scratch(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, ms INTEGER NOT NULL DEFAULT 0);
          CREATE TABLE IF NOT EXISTS dictionary(id INTEGER PRIMARY KEY AUTOINCREMENT, a TEXT NOT NULL, b TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS snippets(id INTEGER PRIMARY KEY AUTOINCREMENT, a TEXT NOT NULL, b TEXT NOT NULL);")?;
        Ok(Db(Mutex::new(c)))
    }
    /// For the MCP server, which must never change anything.
    pub fn open_readonly(p: &std::path::Path) -> Result<Db> { Ok(Db(Mutex::new(Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?))) }
    pub fn last_text(&self) -> Option<String> { self.0.lock().query_row("SELECT text FROM dictations WHERE status='ok' ORDER BY ts DESC, id DESC LIMIT 1", [], |r| r.get(0)).ok() }
    pub fn add(&self, d: &Dictation) -> Result<i64> {
        let c = self.0.lock();
        c.execute("INSERT INTO dictations(ts,text,status,words,ms,latency,app,audio) VALUES(?,?,?,?,?,?,?,?)", params![d.ts, d.text, d.status, d.words, d.ms, d.latency, d.app, d.audio])?;
        Ok(c.last_insert_rowid())
    }
    pub fn set_text(&self, id: i64, text: &str, words: i64) -> Result<()> { self.0.lock().execute("UPDATE dictations SET text=?,words=?,status='ok' WHERE id=?", params![text, words, id])?; Ok(()) }
    pub fn flag(&self, id: i64, on: bool) -> Result<()> { self.0.lock().execute("UPDATE dictations SET flagged=? WHERE id=?", params![on, id])?; Ok(()) }
    pub fn delete(&self, id: i64) -> Result<()> { self.0.lock().execute("DELETE FROM dictations WHERE id=?", [id])?; Ok(()) }
    pub fn clear(&self) -> Result<()> { self.0.lock().execute("DELETE FROM dictations", [])?; Ok(()) }
    pub fn list(&self, from: i64, to: i64, q: &str, limit: i64) -> Result<Vec<Dictation>> {
        let c = self.0.lock();
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let mut s = c.prepare(&format!("SELECT {COLS} FROM dictations WHERE ts>=? AND ts<? AND text LIKE ? ESCAPE '\\' ORDER BY ts DESC, id DESC LIMIT ?"))?;
        let v = s.query_map(params![from, to, like, limit], dictation)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    /// Audio older than `before` is marked gone; returns the ids whose files should be deleted.
    pub fn expire_audio(&self, before: i64) -> Result<Vec<i64>> {
        let c = self.0.lock();
        let ids = c.prepare("SELECT id FROM dictations WHERE audio=1 AND ts<?")?.query_map([before], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        c.execute("UPDATE dictations SET audio=0 WHERE ts<?", [before])?;
        Ok(ids)
    }
    /// (ts, words, ms, app) for every successful dictation.
    pub fn stats(&self) -> Result<Vec<(i64, i64, i64, String)>> {
        let c = self.0.lock();
        let v = c.prepare("SELECT ts,words,ms,app FROM dictations WHERE status='ok' ORDER BY ts")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    pub fn notes(&self, kind: &str) -> Result<Vec<Note>> {
        let c = self.0.lock();
        let v = c.prepare(&format!("SELECT id,ts,title,body,ms FROM {} ORDER BY ts DESC, id DESC", note_table(kind)))?.query_map([], |r| Ok(Note { id: r.get(0)?, ts: r.get(1)?, title: r.get(2)?, body: r.get(3)?, ms: r.get(4)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    pub fn save_note(&self, kind: &str, id: Option<i64>, ts: i64, title: &str, body: &str, ms: i64) -> Result<i64> {
        let (c, t) = (self.0.lock(), note_table(kind));
        if let Some(id) = id { c.execute(&format!("UPDATE {t} SET title=?,body=? WHERE id=?"), params![title, body, id])?; return Ok(id); }
        c.execute(&format!("INSERT INTO {t}(ts,title,body,ms) VALUES(?,?,?,?)"), params![ts, title, body, ms])?;
        Ok(c.last_insert_rowid())
    }
    pub fn delete_note(&self, kind: &str, id: i64) -> Result<()> { self.0.lock().execute(&format!("DELETE FROM {} WHERE id=?", note_table(kind)), [id])?; Ok(()) }
    pub fn pairs(&self, kind: &str) -> Result<Vec<Pair>> {
        let c = self.0.lock();
        let v = c.prepare(&format!("SELECT id,a,b FROM {} ORDER BY id DESC", pair_table(kind)))?.query_map([], |r| Ok(Pair { id: r.get(0)?, a: r.get(1)?, b: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    pub fn save_pair(&self, kind: &str, id: Option<i64>, a: &str, b: &str) -> Result<()> {
        let (c, t) = (self.0.lock(), pair_table(kind));
        match id {
            Some(id) => c.execute(&format!("UPDATE {t} SET a=?,b=? WHERE id=?"), params![a, b, id])?,
            None => c.execute(&format!("INSERT INTO {t}(a,b) VALUES(?,?)"), params![a, b])?,
        };
        Ok(())
    }
    pub fn delete_pair(&self, kind: &str, id: i64) -> Result<()> { self.0.lock().execute(&format!("DELETE FROM {} WHERE id=?", pair_table(kind)), [id])?; Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stores_and_searches() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        let d = |ts, text: &str| Dictation { id: 0, ts, text: text.into(), status: "ok".into(), words: 2, ms: 1000, latency: 300, app: "Notes".into(), flagged: false, audio: true };
        let id = db.add(&d(10, "100% done")).unwrap();
        db.add(&d(20, "kal milte hain")).unwrap();
        assert_eq!(db.list(0, 99, "", 10).unwrap()[0].text, "kal milte hain");
        assert_eq!(db.list(0, 99, "0%", 10).unwrap().len(), 1);
        assert_eq!(db.list(0, 99, "%", 10).unwrap().len(), 1);
        assert_eq!(db.expire_audio(15).unwrap(), vec![id]);
        db.save_pair("snippets", None, "my email", "x").unwrap();
        assert_eq!((db.pairs("snippets").unwrap().len(), db.pairs("dictionary").unwrap().len()), (1, 0));
    }
}
