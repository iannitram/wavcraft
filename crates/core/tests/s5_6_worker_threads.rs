use wavcraft_core::sessions::worker_threads;

#[test]
fn leaves_two_cores_free_but_never_returns_zero() {
    assert_eq!(worker_threads(0), 1);
    assert_eq!(worker_threads(1), 1);
    assert_eq!(worker_threads(2), 1);
    assert_eq!(worker_threads(3), 1);
    assert_eq!(worker_threads(4), 2);
    assert_eq!(worker_threads(8), 6);
    assert_eq!(worker_threads(64), 62);
}
