//! The memory allocator of the app on Linux with glibc (issue #1699): mimalloc, which hands freed
//! pages back to the system. Each edit rebuilds the document on a new thread, and glibc's
//! per-thread arenas kept what the threads before had freed, so a long session grew by hundreds
//! of MB. macOS and Windows keep their own allocators. C libraries still use glibc's.

/// The allocator of every Rust allocation in the app.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Give a freed page back at once. By default mimalloc waits, and purges only when the app next
/// allocates or frees, so an idle app would keep the memory of a document it has closed.
pub(crate) fn configure() {
    mimalloc::option_set(mimalloc::sys::mi_option_purge_delay, 0);
}

#[cfg(test)]
mod tests;
