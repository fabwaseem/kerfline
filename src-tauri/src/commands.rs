// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What the window may ask for. Each one checks its input and stays short.

use crate::db::{self, Full, Progress, Room, Row, Setup, file_name, now, today};
use crate::error::{AppError, Res, fail};
use crate::state::{PRINT_DIR, AppState, Offer, Prefs, Theme};
use kerfline_core::check::check;
use kerfline_core::costs::{Costs, costs as work_out};
use kerfline_core::model::*;
use kerfline_core::pdf::{self, LabelKind, Print};
use kerfline_core::plan::{self, Plan, Request};
use kerfline_core::rescue::{self, Lying, Rescue, Trouble, Wrong};
use kerfline_core::solve::Budget;
use kerfline_core::table::{self, Imported, Table};
use kerfline_core::templates::{self, Built, Spec};
use kerfline_core::units::{MAX, MM, Unit};
use kerfline_core::export;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

type S<'a> = State<'a, AppState>;

/// Set once the page has asked for its first data.
pub static STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    pub prefs: Prefs,
    pub setup: Setup,
    pub labels: Vec<LabelKind>,
    pub data_dir: String,
    pub version: String,
    pub updates: bool,
}

#[tauri::command]
pub async fn boot(s: S<'_>) -> Res<Boot> {
    STARTED.store(true, Relaxed);
    Ok(Boot {
        prefs: s.prefs(),
        setup: s.store().setup()?,
        labels: pdf::label_kinds(),
        data_dir: s.root.to_string_lossy().into_owned(),
        version: env!("CARGO_PKG_VERSION").into(),
        updates: crate::updates::enabled(),
    })
}

#[tauri::command]
pub async fn set_theme(s: S<'_>, theme: Theme) -> Res<()> {
    s.edit_prefs(|p| p.theme = theme).map(drop)
}

#[tauri::command]
pub async fn set_view(s: S<'_>, key: String, value: String) -> Res<()> {
    if key.len() > 60 || value.len() > 2000 {
        return fail("That view setting is too large.");
    }
    s.edit_prefs(|p| drop(p.view.insert(key, value))).map(drop)
}

/// The first choice anyone makes: units and currency. Fills the stock room with common sizes.
#[tauri::command]
pub async fn begin(s: S<'_>, unit: Unit, currency: String) -> Res<()> {
    let st = s.store();
    let mut setup = st.setup()?;
    if setup.ready {
        return Ok(());
    }
    setup.ready = true;
    setup.unit = unit;
    setup.currency = currency_code(&currency)?;
    if unit == Unit::In {
        setup.paper = pdf::Papers::Letter;
        setup.label = "letter-30".into();
    }
    for m in crate::sample::starter(unit) {
        st.put("material", &m.id, &m)?;
    }
    for t in crate::sample::tapes(unit) {
        st.put("tape", &t.id, &t)?;
    }
    st.save_setup(&setup)
}

fn currency_code(c: &str) -> Res<String> {
    let c = c.trim().to_uppercase();
    if c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(c)
    } else {
        fail("A currency is three letters, such as EUR or USD.")
    }
}

#[tauri::command]
pub async fn save_setup(s: S<'_>, setup: Setup) -> Res<()> {
    let st = s.store();
    let old = st.setup()?;
    if setup.markup > 100_000 || setup.tax > 10_000 || !(0..=1_000_000_000).contains(&setup.rate) {
        return fail("That rate is out of range. Check the number.");
    }
    let currency = currency_code(&setup.currency)?;
    st.save_setup(&Setup { ready: true, currency, tag: old.tag, ..setup })
}

#[tauri::command]
pub async fn open_workspace(app: AppHandle, sample: bool) -> Res<()> {
    blocking(app, move |s| s.open_workspace(sample)).await
}

#[tauri::command]
pub async fn reset_sample(app: AppHandle) -> Res<()> {
    blocking(app, |s| s.reset_sample()).await
}

/// Work that takes a while must not hold up the others.
async fn blocking<T: Send + 'static>(app: AppHandle, f: impl FnOnce(&AppState) -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|e| {
            tracing::error!("task: {e}");
            AppError::new("Something went wrong inside Kerfline. Your work is saved. Try again.")
        })?
}

// ---- jobs ----------------------------------------------------------------

#[tauri::command]
pub async fn jobs(s: S<'_>) -> Res<Vec<Row>> {
    s.store().rows()
}

/// A job and whether its plan still matches its parts and the stock.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    #[serde(flatten)]
    pub full: Full,
    pub fits: bool,
}

