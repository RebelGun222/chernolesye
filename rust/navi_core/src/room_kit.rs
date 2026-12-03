//! Набор «кирпичиков», из которых собирается любая комната этажа.
//!
//! Комната = **форма** (как вырезана площадь) + **пол** (основной материал и пятна)
//! + **стены** + **двери** + **реквизит** (по правилам размещения)
//! + **опасности** + **декор** + **точки появления** врагов.
//!
//! Всё здесь — данные. Логика сборки живёт в [`crate::room`].
//! Художнику достаточно нарисовать по спрайту/сцене на каждый вариант перечислений ниже —
//! генератор сам расставит их по правилам.

use crate::room::RoomKind;
use crate::style::{palette, Material, Rgb};

// ---------------------------------------------------------------------------
// Тайлы
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    N,
    E,
    S,
    W,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::E => (1, 0),
            Dir::S => (0, 1),
            Dir::W => (-1, 0),
        }
    }
    pub fn opposite(self) -> Dir {
        match self {
            Dir::N => Dir::S,
            Dir::E => Dir::W,
            Dir::S => Dir::N,
            Dir::W => Dir::E,
        }
    }
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Покрытие пола.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloorKind {
    /// Утоптанная земля с торфом — базовый пол Чернолесья.
    Dirt,
    /// Дощатый настил — внутри срубов и у капища.
    Planks,
    /// Плитняк, вросший в мох — старые святилища.
    Flagstone,
    /// Мох поверх камня — края комнат, пятна.
    Moss,
    /// Гать — бревенчатый настил через трясину.
    Gat,
}

impl FloorKind {
    pub fn material(self) -> Material {
        match self {
            FloorKind::Dirt => Material::Peat,
            FloorKind::Planks | FloorKind::Gat => Material::BlackOak,
            FloorKind::Flagstone => Material::MossStone,
            FloorKind::Moss => Material::MossStone,
        }
    }
    pub fn color(self) -> Rgb {
        match self {
            FloorKind::Dirt => palette::PEAT,
            FloorKind::Planks => palette::OAK,
            FloorKind::Flagstone => palette::STONE,
            FloorKind::Moss => palette::MOSS,
            FloorKind::Gat => palette::OAK_BLACK.mix(palette::OAK, 0.5),
        }
    }
    pub fn name_ru(self) -> &'static str {
        match self {
            FloorKind::Dirt => "земля",
            FloorKind::Planks => "дощатый настил",
            FloorKind::Flagstone => "плитняк",
            FloorKind::Moss => "мох",
            FloorKind::Gat => "гать",
        }
    }
}

/// Стены. Внешний контур комнаты и внутренние перегородки.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WallKind {
    /// Частокол из заострённых брёвен — внешние стены городища.
    Palisade,
    /// Сруб — стены изб, тёмные брёвна с мхом в пазах.
    LogWall,
    /// Бутовая кладка из валунов — капища и курганы.
    Fieldstone,
    /// Бурелом и корни — «лесные» комнаты, края карты.
    Roots,
}

impl WallKind {
    pub fn material(self) -> Material {
        match self {
            WallKind::Palisade | WallKind::LogWall => Material::BlackOak,
            WallKind::Fieldstone => Material::MossStone,
            WallKind::Roots => Material::BlackOak,
        }
    }
    pub fn color(self) -> Rgb {
        match self {
            WallKind::Palisade => palette::OAK_BLACK,
            WallKind::LogWall => palette::OAK_BLACK.mix(palette::MOSS, 0.25),
            WallKind::Fieldstone => palette::STONE_LIGHT,
            WallKind::Roots => palette::SOOT.mix(palette::MOSS, 0.3),
        }
    }
}

/// Опасности — проходимые тайлы с эффектом.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HazardKind {
    /// Трясина: замедляет на 50 %.
    Bog,
    /// Колья: урон при входе, потом раз в секунду.
    Stakes,
    /// Тлеющие угли: поджигают (урон огнём во времени).
    Embers,
}

