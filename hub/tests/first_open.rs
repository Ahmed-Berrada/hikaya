//! The first encrypted connections of a process, opened from many threads at
//! once. SQLCipher sets itself up on first use; two threads racing through
//! that setup made one of them fail ("sqlcipher not initialized") on CI.
//! This file is its own test binary, so these really are the first opens.

use hikaya_hub::vault::{KdfCost, Vault};
use std::sync::{Arc, Barrier};

#[test]
fn vaults_created_at_the_same_moment_all_open() {
    let threads = 16;
    let start = Arc::new(Barrier::new(threads));
    let handles: Vec<_> = (0..threads)
        .map(|i| {
            let start = start.clone();
            std::thread::spawn(move || {
                let dir = tempfile::tempdir().expect("dir");
                let vault = Vault::with_cost(
                    dir.path(),
                    KdfCost {
                        memory_kib: 8,
                        iterations: 1,
                        parallelism: 1,
                    },
                );
                start.wait();
                let key = vault
                    .create("a passphrase long enough")
                    .unwrap_or_else(|e| panic!("vault {i}: {e}"));
                vault
                    .connect(&key)
                    .unwrap_or_else(|e| panic!("vault {i}: {e:#}"));
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("a vault failed to open");
    }
}
