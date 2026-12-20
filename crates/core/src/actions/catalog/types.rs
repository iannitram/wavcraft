//! Action identifiers, execution kinds, metadata rows, and catalog row constructors.

mod id;

pub use self::id::ActionId;

/// Which part of the program carries an action out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Changes the document or the selection: [`crate::actions::Editor::run`].
    Edit,
    /// Needs the window (the view, the playhead, a dialog): the app runs it.
    Window,
}

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub struct Action {
    pub id: ActionId,
    /// The control channel's name for it (`edit.undo`).
    pub name: &'static str,
    /// The menu text when it does not name a step (Undo and Redo add the step's name).
    pub menu: &'static str,
    pub kind: Kind,
}

/// Construct an [`Action`] executed by the document editor.
pub(super) const fn edit(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Edit }
}

/// Construct an [`Action`] executed by the window.
pub(super) const fn window(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Window }
}
