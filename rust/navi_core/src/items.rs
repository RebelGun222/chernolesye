//! Предметы. Класс героя не выбирается — он **собирается** из надетых вещей.
//!
//! У каждой вещи есть очки **сродства** с четырьмя началами:
//! - **Сила** (Might)     — богатырская стать, тяжёлое оружие, броня;
//! - **Ведовство** (Sorcery) — волхование, стихии Перуна, Сварога и Мары;
//! - **Ловкость** (Agility)  — лук, рогатина, скорость, ловушки;
//! - **Навь** (Nav)       — смерть, кровь, вампиризм.
//!
//! Сумма сродств по всем слотам определяет класс ([`crate::class::resolve_class`]).
//! Оружие задаёт анимации атак ([`crate::animation`]), реликвия — навык на F.

use crate::animation::WeaponKind;
use crate::rng::Rng;
use crate::skills::SkillId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Affinity {
    Might = 0,
    Sorcery = 1,
    Agility = 2,
    Nav = 3,
}

impl Affinity {
    pub const ALL: [Affinity; 4] = [Affinity::Might, Affinity::Sorcery, Affinity::Agility, Affinity::Nav];
    pub fn name_ru(self) -> &'static str {
        match self {
            Affinity::Might => "Сила",
            Affinity::Sorcery => "Ведовство",
            Affinity::Agility => "Ловкость",
            Affinity::Nav => "Навь",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Weapon = 0,
    Armor = 1,
    Amulet = 2,
    Relic = 3,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Weapon, Slot::Armor, Slot::Amulet, Slot::Relic];
    pub fn name_ru(self) -> &'static str {
        match self {
            Slot::Weapon => "Оружие",
            Slot::Armor => "Доспех",
            Slot::Amulet => "Оберег",
            Slot::Relic => "Реликвия",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub slot: Slot,
    pub weapon: Option<WeaponKind>,
    /// Очки сродства: [Сила, Ведовство, Ловкость, Навь].
    pub aff: [u8; 4],
    pub hp: i32,
    pub damage_pct: i32,
    pub speed_pct: i32,
    pub cdr_pct: i32,
    /// Скорость атаки, %.
    pub atk_speed_pct: i32,
    pub grants: Option<SkillId>,
    pub lore: &'static str,
}

const BASE: Item = Item {
    id: "",
    name: "",
    slot: Slot::Weapon,
    weapon: None,
    aff: [0; 4],
    hp: 0,
    damage_pct: 0,
    speed_pct: 0,
    cdr_pct: 0,
    atk_speed_pct: 0,
    grants: None,
    lore: "",
};

const fn weapon(id: &'static str, name: &'static str, kind: WeaponKind, aff: [u8; 4], lore: &'static str) -> Item {
    Item { id, name, slot: Slot::Weapon, weapon: Some(kind), aff, lore, ..BASE }
}

pub static ITEMS: &[Item] = &[
    // --- Оружие ---------------------------------------------------------------
    weapon("rusty_sword", "Ржавый харалужный меч", WeaponKind::Sword, [2, 0, 1, 0], "Клинок дружинника, что не вернулся из Чернолесья."),
    weapon("rune_axe", "Рунный топор", WeaponKind::Axe, [4, 4, 0, 0], "На тёмной стали горят резы Перуна."),
    weapon("bearded_axe", "Бородовидная секира", WeaponKind::Axe, [3, 0, 0, 0], "Ею рубили частокол — и тех, кто за ним."),
    weapon("shestoper", "Шестопёр", WeaponKind::Mace, [4, 0, 0, 0], "Шесть перьев железа — шесть сломанных щитов."),
    weapon("kisten", "Кистень", WeaponKind::Mace, [2, 0, 1, 0], "Оружие лихих людей с большой дороги."),
    weapon("bear_spear", "Рогатина на медведя", WeaponKind::Spear, [1, 0, 2, 0], "Медведь был не один."),
    weapon("yew_bow", "Тисовый лук", WeaponKind::Bow, [0, 0, 3, 0], "Тетива из жил лося."),
    weapon("raven_staff", "Посох с вороньим черепом", WeaponKind::Staff, [0, 2, 0, 1], "Ворон всё ещё смотрит."),
    weapon("ash_staff", "Ясеневый посох", WeaponKind::Staff, [0, 3, 0, 0], "Срезан в купальскую ночь."),
    weapon("mara_sickle", "Серп Мары", WeaponKind::Sword, [0, 0, 1, 3], "Холодный, как зимняя полночь."),
    // --- Доспехи --------------------------------------------------------------
    Item { id: "brass_harness", name: "Латунная сбруя", slot: Slot::Armor, aff: [0, 0, 4, 0], hp: 10, cdr_pct: 10, lore: "Рунный механизм подаёт силу по медным трубкам.", ..BASE },
    Item { id: "druzhina_mail", name: "Кольчуга дружинника", slot: Slot::Armor, aff: [2, 0, 0, 0], hp: 20, lore: "Кольца кое-где порваны когтями.", ..BASE },
    Item { id: "wolf_pelt", name: "Волчья шкура", slot: Slot::Armor, aff: [1, 0, 2, 0], speed_pct: 10, atk_speed_pct: 10, lore: "Пахнет лесом и кровью.", ..BASE },
    Item { id: "embroidered_shirt", name: "Обережная рубаха", slot: Slot::Armor, aff: [0, 2, 0, 0], hp: 5, cdr_pct: 10, lore: "Вышивка по вороту не пускает нечисть.", ..BASE },
    Item { id: "shroud", name: "Саван", slot: Slot::Armor, aff: [0, 0, 0, 2], hp: 10, lore: "Тот, кто его носил, ушёл сам.", ..BASE },
    Item { id: "birch_armor", name: "Берестяной доспех", slot: Slot::Armor, aff: [0, 1, 1, 0], hp: 10, speed_pct: 5, lore: "Лёгкий, шуршит при каждом шаге.", ..BASE },
    // --- Обереги --------------------------------------------------------------
    Item { id: "perun_axe_pendant", name: "Перунов топорик", slot: Slot::Amulet, aff: [2, 1, 0, 0], damage_pct: 5, lore: "Бронзовая подвеска-топорик.", ..BASE },
    Item { id: "lunnitsa", name: "Лунница", slot: Slot::Amulet, aff: [0, 1, 0, 1], cdr_pct: 10, lore: "Серебряный полумесяц, тёплый в темноте.", ..BASE },
    Item { id: "wolf_fang", name: "Волчий клык", slot: Slot::Amulet, aff: [1, 0, 1, 0], damage_pct: 10, atk_speed_pct: 5, lore: "Вожак стаи.", ..BASE },
    Item { id: "teeth_necklace", name: "Ожерелье из зубов", slot: Slot::Amulet, aff: [0, 0, 0, 2], lore: "Чьи — лучше не знать.", ..BASE },
    Item { id: "bird_amulet", name: "Утица-оберег", slot: Slot::Amulet, aff: [0, 2, 1, 0], speed_pct: 5, lore: "Птица, что носит солнце через Навь.", ..BASE },
    // --- Реликвии (дают навык на F) -------------------------------------------
    Item { id: "firebird_feather", name: "Перо Жар-птицы", slot: Slot::Relic, aff: [0, 1, 0, 0], grants: Some(SkillId::SvarogFire), lore: "Светится даже в болотном тумане.", ..BASE },
    Item { id: "koschei_needle", name: "Кощеева игла в яйце", slot: Slot::Relic, aff: [0, 0, 0, 2], grants: Some(SkillId::DeathlessNeedle), lore: "Скорлупа треснула.", ..BASE },
    Item { id: "dead_water", name: "Мёртвая вода", slot: Slot::Relic, aff: [1, 0, 0, 1], hp: 15, grants: Some(SkillId::MaraHarvest), lore: "Сращивает раны. И не только раны.", ..BASE },
    Item { id: "razryv_grass", name: "Разрыв-трава", slot: Slot::Relic, aff: [0, 0, 2, 0], grants: Some(SkillId::Snare), lore: "Рвёт замки и цепи.", ..BASE },
    Item { id: "alatyr_shard", name: "Осколок Алатыря", slot: Slot::Relic, aff: [2, 2, 0, 0], grants: Some(SkillId::SvyatogorSlam), lore: "Бел-горюч камень, отец всех камней.", ..BASE },
    Item { id: "invisibility_cap", name: "Шапка-невидимка", slot: Slot::Relic, aff: [0, 1, 2, 0], grants: Some(SkillId::Morok), lore: "Потёртая, но работает.", ..BASE },
];

pub fn item(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.id == id)
}