fn opened(st: &db::Store, id: &str) -> Res<Opened> {
    let full = st.full(id)?;
    let fits = match &full.plan {
        None => false,
        Some(_) if full.cut_at.is_some() => true,
        Some(p) => {
            let r = st.room()?;
            p.options == full.job.options && check(&full.job, &r.materials, &r.offcuts, &r.tapes, p).is_ok()
        }
    };
    Ok(Opened { full, fits })
}

#[tauri::command]
pub async fn job(s: S<'_>, id: String) -> Res<Opened> {
    opened(&s.store(), &id)
}

#[tauri::command]
pub async fn new_job(s: S<'_>, name: String) -> Res<String> {
    let st = s.store();
    let k = st.setup()?;
    st.add_job(&Job {
        name: name.trim().chars().take(120).collect(),
        unit: k.unit,
        costing: Costing { rate: k.rate, markup: k.markup, tax: k.tax, ..Default::default() },
        ..Default::default()
    })
}

fn valid(j: &Job) -> Res<()> {
    if j.parts.len() > table::MAX_ROWS {
        return fail(format!("A job holds up to {} rows of parts. Split it into two jobs.", table::MAX_ROWS));
    }
    let long = |s: &str, n: usize| s.chars().count() > n;
    for p in &j.parts {
        let size = |n: i64| (0..=MAX).contains(&n);
        if !size(p.length) || !size(p.width) || p.qty > 9999 || p.id.is_empty() {
            return fail(format!("“{}” has a size or quantity that is out of range.", p.label));
        }
        if long(&p.label, 200) || long(&p.group, 200) || long(&p.note, 1000) {
            return fail("A name or note is too long. Shorten it.");
        }
    }
    let c = &j.costing;
    let money = |n: i64| (0..=100_000_000_000).contains(&n);
    if long(&j.name, 200) || long(&j.client, 1000) || long(&c.note, 4000) || c.extras.len() > 500 {
        return fail("A text in this job is too long. Shorten it.");
    }
    if !money(c.rate) || c.extras.iter().any(|e| !money(e.cost) || e.qty > 100_000) || c.minutes > 600_000 || c.markup > 100_000 || c.tax > 10_000 {
        return fail("A price or time is out of range. Check the costs.");
    }
    Ok(())
}

/// Returns whether the plan still fits the job.
#[tauri::command]
pub async fn save_job(s: S<'_>, id: String, job: Job) -> Res<bool> {
    valid(&job)?;
    let st = s.store();
    st.save_job(&id, &job)?;
    Ok(opened(&st, &id)?.fits)
}

#[tauri::command]
pub async fn copy_job(s: S<'_>, id: String) -> Res<String> {
    let st = s.store();
    let mut j = st.full(&id)?.job;
    j.name = format!("{} (copy)", j.name).chars().take(200).collect();
    st.add_job(&j)
}

/// `kind` is `job`, `material`, `offcut` or `tape`.
#[tauri::command]
pub async fn delete_thing(s: S<'_>, kind: String, id: String, restore: bool) -> Res<()> {
    if !matches!(kind.as_str(), "job" | "material" | "offcut" | "tape") {
        return fail("That cannot be deleted.");
    }
    s.store().hide(&kind, &id, !restore)
}

