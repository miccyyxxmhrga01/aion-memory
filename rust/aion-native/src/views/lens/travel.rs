//! Event playback over the current Context Lens selection. Dates indicate
//! activity, never an assertion about the note's text or links on that day.
use aion_core::{history, lens::Index, Vault};
use chrono::{Local, NaiveDate};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Dates {
    pub created: Option<NaiveDate>,
    pub updated: Option<NaiveDate>,
    pub archived: Vec<NaiveDate>,
}

impl Dates {
    fn first(&self) -> Option<NaiveDate> {
        self.created
            .into_iter()
            .chain(self.updated)
            .chain(self.archived.iter().copied())
            .min()
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Counts {
    pub created: usize,
    pub updated: usize,
    pub archived: usize,
}

#[derive(Default)]
struct Day {
    counts: Counts,
    changed: BTreeSet<String>,
    arrived: Vec<String>,
}

#[derive(Default)]
pub(super) struct Travel {
    dates: BTreeMap<String, Dates>,
    days: Vec<NaiveDate>,
    events: Vec<Day>,
    visible: BTreeSet<String>,
    pos: usize,
    start: usize,
    end: usize,
    next_tick: Option<f64>,
    notice: String,
}

impl Travel {
    pub fn rebuild(&mut self, vault: &Vault, index: &Index, ids: &[usize]) {
        let entries = ids.iter().filter_map(|&id| index.entries.get(id));
        let archives = history::revision_times(vault, entries.clone().map(|e| &e.note));
        let mut skipped = 0;
        let mut dates = BTreeMap::new();
        for entry in entries {
            let note = &entry.note;
            let mut recorded = Dates {
                created: entry.created,
                updated: entry.updated,
                archived: Vec::new(),
            };
            match archives
                .as_ref()
                .and_then(|map| map.get(note.path.as_str()))
            {
                Some(Ok(times)) => {
                    for time in times {
                        let day = time.with_timezone(&Local).date_naive();
                        if recorded.created.is_some_and(|c| day < c) {
                            skipped += 1;
                        } else {
                            recorded.archived.push(day);
                        }
                    }
                    recorded.archived.sort_unstable();
                }
                Some(Err(_)) => skipped += 1,
                None => {}
            }
            dates.insert(note.path.clone(), recorded);
        }
        *self = Self::index_dates(dates, archives.is_some(), skipped);
    }

    fn index_dates(dates: BTreeMap<String, Dates>, enabled: bool, skipped: usize) -> Self {
        let mut by_day = BTreeMap::<NaiveDate, Day>::new();
        let mut visible = BTreeSet::new();
        let mut incomplete = 0;
        let mut archived = 0;
        for (path, d) in &dates {
            let Some(first) = d.first() else { continue };
            if d.created.is_none() || d.updated.is_none() {
                incomplete += 1;
            }
            visible.insert(path.clone());
            by_day.entry(first).or_default().arrived.push(path.clone());
            let mut record = |day, kind: fn(&mut Counts) -> &mut usize| {
                let event = by_day.entry(day).or_default();
                event.changed.insert(path.clone());
                *kind(&mut event.counts) += 1;
            };
            if let Some(day) = d.created {
                record(day, |c| &mut c.created);
            }
            // Equal dates are normal for new notes and do not prove a second edit.
            if let Some(day) = d.updated.filter(|day| Some(*day) != d.created) {
                record(day, |c| &mut c.updated);
            }
            for &day in &d.archived {
                record(day, |c| &mut c.archived);
                archived += 1;
            }
        }
        let mut info = Vec::new();
        match by_day.len() {
            0 => info.push("No dated activity".to_string()),
            1 => info.push("One recorded day".to_string()),
            _ => {}
        }
        info.push(match (enabled, archived) {
            (false, _) => "History off or unavailable".into(),
            (_, 0) => "No saved revisions in view".into(),
            (_, 1) => "1 saved revision".into(),
            _ => format!("{archived} saved revisions"),
        });
        if skipped > 0 {
            info.push(format!(
                "{} history gap{}",
                skipped,
                if skipped == 1 { "" } else { "s" }
            ));
        }
        if dates.len() > visible.len() {
            info.push(format!("{} undated excluded", dates.len() - visible.len()));
        }
        if incomplete > 0 {
            info.push(format!("{incomplete} with partial dates"));
        }
        info.push("Current text and links only".into());
        let pos = by_day.len().saturating_sub(1);
        let (days, events) = by_day.into_iter().unzip();
        Self {
            dates,
            days,
            events,
            pos,
            start: 0,
            end: pos,
            visible,
            next_tick: None,
            notice: info.join(" · "),
        }
    }

    pub fn notice(&self) -> String {
        self.notice.clone()
    }
    pub fn dates(&self, path: &str) -> Option<&Dates> {
        self.dates.get(path)
    }
    /// Map placement uses the first recorded event in the playback range,
    /// even if the memory was originally created long before that range.
    pub fn layer_day(&self, path: &str, playing_range: bool) -> Option<NaiveDate> {
        let dates = self.dates(path)?;
        if !playing_range {
            return dates.first();
        }
        let interval = *self.days.get(self.start)?..=*self.days.get(self.end)?;
        dates
            .created
            .into_iter()
            .chain(dates.updated)
            .chain(dates.archived.iter().copied())
            .filter(|day| interval.contains(day))
            .min()
    }

    pub fn days(&self) -> &[NaiveDate] {
        &self.days
    }
    pub fn position(&self) -> usize {
        self.pos
    }
    pub fn date(&self) -> Option<NaiveDate> {
        self.days.get(self.pos).copied()
    }
    pub fn visible(&self) -> &BTreeSet<String> {
        &self.visible
    }
    pub fn changed(&self) -> &BTreeSet<String> {
        static EMPTY: BTreeSet<String> = BTreeSet::new();
        self.events.get(self.pos).map_or(&EMPTY, |day| &day.changed)
    }
    pub fn counts(&self) -> Counts {
        self.events
            .get(self.pos)
            .map_or(Counts::default(), |day| day.counts)
    }

    pub fn range(&self) -> (usize, usize) {
        (self.start, self.end)
    }

    // Each memory enters on its first recorded event in the chosen interval.
    // Recompute arrivals only when the boundaries change, never every frame.
    pub fn set_range(&mut self, start: usize, end: usize) {
        if start > end || end >= self.days.len() {
            return;
        }
        self.pause();
        self.start = start;
        self.end = end;
        self.pos = end;
        self.visible.clear();
        for day in &mut self.events[start..=end] {
            day.arrived.clear();
            for path in &day.changed {
                if self.visible.insert(path.clone()) {
                    day.arrived.push(path.clone());
                }
            }
        }
    }

    pub fn seek(&mut self, position: usize) {
        self.pause();
        self.move_to(position.clamp(self.start, self.end));
    }
    pub fn step(&mut self, delta: i32) {
        self.seek(self.pos.saturating_add_signed(delta as isize));
    }
    pub fn playing(&self) -> bool {
        self.next_tick.is_some()
    }
    pub fn pause(&mut self) {
        self.next_tick = None;
    }
    pub fn toggle(&mut self, now: f64) {
        if self.playing() || self.start == self.end || !now.is_finite() {
            self.pause();
            return;
        }
        if self.pos == self.end {
            self.move_to(self.start);
        }
        self.next_tick = Some(now + 1.);
    }
    pub fn tick(&mut self, now: f64) -> bool {
        if !now.is_finite() || self.next_tick.is_none_or(|due| now < due) {
            return false;
        }
        // A late frame advances only once, even after the window was hidden.
        self.move_to(self.pos + 1);
        self.next_tick = (self.pos < self.end).then_some(now + 1.);
        true
    }

    fn move_to(&mut self, pos: usize) {
        // Store each arrival once, applying only the days crossed by a seek.
        while self.pos > pos {
            for path in &self.events[self.pos].arrived {
                self.visible.remove(path);
            }
            self.pos -= 1;
        }
        while self.pos < pos {
            self.pos += 1;
            self.visible
                .extend(self.events[self.pos].arrived.iter().cloned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_core::lens::{Filter, Scope};
    use std::fs;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, d).unwrap()
    }

    fn fixture() -> (tempfile::TempDir, Vault, Index) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("Memories")).unwrap();
        fs::create_dir(root.join("Sessions")).unwrap();
        fs::write(root.join("Memory Index.md"), "# Test").unwrap();
        for (name, project, fields) in [
            ("Brief", "Atlas", "created: 2026-06-01\nupdated: 2026-06-05"),
            ("Check", "Atlas", "date: 2026-06-03T23:11:07+08:00"),
            ("Missing", "Atlas", "created: invalid\nupdated: 2026-02-30"),
            (
                "Reversed",
                "Atlas",
                "created: 2026-06-03\nupdated: 2026-05-03",
            ),
            ("Edit", "Atlas", "updated: 2026-06-05"),
            ("Old", "Atlas", "created: 2020-01-01\nstatus: superseded"),
            (
                "Other",
                "Boreal",
                "created: 2026-06-12\nupdated: 2026-06-12",
            ),
        ] {
            fs::write(
                root.join(format!("Memories/{name}.md")),
                format!("---\nproject: {project}\n{fields}\n---\n# {name}\n[[Other]] [[Old]]"),
            )
            .unwrap();
        }
        let vault = Vault::detect(root.to_path_buf(), None).unwrap();
        let index = Index::load(&vault);
        (temp, vault, index)
    }

    fn select(index: &Index, project: &str) -> Vec<usize> {
        index.select(&Filter {
            scope: Scope::Project(project.into()),
            ..Filter::default()
        })
    }

    #[test]
    fn timeline_follows_selection_without_file_dates_or_link_expansion() {
        let (_temp, vault, index) = fixture();
        let mut t = Travel::default();
        t.rebuild(&vault, &index, &select(&index, "Atlas"));
        assert_eq!(t.days(), [day(1), day(3), day(5)]);
        assert_eq!(t.position(), 2);
        assert_eq!(t.date(), Some(day(5)));
        assert_eq!(
            t.counts(),
            Counts {
                updated: 2,
                ..Counts::default()
            }
        );
        assert_eq!(t.visible().len(), 4);
        assert_eq!(t.changed().len(), 2);
        assert!(t.changed().contains("Memories/Edit.md"));
        assert!(t.notice().contains("1 undated excluded"));
        assert!(t.notice().contains("3 with partial dates"));
        assert!(t.dates("Memories/Old.md").is_none());
        assert!(t.dates("Memories/Other.md").is_none());
        assert_eq!(t.dates("Memories/Reversed.md").unwrap().updated, None);
        let missing = index
            .entries
            .iter()
            .find(|e| e.note.title == "Missing")
            .unwrap();
        assert_eq!(missing.created.or(missing.updated), None);
        t.seek(0);
        assert_eq!(
            t.visible(),
            &BTreeSet::from(["Memories/Brief.md".to_owned()])
        );
        t.step(1);
        assert_eq!(t.visible().len(), 3);
        assert_eq!(t.counts().created, 2);
        t.toggle(0.);
        assert!(t.playing());
        t.rebuild(&vault, &index, &select(&index, "Boreal"));
        assert!(!t.playing());
        assert_eq!(t.days(), [day(12)]);
        assert_eq!(
            t.visible(),
            &BTreeSet::from(["Memories/Other.md".to_owned()])
        );
        assert_eq!(t.counts().updated, 0);
        assert!(t.notice().contains("One recorded day"));
        t.toggle(1.);
        assert!(!t.playing());
    }

    #[test]
    fn empty_and_incomplete_histories_report_gaps_without_playback() {
        let mut t = Travel::index_dates(BTreeMap::new(), false, 0);
        t.seek(usize::MAX);
        t.step(-1);
        t.toggle(0.);
        assert!(t.days().is_empty() && t.visible().is_empty() && t.changed().is_empty());
        assert_eq!(t.date(), None);
        assert_eq!(t.counts(), Counts::default());
        assert!(!t.playing() && !t.tick(5.));
        assert!(t.notice().contains("No dated activity") && t.notice().contains("History off"));
        let t = Travel::index_dates(
            BTreeMap::from([("Undated".into(), Dates::default())]),
            true,
            1,
        );
        assert!(t.days().is_empty() && t.visible().is_empty());
        assert!(t.notice().contains("No saved revisions"));
        assert!(t.notice().contains("1 history gap"));
        assert!(t.notice().contains("1 undated excluded"));
    }

    #[test]
    fn playback_respects_an_inclusive_activity_range() {
        let (_dir, v, ix) = fixture();
        let mut t = Travel::default();
        t.rebuild(&v, &ix, &select(&ix, "Atlas"));
        t.set_range(1, 2);
        assert_eq!(t.visible().len(), 4);
        t.toggle(0.);
        assert_eq!(t.position(), 1);
        assert_eq!(t.visible().len(), 2);
        assert!(t.tick(1.));
        assert_eq!(t.visible().len(), 4);
        t.set_range(0, 1);
        t.step(1);
        assert_eq!(t.position(), 1);
        assert_eq!(t.visible().len(), 3);
        t.set_range(2, 2);
        t.toggle(0.);
        assert!(!t.playing());
        assert_eq!(t.visible(), t.changed());
    }

    #[test]
    fn playback_observes_real_events_and_stops_at_the_end() {
        let dates = BTreeMap::from([
            (
                "a".into(),
                Dates {
                    created: Some(day(1)),
                    updated: Some(day(20)),
                    archived: vec![day(7), day(7)],
                },
            ),
            (
                "b".into(),
                Dates {
                    archived: vec![day(7)],
                    ..Default::default()
                },
            ),
        ]);
        let mut t = Travel::index_dates(dates, true, 0);
        assert_eq!(t.days(), [day(1), day(7), day(20)]);
        t.toggle(3.);
        assert_eq!(t.date(), Some(day(1)));
        assert_eq!(t.visible().len(), 1);
        assert!(!t.tick(3.5));
        assert!(t.tick(10.));
        assert_eq!(t.date(), Some(day(7)));
        assert_eq!(t.counts().archived, 3);
        assert_eq!(t.visible().len(), 2);
        assert_eq!(t.changed().len(), 2);
        t.toggle(10.5);
        assert!(!t.tick(11.));
        t.toggle(12.);
        assert!(t.tick(13.));
        assert_eq!(t.date(), Some(day(20)));
        assert!(!t.playing() && !t.tick(14.));
        assert_eq!(t.changed(), &BTreeSet::from(["a".to_string()]));
        t.toggle(15.);
        t.step(1);
        assert_eq!(t.position(), 1);
        assert!(!t.playing());
        t.step(i32::MIN);
        assert_eq!(t.position(), 0);
        t.seek(usize::MAX);
        assert_eq!(t.position(), 2);
        assert_eq!(t.visible().len(), 2);
    }
}
