//! Экспериментальное цельнокадровое представление героя.
//! Контракт симуляции -> визуальный снимок -> слои. Не меняет хитбоксы или тайминг боя.
//! Поза тела выбирается по игровым фазам, оружие и перекрывающая кисть независимы.
//! Доспех пока нарисован на кадрах; это один комплект, не финальная система экипировки.

use crate::animation::{HitShape, Phase, WeaponKind};
use crate::attack_visual::{AttackStage, AttackVisual};
use crate::items::Slot;
use crate::math::V2;
use crate::rig::{to_screen_dir, weapon_key, Aff, Placed, Tint};
use crate::world::{GameState, Outcome};

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    Idle, WalkContactA, WalkPassA, WalkContactB, WalkPassB,
    Windup, Active, Recovery, Guard, Dash, Hurt, Death,
}

#[derive(Clone, Copy)]
struct FrameInfo {
    body: &'static str,
    hand: &'static str,
    /// Кисть относительно общего якоря стоп, в пикселях арта 2x.
    grip: V2,
    rest_deg: f32,
}

const FRAMES: [FrameInfo; 12] = [
    FrameInfo { body: "hero_frame/idle", hand: "hero_hand/idle", grip: V2::new(-38.0, -84.0), rest_deg: 72.0 },
    FrameInfo { body: "hero_frame/walk_contact_a", hand: "hero_hand/walk_contact_a", grip: V2::new(1.0, -81.0), rest_deg: 66.0 },
    FrameInfo { body: "hero_frame/walk_pass_a", hand: "hero_hand/walk_pass_a", grip: V2::new(14.0, -77.0), rest_deg: 78.0 },
    FrameInfo { body: "hero_frame/walk_contact_b", hand: "hero_hand/walk_contact_b", grip: V2::new(29.0, -88.0), rest_deg: 60.0 },
    FrameInfo { body: "hero_frame/walk_pass_b", hand: "hero_hand/walk_pass_b", grip: V2::new(20.0, -81.0), rest_deg: 77.0 },
    FrameInfo { body: "hero_frame/attack_windup", hand: "hero_hand/attack_windup", grip: V2::new(-20.0, -168.0), rest_deg: -127.0 },
    FrameInfo { body: "hero_frame/attack_active", hand: "hero_hand/attack_active", grip: V2::new(82.0, -138.0), rest_deg: -12.0 },
    FrameInfo { body: "hero_frame/attack_recovery", hand: "hero_hand/attack_recovery", grip: V2::new(52.0, -75.0), rest_deg: 48.0 },
    FrameInfo { body: "hero_frame/guard", hand: "hero_hand/guard", grip: V2::new(11.0, -81.0), rest_deg: 55.0 },
    FrameInfo { body: "hero_frame/dash", hand: "hero_hand/dash", grip: V2::new(-17.0, -95.0), rest_deg: 135.0 },
    FrameInfo { body: "hero_frame/hurt", hand: "hero_hand/hurt", grip: V2::new(-4.0, -106.0), rest_deg: 78.0 },
    FrameInfo { body: "hero_frame/death", hand: "hero_hand/death", grip: V2::new(42.0, -8.0), rest_deg: 15.0 },
];

const WALK: [Frame; 4] = [Frame::WalkContactA, Frame::WalkPassA, Frame::WalkContactB, Frame::WalkPassB];

#[derive(Clone, Copy, Debug)]
struct CastVisual {
    dir: V2,
    progress: f32,
    anim: &'static str,
}

/// Снимок для графики: независим от оборудования, инвентаря, генерации комнат и ИИ.
#[derive(Clone, Copy, Debug)]
pub struct HeroVisual {
    facing: V2,
    velocity: V2,
    swing: V2,
    walk_phase: f32,
    weapon: WeaponKind,
    weapon_sprite: Option<&'static str>,
    attack: Option<AttackVisual>,
    cast: Option<CastVisual>,
    dashing: bool,
    hurt_timer: f32,
    dead: bool,
    alpha: f32,
}

impl HeroVisual {
    pub fn from_game(gs: &GameState) -> Self {
        let p = &gs.player;
        let weapon = p.build.weapon;
        let attack = p.combo.current(weapon.combo()).map(|a| AttackVisual::new(a, p.combo.frame, p.swing_dir));
        let cast = p.cast.map(|c| {
            let def = crate::skills::skill(c.skill);
            CastVisual { dir: c.dir, progress: (c.frame as f32 / def.cast_windup.max(1) as f32).clamp(0.0, 1.0), anim: def.cast_anim }
        });
        let weapon_sprite = if weapon == WeaponKind::Fists {
            None
        } else if p.equipment.get(Slot::Weapon).is_some_and(|i| i.id == "rune_axe") {
            Some("weapon/rune_axe")
        } else {
            Some(weapon_key(weapon))
        };
        let dashing = p.dash.is_some();
        let dead = gs.outcome == Some(Outcome::Death);
        Self {
            facing: p.facing,
            velocity: p.vel,
            swing: p.swing_dir,
            walk_phase: p.walk_phase,
            weapon,
            weapon_sprite,
            attack,
            cast,
            dashing,
            hurt_timer: p.hurt_timer,
            dead,
            alpha: if !dead && p.iframes > 0 && !dashing && (gs.tick / 4) % 2 == 0 { 0.55 } else { 1.0 },
        }
    }

