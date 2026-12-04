//! Анимации атак как данные.
//!
//! Каждый удар — таймлайн из трёх фаз (длительности в кадрах при 60 к/с):
//! - **замах** (windup) — оружие отводится назад, удар можно прочитать;
//! - **удар** (active)  — оружие проходит дугу, хитбокс включён;
//! - **откат** (recovery) — возврат; в «окне отмены» можно нажать следующий удар комбо.
//!
//! Из таймлайна в любой кадр берётся **поза** ([`AttackAnim::pose`]): угол оружия
//! относительно направления прицела, вынос (reach), рывок тела вперёд, видимость шлейфа.
//! Godot-слой рисует по позе — спрайт оружия на шарнире, шлейф, тряску; для готовых
//! спрайтовых анимаций поза задаёт кадр через `phase` + `t`.
//!
//! Ощущение удара («сочность») настраивается здесь же: hitstop (заморозка на попадании),
//! тряска камеры, отброс, рывок.

use crate::math::{ease_in_out, ease_in_quad, ease_out_cubic, lerp};
use crate::style::{palette, Rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponKind {
    /// Без оружия: кулаки изгоя.
    Fists,
    /// Меч-харалужник: быстрые рубящие, укол в конце.
    Sword,
    /// Секира: широкие наискосок, круговой в конце.
    Axe,
    /// Палица / булава: медленно, тяжело, удар сверху с волной.
    Mace,
    /// Рогатина: дальние уколы, размашистый в конце.
    Spear,
    /// Лук: выстрел стрелой.
    Bow,
    /// Посох волхва: взмах и сгусток силы.
    Staff,
}

impl WeaponKind {
    pub fn name_ru(self) -> &'static str {
        match self {
            WeaponKind::Fists => "кулаки",
            WeaponKind::Sword => "меч",
            WeaponKind::Axe => "секира",
            WeaponKind::Mace => "палица",
            WeaponKind::Spear => "рогатина",
            WeaponKind::Bow => "лук",
            WeaponKind::Staff => "посох",
        }
    }
    /// Базовый урон одного удара (до множителей комбо и класса).
    pub fn base_damage(self) -> f32 {
        match self {
            WeaponKind::Fists => 4.0,
            WeaponKind::Sword => 9.0,
            WeaponKind::Axe => 12.0,
            WeaponKind::Mace => 15.0,
            WeaponKind::Spear => 10.0,
            WeaponKind::Bow => 8.0,
            WeaponKind::Staff => 7.0,
        }
    }
    pub fn combo(self) -> &'static [AttackAnim] {
        match self {
            WeaponKind::Fists => FISTS,
            WeaponKind::Sword => SWORD,
            WeaponKind::Axe => AXE,
            WeaponKind::Mace => MACE,
            WeaponKind::Spear => SPEAR,
            WeaponKind::Bow => BOW,
            WeaponKind::Staff => STAFF,
        }
    }
}