#[tauri::command]
pub async fn set_progress(s: S<'_>, id: String, progress: Progress) -> Res<()> {
    if progress.len() > 5000 {
        return fail("That is more sheets than a job can have.");
    }
    s.store().save_progress(&id, &progress)
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Finished {
    pub sheets_taken: u32,
    pub offcuts_used: u32,
    pub offcuts_made: u32,
}

#[tauri::command]
pub async fn finish_job(s: S<'_>, id: String) -> Res<Finished> {
    let f = s.store().finish(&id)?;
    Ok(Finished {
        sheets_taken: f.taken.iter().map(|t| t.2).sum(),
        offcuts_used: f.offcuts_used.len() as u32,
        offcuts_made: f.offcuts_made.len() as u32,
    })
}

#[tauri::command]
pub async fn reopen_job(s: S<'_>, id: String) -> Res<()> {
    s.store().reopen(&id)
}

// ---- planning ------------------------------------------------------------

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Tick {
    /// Of the whole time, 0 to 1.
    pub share: f64,
    pub material: String,
    pub sheets: u32,
}

/// The search reports thousands of times a second; a window can show ten.
fn ten_a_second(on: Channel<Tick>) -> impl Fn(f64, String, u32) + Sync {
    let last = std::sync::Mutex::new(std::time::Instant::now());
    move |share, material, sheets| {
        if let Ok(mut t) = last.try_lock()
            && t.elapsed() >= Duration::from_millis(100)
        {
            *t = std::time::Instant::now();
            let _ = on.send(Tick { share, material, sheets });
        }
    }
}

fn plannable(j: &Job) -> Res<()> {
    let pieces = j.parts.iter().map(|p| p.qty as u64).sum::<u64>().min(u32::MAX as u64) as u32;
    if pieces > MOST_PIECES {
        return fail(format!("This job has {pieces} parts. Kerfline plans up to {MOST_PIECES} at once. Split it into smaller jobs."));
    }
    if pieces == 0 {
        return fail("Add a part first.");
    }
    Ok(())
}

/// `seconds` is for the whole job. Stopping early keeps the best plan so far.
#[tauri::command]
pub async fn plan_job(app: AppHandle, id: String, seconds: f64, on: Channel<Tick>) -> Res<Opened> {
    blocking(app, move |s| {
        let (full, room) = {
            let st = s.store();
            (st.full(&id)?, st.room()?)
        };
        if full.cut_at.is_some() {
            return fail("This job is marked as cut. Reopen it to plan again.");
        }
        plannable(&full.job)?;
        let (stop, forget) = s.begin();
        let r = Request { job: &full.job, materials: &room.materials, offcuts: &room.offcuts, tapes: &room.tapes };
        let tell = ten_a_second(on);
        let new = search(&r, seconds, &stop, &tell);
        if forget.load(Relaxed) {
            return Err(AppError::coded("stopped", "Planning was stopped."));
        }
        let mut new = new?;
        // Looking again must never make things worse.
        if let Some(old) = &full.plan
            && old.options == full.job.options
            && check(&full.job, &room.materials, &room.offcuts, &room.tapes, old).is_ok()
        {
            let o = full.job.options.objective;
            for m in &mut new.materials {
                if let Some(x) = old.materials.iter().find(|x| x.material.id == m.material.id)
                    && plan::rank(x, o) <= plan::rank(m, o)
                {
                    let proven = m.proven || x.proven;
                    *m = x.clone();
                    m.proven = proven;
                }
            }
            if new.materials == old.materials && new.parts == old.parts {
                // Nothing better was found, so the cuts already ticked off stay.
                return opened(&s.store(), &id);
            }
        }
        verify(&r, &new)?;
        let st = s.store();
        // The job may have been edited while the search ran; the window plans again then.
        st.save_plan(&id, Some(&new))?;
        opened(&st, &id)
    })
    .await
}

// ---- when it goes wrong at the saw ---------------------------------------

/// What lies on the bench now, with the last cut where it really went.
#[tauri::command]
pub async fn bench(s: S<'_>, id: String, wrong: Option<Wrong>) -> Res<Vec<Lying>> {
    let f = s.store().full(&id)?;
    let plan = f.plan.ok_or("Plan the cuts first.")?;
    Ok(rescue::bench(&plan, &f.progress, wrong.as_ref())?)
}

/// Ways to go on from what is on the bench, the best one first. Nothing is saved yet.
#[tauri::command]
pub async fn replan(app: AppHandle, id: String, trouble: Trouble, on: Channel<Tick>) -> Res<Vec<Rescue>> {
    blocking(app, move |s| {
        let (full, room) = {
            let st = s.store();
            (st.full(&id)?, st.room()?)
        };
        if full.cut_at.is_some() {
            return fail("This job is marked as cut. Reopen it first.");
        }
        let old = full.plan.ok_or("Plan the cuts first.")?;
        // Nobody is stopped halfway through a job that could be planned when it began.
        let count = |p: &[Part]| p.iter().map(|p| p.qty).sum::<u32>();
        if count(&full.job.parts) > count(&old.parts) {
            plannable(&full.job)?;
        }
        let r = Request { job: &full.job, materials: &room.materials, offcuts: &room.offcuts, tapes: &room.tapes };
        let (stop, forget) = s.begin();
        let tell = ten_a_second(on);
        let work = |anew: bool, from: f64| -> Res<Rescue> {
            let budget = budget(if anew { 1.6 } else { 0.9 });
            let seen = |t: f64, name: &str, n: usize| tell(from + t / 2.0, name.to_owned(), n as u32);
            let mut x = rescue::rescue(&r, &old, &full.progress, &trouble, anew, budget, &stop, &seen)?;
            x.plan.made_at = now();
            verify(&r, &x.plan)?;
            Ok(x)
        };
        // First with the sheets not begun left alone, then with everything open.
        let little = work(false, 0.0);
        let much = work(true, 0.5);
        if forget.load(Relaxed) {
            return Err(AppError::coded("stopped", "Planning was stopped."));
        }
        let rank = |x: &Rescue| match full.job.options.objective {
            Objective::Cost => (x.missing, x.cost, x.sheets as i64),
            _ => (x.missing, x.sheets as i64, x.cost),
        };
        let ways = match (little, much) {
            // Turning everything over has to be worth it.
            (Ok(a), Ok(b)) if rank(&b) < rank(&a) => vec![b, a],
            (Ok(a), _) => vec![a],
            (Err(_), Ok(b)) => vec![b],
            (Err(e), Err(_)) => return Err(e),
        };
        s.put_offer(Some(Offer {
            job: id,
            made_at: old.made_at,
            plans: ways.iter().map(|x| (x.plan.clone(), x.progress.clone())).collect(),
        }));
        Ok(ways)
    })
    .await
}

#[tauri::command]
pub async fn take_replan(s: S<'_>, id: String, way: u32) -> Res<Opened> {
    let stale = "The job has changed in the meantime. Work it out again.";
    let o = s.take_offer().filter(|o| o.job == id).ok_or(stale)?;
    let st = s.store();
    if st.full(&id)?.plan.is_none_or(|p| p.made_at != o.made_at) {
        return fail(stale);
    }
    let (plan, at) = o.plans.get(way as usize).ok_or(stale)?;
    st.save_rescue(&id, plan, at)?;
    opened(&st, &id)
}

/// Back to the plan and the ticks from before the last change at the saw.
#[tauri::command]
pub async fn go_back(s: S<'_>, id: String) -> Res<Opened> {
    let st = s.store();
    st.go_back(&id)?;
    opened(&st, &id)
}

// ---- comparing -----------------------------------------------------------

/// What one aim comes to for this job.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Aim {
    pub objective: Objective,
    pub sheets: u32,
    pub cost: i64,
    /// Share of the stock that becomes parts, in tenths of a percent.
    pub used: u32,
    /// Share that goes back to the rack.
    pub kept: u32,
    pub cuts: u32,
    /// How often the fence is moved.
    pub settings: u32,
    pub missing: u32,
}

