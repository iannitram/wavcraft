//! That memory freed by the app leaves the process (issue #1699).

/// Set in the second process, which measures with no other test running beside it.
const CHILD: &str = "WAVCRAFT_ALLOCATOR_TEST_CHILD";
/// Samples in one block of the store's cache (256 KB).
const BLOCK: usize = 1 << 16;

/// This process's resident memory in MB.
fn rss_mb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}

/// Eight threads allocate 400 MB of blocks and end; all but the last block of each is then
/// freed here. glibc keeps what lies under a block still in use, so nearly all of it stays.
fn measure() {
    super::configure();
    // As in the app: freeing a large block teaches glibc to serve this size from its arenas.
    drop(std::hint::black_box(vec![1.0f32; 16 * BLOCK]));
    let before = rss_mb();
    let threads: Vec<_> = (0..8).map(|_| std::thread::spawn(|| (0..200).map(|_| vec![1.0f32; BLOCK]).collect::<Vec<_>>())).collect();
    let mut blocks: Vec<Vec<Vec<f32>>> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    let full = rss_mb();
    assert!(full >= before + 350, "the blocks are resident: {before} MB, then {full} MB");
    for of_thread in &mut blocks {
        of_thread.drain(..of_thread.len() - 1);
    }
    let after = rss_mb();
    assert!(after < before + 100, "freed memory stayed: {before} MB before, {full} MB held, {after} MB after");
    std::hint::black_box(&blocks);
}

#[test]
fn blocks_freed_after_their_threads_end_leave_the_process() {
    if std::env::var_os(CHILD).is_some() {
        return measure();
    }
    let module = module_path!().split_once("::").unwrap().1;
    let name = format!("{module}::blocks_freed_after_their_threads_end_leave_the_process");
    let exe = std::env::current_exe().unwrap();
    let out = std::process::Command::new(exe).args([name.as_str(), "--exact"]).env(CHILD, "1").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}{}", String::from_utf8_lossy(&out.stderr));
}
