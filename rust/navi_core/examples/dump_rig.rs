//! Выгрузка поз для предпросмотра (tools/preview_rig.py):
//! `cargo run -p navi_core --example dump_rig > /tmp/rig.txt`
use navi_core::math::V2;
use navi_core::rig::{corpse_parts, enemy_parts, hero_parts, Placed};
use navi_core::world::{Corpse, Enemy, EnemyKind, EnemyState, GameState, Input};

fn dump(frame: &str, parts: &[Placed]) {
    for p in parts {
        println!("{frame} {} {} {} {} {} {} {} {}", p.key, p.xf.a.x, p.xf.a.y, p.xf.b.x, p.xf.b.y, p.xf.o.x, p.xf.o.y, p.alpha);
    }
}

fn main() {
    let persp = 0.8;
    let mut gs = GameState::new(4);
    gs.player.build.aff = [0, 0, 0, 0];
    dump("01_idle", &hero_parts(&gs, persp, 1.0, 0.0));
    let aim = gs.player.pos + V2::new(4.0, 0.0);
    for i in 0..12 {
        gs.step(&Input { move_dir: V2::new(1.0, 0.0), aim, ..Default::default() });
        if i == 5 { dump("02_walk_a", &hero_parts(&gs, persp, 1.0, 0.0)); }
        if i == 9 { dump("03_walk_b", &hero_parts(&gs, persp, 1.0, 0.0)); }
    }
    gs.player.vel = V2::ZERO;
    gs.step(&Input { aim, attack: true, ..Default::default() });
    for i in 0..14 {
        gs.step(&Input { aim, ..Default::default() });
        if i == 3 { dump("04_windup", &hero_parts(&gs, persp, 1.0, 0.0)); }
        if i == 8 { dump("05_strike", &hero_parts(&gs, persp, 1.0, 0.0)); }
    }
    let mut g2 = GameState::new(4);
    g2.player.build.aff = [6, 6, 6, 6];
    dump("06_all_gear", &hero_parts(&g2, persp, 1.0, 0.0));
    g2.player.build.aff = [6, 0, 0, 0];
    dump("07_bogatyr", &hero_parts(&g2, persp, 1.0, 0.0));
    g2.player.build.aff = [0, 6, 0, 0];
    dump("08_volkhv", &hero_parts(&g2, persp, 1.0, 0.0));
    g2.player.build.aff = [0, 0, 6, 0];
    dump("09_tinker", &hero_parts(&g2, persp, 1.0, 0.0));
    let left = g2.player.pos - V2::new(4.0, 0.0);
    g2.step(&Input { move_dir: V2::new(-1.0, 0.0), aim: left, dash: true, ..Default::default() });
    dump("10_dash_left", &hero_parts(&g2, persp, 1.0, 0.0));
    for (i, kind) in [EnemyKind::Upyr, EnemyKind::Bolotnik, EnemyKind::Navka, EnemyKind::Volkolak, EnemyKind::Likho].into_iter().enumerate() {
        let mut e = Enemy { id: 1, kind, pos: V2::new(5.0, 5.0), knock: V2::ZERO, hp: 1.0, max_hp: 1.0, state: EnemyState::Chase, last_swing: 0, slow: 0.0, flash: 0, pattern: 0, vel: V2::ZERO, walk_phase: 0.0, facing_x: 1.0, facing_dir: V2::new(1.0, 0.0) };
        dump(&format!("{}_e{i}_idle", 11 + i * 2), &enemy_parts(&e, V2::new(8.0, 5.0), persp, 1.0, 0.0));
        e.state = EnemyState::Windup { frames: 2, dir: V2::new(1.0, 0.0), charge: false };
        dump(&format!("{}_e{i}_windup", 12 + i * 2), &enemy_parts(&e, V2::new(8.0, 5.0), persp, 1.0, 0.0));
    }
    dump("21_corpse", &corpse_parts(&Corpse { kind: EnemyKind::Upyr, pos: V2::ZERO, facing_x: 1.0, age: 1.0 }, 1.0));
}
