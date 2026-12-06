use std::sync::atomic::{AtomicBool, Ordering};

/// A transient, one-shot drawing envelope. Never part of saved preferences.
#[derive(Default)]
pub struct LaunchEntrance {
    claimed: AtomicBool,
    active: AtomicBool,
}
impl LaunchEntrance {
    pub fn begin(&self, allowed: bool) -> bool {
        if self.claimed.swap(true, Ordering::SeqCst) || !allowed {
            return false;
        }
        self.active.store(true, Ordering::SeqCst);
        true
    }
    pub fn active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
    pub fn finish(&self) -> bool {
        self.active.swap(false, Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_shot_envelope_cannot_replay_after_completion_or_skip() {
        let entrance = LaunchEntrance::default();
        assert!(entrance.begin(true));
        assert!(entrance.active());
        assert!(!entrance.begin(true));
        assert!(entrance.finish());
        assert!(!entrance.finish());
        assert!(!entrance.begin(true));
        let skipped = LaunchEntrance::default();
        assert!(!skipped.begin(false));
        assert!(!skipped.begin(true));
        assert!(!skipped.active());
    }
}