    fn direction(&self) -> V2 {
        // При движении опора и корпус ориентированы по скорости, а не по курсору.
        // В момент атаки направление однозначно задаёт симуляция.
        if self.dead { self.facing }
        else if self.dashing && self.velocity.len() > 0.3 { self.velocity }
        else if let Some(cast) = self.cast { cast.dir }
        else if self.attack.is_some() { self.swing }
        else if self.velocity.len() > 0.3 { self.velocity }
        else { self.facing }
    }

    fn frame(&self) -> Frame {
        if self.dead { return Frame::Death; }
        if self.dashing { return Frame::Dash; }
        if let Some(cast) = self.cast {
            return if cast.progress < 0.45 { Frame::Guard }
                else if matches!(cast.anim, "cast_raise" | "cast_slam") { Frame::Windup }
                else { Frame::Active };
        }
        if let Some(attack) = self.attack {
            return match attack.stage() {
                AttackStage::Anticipation | AttackStage::Return => Frame::Guard,
                AttackStage::Windup => Frame::Windup,
                AttackStage::Impact => Frame::Active,
                AttackStage::FollowThrough => Frame::Recovery,
            };
        }
        if self.hurt_timer < 0.18 { return Frame::Hurt; }
        if self.velocity.len() > 0.3 {
            // track_player_motion накапливает пройденные тайлы * 2.2.
            // Один цикл = 1.8 тайла, 4 рисунка. Ноги не шагают при упоре в стену.
            let phase = (self.walk_phase / (2.2 * 1.8)).rem_euclid(1.0);
            return WALK[((phase * 4.0) as usize).min(3)];
        }
        Frame::Idle
    }

    fn weapon_angle(&self, info: FrameInfo, persp: f32, flip: bool) -> f32 {
        if !self.dead && !self.dashing {
            if let Some(cast) = self.cast {
                if matches!(cast.anim, "cast_raise" | "cast_slam") {
                    return -std::f32::consts::FRAC_PI_2;
                }
                return local_angle(cast.dir, persp, flip);
            }
            if let Some(attack) = self.attack {
                let pose = attack.pose;
                let shape = attack.anim.shape;
                let base = local_angle(self.swing, persp, flip);
                if matches!(shape, HitShape::Slam) {
                    let top = -std::f32::consts::FRAC_PI_2;
                    return match pose.phase {
                        Phase::Windup => top - 0.6 * pose.t,
                        Phase::Active => top + (base - top) * pose.t,
                        _ => base + (info.rest_deg.to_radians() - base) * pose.t,
                    };
                }
                return attack.angle(FRAMES[Frame::Guard as usize].rest_deg.to_radians(), persp, flip);
            }
        }
        if self.dead || self.dashing { return info.rest_deg.to_radians(); }
        match self.weapon {
            WeaponKind::Bow => 0.2,
            WeaponKind::Spear | WeaponKind::Staff => -0.9,
            _ => info.rest_deg.to_radians(),
        }
    }

    /// Снимок для VFX, совпадает с текущей позой тела.
    pub fn attack_visual(&self) -> Option<AttackVisual> {
        if self.dead || self.dashing || self.cast.is_some() { None } else { self.attack }
    }

    /// Слои в порядке рисования: тело -> оружие -> кисть.
    /// Пивоты задаются в rig_data; кисть и оружие имеют ровно один мировой сокет.
    pub fn parts(&self, persp: f32, scale: f32, time: f32) -> Vec<Placed> {
        let frame = self.frame();
        let info = FRAMES[frame as usize];
        let dir = self.direction();
        let flip = if dir.x.abs() < 0.05 { self.facing.x < 0.0 } else { dir.x < 0.0 };
        // Мелкое дыхание меняет высоту тела, не положение стоп. Не растягиваем конечности.
        let breath = if frame == Frame::Idle { 1.0 + (time * 2.1).sin() * 0.006 } else { 1.0 };
        let mirror = if flip { -scale } else { scale };
        let root = Aff::scale(mirror, scale * breath);
        let socket = root.apply(info.grip);
        let tint = if !self.dead && self.hurt_timer < 0.08 { Tint::Flash } else { Tint::Lit };
        let mut parts = vec![Placed { key: info.body, xf: root, tint, alpha: self.alpha }];
        if let Some(key) = self.weapon_sprite {
            let mut xf = Aff::scale(mirror, scale).mul(&Aff::rotate(self.weapon_angle(info, persp, flip)));
            xf.o = socket;
            parts.push(Placed { key, xf, tint, alpha: self.alpha });
            // Тот же рисунок кисти поверх рукояти, без чужих деталей и вращения руки.
            let mut hand = root;
            hand.o = socket;
            parts.push(Placed { key: info.hand, xf: hand, tint, alpha: self.alpha });
        }
        parts
    }
}