/// Что делает удар в активной фазе.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitShape {
    /// Дуга: поражает всех в секторе, который оружие прошло к текущему кадру.
    Arc,
    /// Укол: узкая полоса шириной `width` вдоль прицела.
    Thrust { width: f32 },
    /// Удар о землю: круг радиуса `reach` вокруг точки удара перед героем.
    Slam,
    /// Снаряд: на первом активном кадре выпускается снаряд.
    Projectile { speed: f32, radius: f32, pierce: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackAnim {
    pub name: &'static str,
    pub windup: u16,
    pub active: u16,
    pub recovery: u16,
    /// Кадры в конце отката, в которые нажатие сразу запускает следующий удар.
    pub cancel_window: u16,
    /// Углы оружия относительно прицела, градусы: начало и конец дуги.
    pub arc_from: f32,
    pub arc_to: f32,
    /// Насколько оружие отводится назад на замахе (доп. угол от arc_from).
    pub windup_pullback: f32,
    /// Дальность в тайлах.
    pub reach: f32,
    pub shape: HitShape,
    pub damage_mult: f32,
    /// Рывок тела вперёд за время удара, тайлы.
    pub lunge: f32,
    pub knockback: f32,
    pub hitstop: u16,
    pub shake: f32,
    pub trail: Rgb,
}

impl AttackAnim {
    pub fn total(&self) -> u16 {
        self.windup + self.active + self.recovery
    }
    pub fn phase_at(&self, frame: u16) -> Phase {
        if frame < self.windup {
            Phase::Windup
        } else if frame < self.windup + self.active {
            Phase::Active
        } else if frame < self.total() {
            Phase::Recovery
        } else {
            Phase::Done
        }
    }
    pub fn can_cancel(&self, frame: u16) -> bool {
        frame >= self.total().saturating_sub(self.cancel_window)
    }

    /// Конец замаха и начало пройденной боевой дуги.
    pub fn windup_angle(&self) -> f32 {
        let dir = if self.arc_to >= self.arc_from { 1.0 } else { -1.0 };
        self.arc_from.to_radians() - dir * self.windup_pullback.to_radians()
    }

    /// Поза в кадре `frame`.
    pub fn pose(&self, frame: u16) -> Pose {
        let from = self.arc_from.to_radians();
        let to = self.arc_to.to_radians();
        let back = self.windup_angle();
        let phase = self.phase_at(frame);
        match phase {
            Phase::Windup => {
                let t = frame as f32 / self.windup.max(1) as f32;
                Pose { phase, t, angle: lerp(from, back, ease_in_out(t)), reach: self.reach * lerp(0.7, 0.6, t), lunge: 0.0, trail: false }
            }
            Phase::Active => {
                // Последний активный кадр обязан достичь конца дуги.
                // Для выстрела из одного кадра сразу используем конечную позу.
                let t = if self.active <= 1 { 1.0 } else { (frame - self.windup) as f32 / (self.active - 1) as f32 };
                let e = ease_out_cubic(t);
                Pose { phase, t, angle: lerp(back, to, e), reach: self.reach * lerp(0.8, 1.0, e), lunge: self.lunge * e, trail: true }
            }
            Phase::Recovery | Phase::Done => {
                let t = ((frame.saturating_sub(self.windup + self.active)) as f32 / self.recovery.max(1) as f32).min(1.0);
                Pose { phase, t, angle: lerp(to, 0.0, ease_in_quad(t)), reach: self.reach * lerp(1.0, 0.7, t), lunge: self.lunge, trail: false }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Windup,
    Active,
    Recovery,
    Done,
}

/// Поза оружия в конкретный кадр.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub phase: Phase,
    /// Прогресс внутри фазы, 0..1.
    pub t: f32,
    /// Угол оружия относительно прицела, радианы.
    pub angle: f32,
    /// Вынос кончика оружия от центра героя, тайлы.
    pub reach: f32,
    /// Накопленный рывок тела вперёд, тайлы.
    pub lunge: f32,
    /// Рисовать ли шлейф.
    pub trail: bool,
}

// ---------------------------------------------------------------------------
// Таблицы комбо. Числа — стартовые, их будем крутить на плейтестах.
// ---------------------------------------------------------------------------

const fn a(
    name: &'static str,
    windup: u16,
    active: u16,
    recovery: u16,
    cancel_window: u16,
    arc_from: f32,
    arc_to: f32,
    reach: f32,
    shape: HitShape,
    damage_mult: f32,
    lunge: f32,
    knockback: f32,
    hitstop: u16,
    shake: f32,
    trail: Rgb,
) -> AttackAnim {
    AttackAnim { name, windup, active, recovery, cancel_window, arc_from, arc_to, windup_pullback: 25.0, reach, shape, damage_mult, lunge, knockback, hitstop, shake, trail }
}

pub static FISTS: &[AttackAnim] = &[
    a("Тычок левой", 4, 4, 8, 6, -20.0, 10.0, 0.9, HitShape::Thrust { width: 0.6 }, 1.0, 0.15, 0.2, 2, 0.5, palette::BONE),
    a("Тычок правой", 4, 4, 8, 6, 20.0, -10.0, 0.9, HitShape::Thrust { width: 0.6 }, 1.0, 0.15, 0.2, 2, 0.5, palette::BONE),
    a("Удар с плеча", 8, 5, 14, 0, -40.0, 30.0, 1.0, HitShape::Arc, 1.8, 0.35, 0.8, 5, 2.0, palette::BONE),
];

pub static SWORD: &[AttackAnim] = &[
    a("Рубящий слева", 6, 5, 10, 7, -75.0, 70.0, 1.5, HitShape::Arc, 1.0, 0.2, 0.3, 3, 1.0, palette::BONE),
    a("Рубящий справа", 5, 5, 10, 7, 70.0, -75.0, 1.5, HitShape::Arc, 1.1, 0.2, 0.3, 3, 1.0, palette::BONE),
    a("Выпад", 9, 4, 16, 0, 0.0, 0.0, 2.1, HitShape::Thrust { width: 0.7 }, 1.8, 0.8, 1.0, 6, 3.0, palette::EMBER_HOT),
];

pub static AXE: &[AttackAnim] = &[
    a("Наискось", 10, 6, 14, 8, -100.0, 60.0, 1.6, HitShape::Arc, 1.0, 0.25, 0.6, 5, 2.0, palette::RUST),
    a("Наискось обратно", 9, 6, 14, 8, 60.0, -100.0, 1.6, HitShape::Arc, 1.1, 0.25, 0.6, 5, 2.0, palette::RUST),
    a("Круговой", 14, 12, 20, 0, -180.0, 180.0, 1.8, HitShape::Arc, 1.7, 0.0, 1.2, 7, 4.0, palette::BLOOD),
];

pub static MACE: &[AttackAnim] = &[
    a("Тяжёлый замах", 14, 7, 18, 10, -90.0, 80.0, 1.5, HitShape::Arc, 1.0, 0.3, 1.0, 7, 3.5, palette::IRON),
    a("Удар сверху", 18, 6, 26, 0, 0.0, 0.0, 1.3, HitShape::Slam, 2.0, 0.4, 1.6, 10, 7.0, palette::EMBER),
];

pub static SPEAR: &[AttackAnim] = &[
    a("Тычок", 6, 4, 10, 7, 0.0, 0.0, 2.4, HitShape::Thrust { width: 0.5 }, 1.0, 0.25, 0.5, 3, 1.0, palette::BIRCH),
    a("Двойной тычок", 4, 4, 10, 7, 0.0, 0.0, 2.6, HitShape::Thrust { width: 0.5 }, 1.0, 0.3, 0.5, 3, 1.0, palette::BIRCH),
    a("Размашистый", 12, 8, 18, 0, -110.0, 110.0, 2.2, HitShape::Arc, 1.5, 0.1, 1.2, 6, 3.0, palette::EMBER_HOT),
];

pub static BOW: &[AttackAnim] = &[a(
    "Выстрел", 12, 1, 10, 6, 0.0, 0.0, 0.8, HitShape::Projectile { speed: 16.0, radius: 0.2, pierce: 0 }, 1.0, -0.1, 0.4, 2, 0.5, palette::BIRCH,
)];

pub static STAFF: &[AttackAnim] = &[
    a("Взмах посохом", 7, 6, 12, 7, -60.0, 60.0, 1.4, HitShape::Arc, 0.8, 0.1, 0.8, 3, 1.0, palette::NAV),
    a("Сгусток силы", 12, 1, 14, 0, 0.0, 0.0, 0.8, HitShape::Projectile { speed: 9.0, radius: 0.35, pierce: 2 }, 1.6, 0.0, 0.6, 4, 1.5, palette::NAV),
];

/// Состояние проигрывания комбо у бойца.
#[derive(Clone, Copy, Debug, Default)]
pub struct ComboState {
    pub weapon_step: usize,
    pub frame: u16,
    pub playing: bool,
    pub buffered: bool,
    /// Номер взмаха — чтобы каждый враг получал урон один раз за взмах.
    pub swing_id: u32,
}

impl ComboState {
    /// Нажата атака. Возвращает true, если стартовал новый удар.
    pub fn press(&mut self, combo: &[AttackAnim]) -> bool {
        if !self.playing {
            self.start(0);
            return true;
        }
        let cur = &combo[self.weapon_step.min(combo.len() - 1)];
        if cur.can_cancel(self.frame) && self.weapon_step + 1 < combo.len() {
            self.start(self.weapon_step + 1);
            return true;
        }
        self.buffered = true;
        false
    }

    fn start(&mut self, step: usize) {
        self.weapon_step = step;
        self.frame = 0;
        self.playing = true;
        self.buffered = false;
        self.swing_id = self.swing_id.wrapping_add(1);
    }

    /// Шаг на один кадр.
    pub fn tick(&mut self, combo: &[AttackAnim]) {
        if !self.playing {
            return;
        }
        let cur = &combo[self.weapon_step.min(combo.len() - 1)];
        self.frame += 1;
        if self.buffered && cur.can_cancel(self.frame) && self.weapon_step + 1 < combo.len() {
            self.start(self.weapon_step + 1);
            return;
        }
        if self.frame >= cur.total() {
            self.playing = false;
            self.buffered = false;
            self.weapon_step = 0;
        }
    }

    pub fn current<'a>(&self, combo: &'a [AttackAnim]) -> Option<&'a AttackAnim> {
        self.playing.then(|| &combo[self.weapon_step.min(combo.len() - 1)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [WeaponKind; 7] = [
        WeaponKind::Fists,
        WeaponKind::Sword,
        WeaponKind::Axe,
        WeaponKind::Mace,
        WeaponKind::Spear,
        WeaponKind::Bow,
        WeaponKind::Staff,
    ];

    #[test]
    fn timelines_are_sane() {
        for w in ALL {
            for anim in w.combo() {
                assert!(anim.active >= 1, "{}", anim.name);
                assert!(anim.cancel_window <= anim.recovery, "{}", anim.name);
                assert_eq!(anim.phase_at(0), Phase::Windup);
                assert_eq!(anim.phase_at(anim.windup), Phase::Active);
                assert_eq!(anim.phase_at(anim.total()), Phase::Done);
                // поза непрерывна на границе удар → откат
                let end_active = anim.pose(anim.windup + anim.active - 1);
                let start_rec = anim.pose(anim.windup + anim.active);
                assert!((end_active.angle - start_rec.angle).abs() < 0.0001, "{}: рывок позы", anim.name);
                assert!((end_active.lunge - start_rec.lunge).abs() < 0.0001, "{}: рывок перемещения", anim.name);
            }
        }
    }

    #[test]
    fn mashing_runs_full_combo() {
        let combo = SWORD;
        let mut st = ComboState::default();
        let mut steps_seen = vec![];
        for _ in 0..200 {
            st.press(combo);
            if st.playing && steps_seen.last() != Some(&st.weapon_step) {
                steps_seen.push(st.weapon_step);
            }
            st.tick(combo);
        }
        assert!(steps_seen.starts_with(&[0, 1, 2]), "{steps_seen:?}");
    }

    #[test]
    fn single_press_ends() {
        let mut st = ComboState::default();
        st.press(MACE);
        for _ in 0..MACE[0].total() + 1 {
            st.tick(MACE);
        }
        assert!(!st.playing);
    }
}