/// All four aims, planned side by side.
#[tauri::command]
pub async fn compare(app: AppHandle, id: String, on: Channel<Tick>) -> Res<Vec<Aim>> {
    blocking(app, move |s| {
        let (full, room) = {
            let st = s.store();
            (opened(&st, &id)?, st.room()?)
        };
        let Opened { full, fits } = full;
        if full.cut_at.is_some() || full.progress.values().any(|n| *n > 0) {
            return fail("Cutting has begun, so the plan stays as it is.");
        }
        plannable(&full.job)?;
        let (stop, forget) = s.begin();
        let tell = ten_a_second(on);
        let mut aims = vec![];
        let mut plans = vec![];
        let all = [Objective::Waste, Objective::Sheets, Objective::Cost, Objective::Easy];
        for (i, objective) in all.into_iter().enumerate() {
            let mut job = full.job.clone();
            job.options.objective = objective;
            let r = Request { job: &job, materials: &room.materials, offcuts: &room.offcuts, tapes: &room.tapes };
            let p = search(&r, 1.6, &stop, &|t, name, n| tell((i as f64 + t) / 4.0, name, n))?;
            if forget.load(Relaxed) {
                return Err(AppError::coded("stopped", "Comparing was stopped."));
            }
            verify(&r, &p)?;
            plans.push(p);
        }
        // The plan of today takes part, so that nobody ends up with a worse one.
        let ids = |p: &Plan| p.materials.iter().map(|m| m.material.id.clone()).collect::<Vec<_>>();
        if let Some(p) = full.plan.as_ref().filter(|p| fits && ids(p) == ids(&plans[0])) {
            plans.insert(0, p.clone());
        }
        let plans: Vec<_> = (all.into_iter())
            .map(|objective| {
                let p = best_of(objective, &plans);
                aims.push(aim(objective, &p));
                (p, Progress::new())
            })
            .collect();
        for (p, _) in &plans {
            verify(&Request { job: &full.job, materials: &room.materials, offcuts: &room.offcuts, tapes: &room.tapes }, p)?;
        }
        let made_at = full.plan.map(|p| p.made_at).unwrap_or_default();
        s.put_offer(Some(Offer { job: id, made_at, plans }));
        Ok(aims)
    })
    .await
}

/// More than a workshop cuts from one list, and little enough to never run out of memory.
pub(crate) const MOST_PIECES: u32 = 10_000;

/// Any of the plans may turn out best for an aim it was not made for, and each material on its own.
pub(crate) fn best_of(objective: Objective, plans: &[Plan]) -> Plan {
    let mut best = plans[0].clone();
    best.options.objective = objective;
    for (n, m) in best.materials.iter_mut().enumerate() {
        let alone = |p: &Plan| Plan { materials: vec![p.materials[n].clone()], ..p.clone() };
        let p = plans.iter().min_by_key(|p| merit(objective, &alone(p)));
        *m = p.unwrap().materials[n].clone();
    }
    best
}

