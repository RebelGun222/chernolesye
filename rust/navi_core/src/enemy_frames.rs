//! Цельные позы упыря: три рисованных ракурса, четвёртый зеркальный.
//! Выбор по направлению и таймлайну симуляции, без изменения боя.
use crate::math::V2;
use crate::rig::{Aff, Placed, Tint};
use crate::world::{enemy_def, Corpse, Enemy, EnemyKind, EnemyState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Facing { South, North, East, West }

fn facing(dir: V2) -> Facing {
    if dir.y.abs() >= dir.x.abs() {
        if dir.y < 0.0 { Facing::North } else { Facing::South }
    } else if dir.x < 0.0 { Facing::West } else { Facing::East }
}

const KEYS: [[&str; 6]; 3] = [
    ["upyr_frame/south_walk0", "upyr_frame/south_walk1", "upyr_frame/south_walk2", "upyr_frame/south_walk3", "upyr_frame/south_windup", "upyr_frame/south_strike"],
    ["upyr_frame/north_walk0", "upyr_frame/north_walk1", "upyr_frame/north_walk2", "upyr_frame/north_walk3", "upyr_frame/north_windup", "upyr_frame/north_strike"],
    ["upyr_frame/east_walk0", "upyr_frame/east_walk1", "upyr_frame/east_walk2", "upyr_frame/east_walk3", "upyr_frame/east_windup", "upyr_frame/east_strike"],
];

fn row(d: Facing) -> usize {
    match d { Facing::South => 0, Facing::North => 1, _ => 2 }
}

pub fn upyr_part(e: &Enemy, scale: f32, time: f32) -> Placed {
    debug_assert_eq!(e.kind, EnemyKind::Upyr);
    let d = facing(e.facing_dir);
    let k = KEYS[row(d)];
    let def = enemy_def(e.kind);
    let mut key = k[0];
    match e.state {
        EnemyState::Windup { frames, .. } => {
            if frames <= def.windup * 3 / 4 { key = k[4]; }
        }
        EnemyState::Recover { frames } => {
            let elapsed = def.recover.saturating_sub(frames);
            if elapsed < 6 { key = k[5]; }
            else if elapsed < 14 && row(d) == 2 { key = "upyr_frame/east_recover"; }
        }
        EnemyState::Chase | EnemyState::Charging { .. } if e.vel.len() > 0.2 => {
            let phase = (e.walk_phase / (2.2 * 1.4)).rem_euclid(1.0);
            key = k[((phase * 4.0) as usize).min(3)];
        }
        _ => {}
    }
    if e.flash > 0 && row(d) == 2 && matches!(e.state, EnemyState::Chase) {
        key = "upyr_frame/east_hurt";
    }
    let idle = matches!(e.state, EnemyState::Chase) && e.vel.len() <= 0.2 && e.flash == 0;
    let breath = if idle { 1.0 + 0.007 * (time * 3.0 + e.id as f32).sin() } else { 1.0 };
    Placed { key, xf: Aff::scale(if d == Facing::West { -scale } else { scale }, scale * breath),
        tint: if e.flash > 0 { Tint::Flash } else { Tint::Lit }, alpha: 1.0 }
}

/// Падение пока использует боковой рисунок; остальные ракурсы смерти отсутствуют.
pub fn upyr_corpse(c: &Corpse, scale: f32) -> Placed {
    let k = (c.age / 0.35).clamp(0.0, 1.0);
    let flip = c.facing_x < 0.0;
    let sx = if flip { -scale } else { scale };
    let xf = Aff::scale(sx, scale).mul(&Aff::rotate(-0.9 * k));
    Placed { key: if k < 0.55 { "upyr_frame/east_fall" } else { "upyr_frame/east_down" },
        xf, tint: Tint::Lit, alpha: 1.0 - ((c.age - 4.0) / 2.0).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::GameState;
    use crate::room::RoomKind;

    #[test]
    fn cardinal_direction_uses_separate_views() {
        assert_eq!(facing(V2::new(0.0, -1.0)), Facing::North);
        assert_eq!(facing(V2::new(0.0, 1.0)), Facing::South);
        assert_eq!(facing(V2::new(1.0, 0.0)), Facing::East);
        assert_eq!(facing(V2::new(-1.0, 0.0)), Facing::West);
        assert_eq!(KEYS[row(Facing::North)][5], "upyr_frame/north_strike");
        assert_eq!(KEYS[row(Facing::South)][5], "upyr_frame/south_strike");
        assert_eq!(row(Facing::West), row(Facing::East));
    }

    #[test]
    fn actual_enemy_pose_tracks_motion_and_attack() {
        let mut gs = GameState::new(7);
        gs.debug_enter(RoomKind::Boss);
        let mut e = gs.enemies[0].clone();
        e.kind = EnemyKind::Upyr;
        e.facing_dir = V2::new(0.0, -1.0);
        e.state = EnemyState::Chase;
        e.vel = V2::new(0.0, -3.0);
        e.flash = 0;
        for i in 0..4 {
            e.walk_phase = (i as f32 + 0.2) * (2.2 * 1.4) / 4.0;
            assert_eq!(upyr_part(&e, 0.55, 0.0).key, KEYS[1][i]);
        }
        e.state = EnemyState::Windup { frames: 1, dir: e.facing_dir, charge: false };
        assert_eq!(upyr_part(&e, 0.55, 0.0).key, KEYS[1][4]);
        e.state = EnemyState::Recover { frames: enemy_def(e.kind).recover };
        assert_eq!(upyr_part(&e, 0.55, 0.0).key, KEYS[1][5]);
        e.facing_dir = V2::new(-1.0, 0.0);
        assert!(upyr_part(&e, 0.55, 0.0).xf.a.x < 0.0);
    }
}
