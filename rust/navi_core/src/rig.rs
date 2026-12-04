//! Скелетная (cut-out) анимация персонажей.
//!
//! Персонаж — набор костей: таз → торс → голова / руки, таз → ноги. К каждой кости
//! привязана картинка-часть (и слои снаряжения). Поза — углы костей, вычисляются
//! процедурно из состояния симуляции: стойка, ходьба, рывок, удар (по таймлайну
//! [`crate::animation`]), каст, ранение, смерть; у врагов — замах, удар, таран.
//!
//! Модуль выдаёт список [`Placed`]: ключ части + аффинное преобразование её пивота
//! в пространстве «от ступней» в пикселях арта (2×), уже с зеркалированием и масштабом
//! вида. Godot-слой домножает на экранный перенос и рисует.

use crate::animation::{HitShape, Phase, WeaponKind};
use crate::class::tier;
use crate::items::Affinity;
use crate::math::V2;
use crate::world::{enemy_def, Corpse, Enemy, EnemyKind, EnemyState, GameState};
use std::f32::consts::{FRAC_PI_2, PI};

/// Аффинное преобразование 2D: x' = a*x + b*y + o.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aff {
    pub a: V2,
    pub b: V2,
    pub o: V2,
}

impl Aff {
    pub const ID: Aff = Aff { a: V2::new(1.0, 0.0), b: V2::new(0.0, 1.0), o: V2::ZERO };
    pub fn translate(t: V2) -> Aff {
        Aff { o: t, ..Aff::ID }
    }
    pub fn rotate(r: f32) -> Aff {
        let (s, c) = r.sin_cos();
        Aff { a: V2::new(c, s), b: V2::new(-s, c), o: V2::ZERO }
    }
    pub fn scale(sx: f32, sy: f32) -> Aff {
        Aff { a: V2::new(sx, 0.0), b: V2::new(0.0, sy), o: V2::ZERO }
    }
    pub fn apply(&self, p: V2) -> V2 {
        self.a * p.x + self.b * p.y + self.o
    }
    pub fn mul(&self, r: &Aff) -> Aff {
        Aff { a: self.a * r.a.x + self.b * r.a.y, b: self.a * r.b.x + self.b * r.b.y, o: self.apply(r.o) }
    }
    /// Кость: перенос в точку крепления у родителя, затем поворот.
    pub fn bone(&self, offset: V2, angle: f32) -> Aff {
        self.mul(&Aff::translate(offset)).mul(&Aff::rotate(angle))
    }
}

/// Как подсвечивать часть.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    Lit,
    /// Белая вспышка при попадании.
    Flash,
    /// Светится сама (руны, глаза) — не темнеет в тени.
    Glow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub key: &'static str,
    pub xf: Aff,
    pub tint: Tint,
    pub alpha: f32,
}

/// Углы костей (радианы, по часовой при оси Y вниз). Руки и ноги в покое смотрят вниз.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub root_dy: f32,
    pub root_rot: f32,
    pub torso: f32,
    pub head: f32,
    pub arm_b_up: f32,
    pub arm_b_lo: f32,
    pub arm_f_up: f32,
    pub arm_f_lo: f32,
    /// Абсолютный угол оружия в локальном (незеркальном) пространстве.
    pub weapon: f32,
    pub leg_b_up: f32,
    pub leg_b_lo: f32,
    pub leg_f_up: f32,
    pub leg_f_lo: f32,
    /// Слой «волочащегося» плаща.
    pub cape: f32,
}

/// Геометрия вида: размеры скелета в пикселях арта.
#[derive(Clone, Copy, Debug)]
pub struct Species {
    pub key: &'static str,
    pub scale: f32,
    pub hip_h: f32,
    pub head_off: V2,
    pub shoulder_x: f32,
    pub shoulder_y: f32,
    pub upper_arm: f32,
    pub thigh: f32,
    pub legs: bool,
    pub floats: bool,
}