/// Smaller is better, by the figures that are shown side by side.
pub(crate) fn merit(objective: Objective, p: &Plan) -> [i128; 5] {
    let a = aim(objective, p);
    let sheets = p.materials.iter().flat_map(|m| &m.sheets);
    let area = sheets.map(|s| s.length as i128 * s.width as i128).sum::<i128>();
    let waste = 1000 - (a.used + a.kept) as i128;
    let [n, cost, cuts, settings] = [a.sheets as i128, a.cost as i128, a.cuts as i128, a.settings as i128];
    let [x, y, z, w] = match objective {
        Objective::Waste => [area, waste, settings, cuts],
        Objective::Sheets => [n, area, waste, settings],
        Objective::Cost => [cost, area, waste, settings],
        Objective::Easy => [n, settings, cuts, waste],
    };
    [a.missing as i128, x, y, z, w]
}

fn aim(objective: Objective, p: &Plan) -> Aim {
    let sheets: Vec<_> = p.materials.iter().flat_map(|m| &m.sheets).collect();
    let area = |l: i64, w: i64| l as i128 * w as i128;
    let whole = sheets.iter().map(|s| area(s.length, s.width)).sum::<i128>().max(1);
    let used: i128 = sheets.iter().flat_map(|s| &s.placed).map(|q| area(q.rect.l, q.rect.w)).sum();
    let kept: i128 = sheets.iter().flat_map(|s| &s.left).filter(|l| l.keep).map(|l| area(l.rect.l, l.rect.w)).sum();
    let mut settings = 0;
    for m in &p.materials {
        let mut last = None;
        for c in m.sheets.iter().flat_map(|s| &s.cuts) {
            let set = (c.axis == plan::Axis::Along, c.fence);
            settings += (last != Some(set)) as u32;
            last = Some(set);
        }
    }
    Aim {
        objective,
        sheets: sheets.len() as u32,
        cost: sheets.iter().map(|s| s.cost).sum(),
        used: (used * 1000 / whole) as u32,
        kept: (kept * 1000 / whole) as u32,
        cuts: sheets.iter().map(|s| s.cuts.len() as u32).sum(),
        settings,
        missing: p.materials.iter().flat_map(|m| &m.unplaced).map(|u| u.qty).sum(),
    }
}

/// Take one of the compared plans, with its aim.
#[tauri::command]
pub async fn take_aim(s: S<'_>, id: String, objective: Objective) -> Res<Opened> {
    let stale = "The job has changed in the meantime. Compare again.";
    let o = s.take_offer().filter(|o| o.job == id).ok_or(stale)?;
    let st = s.store();
    let f = st.full(&id)?;
    let (p, _) = o.plans.iter().find(|p| p.0.options.objective == objective).ok_or(stale)?;
    if f.job.parts != p.parts || f.plan.map(|p| p.made_at).unwrap_or_default() != o.made_at {
        return fail(stale);
    }
    let mut j = f.job;
    j.options.objective = objective;
    st.save_job(&id, &j)?;
    st.save_plan(&id, Some(p))?;
    opened(&st, &id)
}

/// Several jobs in one, so that they share sheets. The jobs themselves stay.
#[tauri::command]
pub async fn join_jobs(s: S<'_>, ids: Vec<String>) -> Res<String> {
    if !(2..=50).contains(&ids.len()) {
        return fail("Choose two or more jobs to cut together.");
    }
    let st = s.store();
    let k = st.setup()?;
    let mut all: Option<Job> = None;
    for id in &ids {
        let j = st.full(id)?.job;
        let name = if j.name.is_empty() { "Job".to_owned() } else { j.name.clone() };
        let first = all.is_none();
        let to = all.get_or_insert_with(|| Job {
            unit: j.unit,
            options: j.options,
            costing: Costing { rate: k.rate, markup: k.markup, tax: k.tax, ..Default::default() },
            ..Default::default()
        });
        to.name = if first { name.clone() } else { format!("{} + {name}", to.name) };
        for mut p in j.parts {
            p.id = db::new_id();
            p.group = if p.group.is_empty() { name.clone() } else { format!("{name}: {}", p.group) };
            p.group = p.group.chars().take(200).collect();
            to.parts.push(p);
        }
        to.costing.minutes = to.costing.minutes.saturating_add(j.costing.minutes);
        to.costing.extras.extend(j.costing.extras.into_iter().map(|e| Extra { id: db::new_id(), ..e }));
    }
    let mut j = all.unwrap_or_default();
    j.name = j.name.chars().take(200).collect();
    valid(&j)?;
    st.add_job(&j)
}

/// Share of the time, material, sheets so far.
type Seen<'a> = &'a (dyn Fn(f64, String, u32) + Sync);

fn budget(seconds: f64) -> Budget {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
    Budget { time: Duration::from_secs_f64(seconds), rounds: None, threads, seed: 1 }
}

