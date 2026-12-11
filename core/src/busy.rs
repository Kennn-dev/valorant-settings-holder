//! Who may touch Riot sessions right now: shop reads (per account) and
//! account operations (switch / add / sign out) exclude each other, so a
//! switch can never place a session that a read is about to spend.

use std::collections::HashSet;

#[derive(Default, Debug)]
pub struct Gate {
    reading: HashSet<String>,
    switching: bool,
}

impl Gate {
    /// Start reading `id`'s shop; false while a switch runs or `id` is
    /// already being read.
    pub fn begin_read(&mut self, id: &str) -> bool {
        !self.switching && self.reading.insert(id.to_string())
    }

    pub fn end_read(&mut self, id: &str) {
        self.reading.remove(id);
    }

    /// Start a switch / add / sign-out; false while any read or switch runs.
    pub fn begin_switch(&mut self) -> bool {
        if self.switching || !self.reading.is_empty() {
            return false;
        }
        self.switching = true;
        true
    }

    pub fn end_switch(&mut self) {
        self.switching = false;
    }

    /// Nothing holds a session mid-rotation (safe to quit or update).
    pub fn is_idle(&self) -> bool {
        self.reading.is_empty() && !self.switching
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_waits_for_reads_and_reads_wait_for_switch() {
        let mut g = Gate::default();
        assert!(g.begin_read("a"));
        assert!(!g.begin_switch(), "read in flight");
        g.end_read("a");
        assert!(g.begin_switch());
        assert!(!g.begin_read("b"), "switch in flight");
        g.end_switch();
        assert!(g.begin_read("b"));
    }

    #[test]
    fn same_account_read_once() {
        let mut g = Gate::default();
        assert!(g.begin_read("a"));
        assert!(!g.begin_read("a"));
        assert!(g.begin_read("b"));
        assert!(!g.is_idle());
        g.end_read("a");
        g.end_read("b");
        assert!(g.is_idle());
    }
}