pub const HERO: Species = Species { key: "hero", scale: 1.0, hip_h: 72.0, head_off: V2::new(2.0, -52.0), shoulder_x: 9.0, shoulder_y: -46.0, upper_arm: 26.0, thigh: 31.0, legs: true, floats: false };

pub fn species(k: EnemyKind) -> Species {
    match k {
        EnemyKind::Upyr => Species { key: "upyr", scale: 0.95, ..HERO },
        EnemyKind::Volkolak => Species { key: "volkolak", scale: 1.15, head_off: V2::new(8.0, -50.0), ..HERO },
        EnemyKind::Likho => Species { key: "likho", scale: 1.9, ..HERO },
        EnemyKind::Navka => Species { key: "navka", scale: 1.0, legs: false, floats: true, hip_h: 64.0, ..HERO },
        EnemyKind::Bolotnik => Species { key: "bolotnik", scale: 1.0, hip_h: 6.0, head_off: V2::new(0.0, -80.0), shoulder_x: 34.0, shoulder_y: -60.0, upper_arm: 30.0, legs: false, ..HERO },
    }
}

/// Перевод направления из мира (тайлы) в экран с учётом сплющенной перспективы.
pub fn to_screen_dir(d: V2, persp: f32) -> V2 {
    V2::new(d.x, d.y * persp).norm()
}

/// Угол в локальном пространстве персонажа (учитывая зеркало).
fn local_angle(screen_dir: V2, flip: bool) -> f32 {
    if flip {
        V2::new(-screen_dir.x, screen_dir.y).angle()
    } else {
        screen_dir.angle()
    }
}

fn walk(p: &mut Pose, phase: f32, amount: f32) {
    let s = (phase * PI).sin();
    p.leg_f_up = -s * 0.75 * amount;
    p.leg_b_up = s * 0.75 * amount;
    p.leg_f_lo = (s.max(0.0) * 0.95 + 0.05) * amount;
    p.leg_b_lo = ((-s).max(0.0) * 0.95 + 0.05) * amount;
    p.arm_f_up = s * 0.45 * amount;
    p.arm_b_up = -s * 0.45 * amount;
    p.arm_f_lo = -0.25 * amount;
    p.arm_b_lo = -0.25 * amount;
    p.root_dy = -(s.abs()) * 3.0 * amount;
    p.cape = 0.25 * amount + s * 0.08;
}

fn idle(p: &mut Pose, t: f32) {
    let b = (t * 2.0).sin();
    p.root_dy = b * 0.8;
    p.arm_f_up = 0.08 + b * 0.03;
    p.arm_b_up = -0.05 - b * 0.03;
    p.arm_f_lo = -0.15;
    p.arm_b_lo = -0.15;
    p.cape = 0.05 + b * 0.03;
}

/// Направить переднюю руку так, чтобы кисть смотрела по углу `w`.
fn aim_arm(p: &mut Pose, w: f32) {
    p.weapon = w;
    p.arm_f_up = w - FRAC_PI_2 - p.torso;
    p.arm_f_lo = -0.15;
}

