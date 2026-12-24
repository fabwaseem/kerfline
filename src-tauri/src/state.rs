// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use crate::db::{Setup, Store};
use crate::desk::Desk;
use crate::error::{AppError, Res};
use crate::db::Progress;
use kerfline_core::plan::Plan;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Choices that belong to this PC rather than to the jobs.
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub theme: Theme,
    pub sample: bool,
    /// Folder of the user's own data below the data folder. A restore points it elsewhere.
    pub own_dir: String,
    /// Panel widths, last screen, filters.
    pub view: HashMap<String, String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            sample: false,
            own_dir: "own".into(),
            view: HashMap::new(),
        }
    }
}

/// A search that is running. Only one at a time.
pub struct Run {
    /// Stop searching.
    pub stop: Arc<AtomicBool>,
    /// And do not keep what was found.
    pub drop: Arc<AtomicBool>,
}

pub struct AppState {
    pub root: PathBuf,
    pub desk: Box<dyn Desk>,
    store: Mutex<Store>,
    prefs: Mutex<Prefs>,
    /// PDFs being looked at. Pages are drawn on request through the `kf:` protocol.
    views: Mutex<VecDeque<(String, Vec<u8>)>>,
    run: Mutex<Option<Run>>,
    offer: Mutex<Option<Offer>>,
}

/// Plans that were worked out and wait for a choice.
pub struct Offer {
    pub job: String,
    /// The plan they start from.
    pub made_at: String,
    pub plans: Vec<(Plan, Progress)>,
}

const SAMPLE_DIR: &str = "sample";
/// PDFs opened for printing.
pub const PRINT_DIR: &str = "to-print";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic elsewhere leaves SQLite consistent: open transactions roll back.
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl AppState {
    pub fn new(root: PathBuf, desk: Box<dyn Desk>) -> Res<Self> {
        let prefs: Prefs = match std::fs::read(root.join("preferences.json")) {
            // Damaged preferences must not lock anyone out of their jobs.
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Prefs::default(),
        };
        // Copies made for the last printing. A viewer that still holds one open keeps it.
        let _ = std::fs::remove_dir_all(root.join(PRINT_DIR));
        let store = Store::open(&dir(&root, &prefs))?;
        let s = Self {
            root,
            desk,
            store: Mutex::new(store),
            prefs: Mutex::new(prefs),
            views: Mutex::default(),
            run: Mutex::default(),
            offer: Mutex::default(),
        };
        s.edit_prefs(|_| {})?;
        Ok(s)
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }
    pub fn prefs(&self) -> Prefs {
        lock(&self.prefs).clone()
    }
    pub fn edit_prefs(&self, f: impl FnOnce(&mut Prefs)) -> Res<Prefs> {
        let mut p = lock(&self.prefs);
        f(&mut p);
        let mut t = tempfile::NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer_pretty(&mut t, &*p)?;
        t.persist(self.root.join("preferences.json")).map_err(|e| AppError::from(e.error))?;
        Ok(p.clone())
    }

    pub fn put_offer(&self, o: Option<Offer>) {
        *lock(&self.offer) = o;
    }
    pub fn take_offer(&self) -> Option<Offer> {
        lock(&self.offer).take()
    }

    /// Start a new search; whatever was running is told to stop and forget.
    pub fn begin(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        self.halt(true);
        let (stop, drop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        *lock(&self.run) = Some(Run { stop: stop.clone(), drop: drop.clone() });
        (stop, drop)
    }
    pub fn halt(&self, forget: bool) {
        if let Some(r) = lock(&self.run).as_ref() {
            if forget {
                r.drop.store(true, Relaxed);
            }
            r.stop.store(true, Relaxed);
        }
    }

    /// Switch between the user's own workspace and the sample.
    pub fn open_workspace(&self, sample: bool) -> Res<()> {
        self.halt(true);
        let mut p = self.prefs();
        p.sample = sample;
        let next = Store::open(&dir(&self.root, &p))?;
        if sample && !next.setup()?.ready {
            let own: Setup = self.store().setup()?;
            crate::sample::fill(&next, &own)?;
        }
        *lock(&self.store) = next;
        lock(&self.views).clear();
        self.edit_prefs(|x| x.sample = sample)?;
        Ok(())
    }

    /// Put the sample back as it was.
    pub fn reset_sample(&self) -> Res<()> {
        self.open_workspace(false)?;
        let d = self.root.join(SAMPLE_DIR);
        if d.exists() {
            std::fs::remove_dir_all(&d)?;
        }
        self.open_workspace(true)
    }

    /// Continue with a restored folder. The previous one stays where it is.
    pub fn adopt(&self, own_dir: String) -> Res<()> {
        self.edit_prefs(|p| p.own_dir = own_dir)?;
        self.open_workspace(false)
    }

    pub fn show(&self, pdf: Vec<u8>) -> String {
        let token = crate::db::new_id();
        let mut v = lock(&self.views);
        v.push_back((token.clone(), pdf));
        while v.len() > 4 {
            v.pop_front();
        }
        token
    }
    pub fn shown(&self, token: &str) -> Option<Vec<u8>> {
        lock(&self.views).iter().find(|o| o.0 == token).map(|o| o.1.clone())
    }
}

fn dir(root: &Path, p: &Prefs) -> PathBuf {
    let name = if p.sample { SAMPLE_DIR } else { &p.own_dir };
    // Only a plain folder name is ever followed.
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    root.join(if plain { name } else { "own" })
}
