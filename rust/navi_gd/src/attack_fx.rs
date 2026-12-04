//! Короткий шлейф оружия. Только презентация, без собственного хитбокса.
use godot::prelude::*;
use navi_core::animation::HitShape;
use navi_core::hero_frames::HeroVisual;
use navi_core::rig::Placed;
use navi_core::style::palette;
use crate::assets::Assets;
use crate::paint::{cola, Painter, PERSP, TW};

pub fn draw(p: &mut Painter, a: &Assets, feet: Vector2, visual: &HeroVisual, parts: &[Placed]) {
    let Some(attack) = visual.attack_visual() else { return };
    let Some((from, to, alpha)) = attack.trail() else { return };
    let weapon = parts.iter().find(|part| part.key.starts_with("weapon/"));
    let color = if weapon.is_some_and(|w| w.key == "weapon/rune_axe") {
        palette::FROST
    } else { attack.anim.trail.mix(palette::BONE, 0.35) };
    let (center, radius, tip) = if let Some(w) = weapon {
        let Some(asset) = a.parts.get(w.key) else { return };
        let center = feet + Vector2::new(w.xf.o.x, w.xf.o.y);
        let length = (asset.tex.get_size().x - asset.pivot.x - 3.0).max(1.0);
        let tip = center + Vector2::new(w.xf.a.x, w.xf.a.y) * length;
        (center, (tip-center).length(), tip)
    } else {
        let center = feet - Vector2::new(0.0, 31.0);
        let radius = attack.anim.reach * TW * 0.65;
        let angle = attack.projected_angle(to, PERSP);
        (center, radius, center + Vector2::new(angle.cos(), angle.sin()) * radius)
    };
    match attack.anim.shape {
        HitShape::Arc => {
            // След заканчивается на реально отрисованном лезвии; в откате плавно гаснет.
            let tip_angle = (tip-center).angle();
            let projected_end = attack.projected_angle(to, PERSP);
            let offset = tip_angle - projected_end;
            let steps = 20;
            let mut last = center;
            let mut last_inner = center;
            for n in 0..=steps {
                let t = n as f32 / steps as f32;
                let angle = attack.projected_angle(from + (to-from)*t, PERSP) + offset;
                let axis = Vector2::new(angle.cos(), angle.sin());
                let point = center + axis * radius;
                let inner = center + axis * (radius * (0.80 + 0.08*t));
                if n > 0 {
                    let fade = alpha * t.sqrt();
                    p.line(last, point, cola(color, 0.23 * fade), 8.0 * t + 1.0);
                    p.line(last_inner, inner, cola(color, 0.34 * fade), 3.0 * t + 1.0);
                    p.line(last, point, cola(palette::BONE.mix(color, 0.45), 0.9 * fade), 1.8);
                }
                last = point;
                last_inner = inner;
            }
        }
        HitShape::Thrust { .. } => {
            let axis = (tip-center).normalized();
            p.line(tip - axis*radius*0.52, tip, cola(color, 0.45*alpha), 7.0);
            p.line(tip - axis*radius*0.32, tip, cola(palette::BONE, 0.85*alpha), 2.0);
        }
        _ => {}
    }
}
