//! Сборка класса из предметов.
//!
//! 1. Складываем сродства всех надетых вещей (+ благословения капищ).
//! 2. Сумма < 4 → **Изгой** (стартовое состояние, кулаки и рывок).
//! 3. Основное сродство — наибольшее. Если второе ≥ 4 и ≥ 60 % основного —
//!    класс **гибридный** (10 гибридов на 4 начала = 6 пар + 4 чистых).
//! 4. Класс даёт пассивку и навыки Q/R; оружие — анимации атак; реликвия — навык F.
//! 5. Пороги сродства 3/6/9 дают ступенчатые бонусы независимо от класса —
//!    поэтому даже «неправильная» вещь не бесполезна.
//!
//! Пересчёт мгновенный и происходит при каждой смене экипировки: подобрал рогатину
//! вместо меча — и Богатырь может прямо в бою стать Ушкуйником.

use crate::animation::WeaponKind;
use crate::items::{Affinity, Equipment, Slot};
use crate::skills::SkillId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassId {
    Outcast,
    // чистые
    Bogatyr,
    Volkhv,
    Sledopyt,
    Naviy,
    // гибриды (первое — основное сродство)
    VityazPeruna,  // Сила + Ведовство
    Ushkuynik,     // Сила + Ловкость
    Volkolak,      // Сила + Навь
    Morochnik,     // Ведовство + Ловкость
    KoshcheyUchenik, // Ведовство + Навь
    Tat,           // Ловкость + Навь
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passive {
    pub hp: i32,
    pub damage_mult: f32,
    pub speed_mult: f32,
    pub cdr: f32,
    pub lifesteal: f32,
    /// Добавочные кадры заморозки на попадании (тяжёлые классы).
    pub hitstop_bonus: u16,
    pub knockback_mult: f32,
    pub spirit_regen: f32,
    pub attack_speed: f32,
}

const P0: Passive = Passive {
    hp: 0,
    damage_mult: 1.0,
    speed_mult: 1.0,
    cdr: 0.0,
    lifesteal: 0.0,
    hitstop_bonus: 0,
    knockback_mult: 1.0,
    spirit_regen: 4.0,
    attack_speed: 1.0,
};

#[derive(Clone, Copy, Debug)]
pub struct ClassDef {
    pub id: ClassId,
    pub name: &'static str,
    pub desc: &'static str,
    pub passive_name: &'static str,
    pub passive: Passive,
    /// Навык на Q.
    pub q: SkillId,
    /// Навык на R (открывается при 6+ очках основного сродства).
    pub r: Option<SkillId>,
    /// Оружие, с которым класс «дружит» (+15 % урона).
    pub favored: &'static [WeaponKind],
}

pub fn class_def(id: ClassId) -> ClassDef {
    use ClassId::*;
    use SkillId::*;
    use WeaponKind::*;
    match id {
        Outcast => ClassDef { id, name: "Изгой", desc: "Ни роду, ни племени. Всё ещё впереди.", passive_name: "Нечего терять", passive: P0, q: DesperateLunge, r: None, favored: &[] },
        Bogatyr => ClassDef { id, name: "Богатырь", desc: "Тяжёлое оружие, стойкость, сокрушительные удары.", passive_name: "Мать-сыра земля: +30 здоровья, тяжёлые удары сильнее отбрасывают", passive: Passive { hp: 30, knockback_mult: 1.5, hitstop_bonus: 2, ..P0 }, q: SvyatogorSlam, r: Some(BogatyrCharge), favored: &[Axe, Mace] },
        Volkhv => ClassDef { id, name: "Волхв", desc: "Стихии Перуна, Сварога и Мары.", passive_name: "Слово волхва: −20 % перезарядки, быстрее копится дух", passive: Passive { cdr: 0.2, spirit_regen: 7.0, ..P0 }, q: PerunArrow, r: Some(MaraBreath), favored: &[Staff] },
        Sledopyt => ClassDef { id, name: "Механик", desc: "Техномагические механизмы, ловушки и скорость.", passive_name: "Лесная тропа: +15 % скорости", passive: Passive { speed_mult: 1.15, attack_speed: 1.1, ..P0 }, q: ArrowFan, r: Some(WolfLeap), favored: &[Bow, Spear] },
        Naviy => ClassDef { id, name: "Навий", desc: "Сила мёртвых: вампиризм и кровавые обряды.", passive_name: "Навья жажда: 8 % вампиризма", passive: Passive { lifesteal: 0.08, ..P0 }, q: MaraHarvest, r: Some(BloodRite), favored: &[Sword, Staff] },
        VityazPeruna => ClassDef { id, name: "Витязь Перуна", desc: "Воин-громовержец: удары оружием рождают молнии.", passive_name: "Гром в клинке: +10 % урона, +15 здоровья", passive: Passive { hp: 15, damage_mult: 1.1, hitstop_bonus: 1, ..P0 }, q: ThunderStrike, r: Some(SvyatogorSlam), favored: &[Sword, Axe, Mace] },
        Ushkuynik => ClassDef { id, name: "Кузнец-механик", desc: "Сталь и механизмы усиливают ближний бой.", passive_name: "Лихой набег: +10 % скорости, +10 % урона", passive: Passive { speed_mult: 1.1, damage_mult: 1.1, attack_speed: 1.1, ..P0 }, q: RiverRaid, r: Some(BogatyrCharge), favored: &[Axe, Spear] },
        Volkolak => ClassDef { id, name: "Волколак", desc: "Наполовину зверь. Чем больше крови, тем сильнее.", passive_name: "Звериная кровь: 6 % вампиризма, +20 здоровья", passive: Passive { lifesteal: 0.06, hp: 20, ..P0 }, q: WolfFrenzy, r: Some(MaraHarvest), favored: &[Fists, Axe] },
        Morochnik => ClassDef { id, name: "Рунный инженер", desc: "Соединяет руническую магию и механизмы.", passive_name: "Туман: +10 % скорости, −10 % перезарядки", passive: Passive { speed_mult: 1.1, cdr: 0.1, ..P0 }, q: Morok, r: Some(PerunArrow), favored: &[Bow, Staff] },
        KoshcheyUchenik => ClassDef { id, name: "Кощеев ученик", desc: "Знает, где спрятана смерть. И свою, и чужую.", passive_name: "Бессмертие взаймы: 5 % вампиризма, −15 % перезарядки", passive: Passive { lifesteal: 0.05, cdr: 0.15, ..P0 }, q: DeathlessNeedle, r: Some(NavWisps), favored: &[Staff] },
        Tat => ClassDef { id, name: "Тать", desc: "Ночной убийца: ножи, кровь, скорость.", passive_name: "Ночной промысел: +15 % урона, +5 % скорости", passive: Passive { damage_mult: 1.15, speed_mult: 1.05, attack_speed: 1.15, ..P0 }, q: NightKnives, r: Some(WolfLeap), favored: &[Sword, Bow] },
    }
}

/// Определение класса по сумме сродств.
pub fn resolve_class(aff: [u32; 4]) -> ClassId {
    let total: u32 = aff.iter().sum();
    if total < 4 {
        return ClassId::Outcast;
    }
    // Сортировка с фиксированным порядком при равенстве: Сила > Ведовство > Ловкость > Навь.
    let mut order = Affinity::ALL;
    order.sort_by(|a, b| aff[*b as usize].cmp(&aff[*a as usize]).then(a.cmp(b)));
    let (p, s) = (order[0], order[1]);
    let (pv, sv) = (aff[p as usize], aff[s as usize]);
    let hybrid = sv >= 4 && sv * 10 >= pv * 6;
    use Affinity::*;
    use ClassId::*;
    if !hybrid {
        return match p {
            Might => Bogatyr,
            Sorcery => Volkhv,
            Agility => Sledopyt,
            Nav => Naviy,
        };
    }
    let pair = if p < s { (p, s) } else { (s, p) };
    match pair {
        (Might, Sorcery) => VityazPeruna,
        (Might, Agility) => Ushkuynik,
        (Might, Nav) => Volkolak,
        (Sorcery, Agility) => Morochnik,
        (Sorcery, Nav) => KoshcheyUchenik,
        (Agility, Nav) => Tat,
        _ => unreachable!(),
    }
}

/// Итог пересчёта: всё, что нужно бою.
#[derive(Clone, Debug)]
pub struct Build {
    pub class: ClassId,
    pub aff: [u32; 4],
    pub weapon: WeaponKind,
    pub max_hp: f32,
    pub damage_mult: f32,
    pub skill_damage_mult: f32,
    pub speed: f32,
    pub cdr: f32,
    pub lifesteal: f32,
    pub hitstop_bonus: u16,
    pub knockback_mult: f32,
    pub spirit_regen: f32,
    /// Множитель скорости проигрывания атак (1.0 — норма).
    pub attack_speed: f32,
    /// Рывок (Shift/Пробел): дальность в тайлах и перезарядка в секундах.
    pub dash_distance: f32,
    pub dash_cooldown: f32,
    pub q: SkillId,
    pub r: Option<SkillId>,
    pub f: Option<SkillId>,
    /// Описание бонусов порогов для интерфейса.
    pub tier_notes: Vec<String>,
}

impl Build {
    /// Урон одного удара базового комбо (первый удар).
    pub fn hit_damage(&self) -> f32 {
        let c = self.weapon.combo();
        self.weapon.base_damage() * c[0].damage_mult * self.damage_mult
    }
    /// Ударов в секунду при «закликивании» комбо с отменами.
    pub fn hits_per_second(&self) -> f32 {
        let c = self.weapon.combo();
        let frames: u32 = c.iter().map(|a| (a.total() - a.cancel_window) as u32).sum();
        c.len() as f32 * crate::TICKS_PER_SECOND as f32 * self.attack_speed / frames.max(1) as f32
    }
    /// Урон в секунду базовыми атаками (оценка).
    pub fn dps(&self) -> f32 {
        let c = self.weapon.combo();
        let avg = c.iter().map(|a| a.damage_mult).sum::<f32>() / c.len() as f32;
        self.weapon.base_damage() * avg * self.damage_mult * self.hits_per_second()
    }
}

pub const BASE_HP: f32 = 60.0;
pub const BASE_SPEED: f32 = 5.0; // тайлов в секунду

pub fn tier(points: u32) -> u32 {
    match points {
        0..=2 => 0,
        3..=5 => 1,
        6..=8 => 2,
        _ => 3,
    }
}

/// Пересчитать сборку. `blessings` — добавочные очки от капищ.
pub fn compute_build(eq: &Equipment, blessings: [u32; 4]) -> Build {
    let mut aff = blessings;
    let (mut hp, mut dmg, mut spd, mut cdr, mut aspd) = (0i32, 0i32, 0i32, 0i32, 0i32);
    for it in eq.iter() {
        for a in Affinity::ALL {
            aff[a as usize] += it.aff[a as usize] as u32;
        }
        hp += it.hp;
        dmg += it.damage_pct;
        spd += it.speed_pct;
        cdr += it.cdr_pct;
        aspd += it.atk_speed_pct;
    }
    let class = resolve_class(aff);
    let def = class_def(class);
    let weapon = eq.get(Slot::Weapon).and_then(|i| i.weapon).unwrap_or(WeaponKind::Fists);

    let mut notes = Vec::new();
    let t = |a: Affinity| tier(aff[a as usize]) as f32;
    let (tm, ts, ta, tn) = (t(Affinity::Might), t(Affinity::Sorcery), t(Affinity::Agility), t(Affinity::Nav));
    if tm > 0.0 {
        notes.push(format!("Сила {}: +{}% урона, +{} здоровья", tm, tm * 5.0, tm * 10.0));
    }
    if ts > 0.0 {
        notes.push(format!("Ведовство {}: +{}% урона навыков, дух быстрее", ts, ts * 10.0));
    }
    if ta > 0.0 {
        notes.push(format!("Ловкость {}: +{}% скорости, +{}% скорости атаки, −{}% перезарядки", ta, ta * 6.0, ta * 8.0, ta * 4.0));
    }
    if tn > 0.0 {
        notes.push(format!("Навь {}: +{}% вампиризма", tn, tn * 3.0));
    }

    let favored = def.favored.contains(&weapon);
    if favored {
        notes.push(format!("{} в руках класса: +15% урона", weapon.name_ru()));
    }

    let primary_points = *aff.iter().max().unwrap_or(&0);
    let p = def.passive;
    Build {
        class,
        aff,
        weapon,
        max_hp: BASE_HP + (p.hp + hp) as f32 + tm * 10.0,
        damage_mult: p.damage_mult * (1.0 + dmg as f32 / 100.0 + tm * 0.05) * if favored { 1.15 } else { 1.0 },
        skill_damage_mult: 1.0 + ts * 0.10,
        speed: BASE_SPEED * p.speed_mult * (1.0 + spd as f32 / 100.0 + ta * 0.06),
        cdr: (p.cdr + cdr as f32 / 100.0 + ta * 0.04).min(0.6),
        lifesteal: p.lifesteal + tn * 0.03,
        hitstop_bonus: p.hitstop_bonus,
        knockback_mult: p.knockback_mult,
        spirit_regen: p.spirit_regen + ts * 1.5,
        attack_speed: p.attack_speed * (1.0 + aspd as f32 / 100.0 + ta * 0.08),
        dash_distance: 3.2 + ta * 0.3,
        dash_cooldown: (0.9 - ta * 0.08).max(0.5),
        q: def.q,
        r: if primary_points >= 6 { def.r } else { None },
        f: eq.get(Slot::Relic).and_then(|i| i.grants),
        tier_notes: notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::item;

    #[test]
    fn outcast_when_naked() {
        let b = compute_build(&Equipment::default(), [0; 4]);
        assert_eq!(b.class, ClassId::Outcast);
        assert_eq!(b.weapon, WeaponKind::Fists);
        assert_eq!(b.q, SkillId::DesperateLunge);
    }

    #[test]
    fn pure_and_hybrid() {
        assert_eq!(resolve_class([6, 0, 1, 0]), ClassId::Bogatyr);
        assert_eq!(resolve_class([6, 4, 0, 0]), ClassId::VityazPeruna);
        assert_eq!(resolve_class([4, 0, 6, 0]), ClassId::Ushkuynik);
        assert_eq!(resolve_class([0, 5, 0, 5]), ClassId::KoshcheyUchenik);
        assert_eq!(resolve_class([0, 0, 4, 6]), ClassId::Tat);
        assert_eq!(resolve_class([9, 0, 0, 4]), ClassId::Bogatyr); // 4 < 60% от 9
        assert_eq!(resolve_class([1, 1, 1, 0]), ClassId::Outcast);
    }

    #[test]
    fn every_class_reachable_from_items_or_points() {
        use ClassId::*;
        let all = [Bogatyr, Volkhv, Sledopyt, Naviy, VityazPeruna, Ushkuynik, Volkolak, Morochnik, KoshcheyUchenik, Tat];
        let mut seen = std::collections::HashSet::new();
        for a in 0..10u32 {
            for b in 0..10u32 {
                for c in 0..10u32 {
                    for d in 0..10u32 {
                        seen.insert(resolve_class([a, b, c, d]));
                    }
                }
            }
        }
        for c in all {
            assert!(seen.contains(&c), "{c:?} недостижим");
        }
    }

    #[test]
    fn bogatyr_build_from_items() {
        let mut eq = Equipment::default();
        eq.equip(item("shestoper").unwrap());
        eq.equip(item("druzhina_mail").unwrap());
        let b = compute_build(&eq, [0; 4]);
        assert_eq!(b.class, ClassId::Bogatyr);
        assert_eq!(b.weapon, WeaponKind::Mace);
        assert_eq!(b.r, Some(SkillId::BogatyrCharge)); // 6 очков Силы
        assert!(b.damage_mult > 1.15); // любимое оружие + порог
        assert!(b.max_hp > BASE_HP + 30.0);
    }

    #[test]
    fn rune_axe_forms_hybrid_without_class_selection() {
        let mut eq = Equipment::default();
        eq.equip(item("rune_axe").unwrap());
        let b = compute_build(&eq, [0; 4]);
        assert_eq!(b.class, ClassId::VityazPeruna);
        assert_eq!(b.weapon, WeaponKind::Axe);
        assert_eq!(b.q, SkillId::ThunderStrike);
    }

    #[test]
    fn relic_grants_f_skill() {
        let mut eq = Equipment::default();
        eq.equip(item("firebird_feather").unwrap());
        let b = compute_build(&eq, [0; 4]);
        assert_eq!(b.f, Some(SkillId::SvarogFire));
    }
}
