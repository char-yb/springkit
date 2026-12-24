//! Version-aware catalog and local filtering.
use super::App;
use std::collections::BTreeSet;

impl App {
    pub fn compatible(&mut self, id: u64, ids: BTreeSet<String>) {
        if id == self.generation {
            self.allowed = Some(ids);
            self.hit = 0;
            if self.draft.selected.iter().any(|id| self.incompatible(id)) {
                self.query.clear();
                if self.mode == super::Mode::Search {
                    self.cursor = 0;
                }
            }
        }
    }

    pub fn incompatible(&self, id: &str) -> bool {
        self.allowed.as_ref().is_some_and(|set| !set.contains(id))
    }

    pub fn results(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let mut results: Vec<_> = self
            .draft
            .catalog
            .iter()
            .enumerate()
            .filter(|(_, (cat, item))| {
                (self.draft.selected.contains(&item.id)
                    || self
                        .allowed
                        .as_ref()
                        .is_some_and(|set| set.contains(&item.id)))
                    && [cat, &item.name, &item.id]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        results.sort_by_key(|&index| !self.incompatible(&self.draft.catalog[index].1.id));
        results
    }

    pub(super) fn dependency_key(&mut self, k: super::Key) {
        use super::Mode;
        use crate::app::Key::*;
        let rows = self.results();
        match k {
            Up => self.hit = self.hit.saturating_sub(1),
            Down => self.hit = (self.hit + 1).min(rows.len().saturating_sub(1)),
            Char(' ') if !rows.is_empty() => {
                let id = &self.draft.catalog[rows[self.hit]].1.id;
                if !self.draft.selected.remove(id) {
                    self.draft.selected.insert(id.clone());
                }
                self.hit = self.hit.min(self.results().len().saturating_sub(1));
            }
            Enter => {
                self.scroll = 0;
                self.mode = Mode::Review;
            }
            _ => {}
        }
    }
}