pub fn search(r: &Request, seconds: f64, stop: &AtomicBool, seen: Seen) -> Res<Plan> {
    let names: Vec<&str> = r
        .materials
        .iter()
        .filter(|m| r.job.parts.iter().any(|p| p.material_id == m.id && p.qty > 0))
        .map(|m| m.name.as_str())
        .collect();
    let n = names.len().max(1) as f64;
    let seconds = if seconds.is_finite() { seconds.clamp(0.3, 300.0) } else { 2.0 };
    let mut p = plan::make(r, budget((seconds / n).max(0.25)), stop, &|i, t, sheets| {
        let name = names.get(i).copied().unwrap_or_default().to_owned();
        seen((i as f64 + t.clamp(0.0, 1.0)) / n, name, sheets as u32);
    });
    p.made_at = now();
    Ok(p)
}

/// The separate checker saws every sheet on paper before anyone sees the plan.
pub fn verify(r: &Request, p: &Plan) -> Res<()> {
    check(r.job, r.materials, r.offcuts, r.tapes, p).map(drop).map_err(|e| {
        tracing::error!("plan refused: {e:?}");
        AppError::new("Kerfline found a mistake in its own plan and threw it away. Plan the job again.")
    })
}

#[tauri::command]
pub async fn stop_planning(s: S<'_>, forget: bool) -> Res<()> {
    s.halt(forget);
    Ok(())
}

#[tauri::command]
pub async fn costs(s: S<'_>, id: String) -> Res<Option<Costs>> {
    let st = s.store();
    let f = st.full(&id)?;
    let r = st.room()?;
    Ok(f.plan.map(|p| work_out(&f.job.costing, &p, &r.materials, &r.tapes)))
}

// ---- stock room ----------------------------------------------------------

#[tauri::command]
pub async fn room(s: S<'_>) -> Res<Room> {
    s.store().room()
}

#[tauri::command]
pub async fn save_material(s: S<'_>, material: Material) -> Res<String> {
    let mut m = material;
    m.name = m.name.trim().to_owned();
    if m.name.is_empty() || m.name.chars().count() > 120 {
        return fail("Give the material a name of up to 120 letters.");
    }
    if !(0..=50 * MM).contains(&m.kerf) {
        return fail("The saw cut must be between 0 and 50 mm wide.");
    }
    let t = m.trim;
    if [t.left, t.right, t.top, t.bottom].iter().any(|n| !(0..=500 * MM).contains(n)) {
        return fail("Trim up to 500 mm from each edge.");
    }
    if !(0..=1000 * MM).contains(&m.thickness) || m.keep_length < 0 || m.keep_width < 0 {
        return fail("Check the thickness and the size of offcuts to keep.");
    }
    if m.sizes.len() > 100 {
        return fail("A material can have up to 100 sizes.");
    }
    for z in &mut m.sizes {
        let ok = |n: i64| n > 0 && n <= MAX;
        if m.kind == Kind::Length {
            z.width = 0;
        }
        if !ok(z.length) || (m.kind == Kind::Sheet && !ok(z.width)) {
            return fail("Every size needs a length and a width.");
        }
        if !(0..=1_000_000_000).contains(&z.cost) || z.on_hand > 100_000 {
            return fail("Check the price and the number on hand.");
        }
        if z.id.is_empty() {
            z.id = db::new_id();
        }
    }
    if m.id.is_empty() {
        m.id = db::new_id();
    }
    s.store().put("material", &m.id, &m)?;
    Ok(m.id)
}

#[tauri::command]
pub async fn save_offcut(s: S<'_>, offcut: Offcut) -> Res<String> {
    let st = s.store();
    let mut o = offcut;
    let materials: Vec<Material> = st.all("material")?;
    let m = materials.iter().find(|m| m.id == o.material_id).ok_or("Choose the material of this offcut.")?;
    let ok = |n: i64| n > 0 && n <= MAX;
    if !ok(o.length) || (m.kind == Kind::Sheet && !ok(o.width)) {
        return fail("An offcut needs a length and a width.");
    }
    if m.kind == Kind::Length {
        o.width = 0;
    }
    if o.id.is_empty() {
        o.id = db::new_id();
    }
    o.tag = o.tag.trim().chars().take(20).collect();
    if o.tag.is_empty() {
        let mut k = st.setup()?;
        k.tag += 1;
        o.tag = format!("K{}", k.tag);
        st.save_setup(&k)?;
    }
    st.put("offcut", &o.id, &o)?;
    Ok(o.id)
}

