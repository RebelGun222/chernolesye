//! HUD: здоровье, дух (мана) и его восполнение, рывок, навыки с перезарядкой,
//! портрет и характеристики класса, сродства, снаряжение, миникарта, журнал.

use godot::prelude::*;

use navi_core::class::{class_def, tier, ClassId};
use navi_core::items::{Affinity, Slot};
use navi_core::room::RoomKind;
use navi_core::room_kit::Dir;
use navi_core::skills::{skill, BuffKind};
use navi_core::style::{palette, Rgb};
use navi_core::world::{EnemyKind, GameState, Outcome, MAX_SPIRIT};

use crate::assets::Assets;
use crate::paint::*;

const PANEL_X: f32 = 944.0;
const PANEL_W: f32 = 326.0;
const BOTTOM_Y: f32 = 524.0;

fn panel(p: &mut Painter, pos: Vector2, size: Vector2) {
    p.rect(pos, size, cola(palette::VOID, 0.92));
    p.frame(pos, size, col(palette::OAK_BLACK.scale(1.6)), 2.0);
    p.frame(pos + Vector2::new(3.0, 3.0), size - Vector2::new(6.0, 6.0), cola(palette::GOLD, 0.18), 1.0);
}

fn aff_color(a: Affinity) -> Rgb {
    match a {
        Affinity::Might => palette::BLOOD.mix(palette::EMBER, 0.3),
        Affinity::Sorcery => Rgb(0.43, 0.67, 1.0),
        Affinity::Agility => palette::GOLD,
        Affinity::Nav => palette::NAV,
    }
}

fn portrait_key(c: ClassId) -> &'static str {
    use ClassId::*;
    match c {
        Outcast => "outcast",
        Bogatyr | VityazPeruna | Ushkuynik | Volkolak => "warrior",
        Volkhv | Naviy | KoshcheyUchenik | Morochnik => "mage",
        Sledopyt | Tat => "tinker",
    }
}

fn bar(p: &mut Painter, pos: Vector2, size: Vector2, k: f32, fill: Rgb, back: Rgb) {
    p.rect(pos, size, col(back));
    p.rect(pos, Vector2::new(size.x * k.clamp(0.0, 1.0), size.y), col(fill));
    p.rect(pos, Vector2::new(size.x * k.clamp(0.0, 1.0), size.y * 0.35), cola(Rgb(1.0, 1.0, 1.0), 0.12));
    p.frame(pos, size, col(palette::SOOT.scale(0.5)), 2.0);
}

pub fn draw_hud(p: &mut Painter, a: &Assets, s: &GameState, seed: u64, time: f32, mobile: bool) {
    draw_side_panel(p, a, s, seed);
    if mobile { draw_mobile_bottom(p, s); } else { draw_bottom(p, s, time); }
    draw_boss_bar(p, s);
    draw_room_title(p, s);
    if let Some(o) = s.outcome {
        let (title, c) = match o {
            Outcome::Victory => ("ЛИХО ПОВЕРЖЕНО", palette::GOLD),
            Outcome::Death => ("ЧЕРНОЛЕСЬЕ ЗАБРАЛО ТЕБЯ", palette::BLOOD.scale(1.6)),
        };
        p.rect(Vector2::new(0.0, 250.0), Vector2::new(944.0, 120.0), cola(palette::VOID, 0.85));
        p.text_centered(482.0, 305.0, title, 34, col(c));
        p.text_centered(482.0, 345.0, if mobile { "Нажми «Заново»" } else { "Enter — новый забег" }, 18, col(palette::BONE));
    }
}

fn draw_room_title(p: &mut Painter, s: &GameState) {
    let kind = s.current_room().kind;
    let title = format!("{} · {}", s.floor.theme.name, kind.name_ru());
    p.text(Vector2::new(44.0, 28.0), &title, 18, col(palette::BONE));
    if s.current_room().kind.has_enemies() && !s.cleared[s.room] {
        p.text(Vector2::new(44.0, 50.0), &format!("Врагов: {} · выходы закрыты", s.enemies.len()), 14, col(Rgb(1.0, 0.47, 0.34)));
    } else if s.outcome.is_none() {
        p.text(Vector2::new(44.0, 50.0), "Проходы открыты · следуй к стрелке", 14, col(palette::GOLD));
    }
}