/// Сборка частей по позе. `layers` — дополнительные слои (ключ, кость, смещение, позади?).
fn assemble(sp: &Species, pose: &Pose, flip: bool, view_scale: f32, weapon: Option<&'static str>, gear: &[Gear], flash: bool, alpha: f32) -> Vec<Placed> {
    let s = sp.scale * view_scale;
    let root = Aff::scale(if flip { -s } else { s }, s).mul(&Aff::rotate(pose.root_rot)).mul(&Aff::translate(V2::new(0.0, pose.root_dy)));
    let hip = root.bone(V2::new(0.0, -sp.hip_h), 0.0);
    let torso = hip.bone(V2::new(0.0, -2.0), pose.torso);
    let head = torso.bone(sp.head_off, pose.head);
    let arm_b_up = torso.bone(V2::new(-sp.shoulder_x, sp.shoulder_y), pose.arm_b_up);
    let arm_b_lo = arm_b_up.bone(V2::new(0.0, sp.upper_arm), pose.arm_b_lo);
    let arm_f_up = torso.bone(V2::new(sp.shoulder_x, sp.shoulder_y), pose.arm_f_up);
    let arm_f_lo = arm_f_up.bone(V2::new(0.0, sp.upper_arm), pose.arm_f_lo);
    let hand = arm_f_lo.apply(V2::new(0.0, 28.0));
    let leg_b_up = hip.bone(V2::new(-7.0, 2.0), pose.leg_b_up);
    let leg_b_lo = leg_b_up.bone(V2::new(0.0, sp.thigh), pose.leg_b_lo);
    let leg_f_up = hip.bone(V2::new(7.0, 2.0), pose.leg_f_up);
    let leg_f_lo = leg_f_up.bone(V2::new(0.0, sp.thigh), pose.leg_f_lo);
    // оружие: поворот относительно ориентации тела (без наклона торса), в точке кисти
    let body = Aff::scale(if flip { -s } else { s }, s).mul(&Aff::rotate(pose.root_rot));
    let weapon_xf = Aff { o: hand, ..body.mul(&Aff::rotate(pose.weapon)) };

    let bone_of = |b: Bone| -> Aff {
        match b {
            Bone::Hip => hip,
            Bone::Torso => torso,
            Bone::Head => head,
            Bone::ArmFUp => arm_f_up,
            Bone::ArmFLo => arm_f_lo,
            Bone::TorsoCape => torso.bone(V2::new(-4.0, -50.0), pose.cape - pose.torso * 0.5),
        }
    };
    let tint = if flash { Tint::Flash } else { Tint::Lit };
    let mut out = Vec::with_capacity(20);
    let mut push = |key: &'static str, xf: Aff, t: Tint| out.push(Placed { key, xf, tint: t, alpha });
    let k = |part: &str| -> &'static str { part_key(sp.key, part) };

    for g in gear.iter().filter(|g| g.behind) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    push(k("arm_up_b"), arm_b_up, tint);
    push(k("arm_lo_b"), arm_b_lo, tint);
    if sp.legs {
        push(k("leg_up_b"), leg_b_up, tint);
        push(k("leg_lo_b"), leg_b_lo, tint);
        push(k("leg_up"), leg_f_up, tint);
        push(k("leg_lo"), leg_f_lo, tint);
    }
    push(k("hips"), hip, tint);
    for g in gear.iter().filter(|g| !g.behind && g.bone == Bone::Hip) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    push(k("torso"), torso, tint);
    for g in gear.iter().filter(|g| !g.behind && g.bone == Bone::Torso) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    push(k("head"), head, tint);
    for g in gear.iter().filter(|g| !g.behind && g.bone == Bone::Head) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    // оружие позади руки, если поднято вверх-назад
    let weapon_behind = pose.weapon < -FRAC_PI_2 - 0.3 || pose.weapon > PI - 0.3;
    if let (Some(w), true) = (weapon, weapon_behind) {
        push(w, weapon_xf, tint);
    }
    push(k("arm_up"), arm_f_up, tint);
    for g in gear.iter().filter(|g| !g.behind && g.bone == Bone::ArmFUp) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    push(k("arm_lo"), arm_f_lo, tint);
    for g in gear.iter().filter(|g| !g.behind && g.bone == Bone::ArmFLo) {
        push(g.key, bone_of(g.bone).mul(&Aff::translate(g.offset)), if g.glow { Tint::Glow } else { tint });
    }
    if let (Some(w), false) = (weapon, weapon_behind) {
        push(w, weapon_xf, tint);
    }
    out
}

/// Ключ картинки части. Задние конечности используют ту же картинку, что и передние.
fn part_key(species: &str, part: &str) -> &'static str {
    let part = part.trim_end_matches("_b");
    // Набор фиксированный — возвращаем 'static строку через таблицу.
    for &k in ALL_PART_KEYS {
        if let Some((s, p)) = k.split_once('/') {
            if s == species && p == part {
                return k;
            }
        }
    }
    ""
}