fn local_angle(dir: V2, persp: f32, flip: bool) -> f32 {
    let v = to_screen_dir(dir, persp);
    V2::new(if flip { -v.x } else { v.x }, v.y).angle()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Cast, Input};
    use crate::skills::SkillId;

    #[test]
    fn actual_player_uses_body_and_independent_weapon() {
        let mut gs = GameState::new(4);
        gs.debug_equip(&["rune_axe"]);
        let visual = HeroVisual::from_game(&gs);
        let parts = visual.parts(0.77, 0.55, 0.0);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].key, "hero_frame/idle");
        assert_eq!(parts[1].key, "weapon/rune_axe");
        assert_eq!(parts[2].key, "hero_hand/idle");
        assert_eq!(parts[1].xf.o, parts[2].xf.o);
        assert!(!parts.iter().any(|p| p.key.starts_with("hero/")));
        gs.debug_equip(&["bearded_axe"]);
        assert_eq!(HeroVisual::from_game(&gs).parts(0.77, 0.55, 0.0)[1].key, "weapon/axe");
    }

    #[test]
    fn pose_tracks_simulation_attack_phases() {
        let mut gs = GameState::new(7);
        gs.debug_equip(&["rune_axe"]);
        let combo = gs.player.build.weapon.combo();
        gs.player.combo.playing = true;
        gs.player.combo.weapon_step = 0;
        let a = &combo[0];
        for (frame, expected) in [(0, Frame::Guard), (a.windup - 1, Frame::Windup),
            (a.windup, Frame::Active), (a.windup + a.active, Frame::Recovery), (a.total() - 1, Frame::Guard)] {
            gs.player.combo.frame = frame;
            let v = HeroVisual::from_game(&gs);
            assert_eq!(v.frame(), expected);
            let parts = v.parts(0.77, 0.55, 0.0);
            assert_eq!(parts[1].xf.o, parts[2].xf.o);
            assert_eq!(parts[0].key, FRAMES[expected as usize].body);
        }
    }

    #[test]
    fn walk_is_distance_driven_and_mirrored() {
        let mut gs = GameState::new(5);
        gs.player.vel = V2::new(3.0, 0.0);
        for (i, expected) in WALK.iter().enumerate() {
            gs.player.walk_phase = (i as f32 + 0.2) * (2.2 * 1.8) / 4.0;
            assert_eq!(HeroVisual::from_game(&gs).frame(), *expected);
        }
        let a = HeroVisual::from_game(&gs).parts(0.77, 0.55, 0.0);
        gs.player.vel.x = -3.0;
        let b = HeroVisual::from_game(&gs).parts(0.77, 0.55, 0.0);
        assert_eq!(a[0].xf.a.x, -b[0].xf.a.x);
        assert_eq!(a[1].xf.o.x, -b[1].xf.o.x);
        assert_eq!(a[1].xf.o.y, b[1].xf.o.y);
        gs.player.vel = V2::ZERO;
        assert_eq!(HeroVisual::from_game(&gs).frame(), Frame::Idle);
    }

    #[test]
    fn cast_hurt_death_are_separate_visual_states() {
        let mut gs = GameState::new(4);
        gs.player.hurt_timer = 0.04;
        assert_eq!(HeroVisual::from_game(&gs).frame(), Frame::Hurt);
        gs.player.cast = Some(Cast { skill: SkillId::SvarogFire, frame: 0, dir: V2::new(1.0, 0.0), target: V2::ZERO });
        assert_eq!(HeroVisual::from_game(&gs).frame(), Frame::Guard);
        gs.outcome = Some(Outcome::Death);
        let v = HeroVisual::from_game(&gs);
        assert_eq!(v.frame(), Frame::Death);
        assert_eq!(v.parts(0.77, 0.55, 0.0)[0].alpha, 1.0);
    }

    #[test]
    fn render_does_not_change_game_state() {
        let mut gs = GameState::new(9);
        let pos = gs.player.pos;
        gs.step(&Input::default());
        let tick = gs.tick;
        let hp = gs.player.hp;
        let actual_pos = gs.player.pos;
        for i in 0..60 {
            let parts = HeroVisual::from_game(&gs).parts(0.77, 0.55, i as f32 / 60.0);
            assert!(parts.iter().all(|p| p.xf.o.x.is_finite() && p.xf.o.y.is_finite()));
        }
        assert_eq!(gs.tick, tick);
        assert_eq!(gs.player.hp, hp);
        assert_eq!(gs.player.pos, actual_pos);
        assert!(pos.x.is_finite());
    }
}