/// Предмет для ларя. `bias` — сродство, которое чуть вероятнее (капище «подталкивает» сборку).
pub fn roll_item(rng: &mut Rng, exclude: &[&str], bias: Option<Affinity>) -> &'static Item {
    let pool: Vec<&'static Item> = ITEMS.iter().filter(|i| !exclude.contains(&i.id)).collect();
    let pool = if pool.is_empty() { ITEMS.iter().collect() } else { pool };
    let weights: Vec<u32> = pool
        .iter()
        .map(|i| 10 + bias.map_or(0, |a| i.aff[a as usize] as u32 * 6))
        .collect();
    pool[rng.weighted(&weights).unwrap_or(0)]
}

/// Надетые вещи — по одной в слот.
#[derive(Clone, Debug, Default)]
pub struct Equipment {
    pub slots: [Option<&'static Item>; 4],
}

impl Equipment {
    /// Надеть; возвращает снятую вещь.
    pub fn equip(&mut self, item: &'static Item) -> Option<&'static Item> {
        self.slots[item.slot as usize].replace(item)
    }
    pub fn get(&self, slot: Slot) -> Option<&'static Item> {
        self.slots[slot as usize]
    }
    pub fn iter(&self) -> impl Iterator<Item = &'static Item> + '_ {
        self.slots.iter().flatten().copied()
    }
    pub fn ids(&self) -> Vec<&'static str> {
        self.iter().map(|i| i.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_unique_and_slots_valid() {
        let mut ids: Vec<_> = ITEMS.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ITEMS.len());
        for i in ITEMS {
            assert_eq!(i.slot == Slot::Weapon, i.weapon.is_some(), "{}", i.name);
            assert_eq!(i.slot == Slot::Relic, i.grants.is_some(), "{}", i.name);
            assert!(i.aff.iter().sum::<u8>() > 0, "{} без сродства", i.name);
        }
    }

    #[test]
    fn equip_replaces() {
        let mut eq = Equipment::default();
        assert!(eq.equip(item("yew_bow").unwrap()).is_none());
        let old = eq.equip(item("shestoper").unwrap());
        assert_eq!(old.unwrap().id, "yew_bow");
    }
}
