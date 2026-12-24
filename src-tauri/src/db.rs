// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! One workspace: a SQLite database with jobs, the stock room and the shop's settings.

use crate::error::{AppError, Res, fail};
use jiff::ZonedDateTime;
use jiff::civil::Date;
use kerfline_core::model::*;
use kerfline_core::pdf::{Papers, Shop};
use kerfline_core::plan::Plan;
use kerfline_core::units::Unit;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MIGRATIONS: &[&str] = &[include_str!("schema.sql"), include_str!("schema2.sql")];
pub const DB_FILE: &str = "kerfline.db";

pub fn today() -> Date {
    ZonedDateTime::now().date()
}
pub fn now() -> String {
    jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub use kerfline_core::rescue::Progress;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Draft,
    Planned,
    Cutting,
    Cut,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub name: String,
    pub client: String,
    pub state: JobState,
    pub pieces: u32,
    pub sheets: u32,
    /// Share of the stock that became parts, in tenths of a percent.
    pub used: u32,
    pub updated: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Finish {
    /// (material, size, how many were taken off the shelf).
    pub taken: Vec<(String, String, u32)>,
    pub offcuts_used: Vec<String>,
    pub offcuts_made: Vec<String>,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Full {
    pub id: String,
    pub job: Job,
    pub plan: Option<Plan>,
    pub progress: Progress,
    /// Day the job was marked as cut.
    pub cut_at: Option<String>,
    /// The plan was changed at the saw, and there is one before it to go back to.
    pub can_go_back: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Setup {
    /// Units and currency have been chosen.
    pub ready: bool,
    pub unit: Unit,
    pub currency: String,
    pub shop: Shop,
    pub paper: Papers,
    pub label: String,
    /// Starting values for the costs of a new job.
    pub rate: i64,
    pub markup: u32,
    pub tax: u32,
    /// Plan again by itself a moment after each change.
    pub auto_plan: bool,
    /// Last number given to an offcut.
    pub tag: u32,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            ready: false,
            unit: Unit::Mm,
            currency: "EUR".into(),
            shop: Shop::default(),
            paper: Papers::A4,
            label: "a4-24".into(),
            rate: 0,
            markup: 0,
            tax: 0,
            auto_plan: true,
            tag: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub materials: Vec<Material>,
    pub offcuts: Vec<Offcut>,
    pub tapes: Vec<Tape>,
}

pub struct Store {
    pub conn: Connection,
}

impl Store {
    pub fn open(dir: &Path) -> Res<Self> {
        std::fs::create_dir_all(dir)?;
        let conn = Connection::open(dir.join(DB_FILE))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.busy_timeout(std::time::Duration::from_secs(4))?;
        conn.pragma_update(None, "trusted_schema", false)?;
        let done: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if done > MIGRATIONS.len() as i64 {
            return fail("This data was written by a newer version of Kerfline. Install the latest version to open it.");
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done as usize) {
            conn.execute_batch(&format!("BEGIN;{sql};PRAGMA user_version={};COMMIT;", i + 1))?;
        }
        // Deleted things can be brought back for 30 days.
        let limit = "strftime('%Y-%m-%dT%H:%M:%SZ','now','-30 days')";
        conn.execute_batch(&format!(
            "DELETE FROM jobs WHERE deleted_at < {limit}; DELETE FROM things WHERE deleted_at < {limit};"
        ))?;
        Ok(Self { conn })
    }

    pub fn setup(&self) -> Res<Setup> {
        let v: Option<String> =
            self.conn.query_row("SELECT value FROM settings WHERE key='setup'", [], |r| r.get(0)).optional()?;
        Ok(v.map(|v| serde_json::from_str(&v)).transpose()?.unwrap_or_default())
    }
    pub fn save_setup(&self, s: &Setup) -> Res<()> {
        self.conn.execute(
            "INSERT INTO settings VALUES('setup',?1) ON CONFLICT(key) DO UPDATE SET value=?1",
            [serde_json::to_string(s)?],
        )?;
        Ok(())
    }

    // ---- stock room ------------------------------------------------------

    pub fn all<T: DeserializeOwned>(&self, kind: &str) -> Res<Vec<T>> {
        let mut q = self.conn.prepare_cached("SELECT doc FROM things WHERE kind=?1 AND deleted_at IS NULL ORDER BY pos, rowid")?;
        let docs = q.query_map([kind], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        docs.iter().map(|d| Ok(serde_json::from_str(d)?)).collect()
    }
    pub fn put<T: Serialize>(&self, kind: &str, id: &str, t: &T) -> Res<()> {
        self.conn.execute(
            "INSERT INTO things(kind,id,pos,doc) VALUES(?1,?2,(SELECT COALESCE(MAX(pos),0)+1 FROM things WHERE kind=?1),?3)
             ON CONFLICT(kind,id) DO UPDATE SET doc=?3, deleted_at=NULL",
            params![kind, id, serde_json::to_string(t)?],
        )?;
        Ok(())
    }
    /// Nothing is gone at once: a deleted thing can be restored.
    pub fn hide(&self, kind: &str, id: &str, hidden: bool) -> Res<()> {
        let at = hidden.then(now);
        let n = if kind == "job" {
            self.conn.execute("UPDATE jobs SET deleted_at=?2 WHERE id=?1", params![id, at])?
        } else {
            self.conn.execute("UPDATE things SET deleted_at=?3 WHERE kind=?1 AND id=?2", params![kind, id, at])?
        };
        if n == 0 { fail("That is no longer there. It may have been deleted for good.") } else { Ok(()) }
    }
    pub fn room(&self) -> Res<Room> {
        Ok(Room { materials: self.all("material")?, offcuts: self.all("offcut")?, tapes: self.all("tape")? })
    }

    // ---- jobs ------------------------------------------------------------

    pub fn rows(&self) -> Res<Vec<Row>> {
        let mut q = self.conn.prepare_cached(
            "SELECT id,doc,plan,progress,finish IS NOT NULL,updated FROM jobs WHERE deleted_at IS NULL ORDER BY updated DESC, rowid DESC",
        )?;
        let raw = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, bool>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        raw.into_iter()
            .map(|(id, doc, plan, progress, cut, updated)| {
                let j: Job = serde_json::from_str(&doc)?;
                let plan: Option<Plan> = plan.map(|p| serde_json::from_str(&p)).transpose()?;
                let progress: Progress = serde_json::from_str(&progress)?;
                let sheets: Vec<_> = plan.iter().flat_map(|p| &p.materials).flat_map(|m| &m.sheets).collect();
                let whole: i128 = sheets.iter().filter(|s| s.piece.is_none()).map(|s| s.length as i128 * s.width as i128).sum();
                let used: i128 =
                    sheets.iter().flat_map(|s| &s.placed).map(|p| p.rect.l as i128 * p.rect.w as i128).sum();
                Ok(Row {
                    id,
                    name: j.name,
                    client: j.client.lines().next().unwrap_or_default().into(),
                    state: match (cut, plan.is_some(), progress.values().any(|n| *n > 0)) {
                        (true, ..) => JobState::Cut,
                        (_, true, true) => JobState::Cutting,
                        (_, true, _) => JobState::Planned,
                        _ => JobState::Draft,
                    },
                    pieces: j.parts.iter().map(|p| p.qty).sum(),
                    sheets: sheets.len() as u32,
                    used: (used * 1000 / whole.max(1)) as u32,
                    updated,
                })
            })
            .collect()
    }

    pub fn full(&self, id: &str) -> Res<Full> {
        let r = self
            .conn
            .query_row("SELECT doc,plan,progress,finish,before IS NOT NULL FROM jobs WHERE id=?1 AND deleted_at IS NULL", [id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, bool>(4)?,
                ))
            })
            .optional()?
            .ok_or("This job is no longer there. It may have been deleted.")?;
        Ok(Full {
            id: id.into(),
            job: serde_json::from_str(&r.0)?,
            plan: r.1.map(|p| serde_json::from_str(&p)).transpose()?,
            progress: serde_json::from_str(&r.2)?,
            cut_at: r.3.map(|f| serde_json::from_str::<Finish>(&f)).transpose()?.map(|f| f.at),
            can_go_back: r.4,
        })
    }

    pub fn add_job(&self, j: &Job) -> Res<String> {
        let (id, at) = (new_id(), now());
        self.conn.execute(
            "INSERT INTO jobs(id,doc,created,updated) VALUES(?1,?2,?3,?3)",
            params![id, serde_json::to_string(j)?, at],
        )?;
        Ok(id)
    }
    pub fn save_job(&self, id: &str, j: &Job) -> Res<()> {
        let n = self.conn.execute(
            "UPDATE jobs SET doc=?2, updated=?3 WHERE id=?1 AND deleted_at IS NULL",
            params![id, serde_json::to_string(j)?, now()],
        )?;
        if n == 0 { fail("This job is no longer there. It may have been deleted.") } else { Ok(()) }
    }
    /// A new plan starts with nothing cut.
    pub fn save_plan(&self, id: &str, p: Option<&Plan>) -> Res<()> {
        let doc = p.map(serde_json::to_string).transpose()?;
        self.conn.execute(
            "UPDATE jobs SET plan=?2, progress='{}', before=NULL, updated=?3 WHERE id=?1 AND finish IS NULL",
            params![id, doc, now()],
        )?;
        Ok(())
    }
    /// A plan made at the saw. The one before is kept, with its ticks.
    pub fn save_rescue(&self, id: &str, p: &Plan, at: &Progress) -> Res<()> {
        self.conn.execute(
            "UPDATE jobs SET before=json_object('plan',plan,'progress',progress), plan=?2, progress=?3, updated=?4 WHERE id=?1 AND finish IS NULL AND deleted_at IS NULL",
            params![id, serde_json::to_string(p)?, serde_json::to_string(at)?, now()],
        )?;
        Ok(())
    }
    pub fn go_back(&self, id: &str) -> Res<()> {
        let n = self.conn.execute(
            "UPDATE jobs SET plan=json_extract(before,'$.plan'), progress=json_extract(before,'$.progress'), before=NULL, updated=?2
             WHERE id=?1 AND before IS NOT NULL AND finish IS NULL",
            params![id, now()],
        )?;
        if n == 0 { fail("There is no earlier plan to go back to.") } else { Ok(()) }
    }
    pub fn save_progress(&self, id: &str, p: &Progress) -> Res<()> {
        self.conn.execute(
            "UPDATE jobs SET progress=?2, updated=?3 WHERE id=?1",
            params![id, serde_json::to_string(p)?, now()],
        )?;
        Ok(())
    }

    /// Take used stock off the shelf and put the good offcuts on the rack. All or nothing.
    pub fn finish(&mut self, id: &str) -> Res<Finish> {
        let f = self.full(id)?;
        if f.cut_at.is_some() {
            return fail("This job is already marked as cut.");
        }
        let plan = f.plan.ok_or("Plan the cuts first.")?;
        let mut room = self.room()?;
        let mut setup = self.setup()?;
        let mut done = Finish { at: today().to_string(), ..Default::default() };
        let gone = plan
            .materials
            .iter()
            .flat_map(|m| &m.sheets)
            .filter(|s| !s.offcut.is_empty() && s.piece.is_none())
            .find(|s| !room.offcuts.iter().any(|o| o.id == s.stock_id));
        if let Some(s) = gone {
            return fail(format!("Offcut {} is no longer on the rack. Plan the job again.", s.offcut));
        }
        for mp in &plan.materials {
            for s in &mp.sheets {
                if s.piece.is_some() {
                    // Came from a sheet that is counted already.
                } else if !s.offcut.is_empty() {
                    done.offcuts_used.push(s.stock_id.clone());
                } else if let Some(z) = room
                    .materials
                    .iter_mut()
                    .find(|m| m.id == mp.material.id)
                    .and_then(|m| m.sizes.iter_mut().find(|z| z.id == s.stock_id))
                    && z.on_hand > 0
                {
                    z.on_hand -= 1;
                    let key = (mp.material.id.as_str(), s.stock_id.as_str());
                    match done.taken.iter_mut().find(|t| (t.0.as_str(), t.1.as_str()) == key) {
                        Some(t) => t.2 += 1,
                        None => done.taken.push((key.0.into(), key.1.into(), 1)),
                    }
                }
            }
        }
        let mut made = vec![];
        for mp in &plan.materials {
            for l in mp.sheets.iter().flat_map(|s| &s.left).filter(|l| l.keep) {
                setup.tag += 1;
                let o = Offcut {
                    id: new_id(),
                    material_id: mp.material.id.clone(),
                    tag: format!("K{}", setup.tag),
                    length: l.rect.l,
                    width: if mp.material.kind == Kind::Length { 0 } else { l.rect.w },
                    note: f.job.name.clone(),
                };
                done.offcuts_made.push(o.id.clone());
                made.push(o);
            }
        }
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let all = || -> Res<()> {
            for m in room.materials.iter().filter(|m| done.taken.iter().any(|t| t.0 == m.id)) {
                self.put("material", &m.id, m)?;
            }
            for o in &done.offcuts_used {
                self.hide("offcut", o, true)?;
            }
            for o in &made {
                self.put("offcut", &o.id, o)?;
            }
            self.save_setup(&setup)?;
            self.conn.execute("UPDATE jobs SET finish=?2, updated=?3 WHERE id=?1", params![id, serde_json::to_string(&done)?, now()])?;
            Ok(())
        };
        self.end(all())?;
        Ok(done)
    }

    /// Undo `finish`: stock back on the shelf, its new offcuts off the rack.
    pub fn reopen(&mut self, id: &str) -> Res<()> {
        let text: Option<String> = self.conn.query_row("SELECT finish FROM jobs WHERE id=?1", [id], |r| r.get(0))?;
        let Some(text) = text else { return Ok(()) };
        let f: Finish = serde_json::from_str(&text)?;
        let mut room = self.room()?;
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let mut all = || -> Res<()> {
            for (m, z, n) in &f.taken {
                if let Some(m) = room.materials.iter_mut().find(|x| &x.id == m)
                    && let Some(z) = m.sizes.iter_mut().find(|x| &x.id == z)
                {
                    z.on_hand += n;
                    self.put("material", &m.id, m)?;
                }
            }
            for o in &f.offcuts_used {
                // Swept after 30 days; then there is nothing to bring back.
                let _ = self.hide("offcut", o, false);
            }
            for o in &f.offcuts_made {
                let _ = self.hide("offcut", o, true);
            }
            self.conn.execute("UPDATE jobs SET finish=NULL, updated=?2 WHERE id=?1", params![id, now()])?;
            Ok(())
        };
        let r = all();
        self.end(r)
    }

    fn end(&self, r: Res<()>) -> Res<()> {
        self.conn.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        r
    }

    // ---- backup ----------------------------------------------------------

    pub fn export_all(&self, to: &Path) -> Res<()> {
        let dir = to.parent().ok_or("Choose a folder to save to.")?;
        let mut z = zip::ZipWriter::new(tempfile::NamedTempFile::new_in(dir)?);
        let o = zip::write::SimpleFileOptions::default();
        let mut add = |name: &str, bytes: &[u8]| -> Res<()> {
            z.start_file(name, o).map_err(bad_zip)?;
            z.write_all(bytes)?;
            Ok(())
        };
        add(
            "README.txt",
            b"Everything Kerfline keeps for you.\r\n\r\nkerfline.db   the database (SQLite)\r\nparts/        the parts list of every job as CSV\r\ncuts/         the cuts of every planned job as CSV\r\n\r\nTo go back to this state, use Settings, Data, Restore in Kerfline.\r\n",
        )?;
        let copy = tempfile::tempdir()?;
        let db = copy.path().join(DB_FILE);
        self.conn.execute("VACUUM INTO ?1", [db.to_string_lossy()])?;
        add(DB_FILE, &std::fs::read(&db)?)?;
        let room = self.room()?;
        for (n, r) in self.rows()?.into_iter().enumerate() {
            let f = self.full(&r.id)?;
            let name = file_name(&format!("{:03} {}", n + 1, f.job.name));
            add(&format!("parts/{name}.csv"), &kerfline_core::export::parts_csv(&f.job, &room.materials, &room.tapes)?)?;
            if let Some(p) = &f.plan {
                add(&format!("cuts/{name}.csv"), &kerfline_core::export::cuts_csv(p, f.job.unit)?)?;
            }
        }
        let tmp = z.finish().map_err(bad_zip)?;
        tmp.as_file().sync_all()?;
        tmp.persist(to).map_err(|e| AppError::from(e.error))?;
        Ok(())
    }
}

fn bad_zip(e: impl std::fmt::Display) -> AppError {
    tracing::error!("zip: {e}");
    AppError::new("The backup file could not be written or read. Check the drive and choose another place, then try again.")
}

/// A name Windows accepts.
pub fn file_name(s: &str) -> String {
    let s: String =
        s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(80).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_end_matches('.').trim();
    let stem = s.split('.').next().unwrap_or_default().trim().to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    match (s.is_empty(), device) {
        (true, _) => "Job".into(),
        (_, true) => format!("Job {s}"),
        _ => s.into(),
    }
}

/// Unpack a backup next to the live data and prove it opens before it replaces anything.
pub fn unpack(zip: &Path, into: &PathBuf) -> Res<()> {
    let not = "That is not a Kerfline backup. Choose a zip file made with Export everything.";
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip)?).map_err(|_| not)?;
    let mut f = z.by_name(DB_FILE).map_err(|_| not)?;
    std::fs::create_dir_all(into)?;
    let mut b = vec![];
    f.by_ref().take(1 << 30).read_to_end(&mut b)?;
    std::fs::write(into.join(DB_FILE), b)?;
    let broken = "The database in this backup is damaged. Try an older backup.";
    let s = Store::open(into).map_err(|_| broken)?;
    let ok: String = s.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| broken)?;
    if ok != "ok" {
        return fail(broken);
    }
    // Kerfline has no triggers or views, so a backup that brings some was tampered with.
    let odd: i64 = (s.conn)
        .query_row("SELECT COUNT(*) FROM sqlite_schema WHERE type IN ('trigger','view')", [], |r| r.get(0))
        .map_err(|_| broken)?;
    if odd > 0 {
        return fail(not);
    }
    s.setup()?;
    s.room()?;
    s.rows()?;
    Ok(())
}
