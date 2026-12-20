/// Where document number `i` is kept.
#[derive(Debug, PartialEq, Eq)]
pub enum Where {
    /// In the window's fields: the current document.
    Current,
    /// In the parked list, at this index.
    Parked(usize),
}

/// The parked documents and the position of the current one among all of them: the full order
/// is the parked list with the current document inserted at `current`.
#[derive(Debug)]
pub struct DocList<T> {
    pub(super) parked: Vec<T>,
    pub(super) current: usize,
}

impl<T> Default for DocList<T> {
    /// Returns an empty document list with `current` set to 0.
    fn default() -> Self {
        Self::new()
    }
}

impl<T> DocList<T> {
    /// Creates an empty `DocList` with no parked documents and `current` index 0.
    pub fn new() -> Self {
        DocList { parked: Vec::new(), current: 0 }
    }

    /// How many documents are open, given whether the window holds a current one.
    pub fn len(&self, has_current: bool) -> usize {
        self.parked.len() + usize::from(has_current)
    }

    /// The current document's position (0 when it is the only one, or none is open).
    pub fn current(&self) -> usize {
        self.current
    }

    /// Maps a global tab index `i` to either `Where::Current` or its adjusted index in `parked`.
    pub fn locate(&self, i: usize) -> Where {
        match i.cmp(&self.current) {
            std::cmp::Ordering::Equal => Where::Current,
            std::cmp::Ordering::Less => Where::Parked(i),
            // Indices past `current` shift down by 1 in `parked` because the current document is held outside the Vec.
            std::cmp::Ordering::Greater => Where::Parked(i - 1),
        }
    }

    /// Returns a shared slice of all non-current (parked) documents in tab order.
    pub fn parked(&self) -> &[T] {
        &self.parked
    }

    /// Returns a mutable slice of all non-current (parked) documents in tab order.
    pub fn parked_mut(&mut self) -> &mut [T] {
        &mut self.parked
    }
}