/// Все ключи частей тел (повторяют rig_data.rs в Godot-слое).
const ALL_PART_KEYS: &[&str] = &[
    "hero/head", "hero/torso", "hero/hips", "hero/arm_up", "hero/arm_lo", "hero/leg_up", "hero/leg_lo",
    "upyr/head", "upyr/torso", "upyr/hips", "upyr/arm_up", "upyr/arm_lo", "upyr/leg_up", "upyr/leg_lo",
    "volkolak/head", "volkolak/torso", "volkolak/hips", "volkolak/arm_up", "volkolak/arm_lo", "volkolak/leg_up", "volkolak/leg_lo",
    "likho/head", "likho/torso", "likho/hips", "likho/arm_up", "likho/arm_lo", "likho/leg_up", "likho/leg_lo",
    "navka/head", "navka/torso", "navka/hips", "navka/arm_up", "navka/arm_lo", "navka/leg_up", "navka/leg_lo",
    "bolotnik/head", "bolotnik/torso", "bolotnik/hips", "bolotnik/arm_up", "bolotnik/arm_lo", "bolotnik/leg_up", "bolotnik/leg_lo",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bone {
    Hip,
    Torso,
    Head,
    ArmFUp,
    ArmFLo,
    TorsoCape,
}

/// Слой снаряжения поверх тела.
#[derive(Clone, Copy, Debug)]
pub struct Gear {
    pub key: &'static str,
    pub bone: Bone,
    pub offset: V2,
    pub behind: bool,
    pub glow: bool,
}

const fn gear(key: &'static str, bone: Bone, ox: f32, oy: f32, behind: bool, glow: bool) -> Gear {
    Gear { key, bone, offset: V2::new(ox, oy), behind, glow }
}

/// Облик героя складывается из начал: каждое начало с 3+ очками добавляет свой слой,
/// с 6+ — второй. Так совмещённые классы видно по силуэту.
pub fn hero_gear(aff: [u32; 4]) -> Vec<Gear> {
    let t = |a: Affinity| tier(aff[a as usize]);
    let mut g = Vec::new();
    // позади тела
    if t(Affinity::Might) >= 1 {
        g.push(gear("gear/cape_red", Bone::TorsoCape, 0.0, 0.0, true, false));
    }
    if t(Affinity::Sorcery) >= 2 {
        g.push(gear("gear/cloak_blue", Bone::TorsoCape, 0.0, 0.0, true, false));
    }
    if t(Affinity::Agility) >= 2 {
        g.push(gear("gear/brass_pack", Bone::Torso, -16.0, -4.0, true, false));
    }
    // на теле
    if t(Affinity::Nav) >= 1 {
        g.push(gear("gear/shroud", Bone::Hip, 0.0, -2.0, false, false));
    }
    if t(Affinity::Agility) >= 1 {
        g.push(gear("gear/harness", Bone::Torso, 0.0, 0.0, false, false));
    }
    if t(Affinity::Might) >= 2 {
        g.push(gear("gear/fur_mantle", Bone::Torso, 0.0, -48.0, false, false));
    }
    if t(Affinity::Agility) >= 1 {
        g.push(gear("gear/goggles", Bone::Head, 0.0, 0.0, false, false));
    }
    if t(Affinity::Sorcery) >= 2 {
        g.push(gear("gear/hood_blue", Bone::Head, 2.0, 2.0, false, false));
    }
    if t(Affinity::Nav) >= 2 {
        g.push(gear("gear/nav_eyes", Bone::Head, 0.0, 0.0, false, true));
    }
    if t(Affinity::Might) >= 1 {
        g.push(gear("gear/pauldron", Bone::ArmFUp, 0.0, 6.0, false, false));
    }
    if t(Affinity::Sorcery) >= 1 {
        g.push(gear("gear/rune_bracer", Bone::ArmFLo, 0.0, 0.0, false, true));
    }
    g
}

pub fn weapon_key(w: WeaponKind) -> &'static str {
    match w {
        WeaponKind::Fists => "weapon/fists",
        WeaponKind::Sword => "weapon/sword",
        WeaponKind::Axe => "weapon/axe",
        WeaponKind::Mace => "weapon/mace",
        WeaponKind::Spear => "weapon/spear",
        WeaponKind::Bow => "weapon/bow",
        WeaponKind::Staff => "weapon/staff",
    }
}

