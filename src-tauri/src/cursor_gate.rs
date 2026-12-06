//! Bounded trailing delivery, driven by input events, not a polling interval.
#[derive(Default)]
pub struct CursorGate {
    active: bool,
    pending: bool,
    last_sample: Option<u64>,
    last_point: Option<(i32, i32)>,
    interval: u64,
}
#[derive(Debug, PartialEq)]
pub enum CursorWork {
    None,
    Sample,
    Arm(u32),
}
impl CursorGate {
    pub fn set_eco(&mut self, eco: bool) {
        self.interval = if eco { 67 } else { 34 };
    }
    pub fn activate(&mut self, active: bool) {
        if self.active != active {
            self.pending = false;
            self.last_sample = None;
            self.last_point = None;
        }
        self.active = active;
    }
    pub fn movement(&mut self, now: u64) -> CursorWork {
        if !self.active || self.pending {
            return CursorWork::None;
        }
        let interval = if self.interval == 0 {
            34
        } else {
            self.interval
        };
        let wait = interval.saturating_sub(
            self.last_sample
                .map_or(interval, |last| now.saturating_sub(last)),
        );
        if wait == 0 {
            CursorWork::Sample
        } else {
            self.pending = true;
            CursorWork::Arm(wait as u32)
        }
    }
    pub fn timer(&mut self) -> bool {
        let sample = self.active && self.pending;
        self.pending = false;
        sample
    }
    pub fn observed(&mut self, now: u64, point: (i32, i32), force: bool) -> bool {
        self.last_sample = Some(now);
        let changed = self.last_point != Some(point);
        self.last_point = Some(point);
        self.active && (force || changed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eco_throttles_only_movement_and_restores_normal_delivery() {
        let mut g = CursorGate::default();
        g.activate(true);
        g.set_eco(true);
        assert!(g.observed(0, (1, 1), true));
        assert_eq!(g.movement(1), CursorWork::Arm(66));
        assert!(g.timer());
        assert!(g.observed(67, (3, 3), false));
        g.set_eco(false);
        assert_eq!(g.movement(101), CursorWork::Sample);
        assert!(!g.timer());
        g.activate(false);
        assert_eq!(g.movement(5000), CursorWork::None);
    }
    #[test]
    fn coalesces_a_high_rate_stream_and_keeps_the_final_sample() {
        let mut gate = CursorGate::default();
        gate.activate(true);
        assert_eq!(gate.movement(0), CursorWork::Sample);
        assert!(gate.observed(0, (-1920, 300), false));
        assert_eq!(gate.movement(1), CursorWork::Arm(33));
        for t in 2..34 {
            assert_eq!(gate.movement(t), CursorWork::None);
        }
        assert!(gate.timer());
        assert!(gate.observed(34, (-800, 450), false));
        assert!(!gate.timer()); // stationary: no recurring work remains
        assert_eq!(gate.movement(5000), CursorWork::Sample);
        assert!(!gate.observed(5000, (-800, 450), false));
    }
    #[test]
    fn stops_pending_work_while_inactive_and_reseeds_on_resume_or_layout_change() {
        let mut gate = CursorGate::default();
        assert_eq!(gate.movement(0), CursorWork::None);
        gate.activate(true);
        assert!(gate.observed(0, (100, 200), true));
        gate.movement(1);
        gate.activate(false);
        assert!(!gate.timer());
        assert_eq!(gate.movement(100), CursorWork::None);
        gate.activate(true);
        assert!(gate.observed(200, (100, 200), true));
        assert!(gate.observed(201, (100, 200), true));
    }
}
