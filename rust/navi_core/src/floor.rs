//! Генерация этажа. Пока только первый — «Чернолесье».
//!
//! Этаж — сетка ячеек, каждая ячейка — комната 17×11. Алгоритм:
//! 1. «Ветвящийся рост» из стартовой ячейки: берём ячейку из очереди, пробуем
//!    прирастить соседей. Сосед отвергается, если у него уже больше одного
//!    занятого соседа — так этаж получается деревом с тупиками, а не кашей.
//! 2. Тупики сортируем по расстоянию (BFS) от входа: самый дальний — Лихо,
//!    дальше — сокровищница, капище, торжок.
//! 3. Одна из обычных комнат на расстоянии ≥ 3 становится логовом (элита).
//! 4. Двери ставятся по соседству, каждая комната собирается [`crate::room::build_room`].
//!
//! Если тупиков меньше, чем нужно особых комнат, этаж перегенерируется
//! с тем же потоком случайных чисел — результат по-прежнему детерминирован сидом.

use crate::rng::Rng;
use crate::room::{build_room, Room, RoomKind};
use crate::room_kit::Dir;
use crate::style::{FloorTheme, FLOOR_1};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug)]
pub struct FloorParams {
    pub min_rooms: usize,
    pub max_rooms: usize,
    /// Особые комнаты, которые ставятся в тупики, по порядку удалённости.
    pub specials: &'static [RoomKind],
    pub elites: usize,
}

pub const FLOOR_1_PARAMS: FloorParams = FloorParams {
    min_rooms: 10,
    max_rooms: 14,
    specials: &[RoomKind::Boss, RoomKind::Treasure, RoomKind::Shrine, RoomKind::Merchant],
    elites: 1,
};

#[derive(Clone, Debug)]
pub struct Floor {
    pub theme: FloorTheme,
    pub seed: u64,
    /// Координаты ячейки → индекс в `rooms`.
    pub grid: HashMap<(i32, i32), usize>,
    pub cells: Vec<(i32, i32)>,
    pub rooms: Vec<Room>,
    pub depth: Vec<u32>,
    pub start: usize,
}

impl Floor {
    pub fn neighbor(&self, room: usize, dir: Dir) -> Option<usize> {
        let (x, y) = self.cells[room];
        let (dx, dy) = dir.delta();
        self.grid.get(&(x + dx, y + dy)).copied()
    }
    pub fn index_of(&self, kind: RoomKind) -> Option<usize> {
        self.rooms.iter().position(|r| r.kind == kind)
    }
}

pub fn generate_floor_1(seed: u64) -> Floor {
    generate(seed, FLOOR_1, FLOOR_1_PARAMS)
}

pub fn generate(seed: u64, theme: FloorTheme, params: FloorParams) -> Floor {
    let mut rng = Rng::new(seed);
    let mut layout_rng = rng.fork(1);
    let mut room_rng = rng.fork(2);

    loop {
        if let Some((cells, kinds)) = try_layout(&mut layout_rng, &params) {
            let grid: HashMap<(i32, i32), usize> = cells.iter().enumerate().map(|(i, c)| (*c, i)).collect();
            let depth = bfs_depth(&cells, &grid, 0);
            let rooms = cells
                .iter()
                .zip(&kinds)
                .map(|(&(x, y), &kind)| {
                    let doors = Dir::ALL.map(|d| {
                        let (dx, dy) = d.delta();
                        grid.contains_key(&(x + dx, y + dy))
                    });
                    build_room(kind, doors, &mut room_rng)
                })
                .collect();
            return Floor { theme, seed, grid, cells, rooms, depth, start: 0 };
        }
    }
}

fn neighbors_count(grid: &HashMap<(i32, i32), usize>, (x, y): (i32, i32)) -> usize {
    Dir::ALL
        .iter()
        .filter(|d| {
            let (dx, dy) = d.delta();
            grid.contains_key(&(x + dx, y + dy))
        })
        .count()
}

fn bfs_depth(cells: &[(i32, i32)], grid: &HashMap<(i32, i32), usize>, start: usize) -> Vec<u32> {
    let mut depth = vec![u32::MAX; cells.len()];
    depth[start] = 0;
    let mut q = VecDeque::from([start]);
    while let Some(i) = q.pop_front() {
        let (x, y) = cells[i];
        for d in Dir::ALL {
            let (dx, dy) = d.delta();
            if let Some(&j) = grid.get(&(x + dx, y + dy)) {
                if depth[j] == u32::MAX {
                    depth[j] = depth[i] + 1;
                    q.push_back(j);
                }
            }
        }
    }
    depth
}