#[tauri::command]
pub async fn save_tape(s: S<'_>, tape: Tape) -> Res<String> {
    let mut t = tape;
    t.name = t.name.trim().to_owned();
    if t.name.is_empty() || t.name.chars().count() > 120 {
        return fail("Give the tape a name of up to 120 letters.");
    }
    if !(0..=20 * MM).contains(&t.thickness) || !(0..=100_000_000).contains(&t.cost_per_m) {
        return fail("Check the thickness and the price of the tape.");
    }
    if t.id.is_empty() {
        t.id = db::new_id();
    }
    s.store().put("tape", &t.id, &t)?;
    Ok(t.id)
}

// ---- parts from elsewhere ------------------------------------------------

#[tauri::command]
pub async fn read_table(text: String) -> Res<Table> {
    if text.len() > 10 << 20 {
        return fail("That is too much to paste at once. Save it as a CSV file and import that.");
    }
    Ok(table::read(&text)?)
}

fn table_file(p: &Path) -> Res<Table> {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    if !matches!(ext.as_str(), "csv" | "tsv" | "txt") {
        return fail("Kerfline reads CSV files. In your spreadsheet, choose Save as and then CSV, or copy the cells and paste them here.");
    }
    if std::fs::metadata(p)?.len() > 10 << 20 {
        return fail("This file is larger than 10 MB. Split it into smaller ones.");
    }
    Ok(table::read(&table::decode(&std::fs::read(p)?))?)
}

#[tauri::command]
pub async fn choose_table(s: S<'_>) -> Res<Option<Table>> {
    let p = s.desk.pick_open("Choose a parts list", "CSV", &["csv", "tsv", "txt"]);
    p.map(|p| table_file(&p)).transpose()
}

#[tauri::command]
pub async fn drop_table(path: String) -> Res<Table> {
    table_file(Path::new(&path))
}

#[tauri::command]
pub async fn table_parts(s: S<'_>, table: Table, unit: Unit, material: String) -> Res<Imported> {
    let r = s.store().room()?;
    let mut i = table::parts(&table, unit, &r.materials, &r.tapes, &material);
    for p in &mut i.parts {
        p.id = db::new_id();
    }
    Ok(i)
}

#[tauri::command]
pub async fn build_template(s: S<'_>, spec: Spec, unit: Unit) -> Res<Built> {
    let m: Vec<Material> = s.store().all("material")?;
    let mut b = templates::build(&spec, &m, unit)?;
    for p in &mut b.parts {
        p.id = db::new_id();
    }
    Ok(b)
}

// ---- paper and files -----------------------------------------------------

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub token: String,
    /// Width and height of each page in points.
    pub pages: Vec<(f32, f32)>,
}

#[tauri::command]
pub async fn preview(app: AppHandle, id: String, what: Print) -> Res<Preview> {
    blocking(app, move |s| {
        let (f, r, k) = {
            let st = s.store();
            (st.full(&id)?, st.room()?, st.setup()?)
        };
        let Some(p) = &f.plan else { return fail("Plan the cuts first. Then there is something to print.") };
        let c = work_out(&f.job.costing, p, &r.materials, &r.tapes);
        let date = today().strftime("%-d %b %Y").to_string();
        let bytes = pdf::render(&what, &f.job, p, &c, &k.shop, &k.currency, &date)?;
        let pages = pdf::page_sizes(bytes.clone())?;
        Ok(Preview { token: s.show(bytes), pages })
    })
    .await
}

fn shown(s: &AppState, token: &str) -> Res<Vec<u8>> {
    s.shown(token).ok_or(AppError::new("This preview has gone. Open it again."))
}

