//! Навыки.
//!
//! Навык = форма ([`SkillShape`]) + стихия + числа + анимация каста.
//! Откуда берутся навыки (см. [`crate::class`]):
//! - **Q** — фирменный навык класса;
//! - **R** — второй навык класса, открывается при 6+ очках основного сродства;
//! - **F** — навык реликвии (предмет в слоте «Реликвия»).
//!
//! Урон: `base_damage × (1 + per_point × очки_сродства) × множители_сборки`.

use crate::items::Affinity;
use crate::style::{palette, Rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Physical,
    /// Огонь Сварога: поджог.
    Fire,
    /// Молния Перуна: перескакивает / пробивает.
    Lightning,
    /// Холод Мары: замедляет.
    Frost,
    /// Навь: вытягивает жизнь.
    Nav,
    /// Кровь: стоит здоровья, бьёт сильнее.
    Blood,
}

impl Element {
    pub fn color(self) -> Rgb {
        match self {
            Element::Physical => palette::BONE,
            Element::Fire => palette::EMBER,
            Element::Lightning => palette::EMBER_HOT.mix(palette::FROST, 0.5),
            Element::Frost => palette::FROST,
            Element::Nav => palette::NAV,
            Element::Blood => palette::BLOOD,
        }
    }
    pub fn name_ru(self) -> &'static str {
        match self {
            Element::Physical => "сила",
            Element::Fire => "огонь Сварога",
            Element::Lightning => "молния Перуна",
            Element::Frost => "холод Мары",
            Element::Nav => "Навь",
            Element::Blood => "кровь",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BuffKind {
    /// Снижение входящего урона (доля).
    Ward(f32),
    /// Ускорение передвижения (доля).
    Haste(f32),
    /// Вампиризм (доля урона в здоровье).
    Lifesteal(f32),
    /// Усиление урона (доля), обычно за кровь.
    Fury(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkillShape {
    /// Удар по площади вокруг героя.
    Slam { radius: f32 },
    /// Рывок к прицелу; бьёт всех на пути; неуязвимость на время рывка.
    Dash { distance: f32, width: f32 },
    /// Снаряды веером.
    Projectile { speed: f32, radius: f32, count: u8, spread_deg: f32, pierce: u8 },
    /// Зона в точке прицела, наносит урон каждую секунду.
    Zone { range: f32, radius: f32, duration: f32 },
    /// Усиление себя.
    Buff { kind: BuffKind, duration: f32 },
    /// Удар по площади + усиление (например, «Жатва Мары»: урон + вампиризм).
    SlamBuff { radius: f32, kind: BuffKind, duration: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkillId {
    // Изгой
    DesperateLunge,
    // Богатырь
    SvyatogorSlam,
    BogatyrCharge,
    OakSkin,
    // Волхв
    PerunArrow,
    SvarogFire,
    MaraBreath,
    // Следопыт
    ArrowFan,
    WolfLeap,
    Snare,
    // Навий
    MaraHarvest,
    BloodRite,
    NavWisps,
    // Гибриды (фирменные)
    ThunderStrike,
    RiverRaid,
    WolfFrenzy,
    Morok,
    DeathlessNeedle,
    NightKnives,
}

#[derive(Clone, Copy, Debug)]
pub struct SkillDef {
    pub id: SkillId,
    pub name: &'static str,
    pub desc: &'static str,
    /// Стоимость в «духе» (мана).
    pub cost: f32,
    /// Здоровье, которое навык отнимает у героя (кровавые навыки).
    pub hp_cost: f32,
    pub cooldown: f32,
    pub shape: SkillShape,
    pub element: Element,
    pub base_damage: f32,
    pub scaling: Affinity,
    pub per_point: f32,
    /// Анимация каста: замах и откат в кадрах.
    pub cast_windup: u16,
    pub cast_recovery: u16,
    /// Поза каста — имя анимации для спрайта (`cast_slam`, `cast_point`, `cast_raise`, `dash`).
    pub cast_anim: &'static str,
}

pub fn skill(id: SkillId) -> SkillDef {
    use Affinity as A;
    use BuffKind::*;
    use Element::*;
    use SkillId::*;
    use SkillShape::*;
    let s = |name, desc, cost, cooldown, shape, element, base_damage, scaling, cast_windup, cast_recovery, cast_anim| SkillDef {
        id,
        name,
        desc,
        cost,
        hp_cost: 0.0,
        cooldown,
        shape,
        element,
        base_damage,
        scaling,
        per_point: 0.08,
        cast_windup,
        cast_recovery,
        cast_anim,
    };
    match id {
        DesperateLunge => s("Отчаянный рывок", "Короткий рывок; неуязвимость на время рывка.", 10.0, 3.0, Dash { distance: 3.0, width: 0.6 }, Physical, 4.0, A::Might, 2, 6, "dash"),

        SvyatogorSlam => s("Удар Святогора", "Бьёт оземь: урон и отброс вокруг. Чем больше Силы, тем шире волна.", 25.0, 6.0, Slam { radius: 2.6 }, Physical, 22.0, A::Might, 16, 14, "cast_slam"),
        BogatyrCharge => s("Богатырский натиск", "Рывок сквозь врагов, сбивая их с ног.", 20.0, 5.0, Dash { distance: 5.0, width: 1.0 }, Physical, 14.0, A::Might, 6, 10, "dash"),
        OakSkin => s("Дубовая кожа", "На 5 с входящий урон снижен на 40 %.", 30.0, 14.0, Buff { kind: Ward(0.4), duration: 5.0 }, Physical, 0.0, A::Might, 10, 8, "cast_raise"),

        PerunArrow => s("Перунова стрела", "Молния пробивает всех врагов на линии.", 20.0, 2.5, Projectile { speed: 22.0, radius: 0.3, count: 1, spread_deg: 0.0, pierce: 99 }, Lightning, 18.0, A::Sorcery, 10, 8, "cast_point"),
        SvarogFire => s("Огонь Сварога", "Поджигает землю в точке прицела на 4 с.", 30.0, 8.0, Zone { range: 6.0, radius: 1.8, duration: 4.0 }, Fire, 9.0, A::Sorcery, 14, 10, "cast_point"),
        MaraBreath => s("Дыхание Мары", "Ледяная волна вокруг: урон и замедление.", 25.0, 7.0, Slam { radius: 3.0 }, Frost, 12.0, A::Sorcery, 12, 10, "cast_raise"),

        ArrowFan => s("Веер стрел", "Пять стрел веером.", 15.0, 3.0, Projectile { speed: 17.0, radius: 0.2, count: 5, spread_deg: 40.0, pierce: 0 }, Physical, 8.0, A::Agility, 8, 6, "cast_point"),
        WolfLeap => s("Волчий скок", "Длинный прыжок к прицелу, неуязвимость в полёте.", 10.0, 2.5, Dash { distance: 4.5, width: 0.5 }, Physical, 6.0, A::Agility, 3, 5, "dash"),
        Snare => s("Силки", "Ставит силки: враги в зоне получают урон.", 20.0, 9.0, Zone { range: 5.0, radius: 1.3, duration: 6.0 }, Physical, 6.0, A::Agility, 10, 6, "cast_slam"),

        MaraHarvest => s("Жатва Мары", "Удар косой Нави вокруг; 4 с вампиризма 25 %.", 25.0, 8.0, SlamBuff { radius: 2.4, kind: Lifesteal(0.25), duration: 4.0 }, Nav, 16.0, A::Nav, 12, 12, "cast_slam"),
        BloodRite => SkillDef { hp_cost: 12.0, ..s("Кровавый обряд", "Отдай 12 здоровья: +50 % урона на 6 с.", 0.0, 12.0, Buff { kind: Fury(0.5), duration: 6.0 }, Blood, 0.0, A::Nav, 10, 6, "cast_raise") },
        NavWisps => s("Навьи огоньки", "Три болотных огонька летят к прицелу, пробивая врагов.", 20.0, 4.0, Projectile { speed: 8.0, radius: 0.35, count: 3, spread_deg: 25.0, pierce: 2 }, Nav, 10.0, A::Nav, 10, 8, "cast_point"),

        ThunderStrike => s("Громовой удар", "Удар оружием, от которого расходится молния.", 30.0, 6.0, Slam { radius: 3.2 }, Lightning, 26.0, A::Might, 14, 12, "cast_slam"),
        RiverRaid => s("Ушкуйный налёт", "Два рывка подряд — второй сразу после первого.", 20.0, 5.0, Dash { distance: 6.0, width: 0.9 }, Physical, 16.0, A::Agility, 4, 8, "dash"),
        WolfFrenzy => s("Волчья ярость", "6 с: +30 % скорости и вампиризм 15 %.", 30.0, 14.0, Buff { kind: Haste(0.3), duration: 6.0 }, Nav, 0.0, A::Might, 8, 6, "cast_raise"),
        Morok => s("Морок", "Растворяешься в тумане и выходишь из него, оставляя ледяную волну.", 25.0, 6.0, Dash { distance: 4.0, width: 2.0 }, Frost, 12.0, A::Sorcery, 6, 8, "dash"),
        DeathlessNeedle => s("Кощеева игла", "Медленная игла Нави, пробивает всех и бьёт очень больно.", 35.0, 7.0, Projectile { speed: 7.0, radius: 0.45, count: 1, spread_deg: 0.0, pierce: 99 }, Nav, 40.0, A::Nav, 18, 10, "cast_point"),
        NightKnives => s("Ночные ножи", "Три быстрых ножа веером.", 12.0, 2.0, Projectile { speed: 24.0, radius: 0.18, count: 3, spread_deg: 18.0, pierce: 1 }, Blood, 9.0, A::Agility, 4, 6, "cast_point"),
    }
}

/// Добавочный эффект «Волчьей ярости» (у неё два эффекта, а форма одна).
pub fn extra_buff(id: SkillId) -> Option<(BuffKind, f32)> {
    match id {
        SkillId::WolfFrenzy => Some((BuffKind::Lifesteal(0.15), 6.0)),
        _ => None,
    }
}

pub const ALL_SKILLS: [SkillId; 19] = [
    SkillId::DesperateLunge,
    SkillId::SvyatogorSlam,
    SkillId::BogatyrCharge,
    SkillId::OakSkin,
    SkillId::PerunArrow,
    SkillId::SvarogFire,
    SkillId::MaraBreath,
    SkillId::ArrowFan,
    SkillId::WolfLeap,
    SkillId::Snare,
    SkillId::MaraHarvest,
    SkillId::BloodRite,
    SkillId::NavWisps,
    SkillId::ThunderStrike,
    SkillId::RiverRaid,
    SkillId::WolfFrenzy,
    SkillId::Morok,
    SkillId::DeathlessNeedle,
    SkillId::NightKnives,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_skills_defined_consistently() {
        for id in ALL_SKILLS {
            let s = skill(id);
            assert_eq!(s.id, id);
            assert!(s.cooldown > 0.0, "{}", s.name);
            assert!(s.cost >= 0.0 && s.hp_cost >= 0.0);
            let deals_damage = !matches!(s.shape, SkillShape::Buff { .. });
            assert_eq!(deals_damage, s.base_damage > 0.0, "{}: урон и форма не согласованы", s.name);
        }
    }
}
