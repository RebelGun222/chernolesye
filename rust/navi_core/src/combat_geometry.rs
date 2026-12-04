//! Геометрия боевых попаданий. Не зависит от мира, рендера или ресурсов.
use crate::animation::{AttackAnim, HitShape};
use crate::math::{wrap_angle, V2};
use std::f32::consts::TAU;

/// Проверка угла на непрерывной дуге, включая переход через ±PI.
pub fn angle_in_sweep(angle: f32, lo: f32, hi: f32, tolerance: f32) -> bool {
    let width = hi - lo + 2.0 * tolerance;
    if width >= TAU - 0.00001 { return true; }
    (angle - (lo - tolerance)).rem_euclid(TAU) <= width
}

/// to — вектор от центра атакующего к центру цели. swept — уже пройденная дуга.
pub fn melee_hits(anim: &AttackAnim, dir: V2, swept: (f32, f32), to: V2, radius: f32) -> bool {
    match anim.shape {
        HitShape::Arc => {
            let d = to.len();
            if d > anim.reach + radius { return false; }
            if d < 0.6 { return true; }
            let relative = wrap_angle(to.angle() - dir.angle());
            angle_in_sweep(relative, swept.0, swept.1, (radius / d).atan())
        }
        HitShape::Thrust { width } => {
            let along = to.dot(dir);
            let perp = (to - dir * along).len();
            along > -radius && along <= anim.reach + radius && perp <= width / 2.0 + radius
        }
        HitShape::Slam => (to - dir * (anim.reach * 0.8)).len() <= anim.reach + radius,
        HitShape::Projectile { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AXE, SPEAR, MACE, BOW};
    fn rad(d: f32) -> f32 { d.to_radians() }

    #[test]
    fn arc_crosses_seam_in_both_directions() {
        for angle in [179.0, -179.0, -170.0] {
            assert!(angle_in_sweep(rad(angle), rad(165.0), rad(195.0), 0.0));
            assert!(angle_in_sweep(rad(angle), rad(-195.0), rad(-165.0), 0.0));
        }
        assert!(!angle_in_sweep(0.0, rad(165.0), rad(195.0), 0.0));
        assert!(angle_in_sweep(rad(-169.0), rad(165.0), rad(190.0), rad(2.0)));
    }

    #[test]
    fn completed_spin_hits_every_direction_but_not_outside_reach() {
        let a = &AXE[2];
        let first = a.windup_angle();
        let last = a.pose(a.windup + a.active - 1).angle;
        for i in 0..72 {
            let v = V2::from_angle(i as f32 * TAU / 72.0);
            assert!(melee_hits(a, V2::new(1.0, 0.0), (first.min(last), first.max(last)), v * 1.5, 0.2));
            assert!(!melee_hits(a, V2::new(1.0, 0.0), (first.min(last), first.max(last)), v * 3.0, 0.2));
        }
    }

    #[test]
    fn shape_contracts_are_distinct() {
        let dir = V2::new(1.0, 0.0);
        assert!(melee_hits(&SPEAR[0], dir, (0.0, 0.0), V2::new(2.0, 0.0), 0.2));
        assert!(!melee_hits(&SPEAR[0], dir, (0.0, 0.0), V2::new(2.0, 1.0), 0.2));
        assert!(melee_hits(&MACE[1], dir, (0.0, 0.0), V2::new(1.0, 0.0), 0.2));
        assert!(!melee_hits(&BOW[0], dir, (0.0, 0.0), V2::new(0.5, 0.0), 0.2));
    }
}
