//! Undo and redo over whole project values (project.rs), so every editor gets undo for free.

use crate::project::Project;

/// Steps kept; older ones are dropped.
pub const LIMIT: usize = 200;

pub struct History {
    pub past: Vec<Project>,
    pub present: Project,
    pub future: Vec<Project>,
    /// The last change's tag: a run of changes with one tag (a drag, typing) is one step.
    last_tag: Option<String>,
    /// Shelved assets that changes since this was last taken brought into the game by naming
    /// them (a door to a shelved scene): the window says so.
    pub unshelved: Vec<String>,
}

impl History {
    pub fn new(p: Project) -> Self {
        History { past: vec![], present: p, future: vec![], last_tag: None, unshelved: vec![] }
    }

    /// Record a change. Changes with the same `tag` in a row merge into one undo step.
    pub fn apply(&mut self, next: Project, tag: Option<&str>) {
        if next.same(&self.present) {
            return;
        }
        // Naming a shelved asset adds it to the game, in the same step.
        let asked = crate::shelf::list(&next);
        let next = crate::shelf::settle(&self.present, next);
        // A layered background's flattened picture follows its layers, in the same step.
        let next = crate::layers::settle(&self.present, &next);
        let after = crate::shelf::list(&next);
        self.unshelved.extend(asked.into_iter().filter(|id| !after.contains(id)));
        self.future.clear();
        if tag.is_some() && tag == self.last_tag.as_deref() {
            self.present = next;
            return;
        }
        self.past.push(std::mem::replace(&mut self.present, next));
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        self.last_tag = tag.map(str::to_owned);
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.past.pop() {
            self.future.insert(0, std::mem::replace(&mut self.present, p));
            self.last_tag = None;
        }
    }

    pub fn redo(&mut self) {
        if !self.future.is_empty() {
            let p = self.future.remove(0);
            self.past.push(std::mem::replace(&mut self.present, p));
            self.last_tag = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn named(p: &Project, n: &str) -> Project {
        p.with_file("n.txt", Some(n.as_bytes().to_vec()))
    }

    #[test]
    fn undoes_redoes_and_merges_tagged_runs() {
        let a = example();
        let mut h = History::new(a.clone());
        h.apply(named(&a, "b"), None);
        h.apply(named(&a, "c"), None);
        h.undo();
        assert_eq!(h.present.files["n.txt"].as_slice(), b"b");
        h.redo();
        assert_eq!(h.present.files["n.txt"].as_slice(), b"c");
        h.undo();
        h.apply(named(&a, "d"), None);
        assert!(h.future.is_empty(), "a new edit drops the redo steps");
        for n in ["x", "xy", "xyz"] {
            h.apply(named(&a, n), Some("name"));
        }
        assert_eq!(h.past.len(), 3);
        h.apply(named(&a, "other"), Some("id"));
        assert_eq!(h.past.len(), 4);
        for _ in 0..10 {
            h.undo();
        }
        assert!(h.present.same(&a));
    }

    #[test]
    fn keeps_a_limited_number_of_steps() {
        let mut h = History::new(example());
        for i in 0..LIMIT + 20 {
            let next = named(&h.present, &i.to_string());
            h.apply(next, None);
        }
        assert_eq!(h.past.len(), LIMIT);
    }
}