fn draw_side_panel(p: &mut Painter, a: &Assets, s: &GameState, seed: u64) {
    let pl = &s.player;
    let b = &pl.build;
    let cd = class_def(b.class);
    panel(p, Vector2::new(PANEL_X, 8.0), Vector2::new(PANEL_W, 704.0));
    let x = PANEL_X + 14.0;

    // портрет + имя класса
    let por = Vector2::new(x, 20.0);
    if let Some(t) = a.portraits.get(portrait_key(b.class)) {
        p.sprite_rect(t, por, Vector2::new(112.0, 112.0), Color::from_rgb(1.0, 1.0, 1.0));
    }
    p.frame(por, Vector2::new(112.0, 112.0), col(palette::GOLD.scale(0.8)), 2.0);
    let tx = x + 124.0;
    p.text(Vector2::new(tx, 42.0), cd.name, 22, col(palette::GOLD));
    p.text_wrapped(Vector2::new(tx, 64.0), cd.passive_name, 12, col(palette::BONE.scale(0.85)), 26);

    // характеристики
    let mut y = 152.0;
    p.text(Vector2::new(x, y), "ХАРАКТЕРИСТИКИ", 13, col(palette::GOLD.scale(0.8)));
    y += 20.0;
    let stats: [(&str, String); 8] = [
        ("Здоровье", format!("{:.0} / {:.0}", pl.hp.max(0.0), b.max_hp)),
        ("Атака", format!("{:.1} за удар ({})", b.hit_damage() * pl.fury(), b.weapon.name_ru())),
        ("Скорость атаки", format!("{:.2} уд/с  (×{:.2})", b.hits_per_second(), b.attack_speed)),
        ("Урон в секунду", format!("{:.1}", b.dps() * pl.fury())),
        ("Скорость", format!("{:.1} шаг/с", b.speed * pl.haste())),
        ("Дух", format!("{:.0} / {:.0}  +{:.1}/с", pl.spirit, MAX_SPIRIT, b.spirit_regen)),
        ("Перезарядка", format!("−{:.0}%   Вампиризм {:.0}%", b.cdr * 100.0, pl.lifesteal() * 100.0)),
        ("Рывок", format!("{:.1} шага, раз в {:.2} с", b.dash_distance, b.dash_cooldown)),
    ];
    for (k, v) in stats.iter() {
        p.text(Vector2::new(x, y), k, 13, col(palette::BONE.scale(0.7)));
        p.text(Vector2::new(x + 118.0, y), v, 13, col(palette::BONE));
        y += 18.0;
    }

    // сродства с порогами
    y += 8.0;
    p.text(Vector2::new(x, y), "НАЧАЛА", 13, col(palette::GOLD.scale(0.8)));
    y += 8.0;
    for af in Affinity::ALL {
        let pts = b.aff[af as usize];
        let c = aff_color(af);
        p.text(Vector2::new(x, y + 12.0), af.name_ru(), 13, col(c.scale(1.2)));
        // шкала до 9 очков с засечками порогов 3/6/9
        let bx = x + 92.0;
        let bw = 150.0;
        bar(p, Vector2::new(bx, y + 3.0), Vector2::new(bw, 9.0), pts as f32 / 9.0, c, palette::SOOT);
        for t in [3.0, 6.0] {
            p.line(Vector2::new(bx + bw * t / 9.0, y + 1.0), Vector2::new(bx + bw * t / 9.0, y + 14.0), col(palette::BONE.scale(0.6)), 1.0);
        }
        p.text(Vector2::new(bx + bw + 8.0, y + 12.0), &format!("{pts} · {}", ["—", "I", "II", "III"][tier(pts) as usize]), 12, col(palette::BONE));
        y += 18.0;
    }

    // снаряжение
    y += 10.0;
    p.text(Vector2::new(x, y), "СНАРЯЖЕНИЕ", 13, col(palette::GOLD.scale(0.8)));
    y += 18.0;
    for slot in Slot::ALL {
        let name = pl.equipment.get(slot).map_or("—", |i| i.name);
        p.text(Vector2::new(x, y), slot.name_ru(), 12, col(palette::BONE.scale(0.6)));
        p.text(Vector2::new(x + 80.0, y), name, 12, col(palette::BONE));
        y += 16.0;
    }
    for n in b.tier_notes.iter().take(4) {
        y += p.text_wrapped(Vector2::new(x, y), &format!("• {n}"), 11, col(palette::WISP.scale(0.8)), 46);
    }

    // миникарта
    draw_minimap(p, s, Vector2::new(x, 600.0));
    p.text(Vector2::new(x + 200.0, 700.0), &format!("сид {seed}"), 11, col(palette::BONE.scale(0.4)));
}

