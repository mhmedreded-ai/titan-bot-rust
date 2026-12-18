#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WalkDir {
    Left,
    Right,
    Up,
    Down,
}

impl WalkDir {
    pub fn anim_name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    pub fn cycle_pixels(self) -> f64 {
        match self {
            Self::Left | Self::Right => 60.0,
            Self::Up | Self::Down => 46.0,
        }
    }

    pub fn neutral_phases(self) -> (f64, f64) {
        match self {
            Self::Left | Self::Right => (1.0 / 24.0 + 1e-4, 13.0 / 24.0 + 1e-4),
            Self::Up | Self::Down => (1e-4, 0.5 + 1e-4),
        }
    }

    pub fn step_triggers(self) -> (f64, f64) {
        match self {
            Self::Left | Self::Right => (7.0 / 24.0, 19.0 / 24.0),
            Self::Up | Self::Down => (0.25, 0.75),
        }
    }
}

pub const MAX_SPEED: f64 = 1.7;

#[derive(Debug, Clone)]
pub struct PhysicsState {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub phase: f64,
    pub walking: bool,
    pub view: Option<WalkDir>,
    pub stride: Option<WalkDir>,
}

impl Default for PhysicsState {
    fn default() -> Self {
        Self {
            x: 300.0,
            y: 300.0,
            vx: 0.0,
            vy: 0.0,
            phase: 0.0,
            walking: false,
            view: None,
            stride: None,
        }
    }
}

impl PhysicsState {
    /// Smoothly steers velocity toward `(pointer_x, pointer_y)` and updates `(x, y)`.
    /// Returns `(speed, dx, dy, distance)` for state-machine logic.
    pub fn step_motion(
        &mut self,
        pointer_x: f64,
        pointer_y: f64,
        step: f64,
        can_follow: bool,
        is_flying: bool,
        is_teleporting: bool,
        card_open: bool,
    ) -> (f64, f64, f64, f64) {
        let dx = pointer_x - self.x;
        let dy = pointer_y - (self.y - 90.0);
        let distance = dx.hypot(dy).max(1.0);

        let threshold = if self.walking { 130.0 } else { 210.0 };
        self.walking = !card_open
            && ((is_flying && distance > 70.0) || (can_follow && distance > threshold));

        let pace = if self.walking {
            ((distance - 120.0).max(0.0) / 40.0).min(MAX_SPEED)
        } else {
            0.0
        };

        let ease = (0.07 * step).min(1.0);
        self.vx += (dx / distance * pace - self.vx) * ease;
        self.vy += (dy / distance * pace - self.vy) * ease;

        if is_flying && self.walking {
            let boost = ((distance - 70.0) / 35.0).min(5.0);
            let fly_ease = (0.05 * step).min(1.0);
            self.vx += (dx / distance * boost - self.vx) * fly_ease;
            self.vy += (dy / distance * boost - self.vy) * fly_ease;
        }

        if is_teleporting {
            self.vx = 0.0;
            self.vy = 0.0;
        }

        let speed = self.vx.hypot(self.vy);
        self.x += self.vx * step;
        self.y += self.vy * step;

        (speed, dx, dy, distance)
    }

    /// Advances the walk cycle and returns any footstep sound IDs (`"step_l"` / `"step_r"`) triggered.
    pub fn advance_walk(
        &mut self,
        speed: f64,
        step: f64,
        steps_enabled: bool,
    ) -> (WalkDir, Vec<&'static str>) {
        let side = if self.vx > 0.0 {
            WalkDir::Right
        } else {
            WalkDir::Left
        };
        let vertical = if self.vy > 0.0 {
            WalkDir::Down
        } else {
            WalkDir::Up
        };
        let keep_side = matches!(self.view, Some(WalkDir::Left | WalkDir::Right));
        let factor = if keep_side { 1.4 } else { 0.8 };
        let dir = if self.vx.abs() * factor > self.vy.abs() {
            side
        } else {
            vertical
        };

        self.view = Some(dir);
        self.stride = Some(dir);
        let old_phase = self.phase;
        self.phase = (self.phase + speed * step / dir.cycle_pixels()).rem_euclid(1.0);

        let mut sfx = Vec::new();
        if steps_enabled {
            let (p0, p1) = dir.step_triggers();
            for (idx, p) in [p0, p1].into_iter().enumerate() {
                let crossed = if old_phase <= self.phase {
                    old_phase < p && p <= self.phase
                } else {
                    p > old_phase || p <= self.phase
                };
                if crossed {
                    sfx.push(if idx == 0 { "step_l" } else { "step_r" });
                }
            }
        }
        (dir, sfx)
    }

    /// Finishes the current stride to a neutral two-feet-together pose when stopping.
    /// Returns `Some((dir, phase))` while finishing, or `None` once neutral is reached.
    pub fn finish_stride(&mut self, step: f64) -> Option<(WalkDir, f64)> {
        let dir = self.stride?;
        self.view = Some(dir);
        let (n0, n1) = dir.neutral_phases();
        let d0 = (n0 - self.phase).rem_euclid(1.0);
        let d1 = (n1 - self.phase).rem_euclid(1.0);
        let (target, dist) = if d0 <= d1 { (n0, d0) } else { (n1, d1) };

        let advance = 1.6 * step / dir.cycle_pixels();
        if dist <= advance {
            self.phase = target;
            self.stride = None;
        } else {
            self.phase = (self.phase + advance).rem_euclid(1.0);
        }
        Some((dir, self.phase))
    }

    pub fn stop_immediately(&mut self) {
        self.vx = 0.0;
        self.vy = 0.0;
        self.walking = false;
        self.stride = None;
        self.view = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_walk_and_finish_stride_to_neutral() {
        let mut phys = PhysicsState::default();
        phys.vx = 1.2;
        phys.vy = 0.0;
        phys.phase = 0.30;

        let (dir, _) = phys.advance_walk(1.2, 1.0, false);
        assert_eq!(dir, WalkDir::Right);
        assert_eq!(phys.stride, Some(WalkDir::Right));

        // Now finish the stride until neutral is reached.
        let mut iterations = 0;
        while phys.finish_stride(1.0).is_some() {
            iterations += 1;
            assert!(iterations < 100, "stride did not converge");
        }
        assert!(phys.stride.is_none());
        let (n0, n1) = WalkDir::Right.neutral_phases();
        assert!(
            (phys.phase - n0).abs() < 1e-6 || (phys.phase - n1).abs() < 1e-6,
            "ended at phase {}, expected neutral {n0} or {n1}",
            phys.phase
        );
    }
}
