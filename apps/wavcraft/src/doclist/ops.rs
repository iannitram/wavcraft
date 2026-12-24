use super::DocList;

impl<T> DocList<T> {
    /// A new document is about to become current, at the end. `old` is the document that was
    /// current (`None` when nothing was open); it is parked where it was.
    pub fn add(&mut self, old: Option<T>) {
        if let Some(old) = old {
            self.parked.insert(self.current.min(self.parked.len()), old);
            self.current = self.parked.len();
        } else {
            self.current = self.parked.len();
        }
    }

    /// Make document `i` current. `old` is the current one, parked in its place. Returns the
    /// document to load into the window's fields, or gives `old` back when `i` is out of range.
    pub fn switch(&mut self, i: usize, old: T) -> Result<T, T> {
        if i > self.parked.len() {
            return Err(old);
        }
        // Re-insert the outgoing current doc at its logical slot first so `i` addresses the full list consistently.
        self.parked.insert(self.current.min(self.parked.len()), old);
        self.current = i;
        Ok(self.parked.remove(i))
    }

    /// The current document was closed: the one that takes its place (the next, or the last),
    /// or `None` when it was the only one.
    pub fn close_current(&mut self) -> Option<T> {
        if self.parked.is_empty() {
            self.current = 0;
            return None;
        }
        self.current = self.current.min(self.parked.len() - 1);
        Some(self.parked.remove(self.current))
    }

    /// Remove the parked document at `p`, keeping the current one current.
    pub fn remove_parked(&mut self, p: usize) -> Option<T> {
        if p >= self.parked.len() {
            return None;
        }
        if p < self.current {
            self.current -= 1;
        }
        Some(self.parked.remove(p))
    }
}