fn draw_minimap(p: &mut Painter, s: &GameState, origin: Vector2) {
    let cell = Vector2::new(20.0, 13.0);
    let minx = s.floor.cells.iter().map(|c| c.0).min().unwrap_or(0);
    let miny = s.floor.cells.iter().map(|c| c.1).min().unwrap_or(0);
    for (i, &(cx, cy)) in s.floor.cells.iter().enumerate() {
        let near = Dir::ALL.iter().filter_map(|&d| s.floor.neighbor(i, d)).any(|j| s.visited[j]);
        if !s.visited[i] && !near {
            continue;
        }
        let pos = origin + Vector2::new((cx - minx) as f32 * (cell.x + 3.0), (cy - miny) as f32 * (cell.y + 3.0));
        let c = match s.floor.rooms[i].kind {
            RoomKind::Boss => palette::BLOOD,
            RoomKind::Treasure => palette::GOLD,
            RoomKind::Shrine => palette::NAV,
            RoomKind::Merchant => palette::BIRCH,
            RoomKind::Elite => palette::RUST,
            _ => palette::STONE_LIGHT,
        };
        p.rect(pos, cell, cola(c, if s.visited[i] { 0.9 } else { 0.3 }));
        if i == s.room {
            p.frame(pos - Vector2::new(1.0, 1.0), cell + Vector2::new(2.0, 2.0), col(palette::EMBER_HOT), 2.0);
        }
    }
}

fn draw_bottom(p: &mut Painter, s: &GameState, time: f32) {
    let pl = &s.player;
    let b = &pl.build;
    panel(p, Vector2::new(8.0, BOTTOM_Y), Vector2::new(928.0, 188.0));
    let x = 24.0;
    let y = BOTTOM_Y + 16.0;

    // здоровье
    let hpk = pl.hp / b.max_hp;
    let low = hpk < 0.3 && (time * 6.0).sin() > 0.0;
    bar(p, Vector2::new(x, y), Vector2::new(400.0, 22.0), hpk, if low { palette::BLOOD.scale(1.5) } else { palette::BLOOD }, palette::SOOT);
    p.text(Vector2::new(x + 8.0, y + 17.0), &format!("Здоровье {:.0} / {:.0}", pl.hp.max(0.0), b.max_hp), 14, col(palette::BONE));
    // дух
    bar(p, Vector2::new(x, y + 28.0), Vector2::new(400.0, 14.0), pl.spirit / MAX_SPIRIT, palette::NAV, palette::SOOT);
    p.text(Vector2::new(x + 8.0, y + 40.0), &format!("Дух {:.0} / {:.0}   +{:.1}/с", pl.spirit, MAX_SPIRIT, b.spirit_regen), 12, col(palette::BONE));

    // активные усиления
    let mut bx = x;
    for (buff, left) in &pl.buffs {
        let (name, c) = match buff {
            BuffKind::Ward(_) => ("Дубовая кожа", palette::OAK.scale(2.0)),
            BuffKind::Haste(_) => ("Ускорение", palette::GOLD),
            BuffKind::Lifesteal(_) => ("Вампиризм", palette::BLOOD.scale(1.5)),
            BuffKind::Fury(_) => ("Ярость", palette::EMBER),
        };
        let label = format!("{name} {left:.1}с");
        p.text(Vector2::new(bx, y + 62.0), &label, 12, col(c));
        bx += Painter::text_w(&label, 12) + 14.0;
    }

    // ячейки: ЛКМ, Рывок, Q, R, F
    let sx = 450.0;
    let size = 62.0;
    let gap = 10.0;
    // атака
    {
        let pos = Vector2::new(sx, y);
        slot_box(p, pos, size, palette::BONE);
        p.text(pos + Vector2::new(4.0, 14.0), "ЛКМ", 11, col(palette::BONE.scale(0.7)));
        p.text_centered(pos.x + size / 2.0, pos.y + 38.0, b.weapon.name_ru(), 12, col(palette::BONE));
        let combo = b.weapon.combo();
        for (i, _) in combo.iter().enumerate() {
            let on = pl.combo.playing && pl.combo.weapon_step == i;
            p.circle(pos + Vector2::new(14.0 + i as f32 * 12.0, size - 10.0), 4.0, col(if on { palette::EMBER_HOT } else { palette::SOOT.scale(2.0) }));
        }
    }
    // рывок
    {
        let pos = Vector2::new(sx + size + gap, y);
        slot_box(p, pos, size, palette::FROST);
        p.text(pos + Vector2::new(4.0, 14.0), "Shift", 11, col(palette::BONE.scale(0.7)));
        p.text_centered(pos.x + size / 2.0, pos.y + 38.0, "Рывок", 12, col(palette::BONE));
        cooldown_cover(p, pos, size, pl.dash_cd / b.dash_cooldown.max(0.01), pl.dash_cd);
    }
    // навыки
    for (slot, key) in ["Q", "R", "F"].iter().enumerate() {
        let pos = Vector2::new(sx + (size + gap) * (slot as f32 + 2.0), y);
        match pl.skill_in_slot(slot) {
            Some(id) => {
                let d = skill(id);
                let c = d.element.color();
                slot_box(p, pos, size, c);
                p.circle(pos + Vector2::new(size / 2.0, size / 2.0 - 2.0), 13.0, cola(c, 0.35));
                p.text(pos + Vector2::new(4.0, 14.0), key, 12, col(palette::BONE));
                let cost = if d.hp_cost > 0.0 { format!("{:.0} зд", d.hp_cost) } else { format!("{:.0}", d.cost) };
                p.text(pos + Vector2::new(size - 22.0, 14.0), &cost, 10, col(if pl.spirit >= d.cost { palette::NAV.scale(1.6) } else { palette::BLOOD.scale(1.6) }));
                let cdmax = d.cooldown * (1.0 - b.cdr);
                cooldown_cover(p, pos, size, pl.cooldowns[slot] / cdmax.max(0.01), pl.cooldowns[slot]);
                p.text_wrapped(pos + Vector2::new(0.0, size + 13.0), d.name, 10, col(palette::BONE.scale(0.9)), 13);
            }
            None => {
                slot_box(p, pos, size, palette::SOOT.scale(2.0));
                p.text(pos + Vector2::new(4.0, 14.0), key, 12, col(palette::BONE.scale(0.4)));
                let hint = if slot == 1 { "6 очков" } else { "реликвия" };
                p.text_centered(pos.x + size / 2.0, pos.y + 38.0, hint, 11, col(palette::BONE.scale(0.45)));
            }
        }
    }

    // журнал
    let start = s.log.len().saturating_sub(4);
    let mut ly = BOTTOM_Y + 100.0;
    for (i, line) in s.log[start..].iter().enumerate() {
        let fade = 0.45 + 0.55 * (i as f32 + 1.0) / 4.0;
        let short: String = line.chars().take(70).collect();
        p.text(Vector2::new(x, ly), &short, 12, cola(palette::BONE, fade));
        ly += 17.0;
    }
    p.text(Vector2::new(x, BOTTOM_Y + 180.0), "WASD — ходьба · ЛКМ — удар · Shift/Пробел — рывок · Q/R/F — навыки · E — взаимодействие", 11, col(palette::BONE.scale(0.45)));
}