fn try_layout(rng: &mut Rng, p: &FloorParams) -> Option<(Vec<(i32, i32)>, Vec<RoomKind>)> {
    let target = rng.range(p.min_rooms as i32, p.max_rooms as i32 + 1) as usize;
    let mut cells = vec![(0, 0)];
    let mut grid = HashMap::from([((0, 0), 0usize)]);
    let mut queue = VecDeque::from([(0, 0)]);

    while let Some(cell) = queue.pop_front() {
        let mut dirs = Dir::ALL;
        rng.shuffle(&mut dirs);
        for d in dirs {
            if cells.len() >= target {
                break;
            }
            let (dx, dy) = d.delta();
            let n = (cell.0 + dx, cell.1 + dy);
            if grid.contains_key(&n) || neighbors_count(&grid, n) > 1 || !rng.chance(0.5) {
                continue;
            }
            // этаж не должен разрастаться слишком широко
            if n.0.abs() > 4 || n.1.abs() > 3 {
                continue;
            }
            grid.insert(n, cells.len());
            cells.push(n);
            queue.push_back(n);
        }
        if queue.is_empty() && cells.len() < target {
            // Рост заглох — перезапускаем очередь со случайной ячейки.
            queue.push_back(*rng.pick(&cells).unwrap());
            if rng.chance(0.02) {
                return None;
            }
        }
    }
    if cells.len() < p.min_rooms {
        return None;
    }

    let depth = bfs_depth(&cells, &grid, 0);
    let mut dead_ends: Vec<usize> = (1..cells.len()).filter(|&i| neighbors_count(&grid, cells[i]) == 1).collect();
    if dead_ends.len() < p.specials.len() {
        return None;
    }
    dead_ends.sort_by_key(|&i| std::cmp::Reverse(depth[i]));
    // Лихо — строго в самом дальнем тупике и не рядом со входом.
    if depth[dead_ends[0]] < 3 {
        return None;
    }

    let mut kinds = vec![RoomKind::Combat; cells.len()];
    kinds[0] = RoomKind::Start;
    // Первый — самый дальний (босс); остальные особые раскладываем случайно по тупикам.
    kinds[dead_ends[0]] = p.specials[0];
    let mut rest: Vec<usize> = dead_ends[1..].to_vec();
    rng.shuffle(&mut rest);
    for (k, &i) in p.specials[1..].iter().zip(&rest) {
        kinds[i] = *k;
    }
    let mut elite_cands: Vec<usize> =
        (1..cells.len()).filter(|&i| kinds[i] == RoomKind::Combat && depth[i] >= 3).collect();
    rng.shuffle(&mut elite_cands);
    for &i in elite_cands.iter().take(p.elites) {
        kinds[i] = RoomKind::Elite;
    }
    Some((cells, kinds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_has_all_specials_and_is_connected() {
        for seed in 0..300 {
            let f = generate_floor_1(seed);
            assert!(f.rooms.len() >= 10 && f.rooms.len() <= 14, "seed {seed}: {}", f.rooms.len());
            assert_eq!(f.rooms[f.start].kind, RoomKind::Start);
            for k in [RoomKind::Boss, RoomKind::Treasure, RoomKind::Shrine, RoomKind::Merchant] {
                assert_eq!(f.rooms.iter().filter(|r| r.kind == k).count(), 1, "seed {seed}: {k:?}");
            }
            assert!(f.depth.iter().all(|&d| d != u32::MAX), "seed {seed}: несвязный этаж");
            let boss = f.index_of(RoomKind::Boss).unwrap();
            assert_eq!(f.depth[boss], *f.depth.iter().max().unwrap(), "seed {seed}: босс не в самом дальнем");
        }
    }

    #[test]
    fn doors_match_neighbors() {
        let f = generate_floor_1(77);
        for (i, room) in f.rooms.iter().enumerate() {
            for d in Dir::ALL {
                assert_eq!(room.has_door(d), f.neighbor(i, d).is_some());
            }
        }
    }

    #[test]
    fn same_seed_same_floor() {
        let a = generate_floor_1(2026);
        let b = generate_floor_1(2026);
        assert_eq!(a.cells, b.cells);
        for (ra, rb) in a.rooms.iter().zip(&b.rooms) {
            assert_eq!(ra.tiles, rb.tiles);
            assert_eq!(ra.props, rb.props);
        }
    }
}
