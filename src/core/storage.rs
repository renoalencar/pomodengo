//! Persistência local em SQLite. Nada aqui (nem em lugar nenhum do app) fala com a rede.

use super::settings::Settings;
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use rusqlite::{Connection, Result, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub struct Store {
    db: Connection,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Bucket {
    pub key: String,
    pub focus_s: i64,
    pub active_s: i64,
    pub rounds: i64,
    pub taken: i64,
    pub skipped: i64,
}

#[derive(Default, Debug)]
pub struct Stats {
    pub hours: Vec<Bucket>,  // hoje, 0–23 h
    pub week: Vec<Bucket>,   // últimos 7 dias
    pub year: Vec<Bucket>,   // 52 colunas de semanas, de domingo até hoje
    pub months: Vec<Bucket>, // todo o período, por mês
    pub best_day: Option<(String, i64)>,
    pub streak: i64,
}

const SCHEMA: &str = "
BEGIN;
CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE hour(day TEXT NOT NULL, hour INTEGER NOT NULL,
                  focus_ms INTEGER NOT NULL, active_ms INTEGER NOT NULL,
                  PRIMARY KEY(day, hour)) WITHOUT ROWID;
CREATE TABLE event(id INTEGER PRIMARY KEY, day TEXT NOT NULL, hour INTEGER NOT NULL, at INTEGER NOT NULL,
                   kind TEXT NOT NULL, done INTEGER NOT NULL, ms INTEGER NOT NULL);
CREATE INDEX event_day ON event(day);
PRAGMA user_version = 1;
COMMIT;";

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(db: Connection) -> Result<Self> {
        db.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        db.pragma_update(None, "synchronous", "FULL")?; // sobrevive a queda de energia
        let v: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v < 1 {
            db.execute_batch(SCHEMA)?;
        }
        Ok(Store { db })
    }

    pub fn settings(&self) -> Settings {
        self.get("settings").and_then(|s| serde_json::from_str::<Settings>(&s).ok()).unwrap_or_default().clean()
    }
    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.set("settings", &serde_json::to_string(s).expect("Settings sempre serializa"))
    }
    pub fn get(&self, k: &str) -> Option<String> {
        self.db.query_row("SELECT value FROM kv WHERE key=?1", [k], |r| r.get(0)).ok()
    }
    pub fn set(&self, k: &str, v: &str) -> Result<()> {
        self.db.execute("INSERT INTO kv VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![k, v]).map(|_| ())
    }

    pub fn add_time(&self, focus_ms: i64, active_ms: i64) -> Result<()> {
        let n = Local::now();
        self.add_time_at(n.date_naive(), n.hour(), focus_ms, active_ms)
    }
    fn add_time_at(&self, day: NaiveDate, hour: u32, f: i64, a: i64) -> Result<()> {
        let sql = "INSERT INTO hour VALUES(?1,?2,?3,?4)
                   ON CONFLICT(day,hour) DO UPDATE SET focus_ms=focus_ms+?3, active_ms=active_ms+?4";
        self.db.execute(sql, params![day.to_string(), hour, f, a]).map(|_| ())
    }

    /// `kind`: focus | eye | stretch | short | long
    pub fn add_event(&self, kind: &str, done: bool, ms: i64) -> Result<()> {
        let n = Local::now();
        self.add_event_at(n.date_naive(), n.hour(), n.timestamp(), kind, done, ms)
    }
    fn add_event_at(&self, day: NaiveDate, hour: u32, at: i64, kind: &str, done: bool, ms: i64) -> Result<()> {
        let sql = "INSERT INTO event(day,hour,at,kind,done,ms) VALUES(?1,?2,?3,?4,?5,?6)";
        self.db.execute(sql, params![day.to_string(), hour, at, kind, done, ms]).map(|_| ())
    }

    /// Agrupa tempo e eventos por uma expressão SQL fixa (nunca vinda do usuário).
    fn group(&self, key: &str, from: &str) -> Result<Vec<Bucket>> {
        let sql = format!(
            "SELECT k, SUM(f), SUM(a), SUM(r), SUM(t), SUM(s) FROM (
               SELECT {key} k, focus_ms f, active_ms a, 0 r, 0 t, 0 s FROM hour WHERE day >= ?1
               UNION ALL
               SELECT {key}, 0, 0, kind='focus', kind<>'focus' AND done, kind<>'focus' AND NOT done FROM event WHERE day >= ?1
             ) GROUP BY k ORDER BY k"
        );
        let mut st = self.db.prepare(&sql)?;
        let rows = st.query_map([from], |r| {
            Ok(Bucket {
                key: r.get(0)?,
                focus_s: r.get::<_, i64>(1)? / 1000,
                active_s: r.get::<_, i64>(2)? / 1000,
                rounds: r.get(3)?,
                taken: r.get(4)?,
                skipped: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn today(&self) -> Bucket {
        let d = Local::now().date_naive().to_string();
        self.group("day", &d).ok().and_then(|v| v.into_iter().find(|b| b.key == d)).unwrap_or_default()
    }

    pub fn stats(&self) -> Result<Stats> {
        self.stats_at(Local::now().date_naive())
    }
    fn stats_at(&self, today: NaiveDate) -> Result<Stats> {
        let fill = |rows: Vec<Bucket>, keys: Vec<String>| -> Vec<Bucket> {
            let mut map: HashMap<_, _> = rows.into_iter().map(|b| (b.key.clone(), b)).collect();
            keys.into_iter().map(|k| map.remove(&k).unwrap_or(Bucket { key: k, ..Default::default() })).collect()
        };
        let days = |from: NaiveDate| -> Vec<String> { from.iter_days().take_while(|d| *d <= today).map(|d| d.to_string()).collect() };
        let week0 = today - Duration::days(6);
        // 52 colunas: a semana atual e as 51 anteriores, começando no domingo
        let year0 = today - Duration::days(today.weekday().num_days_from_sunday() as i64 + 51 * 7);

        let all = self.group("day", "")?;
        let focused: HashSet<_> = all.iter().filter(|b| b.focus_s >= 60).map(|b| b.key.as_str()).collect();
        let has = |d: NaiveDate| focused.contains(d.to_string().as_str());
        // a sequência não quebra só porque hoje ainda não começou
        let mut d = if has(today) { today } else { today - Duration::days(1) };
        let mut streak = 0;
        while has(d) {
            streak += 1;
            d -= Duration::days(1);
        }
        let mut months = self.group("substr(day,1,7)", "")?;
        if months.len() > 24 {
            months = months.split_off(months.len() - 24);
        }
        Ok(Stats {
            hours: fill(self.group("printf('%02d',hour)", &today.to_string())?, (0..24).map(|h| format!("{h:02}")).collect()),
            week: fill(self.group("day", &week0.to_string())?, days(week0)),
            year: fill(self.group("day", &year0.to_string())?, days(year0)),
            months,
            best_day: all.iter().filter(|b| b.focus_s > 0).max_by_key(|b| b.focus_s).map(|b| (b.key.clone(), b.focus_s)),
            streak,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn aggregates_day_week_year_and_streak() {
        let s = Store::init(Connection::open_in_memory().unwrap()).unwrap();
        let t = d("2026-12-29"); // terça-feira
        s.add_time_at(t, 9, 1_500_000, 1_800_000).unwrap();
        s.add_time_at(t, 9, 1_500_000, 0).unwrap();
        s.add_time_at(d("2026-12-28"), 22, 60_000, 60_000).unwrap();
        s.add_time_at(d("2025-01-05"), 10, 600_000, 0).unwrap(); // fora das 52 semanas
        s.add_event_at(t, 9, 0, "focus", true, 0).unwrap();
        s.add_event_at(t, 9, 0, "eye", true, 0).unwrap();
        s.add_event_at(t, 10, 0, "stretch", false, 0).unwrap();
        let r = s.stats_at(t).unwrap();
        assert_eq!(r.hours.len(), 24);
        assert_eq!((r.hours[9].focus_s, r.hours[9].rounds, r.hours[9].taken, r.hours[10].skipped), (3000, 1, 1, 1));
        assert_eq!((r.week.len(), r.week[6].focus_s, r.week[5].focus_s), (7, 3000, 60));
        assert_eq!(r.year.len(), 51 * 7 + 3);
        assert_eq!(d(&r.year[0].key).weekday(), chrono::Weekday::Sun);
        assert_eq!(r.streak, 2);
        assert_eq!(r.best_day, Some(("2026-12-29".into(), 3000)));
        assert_eq!(r.months.len(), 2);
    }

    #[test]
    fn data_survives_reopen_without_clean_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.db");
        let a = Store::open(&p).unwrap();
        a.add_time(5000, 7000).unwrap();
        a.save_settings(&Settings { focus_min: 42, ..Default::default() }).unwrap();
        std::mem::forget(a); // simula o processo morrendo sem fechar o banco
        let b = Store::open(&p).unwrap();
        assert_eq!((b.today().focus_s, b.settings().focus_min), (5, 42));
    }
}