/// Угол оружия в покое (локально, герой смотрит вправо).
fn rest_weapon_angle(w: WeaponKind) -> f32 {
    match w {
        WeaponKind::Bow => 0.2,
        WeaponKind::Spear | WeaponKind::Staff => -0.9,
        _ => 1.1,
    }
}

/// Части героя для текущего кадра.
pub fn hero_parts(gs: &GameState, persp: f32, view_scale: f32, time: f32) -> Vec<Placed> {
    let p = &gs.player;
    let aim_screen = to_screen_dir(p.facing, persp);
    // смотрим туда, куда целимся; во время удара — по направлению взмаха
    let swing_screen = to_screen_dir(p.swing_dir, persp);
    let attacking = p.combo.playing;
    let face_dir = if attacking { swing_screen } else { aim_screen };
    let flip = face_dir.x < 0.0;
    let mut pose = Pose::default();
    let speed = p.vel.len();
    if speed > 0.3 {
        walk(&mut pose, p.walk_phase, (speed / 5.0).min(1.0));
    } else {
        idle(&mut pose, time);
    }
    let weapon = p.build.weapon;
    pose.weapon = rest_weapon_angle(weapon);
    pose.arm_f_up = pose.weapon - FRAC_PI_2 + 0.3;

    if let Some(anim) = p.combo.current(weapon.combo()) {
        let ap = anim.pose(p.combo.frame);
        let base = local_angle(swing_screen, flip);
        let w = base + if flip { -ap.angle } else { ap.angle };
        pose.torso = match ap.phase {
            Phase::Windup => -0.15 * ap.t,
            Phase::Active => 0.2,
            _ => 0.2 * (1.0 - ap.t),
        };
        if matches!(anim.shape, HitShape::Slam) && ap.phase == Phase::Windup {
            aim_arm(&mut pose, -FRAC_PI_2 - 0.6 * ap.t); // замах над головой
        } else if matches!(anim.shape, HitShape::Slam) && ap.phase == Phase::Active {
            aim_arm(&mut pose, -FRAC_PI_2 + (base + FRAC_PI_2) * ap.t.min(1.0));
        } else {
            aim_arm(&mut pose, w);
        }
        pose.arm_b_up = -0.4;
    }
    if let Some(cast) = p.cast {
        let def = crate::skills::skill(cast.skill);
        let k = (cast.frame as f32 / def.cast_windup.max(1) as f32).min(1.0);
        pose.torso = -0.15 * k;
        match def.cast_anim {
            "cast_slam" => {
                pose.arm_f_up = -2.6 * k;
                pose.arm_b_up = -2.4 * k;
                pose.weapon = -FRAC_PI_2 - 0.4 * k;
            }
            "cast_raise" => {
                pose.arm_f_up = -2.8 * k;
                pose.arm_b_up = -2.8 * k;
            }
            _ => {
                let dir = local_angle(to_screen_dir(cast.dir, persp), flip);
                pose.arm_f_up = dir - FRAC_PI_2;
                pose.arm_b_up = dir - FRAC_PI_2 + 0.3;
            }
        }
    }
    if p.dash.is_some() {
        pose.torso = 0.45;
        pose.leg_f_up = -0.9;
        pose.leg_f_lo = 1.0;
        pose.leg_b_up = 0.7;
        pose.leg_b_lo = 0.6;
        pose.arm_b_up = 0.9;
        pose.arm_f_up = 0.6;
        pose.cape = 0.9;
        pose.root_dy = -4.0;
    }
    if p.hurt_timer < 0.25 {
        let k = 1.0 - p.hurt_timer / 0.25;
        pose.torso -= 0.3 * k;
        pose.head -= 0.2 * k;
    }
    let dead = gs.outcome == Some(crate::world::Outcome::Death);
    if dead {
        pose.root_rot = -FRAC_PI_2;
    }
    let flash = p.hurt_timer < 0.08;
    let alpha = if p.iframes > 0 && p.dash.is_none() && (gs.tick / 4) % 2 == 0 { 0.55 } else { 1.0 };
    let gear = hero_gear(p.build.aff);
    let rune_axe = p.equipment.get(crate::items::Slot::Weapon).is_some_and(|i| i.id == "rune_axe");
    let wk = if rune_axe { Some("weapon/rune_axe") } else if weapon == WeaponKind::Fists { None } else { Some(weapon_key(weapon)) };
    assemble(&HERO, &pose, flip, view_scale, wk, &gear, flash, alpha)
}

