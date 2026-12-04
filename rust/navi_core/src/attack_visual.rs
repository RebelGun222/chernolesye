//! Общий визуальный таймлайн атаки. Симуляция определяет попадания, этот слой — позу и VFX.
use crate::animation::{AttackAnim, Phase, Pose};
use crate::math::{ease_in_out, wrap_angle, V2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackStage { Anticipation, Windup, Impact, FollowThrough, Return }

#[derive(Clone, Copy, Debug)]
pub struct AttackVisual {
    pub anim: &'static AttackAnim,
    pub frame: u16,
    pub dir: V2,
    pub pose: Pose,
}

impl AttackVisual {
    pub fn new(anim: &'static AttackAnim, frame: u16, dir: V2) -> Self {
        Self { anim, frame, dir, pose: anim.pose(frame) }
    }
    pub fn stage(self) -> AttackStage {
        match self.pose.phase {
            Phase::Windup if self.pose.t < 0.25 => AttackStage::Anticipation,
            Phase::Windup => AttackStage::Windup,
            Phase::Active => AttackStage::Impact,
            Phase::Recovery if self.pose.t < 0.75 => AttackStage::FollowThrough,
            _ => AttackStage::Return,
        }
    }
    /// Проецируем весь мировой угол, а не только направление взгляда.
    pub fn projected_angle(self, relative: f32, persp: f32) -> f32 {
        let d = V2::from_angle(self.dir.angle() + relative);
        V2::new(d.x, d.y * persp).angle()
    }
    /// В начале и конце клипа мягко стыкуемся с положением оружия в стойке.
    pub fn angle(self, rest: f32, persp: f32, flip: bool) -> f32 {
        let angle = self.projected_angle(self.pose.angle, persp);
        let local = if flip { wrap_angle(std::f32::consts::PI - angle) } else { angle };
        let blend = match self.pose.phase {
            Phase::Windup => ease_in_out((self.pose.t / 0.25).clamp(0.0, 1.0)),
            Phase::Recovery => 1.0 - ease_in_out(((self.pose.t - 0.55) / 0.45).clamp(0.0, 1.0)),
            Phase::Done => 0.0,
            _ => 1.0,
        };
        rest + wrap_angle(local - rest) * blend
    }
    /// Короткий хвост только за свежей частью взмаха, а не весь пройденный сектор.
    /// Возвращает начало, конец (мировые углы относительно прицела) и непрозрачность.
    pub fn trail(self) -> Option<(f32, f32, f32)> {
        let a = self.anim;
        let end = a.windup + a.active - 1;
        let (last, alpha) = match self.pose.phase {
            Phase::Active => (self.frame, 1.0),
            Phase::Recovery if self.pose.t < 0.22 => (end, 1.0 - self.pose.t / 0.22),
            _ => return None,
        };
        let start = last.saturating_sub(3);
        let from = if start < a.windup { a.windup_angle() } else { a.pose(start).angle };
        let to = a.pose(last).angle;
        Some((from, to, alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::AXE;
    #[test]
    fn five_visual_stages_share_combat_clock() {
        let a = &AXE[0];
        let at = |f| AttackVisual::new(a, f, V2::new(1.0, 0.0));
        assert_eq!(at(0).stage(), AttackStage::Anticipation);
        assert_eq!(at(a.windup-1).stage(), AttackStage::Windup);
        assert_eq!(at(a.windup).stage(), AttackStage::Impact);
        assert_eq!(at(a.windup+a.active).stage(), AttackStage::FollowThrough);
        assert_eq!(at(a.total()-1).stage(), AttackStage::Return);
        assert!(at(0).trail().is_none());
        assert!(at(a.windup+1).trail().is_some());
        assert!(at(a.total()-1).trail().is_none());
    }
    #[test]
    fn projected_angle_and_mirror_preserve_aim() {
        let v = AttackVisual::new(&AXE[0], AXE[0].windup, V2::new(0.0, 1.0));
        let p = v.projected_angle(0.5, 0.77);
        let expected = V2::new(-0.5_f32.sin(), 0.77 * 0.5_f32.cos()).angle();
        assert!(wrap_angle(p-expected).abs() < 0.0001);
        let rest = 0.9;
        let l = v.angle(rest, 0.77, true);
        let r = v.angle(rest, 0.77, false);
        assert!(wrap_angle(std::f32::consts::PI - l - r).abs() < 0.0001);
    }
    #[test]
    fn trail_is_short_and_fades() {
        let a = &AXE[2];
        let at = |f| AttackVisual::new(a, f, V2::new(1.0, 0.0));
        let (from,to,alpha) = at(a.windup+a.active-1).trail().unwrap();
        assert!((to-from).abs() < std::f32::consts::PI);
        assert_eq!(alpha, 1.0);
        assert!(at(a.windup+a.active+2).trail().unwrap().2 < 1.0);
    }
}