impl HazardKind {
    pub fn color(self) -> Rgb {
        match self {
            HazardKind::Bog => palette::BOG,
            HazardKind::Stakes => palette::RUST,
            HazardKind::Embers => palette::EMBER.scale(0.55),
        }
    }
    pub fn speed_mult(self) -> f32 {
        match self {
            HazardKind::Bog => 0.5,
            _ => 1.0,
        }
    }
    /// Урон в секунду стоящему на тайле.
    pub fn dps(self) -> f32 {
        match self {
            HazardKind::Bog => 0.0,
            HazardKind::Stakes => 6.0,
            HazardKind::Embers => 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    /// За пределами комнаты.
    Void,
    Floor(FloorKind),
    Wall(WallKind),
    /// Проём в стене; ведёт в соседнюю комнату.
    Door(Dir),
    Hazard(HazardKind),
}

impl Tile {
    pub fn walkable(self) -> bool {
        matches!(self, Tile::Floor(_) | Tile::Door(_) | Tile::Hazard(_))
    }
}

// ---------------------------------------------------------------------------
// Формы комнат
// ---------------------------------------------------------------------------

/// Как вырезается внутренность прямоугольника 15×9.
/// Все формы сохраняют центральный «крест» проходов, чтобы любые двери соединялись.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomShape {
    /// Обычная прямоугольная поляна.
    Clearing,
    /// Крест: углы заняты буреломом.
    Cross,
    /// Изба-сруб со столбами: два ряда опорных столбов.
    PillarHall,
    /// Трясина в центре, по краям — твёрдая земля, крест из гати.
    BogPool,
    /// Курган: в центре каменный круг (подходит для капища и босса).
    StoneCircle,
}

impl RoomShape {
    pub const ALL: [RoomShape; 5] = [
        RoomShape::Clearing,
        RoomShape::Cross,
        RoomShape::PillarHall,
        RoomShape::BogPool,
        RoomShape::StoneCircle,
    ];
    pub fn name_ru(self) -> &'static str {
        match self {
            RoomShape::Clearing => "поляна",
            RoomShape::Cross => "перекрёсток",
            RoomShape::PillarHall => "столбовая изба",
            RoomShape::BogPool => "трясина",
            RoomShape::StoneCircle => "каменный круг",
        }
    }
    /// Вес формы для типа комнаты (0 — запрещена).
    pub fn weight_for(self, kind: RoomKind) -> u32 {
        use RoomKind::*;
        use RoomShape::*;
        match (kind, self) {
            (Start, Clearing) => 10,
            (Start, _) => 0,
            (Boss, StoneCircle) => 10,
            (Boss, _) => 0,
            (Shrine, StoneCircle) => 8,
            (Shrine, Clearing) => 2,
            (Shrine, _) => 0,
            (Treasure, PillarHall) => 6,
            (Treasure, Clearing) => 3,
            (Treasure, _) => 0,
            (Merchant, PillarHall) => 8,
            (Merchant, _) => 0,
            (Combat | Elite, Clearing) => 4,
            (Combat | Elite, Cross) => 4,
            (Combat | Elite, PillarHall) => 3,
            (Combat | Elite, BogPool) => 3,
            (Combat | Elite, StoneCircle) => 1,
        }
    }
    /// Какой материал у стен по умолчанию.
    pub fn wall(self) -> WallKind {
        match self {
            RoomShape::Clearing | RoomShape::Cross => WallKind::Palisade,
            RoomShape::PillarHall => WallKind::LogWall,
            RoomShape::BogPool => WallKind::Roots,
            RoomShape::StoneCircle => WallKind::Fieldstone,
        }
    }
    /// Основной пол.
    pub fn floor(self) -> FloorKind {
        match self {
            RoomShape::Clearing | RoomShape::Cross | RoomShape::BogPool => FloorKind::Dirt,
            RoomShape::PillarHall => FloorKind::Planks,
            RoomShape::StoneCircle => FloorKind::Flagstone,
        }
    }
    /// Пятна второго покрытия поверх основного.
    pub fn patch(self) -> Option<FloorKind> {
        match self {
            RoomShape::Clearing | RoomShape::Cross | RoomShape::StoneCircle => Some(FloorKind::Moss),
            RoomShape::BogPool => Some(FloorKind::Moss),
            RoomShape::PillarHall => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Реквизит
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropKind {
    /// Деревянный идол (чур) — покосившийся, с вырезанным ликом.
    Idol,
    /// Жаровня на треноге — источник тёплого света.
    Brazier,
    /// Лучина в светце у стены — слабый тёплый свет.
    Torch,
    /// Ларь, окованный железом. Содержит предмет.
    Chest,
    /// Требный камень — алтарь капища. Даёт благословение.
    Altar,
    /// Колодец-журавль. Восстанавливает здоровье один раз.
    Well,
    /// Котёл ведьмы над потухшим очагом.
    Cauldron,
    /// Череп на колу — отпугивающий оберег.
    SkullPole,
    /// Камень с резами (рунами).
    RuneStone,
    /// Россыпь костей.
    Bones,
    /// Пень, поросший опятами.
    Stump,
    /// Бочки и кадки.
    Barrels,
    /// Лавка у стены.
    Bench,
    /// Паутина в углу.
    Web,
    /// Короб странствующего коробейника.
    PeddlerPack,
    /// Тёмная ель.
    Spruce,
    /// Мёртвый дуб с голыми сучьями.
    DeadOak,
}

/// Где разрешено ставить реквизит.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// В центре комнаты (на ±2 тайла).
    Center,
    /// В углу.
    Corner,
    /// Вплотную к стене, но не у двери.
    AgainstWall,
    /// Где угодно на свободном полу, не ближе 2 тайлов к двери.
    Free,
}

/// Что происходит при взаимодействии (кнопка E).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interaction {
    OpenChest,
    Bless,
    DrinkWell,
    Trade,
}

#[derive(Clone, Copy, Debug)]
pub struct PropDef {
    pub kind: PropKind,
    pub name: &'static str,
    pub placement: Placement,
    /// Перекрывает ли проход.
    pub blocks: bool,
    pub material: Material,
    pub color: Rgb,
    /// (цвет, радиус в тайлах) — если светится.
    pub light: Option<(Rgb, f32)>,
    pub interact: Option<Interaction>,
    /// Только декор (не влияет на геймплей), ставится на последнем шаге.
    pub decor: bool,
}

pub const fn prop_def(kind: PropKind) -> PropDef {
    use palette::*;
    use Placement::*;
    use PropKind::*;
    match kind {
        Idol => PropDef { kind, name: "Идол-чур", placement: Center, blocks: true, material: Material::BlackOak, color: OAK, light: None, interact: None, decor: false },
        Brazier => PropDef { kind, name: "Жаровня", placement: Free, blocks: true, material: Material::Iron, color: IRON, light: Some((EMBER, 4.5)), interact: None, decor: false },
        Torch => PropDef { kind, name: "Лучина в светце", placement: AgainstWall, blocks: false, material: Material::Iron, color: RUST, light: Some((EMBER_HOT, 2.5)), interact: None, decor: true },
        Chest => PropDef { kind, name: "Окованный ларь", placement: Center, blocks: true, material: Material::BlackOak, color: GOLD, light: None, interact: Some(Interaction::OpenChest), decor: false },
        Altar => PropDef { kind, name: "Требный камень", placement: Center, blocks: true, material: Material::MossStone, color: STONE_LIGHT, light: Some((NAV, 3.0)), interact: Some(Interaction::Bless), decor: false },
        Well => PropDef { kind, name: "Колодец-журавль", placement: Free, blocks: true, material: Material::BlackOak, color: OAK, light: None, interact: Some(Interaction::DrinkWell), decor: false },
        Cauldron => PropDef { kind, name: "Ведьмин котёл", placement: Free, blocks: true, material: Material::Iron, color: IRON, light: Some((WISP, 2.0)), interact: None, decor: false },
        SkullPole => PropDef { kind, name: "Череп на колу", placement: AgainstWall, blocks: true, material: Material::Bone, color: BONE, light: None, interact: None, decor: true },
        RuneStone => PropDef { kind, name: "Камень с резами", placement: Free, blocks: true, material: Material::MossStone, color: STONE_LIGHT, light: Some((NAV, 1.5)), interact: None, decor: false },
        Bones => PropDef { kind, name: "Кости", placement: Free, blocks: false, material: Material::Bone, color: BONE, light: None, interact: None, decor: true },
        Stump => PropDef { kind, name: "Пень с опятами", placement: Free, blocks: true, material: Material::BlackOak, color: OAK_BLACK, light: None, interact: None, decor: false },
        Barrels => PropDef { kind, name: "Кадки", placement: Corner, blocks: true, material: Material::BlackOak, color: OAK, light: None, interact: None, decor: false },
        Bench => PropDef { kind, name: "Лавка", placement: AgainstWall, blocks: true, material: Material::BlackOak, color: OAK, light: None, interact: None, decor: false },
        Web => PropDef { kind, name: "Паутина", placement: Corner, blocks: false, material: Material::Bone, color: BIRCH, light: None, interact: None, decor: true },
        Spruce => PropDef { kind, name: "Тёмная ель", placement: Free, blocks: true, material: Material::BlackOak, color: MOSS, light: None, interact: None, decor: false },
        DeadOak => PropDef { kind, name: "Мёртвый дуб", placement: Free, blocks: true, material: Material::BlackOak, color: OAK_BLACK, light: None, interact: None, decor: false },
        PeddlerPack => PropDef { kind, name: "Короб коробейника", placement: Center, blocks: true, material: Material::BirchBark, color: BIRCH, light: Some((EMBER_HOT, 3.0)), interact: Some(Interaction::Trade), decor: false },
    }
}

/// Правило заполнения: «в комнате такого типа поставь от min до max таких предметов».
#[derive(Clone, Copy, Debug)]
pub struct PropRule {
    pub kind: PropKind,
    pub min: u8,
    pub max: u8,
    /// Шанс, что правило вообще сработает (0..1).
    pub chance: f32,
}

const fn r(kind: PropKind, min: u8, max: u8, chance: f32) -> PropRule {
    PropRule { kind, min, max, chance }
}

/// Таблица наполнения комнат первого этажа. Порядок важен: сначала ключевые
/// (интерактивные и центральные) предметы, потом окружение, в конце — декор.
pub fn prop_rules(kind: RoomKind) -> &'static [PropRule] {
    use PropKind::*;
    match kind {
        RoomKind::Start => { const R: &[PropRule] = &[r(Idol, 1, 1, 1.0), r(Spruce, 1, 3, 0.9), r(Torch, 2, 3, 1.0), r(Barrels, 0, 1, 0.5), r(Web, 1, 2, 0.6)]; R }
        RoomKind::Combat => { const R: &[PropRule] = &[
            r(Brazier, 0, 2, 0.7),
            r(Spruce, 1, 4, 0.8),
            r(DeadOak, 0, 2, 0.5),
            r(Stump, 0, 2, 0.5),
            r(RuneStone, 0, 1, 0.3),
            r(Cauldron, 0, 1, 0.15),
            r(Barrels, 0, 2, 0.5),
            r(SkullPole, 0, 2, 0.5),
            r(Torch, 1, 3, 0.9),
            r(Bones, 1, 4, 0.8),
            r(Web, 0, 2, 0.6),
        ]; R }
        RoomKind::Elite => { const R: &[PropRule] = &[
            r(Brazier, 2, 2, 1.0),
            r(DeadOak, 1, 2, 0.8),
            r(SkullPole, 2, 4, 1.0),
            r(RuneStone, 1, 2, 0.7),
            r(Bones, 3, 6, 1.0),
            r(Torch, 2, 3, 1.0),
        ]; R }
        RoomKind::Treasure => { const R: &[PropRule] = &[r(Chest, 1, 1, 1.0), r(Torch, 2, 4, 1.0), r(Barrels, 1, 2, 0.8), r(Bench, 0, 2, 0.6), r(Web, 1, 2, 0.8)]; R }
        RoomKind::Shrine => { const R: &[PropRule] = &[r(Altar, 1, 1, 1.0), r(RuneStone, 2, 4, 1.0), r(Brazier, 2, 2, 1.0), r(SkullPole, 0, 2, 0.5), r(Bones, 0, 3, 0.5)]; R }
        RoomKind::Merchant => { const R: &[PropRule] = &[r(PeddlerPack, 1, 1, 1.0), r(Well, 0, 1, 0.6), r(Bench, 1, 2, 1.0), r(Barrels, 1, 2, 1.0), r(Torch, 2, 3, 1.0)]; R }
        RoomKind::Boss => { const R: &[PropRule] = &[r(Brazier, 4, 4, 1.0), r(SkullPole, 2, 4, 1.0), r(Bones, 4, 8, 1.0)]; R }
    }
}

/// Шанс и вид опасности для типа комнаты.
pub fn hazard_rule(kind: RoomKind, shape: RoomShape) -> Option<(HazardKind, f32, u8)> {
    match (kind, shape) {
        (RoomKind::Combat | RoomKind::Elite, RoomShape::BogPool) => None, // трясина уже в форме
        (RoomKind::Combat, _) => Some((HazardKind::Stakes, 0.35, 3)),
        (RoomKind::Elite, _) => Some((HazardKind::Embers, 0.6, 5)),
        (RoomKind::Boss, _) => Some((HazardKind::Bog, 1.0, 6)),
        _ => None,
    }
}