/// Части врага для текущего кадра.
pub fn enemy_parts(e: &Enemy, player: V2, persp: f32, view_scale: f32, time: f32) -> Vec<Placed> {
    let sp = species(e.kind);
    let def = enemy_def(e.kind);
    let flip = e.facing_x < 0.0;
    let to_p = to_screen_dir(player - e.pos, persp);
    let mut pose = Pose::default();
    let speed = e.vel.len();
    if speed > 0.2 {
        walk(&mut pose, e.walk_phase, (speed / 3.0).min(1.0));
    } else {
        idle(&mut pose, time + e.id as f32);
    }
    match e.state {
        EnemyState::Windup { frames, .. } => {
            let k = 1.0 - frames as f32 / def.windup.max(1) as f32;
            pose.torso = -0.3 * k;
            pose.arm_f_up = -2.6 * k;
            pose.arm_b_up = -2.3 * k;
            pose.head = -0.1 * k;
        }
        EnemyState::Recover { frames } if def.recover.saturating_sub(frames) < 10 => {
            // удар: резкий выброс рук вперёд
            let k = 1.0 - (def.recover - frames) as f32 / 10.0;
            let dir = local_angle(to_p, flip);
            pose.torso = 0.35 * k;
            pose.arm_f_up = (dir - FRAC_PI_2) * k;
            pose.arm_b_up = (dir - FRAC_PI_2 + 0.3) * k;
        }
        EnemyState::Charging { .. } => {
            pose.torso = 0.6;
            pose.arm_f_up = 0.9;
            pose.arm_b_up = 1.1;
            walk(&mut pose, e.walk_phase * 1.5, 1.0);
            pose.torso = 0.6;
        }
        _ => {}
    }
    if sp.floats {
        pose.root_dy = -8.0 + (time * 2.5 + e.id as f32).sin() * 4.0;
    }
    if e.kind == EnemyKind::Upyr || e.kind == EnemyKind::Volkolak {
        pose.torso += 0.25; // сутулые
        pose.head -= 0.15;
    }
    if e.kind == EnemyKind::Likho {
        pose.torso += 0.15;
    }
    assemble(&sp, &pose, flip, view_scale, None, &[], e.flash > 0, 1.0)
}