fn save(path: &Path, bytes: &[u8]) -> Res<String> {
    use std::io::Write;
    let dir = path.parent().ok_or("Choose a folder to save to.")?;
    let mut t = tempfile::NamedTempFile::new_in(dir)?;
    t.write_all(bytes)?;
    t.persist(path).map_err(|e| AppError::from(e.error))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn save_pdf(s: S<'_>, token: String, name: String) -> Res<Option<String>> {
    let b = shown(&s, &token)?;
    let p = s.desk.pick_save(&format!("{}.pdf", file_name(&name)));
    p.map(|p| save(&p, &b)).transpose()
}

#[tauri::command]
pub async fn printers() -> Res<Vec<crate::print::Printer>> {
    crate::print::printers()
}

#[tauri::command]
pub async fn print_pages(app: AppHandle, token: String, name: String, printer: String, copies: u32) -> Res<()> {
    blocking(app, move |s| {
        let b = shown(s, &token)?;
        let out = s.desk.print_to(&printer)?;
        crate::print::print(&printer, &file_name(&name), b, copies, out.as_deref())
    })
    .await
}

/// Open the pages in the system's PDF viewer, to be printed there. The file stays in the data
/// folder, where other people on this computer cannot reach it, until the next start.
#[tauri::command]
pub async fn open_pdf(s: S<'_>, token: String, name: String) -> Res<()> {
    let b = shown(&s, &token)?;
    let dir = s.root.join(PRINT_DIR);
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(format!("{}.pdf", file_name(&name)));
    save(&p, &b)?;
    s.desk.open_path(&p)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Parts,
    Cuts,
    Shopping,
    Dxf,
    /// A page for a phone at the saw.
    Workshop,
}

#[tauri::command]
pub async fn export_job(s: S<'_>, id: String, kind: FileKind) -> Res<Option<String>> {
    let (f, r, k) = {
        let st = s.store();
        (st.full(&id)?, st.room()?, st.setup()?)
    };
    let plan = || f.plan.as_ref().ok_or(AppError::new("Plan the cuts first. Then there is something to export."));
    let u = f.job.unit;
    let (what, ext, bytes) = match kind {
        FileKind::Parts => ("parts", "csv", export::parts_csv(&f.job, &r.materials, &r.tapes)?),
        FileKind::Cuts => ("cuts", "csv", export::cuts_csv(plan()?, u)?),
        FileKind::Shopping => {
            let c = work_out(&f.job.costing, plan()?, &r.materials, &r.tapes);
            ("shopping list", "csv", export::shopping_csv(&c, u, &k.currency)?)
        }
        FileKind::Dxf => ("plan", "dxf", export::dxf(plan()?, u).into_bytes()),
        FileKind::Workshop => {
            let done = |m: &str, n: usize| f.progress.get(&rescue::key(m, n)).copied().unwrap_or(0);
            ("for the workshop", "html", export::workshop(&f.job, plan()?, &done).into_bytes())
        }
    };
    let name = format!("{} {what}.{ext}", file_name(&f.job.name));
    s.desk.pick_save(&name).map(|p| save(&p, &bytes)).transpose()
}

#[tauri::command]
pub async fn reveal(s: S<'_>, path: String) -> Res<()> {
    s.desk.reveal(Path::new(&path))
}

// ---- the app itself ------------------------------------------------------

const AUTHOR_URL: &str = "https://fabwaseem.com/";
const SOURCE_URL: &str = "https://github.com/fabwaseem/kerfline";

#[tauri::command]
pub async fn open_author(s: S<'_>) -> Res<()> {
    s.desk.open_url(AUTHOR_URL)
}

#[tauri::command]
pub async fn open_source_code(s: S<'_>) -> Res<()> {
    s.desk.open_url(SOURCE_URL)
}

/// The licence of Kerfline itself.
#[tauri::command]
pub async fn open_licence(app: AppHandle, s: S<'_>) -> Res<()> {
    let dir = app.path().resource_dir().map_err(|e| e.to_string())?;
    s.desk.open_path(&dir.join("LICENSE.txt"))
}

/// The licences of the open-source software inside Kerfline.
#[tauri::command]
pub async fn open_notices(app: AppHandle, s: S<'_>) -> Res<()> {
    let dir = app.path().resource_dir().map_err(|e| e.to_string())?;
    s.desk.open_path(&dir.join("THIRD_PARTY.txt"))
}

#[tauri::command]
pub async fn open_data_folder(s: S<'_>) -> Res<()> {
    s.desk.open_path(&s.root)
}

#[tauri::command]
pub async fn export_all(s: S<'_>) -> Res<Option<String>> {
    let sample = if s.prefs().sample { "sample " } else { "" };
    let Some(path) = s.desk.pick_save(&format!("Kerfline {sample}{}.zip", today())) else {
        return Ok(None);
    };
    s.store().export_all(&path)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Replace the open workspace with a backup. The current one stays in the data folder.
#[tauri::command]
pub async fn restore_all(s: S<'_>) -> Res<bool> {
    let Some(zip) = s.desk.pick_open("Choose a Kerfline backup", "Backup", &["zip"]) else {
        return Ok(false);
    };
    let name = format!("restored-{}", now().replace([':', 'Z'], "").replace('T', "-"));
    let into = s.root.join(&name);
    if into.exists() {
        return fail("A backup was restored a moment ago. Wait a second and try again.");
    }
    if let Err(e) = db::unpack(&zip, &into) {
        // Only ever removes the folder made just now.
        let _ = std::fs::remove_dir_all(&into);
        return Err(e);
    }
    s.adopt(name)?;
    Ok(true)
}

/// Keep the screen on while someone stands at the saw.
#[tauri::command]
pub async fn stay_awake(app: AppHandle, on: bool) -> Res<()> {
    // Windows ties this to the thread that asked, so ask from the one that lives longest.
    app.run_on_main_thread(move || crate::desk::stay_awake(on))
        .map_err(|_| AppError::new("The screen could not be kept on. Set a longer screen time in the system settings."))
}
