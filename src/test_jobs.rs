//! テストの中で並列に回す重い処理 (作曲・描画) の同時実行数の上限。
//! プロセス全体で 1 つの計数セマフォを共有し、上限は環境変数 `IBGM_TEST_JOBS` (未設定・不正なら
//! `available_parallelism`)。`--test-threads` はテストの本数しか絞らないので、テストの中で
//! `thread::scope` で立てたスレッドは `sc.spawn(f)` の代わりに `test_jobs::spawn(sc, f)` で立てる。
//! 枠は葉の処理 (それ以上スレッドを立てない処理) だけが取ること。枠を持ったまま、子のスレッドが
//! 枠を取るのを待つとデッドロックする

use std::sync::{Condvar, Mutex, PoisonError};
use std::thread::{Scope, ScopedJoinHandle};

/// 空いている枠の数 (初回に上限で埋める)
static FREE: Mutex<Option<usize>> = Mutex::new(None);
static FREED: Condvar = Condvar::new();

fn limit() -> usize {
    std::env::var("IBGM_TEST_JOBS")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// 枠が空くまで待ってから `f` を実行する。`f` が panic しても枠は返す
pub(crate) fn with_slot<T>(f: impl FnOnce() -> T) -> T {
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            let mut free = FREE.lock().unwrap_or_else(PoisonError::into_inner);
            *free = Some(free.unwrap() + 1);
            FREED.notify_one();
        }
    }
    let mut free = FREE.lock().unwrap_or_else(PoisonError::into_inner);
    while *free.get_or_insert_with(limit) == 0 {
        free = FREED.wait(free).unwrap_or_else(PoisonError::into_inner);
    }
    *free = free.map(|n| n - 1);
    drop(free);
    let _slot = Slot;
    f()
}

/// `sc.spawn(f)` と同じだが、本体を [`with_slot`] の中で動かす
pub(crate) fn spawn<'s, T: Send + 's>(
    sc: &'s Scope<'s, '_>,
    f: impl FnOnce() -> T + Send + 's,
) -> ScopedJoinHandle<'s, T> {
    sc.spawn(|| with_slot(f))
}

#[test]
fn with_slot_caps_concurrency() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    let (now, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|sc| {
        for _ in 0..4 * limit() {
            sc.spawn(|| {
                with_slot(|| {
                    peak.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    now.fetch_sub(1, SeqCst);
                })
            });
        }
    });
    // 他のテストも同時に枠を使うので、上限以下であることだけを見る
    assert!(peak.load(SeqCst) <= limit());
}