/// Труп: падает назад за 0.35 с и тает через 4 с.
pub fn corpse_parts(c: &Corpse, view_scale: f32) -> Vec<Placed> {
    let sp = species(c.kind);
    let k = (c.age / 0.35).min(1.0);
    let pose = Pose { root_rot: -FRAC_PI_2 * k * k, torso: -0.3 * k, arm_f_up: -1.2 * k, arm_b_up: -0.8 * k, leg_f_up: -0.3 * k, ..Pose::default() };
    let alpha = 1.0 - ((c.age - 4.0) / 2.0).clamp(0.0, 1.0);
    assemble(&sp, &pose, c.facing_x < 0.0, view_scale, None, &[], false, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Input;

    #[test]
    fn aff_compose() {
        let t = Aff::translate(V2::new(10.0, 0.0)).mul(&Aff::rotate(FRAC_PI_2));
        let p = t.apply(V2::new(1.0, 0.0));
        assert!((p.x - 10.0).abs() < 1e-4 && (p.y - 1.0).abs() < 1e-4);
    }

    #[test]
    fn all_part_keys_resolve() {
        for sp in [HERO, species(EnemyKind::Upyr), species(EnemyKind::Bolotnik), species(EnemyKind::Navka), species(EnemyKind::Likho), species(EnemyKind::Volkolak)] {
            for part in ["head", "torso", "hips", "arm_up", "arm_lo", "leg_up", "leg_lo", "arm_up_b", "leg_lo_b"] {
                assert!(!part_key(sp.key, part).is_empty(), "{}/{}", sp.key, part);
            }
        }
    }

    #[test]
    fn hero_has_body_weapon_and_gear() {
        let mut gs = GameState::new(4);
        gs.player.build.aff = [6, 3, 3, 6];
        let parts = hero_parts(&gs, 0.8, 0.5, 0.0);
        let keys: Vec<_> = parts.iter().map(|p| p.key).collect();
        for k in ["hero/head", "hero/torso", "weapon/sword", "gear/fur_mantle", "gear/cape_red", "gear/rune_bracer", "gear/goggles", "gear/nav_eyes"] {
            assert!(keys.contains(&k), "нет {k}: {keys:?}");
        }
        // голова выше ступней
        let head = parts.iter().find(|p| p.key == "hero/head").unwrap();
        assert!(head.xf.o.y < -40.0);
    }

    #[test]
    fn walking_moves_legs_and_attack_moves_weapon() {
        let mut gs = GameState::new(4);
        let aim = gs.player.pos + V2::new(3.0, 0.0);
        let still = hero_parts(&gs, 0.8, 0.5, 0.0);
        for _ in 0..20 {
            gs.step(&Input { move_dir: V2::new(1.0, 0.3), aim, ..Default::default() });
        }
        let walking = hero_parts(&gs, 0.8, 0.5, 0.0);
        let leg = |v: &[Placed]| v.iter().find(|p| p.key == "hero/leg_lo").unwrap().xf.o;
        assert_ne!(leg(&still), leg(&walking));
        let w0 = walking.iter().find(|p| p.key == "weapon/sword").unwrap().xf;
        gs.step(&Input { aim, attack: true, ..Default::default() });
        for _ in 0..8 {
            gs.step(&Input { aim, ..Default::default() });
        }
        let swinging = hero_parts(&gs, 0.8, 0.5, 0.0);
        let w1 = swinging.iter().find(|p| p.key == "weapon/sword").unwrap().xf;
        assert!((w0.a.x - w1.a.x).abs() + (w0.a.y - w1.a.y).abs() > 0.1, "оружие не повернулось");
    }

    #[test]
    fn rune_axe_has_independent_sprite() {
        let mut gs = GameState::new(4);
        gs.debug_equip(&["rune_axe"]);
        let parts = hero_parts(&gs, 0.8, 0.5, 0.0);
        assert!(parts.iter().any(|p| p.key == "hero/arm_lo"));
        assert!(parts.iter().any(|p| p.key == "weapon/rune_axe"));
        gs.debug_equip(&["bearded_axe"]);
        assert!(hero_parts(&gs, 0.8, 0.5, 0.0).iter().any(|p| p.key == "weapon/axe"));
    }

    #[test]
    fn enemies_and_corpses_assemble() {
        let gs = GameState::new(9);
        for kind in [EnemyKind::Upyr, EnemyKind::Bolotnik, EnemyKind::Navka, EnemyKind::Volkolak, EnemyKind::Likho] {
            let e = Enemy { id: 1, kind, pos: V2::new(5.0, 5.0), knock: V2::ZERO, hp: 1.0, max_hp: 1.0, state: EnemyState::Chase, last_swing: 0, slow: 0.0, flash: 0, pattern: 0, vel: V2::ZERO, walk_phase: 0.0, facing_x: -1.0, facing_dir: V2::new(-1.0, 0.0) };
            assert!(enemy_parts(&e, gs.player.pos, 0.8, 0.5, 1.0).len() >= 5);
            let c = Corpse { kind, pos: e.pos, facing_x: 1.0, age: 5.0 };
            let parts = corpse_parts(&c, 0.5);
            assert!(parts.iter().all(|p| p.alpha < 1.0));
        }
    }
}