fn slot_box(p: &mut Painter, pos: Vector2, size: f32, c: Rgb) {
    p.rect(pos, Vector2::new(size, size), col(palette::SOOT));
    p.frame(pos, Vector2::new(size, size), cola(c, 0.9), 2.0);
}

fn cooldown_cover(p: &mut Painter, pos: Vector2, size: f32, k: f32, secs: f32) {
    if secs <= 0.0 {
        return;
    }
    let h = size * k.clamp(0.0, 1.0);
    p.rect(pos + Vector2::new(0.0, size - h), Vector2::new(size, h), cola(palette::VOID, 0.7));
    p.text_centered(pos.x + size / 2.0, pos.y + size / 2.0 + 6.0, &format!("{secs:.1}"), 16, col(palette::BONE));
}

fn draw_boss_bar(p: &mut Painter, s: &GameState) {
    if let Some(e) = s.enemies.iter().find(|e| e.kind == EnemyKind::Likho) {
        let w = 520.0;
        let x = 40.0 + (884.0 - w) / 2.0;
        let y = 40.0;
        p.text_centered(x + w / 2.0, y - 6.0, "Лихо Одноглазое", 16, col(palette::BONE));
        bar(p, Vector2::new(x, y), Vector2::new(w, 12.0), e.hp / e.max_hp, palette::BLOOD, palette::SOOT);
    }
}

fn draw_mobile_bottom(p: &mut Painter, s: &GameState) {
    let pl = &s.player;
    panel(p, Vector2::new(8.0, BOTTOM_Y), Vector2::new(928.0, 188.0));
    let x = 225.0;
    let y = 538.0;
    bar(p, Vector2::new(x,y), Vector2::new(340.0,20.0), pl.hp/pl.build.max_hp, palette::BLOOD, palette::SOOT);
    p.text(Vector2::new(x+6.0,y+15.0), &format!("Здоровье {:.0}/{:.0}",pl.hp.max(0.0),pl.build.max_hp),14,col(palette::BONE));
    bar(p, Vector2::new(x,y+24.0), Vector2::new(340.0,12.0), pl.spirit/MAX_SPIRIT,palette::NAV,palette::SOOT);
    p.text(Vector2::new(x+6.0,y+35.0), &format!("Дух {:.0}",pl.spirit),11,col(palette::BONE));
    p.text(Vector2::new(x, y+55.0), &format!("Рывок {:.1}с",pl.dash_cd),14,col(palette::FROST));
    for i in 0..3 {
        let name = pl.skill_in_slot(i).map(|id| skill(id).name).unwrap_or("Закрыт");
        p.text(Vector2::new(x,y+76.0+i as f32*18.0), &format!("{} · {} {:.1}с",i+1,name,pl.cooldowns[i]),13,col(palette::BONE));
    }
}
