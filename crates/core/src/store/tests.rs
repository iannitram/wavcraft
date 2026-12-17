use super::*;

static TEST_LOCK: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("wavcraft-store-test-{}-{name}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct HookGuard;

impl Drop for HookGuard {
    fn drop(&mut self) {
        *lock(&CREATE_HOOK) = None;
    }
}

#[test]
fn sweep_between_held_creation_and_lock_keeps_new_session() {
    let _guard = lock(&TEST_LOCK);
    let temp = TempDir::new("sweep-held");
    let root = temp.0.clone();

    *lock(&CREATE_HOOK) = Some(Box::new(|session_dir| {
        if let Some(root) = session_dir.parent() {
            sweep_stale_sessions(Some(root));
        }
    }));
    let _hook = HookGuard;

    let res = Store::create_session(Some(&root), StoreOptions::default());
    assert!(res.is_ok());
    let store = res.unwrap();
    let dir = store.dir();
    assert!(dir.exists());
    assert!(dir.join(HELD_FILE).exists());
    assert!(dir.join(LOCK_FILE).exists());
}
