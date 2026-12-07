//! Визуальные эффекты, индикатор инструмента, жетоны, телеграфы и мировые ивенты
//! (`src/game/render/effects.ts` L1–1491 и визуальные пулы `src/game/engine.ts` L2495–2738).

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use roymed_core::engine::{CombatAiState, FloatGroupKey, TelegraphShape};
use roymed_core::types::{AbilityKind, GamePhase, SproutTierId, ToolDef, ToolId, ToolZoneShape};

use crate::app::{PendingRenderEvents, SimEngineResource};
use crate::theme::{parse_theme_color_or, THEME};

use super::mesh_builder::ColorMeshBuilder;
use super::types::{
    sim_to_world_xz, ButterflyVfx, FloatingTextPriority, FloatingTextVfx, FlyingOrbVfx,
    GameUpdateSet, HiveFlowOrbVfx, LightningArcVfx, ParticleVfx, ShockwaveVfx, SwingArcVfx,
    SIM_TO_WORLD,
};

const INK_DARK: Color = Color::srgb_u8(0x23, 0x17, 0x0F);

/// Простой детерминированный xorshift PRNG для визуального джиттера без системного RNG.
#[inline]
fn next_vfx_rand(state: &mut u64) -> f64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x >> 11) as f64) / ((1_u64 << 53) as f64)
}

#[inline]
fn bezier_quadratic_2d(p0: Vec2, ctrl: Vec2, p1: Vec2, t: f32) -> Vec2 {
    let inv = 1.0 - t;
    p0 * (inv * inv) + ctrl * (2.0 * inv * t) + p1 * (t * t)
}

#[inline]
fn wrap_coord(val: f64, min: f64, span: f64) -> f64 {
    if span <= 0.001 {
        return val;
    }
    let rel = (val - min).rem_euclid(span);
    min + rel
}

/// Нормализует текст всплывающего VFX-эффекта без потери кириллицы (DejaVuSans поддерживает UTF-8).
#[inline]
fn normalize_vfx_text(raw: &str) -> String {
    if !raw.contains('\u{00a0}') {
        return raw.to_string();
    }
    raw.replace('\u{00a0}', " ")
}

/// Строит 3D-меш зоны инструмента (`drawToolZoneIndicator` из `effects.ts` L27–140) в локальной XZ плоскости.
pub fn build_tool_zone_mesh(tool: &ToolDef, fill: Color, stroke: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let y_fill = 0.014_f32;
    let y_ring = 0.022_f32;
    let r = (tool.range as f32) * SIM_TO_WORLD;
    let ring_w = (2.8 * SIM_TO_WORLD).max(0.08);

    let push_disc_arc = |mb: &mut ColorMeshBuilder,
                         cx: f32,
                         cz: f32,
                         r_in: f32,
                         r_out: f32,
                         a0: f32,
                         a1: f32,
                         segs: usize| {
        for i in 0..segs {
            let t0 = (i as f32) / (segs as f32);
            let t1 = ((i + 1) as f32) / (segs as f32);
            let ang0 = a0 + (a1 - a0) * t0;
            let ang1 = a0 + (a1 - a0) * t1;
            let p0_in = Vec3::new(cx + ang0.cos() * r_in, y_fill, cz + ang0.sin() * r_in);
            let p1_in = Vec3::new(cx + ang1.cos() * r_in, y_fill, cz + ang1.sin() * r_in);
            let p0_out = Vec3::new(cx + ang0.cos() * r_out, y_fill, cz + ang0.sin() * r_out);
            let p1_out = Vec3::new(cx + ang1.cos() * r_out, y_fill, cz + ang1.sin() * r_out);
            if r_in <= 0.001 {
                let c = Vec3::new(cx, y_fill, cz);
                mb.push_tri_oriented(c, p1_out, p0_out, Vec3::Y, fill);
            } else {
                mb.push_quad_oriented(p0_in, p0_out, p1_out, p1_in, Vec3::Y, fill);
            }
            let r_s0 = (r_out - ring_w * 0.5).max(0.0);
            let r_s1 = r_out + ring_w * 0.5;
            mb.push_quad_oriented(
                Vec3::new(cx + ang0.cos() * r_s0, y_ring, cz + ang0.sin() * r_s0),
                Vec3::new(cx + ang0.cos() * r_s1, y_ring, cz + ang0.sin() * r_s1),
                Vec3::new(cx + ang1.cos() * r_s1, y_ring, cz + ang1.sin() * r_s1),
                Vec3::new(cx + ang1.cos() * r_s0, y_ring, cz + ang1.sin() * r_s0),
                Vec3::Y,
                stroke,
            );
        }
    };

    if matches!(
        tool.shape,
        ToolZoneShape::MagnetCircle | ToolZoneShape::PulseRing
    ) || tool.arc_deg >= 360.0
    {
        push_disc_arc(&mut mb, 0.0, 0.0, 0.0, r, 0.0, std::f32::consts::TAU, 32);
    } else if tool.id == ToolId::Rake {
        for i in [-1.5_f32, -0.5, 0.5, 1.5] {
            let sy = i * 34.0 * SIM_TO_WORLD;
            let r_sim = tool.range as f32;
            let lane_len = (r_sim * r_sim - (i * 34.0) * (i * 34.0)).max(1600.0).sqrt() * SIM_TO_WORLD;
            let len = (lane_len - 10.0 * SIM_TO_WORLD).max(24.0 * SIM_TO_WORLD);
            let x0 = 10.0 * SIM_TO_WORLD;
            let x1 = x0 + len;
            let hw = 12.0 * SIM_TO_WORLD;
            mb.push_quad_oriented(
                Vec3::new(x0, y_fill, sy - hw),
                Vec3::new(x1, y_fill, sy - hw),
                Vec3::new(x1, y_fill, sy + hw),
                Vec3::new(x0, y_fill, sy + hw),
                Vec3::Y,
                fill,
            );
            // Передняя кромка граблей
            mb.push_quad_oriented(
                Vec3::new(x1 - ring_w, y_ring, sy - hw),
                Vec3::new(x1 + ring_w * 0.5, y_ring, sy - hw),
                Vec3::new(x1 + ring_w * 0.5, y_ring, sy + hw),
                Vec3::new(x1 - ring_w, y_ring, sy + hw),
                Vec3::Y,
                stroke,
            );
        }
    } else if tool.id == ToolId::Clippers {
        let half_edge = (30.0 + (tool.range as f32) * 0.22) * SIM_TO_WORLD;
        let tip0 = Vec3::new(0.0, y_fill, -24.0 * SIM_TO_WORLD);
        let tip1 = Vec3::new(0.0, y_fill, 24.0 * SIM_TO_WORLD);
        let far0 = Vec3::new(r, y_fill, -half_edge);
        let far1 = Vec3::new(r, y_fill, half_edge);
        mb.push_quad_oriented(tip0, far0, far1, tip1, Vec3::Y, fill);
        push_disc_arc(&mut mb, 0.0, 0.0, r * 0.85, r, -0.45, 0.45, 14);
    } else if tool.id == ToolId::HoneyDipper {
        push_disc_arc(
            &mut mb,
            r * 0.48,
            0.0,
            0.0,
            r * 0.54,
            0.0,
            std::f32::consts::TAU,
            24,
        );
    } else if matches!(tool.id, ToolId::BubbleWand | ToolId::TidePopper) {
        let half_rad = ((tool.arc_deg as f32) * 0.5).to_radians();
        push_disc_arc(
            &mut mb,
            0.0,
            0.0,
            0.0,
            r * 0.68,
            -half_rad * 0.72,
            half_rad * 0.72,
            18,
        );
        push_disc_arc(
            &mut mb,
            0.0,
            0.0,
            r * 0.58,
            r,
            -half_rad * 1.18,
            half_rad * 1.18,
            22,
        );
    } else if tool.shape == ToolZoneShape::ScytheArc {
        let half_rad = ((tool.arc_deg as f32) * 0.5).to_radians();
        push_disc_arc(&mut mb, 0.0, 0.0, r * 0.34, r, -half_rad, half_rad, 20);
    } else if tool.shape == ToolZoneShape::PetalWave {
        let half_rad = ((tool.arc_deg as f32) * 0.5).to_radians();
        let steps = 28usize;
        let c = Vec3::new(0.0, y_fill, 0.0);
        for i in 0..steps {
            let off0 = -half_rad + (i as f32 / steps as f32) * (half_rad * 2.0);
            let off1 = -half_rad + ((i + 1) as f32 / steps as f32) * (half_rad * 2.0);
            let r0 = r * (0.72 + 0.28 * (off0 * 2.5).cos().abs());
            let r1 = r * (0.72 + 0.28 * (off1 * 2.5).cos().abs());
            let p0 = Vec3::new(off0.cos() * r0, y_fill, off0.sin() * r0);
            let p1 = Vec3::new(off1.cos() * r1, y_fill, off1.sin() * r1);
            mb.push_tri_oriented(c, p1, p0, Vec3::Y, fill);
            mb.push_quad_oriented(
                Vec3::new(off0.cos() * (r0 - ring_w), y_ring, off0.sin() * (r0 - ring_w)),
                Vec3::new(off0.cos() * r0, y_ring, off0.sin() * r0),
                Vec3::new(off1.cos() * r1, y_ring, off1.sin() * r1),
                Vec3::new(off1.cos() * (r1 - ring_w), y_ring, off1.sin() * (r1 - ring_w)),
                Vec3::Y,
                stroke,
            );
        }
    } else if tool.id == ToolId::Gummyballer {
        let half_rad = ((tool.arc_deg as f32) * 0.5).to_radians();
        push_disc_arc(&mut mb, 0.0, 0.0, 0.0, r, -half_rad, half_rad, 20);
        push_disc_arc(
            &mut mb,
            r * 0.62,
            0.0,
            0.0,
            r * 0.44,
            0.0,
            std::f32::consts::TAU,
            20,
        );
    } else {
        let half_rad = ((tool.arc_deg as f32) * 0.5).to_radians();
        push_disc_arc(&mut mb, 0.0, 0.0, 0.0, r, -half_rad, half_rad, 20);
    }

    mb.build()
}

/// Строит объёмный двусторонний 3D-жетон способности для плавного вращения вокруг оси Y.
pub fn build_ability_token_mesh(kind: AbilityKind, token_color: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;

    // Внешняя скошенная плитка жетона + цветная каёмка (симметрична по Z)
    mb.push_beveled_box(
        Vec3::ZERO,
        Vec3::new(40.0 * s, 40.0 * s, 0.06),
        0.03,
        INK_DARK,
    );
    mb.push_beveled_box(
        Vec3::ZERO,
        Vec3::new(36.0 * s, 36.0 * s, 0.10),
        0.04,
        token_color,
    );

    for &side_sign in &[1.0_f32, -1.0_f32] {
        mb.push_torus_arc(
            Vec3::new(0.0, 0.0, side_sign * 0.048),
            16.2 * s,
            1.7 * s,
            0.0,
            std::f32::consts::TAU,
            24,
            6,
            0.0,
            std::f32::consts::FRAC_PI_2,
            0.0,
            ColorMeshBuilder::mix_color(token_color, THEME.effects.token_rim_highlight, 0.65),
        );
        // Тёмный внутренний колодец иконки
        mb.push_beveled_box(
            Vec3::new(0.0, 0.0, side_sign * 0.055),
            Vec3::new(26.5 * s, 26.5 * s, 0.04),
            0.025,
            THEME.effects.token_inner_bg,
        );
        // Верхний блик
        mb.push_beveled_box(
            Vec3::new(0.0, 14.8 * s, side_sign * 0.062),
            Vec3::new(26.0 * s, 3.8 * s, 0.024),
            0.012,
            Color::srgba(1.0, 1.0, 1.0, 0.62),
        );

        let sym_z = side_sign * 0.085;
        let dz = |d: f32| sym_z + side_sign * d;
        let sx = |x: f32| x * side_sign;
        match kind {
            AbilityKind::Haste => {
                let gold = Color::srgb_u8(0xFD, 0xE0, 0x47);
                for ox in [-5.8 * s, 3.2 * s] {
                    mb.push_box(Vec3::new(sx(ox), 3.4 * s, sym_z), Vec3::new(6.8 * s, 2.4 * s, 0.03), Color::WHITE);
                    mb.push_box(Vec3::new(sx(ox + 2.4 * s), 0.0, dz(0.01)), Vec3::new(3.2 * s, 4.4 * s, 0.03), gold);
                    mb.push_box(Vec3::new(sx(ox), -3.4 * s, sym_z), Vec3::new(6.8 * s, 2.4 * s, 0.03), Color::WHITE);
                }
            }
            AbilityKind::Focus => {
                let lime = Color::srgb_u8(0xA3, 0xE6, 0x35);
                mb.push_torus_arc(
                    Vec3::new(0.0, 0.0, sym_z),
                    8.0 * s,
                    1.5 * s,
                    0.0,
                    std::f32::consts::TAU,
                    18,
                    5,
                    0.0,
                    std::f32::consts::FRAC_PI_2,
                    0.0,
                    lime,
                );
                mb.push_faceted_gem(
                    Vec3::new(0.0, 0.0, dz(0.02)),
                    3.0 * s,
                    5.4 * s,
                    4,
                    Color::WHITE,
                    lime,
                );
                mb.push_box(Vec3::new(-9.0 * s, 0.0, dz(0.02)), Vec3::new(4.2 * s, 1.8 * s, 0.02), lime);
                mb.push_box(Vec3::new(9.0 * s, 0.0, dz(0.02)), Vec3::new(4.2 * s, 1.8 * s, 0.02), lime);
                mb.push_box(Vec3::new(0.0, -9.0 * s, dz(0.02)), Vec3::new(1.8 * s, 4.2 * s, 0.02), lime);
                mb.push_box(Vec3::new(0.0, 9.0 * s, dz(0.02)), Vec3::new(1.8 * s, 4.2 * s, 0.02), lime);
            }
            AbilityKind::Melody => {
                let pink = Color::srgb_u8(0xF4, 0x72, 0xB6);
                mb.push_oriented_ellipsoid(Vec3::new(sx(-4.5 * s), -4.8 * s, sym_z), Vec3::new(3.8 * s, 3.0 * s, 0.03), 0.0, 0.0, 0.0, 2, 8, pink);
                mb.push_oriented_ellipsoid(Vec3::new(sx(4.2 * s), -3.2 * s, sym_z), Vec3::new(3.8 * s, 3.0 * s, 0.03), 0.0, 0.0, 0.0, 2, 8, pink);
                mb.push_box(Vec3::new(sx(-1.8 * s), 1.0 * s, sym_z), Vec3::new(2.2 * s, 11.2 * s, 0.03), pink);
                mb.push_box(Vec3::new(sx(6.8 * s), 2.5 * s, sym_z), Vec3::new(2.2 * s, 11.2 * s, 0.03), pink);
                mb.push_box(Vec3::new(sx(2.5 * s), 7.2 * s, sym_z), Vec3::new(10.8 * s, 2.8 * s, 0.03), Color::WHITE);
            }
            AbilityKind::Bomb => {
                mb.push_oriented_ellipsoid(
                    Vec3::new(sx(-0.5 * s), -2.0 * s, sym_z),
                    Vec3::new(7.8 * s, 7.8 * s, 0.04),
                    0.0,
                    0.0,
                    0.0,
                    3,
                    12,
                    Color::srgb_u8(0x1E, 0x29, 0x3B),
                );
                mb.push_oriented_ellipsoid(
                    Vec3::new(sx(-3.0 * s), 0.6 * s, dz(0.03)),
                    Vec3::new(2.4 * s, 2.4 * s, 0.02),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    8,
                    Color::srgb_u8(0xFB, 0x92, 0x3C),
                );
                mb.push_box(
                    Vec3::new(sx(3.4 * s), 5.2 * s, sym_z),
                    Vec3::new(2.4 * s, 4.6 * s, 0.03),
                    Color::srgb_u8(0xFD, 0xE0, 0x47),
                );
                mb.push_faceted_gem(
                    Vec3::new(sx(5.4 * s), 8.2 * s, dz(0.02)),
                    3.2 * s,
                    5.0 * s,
                    4,
                    Color::srgb_u8(0xFE, 0xF0, 0x8A),
                    Color::srgb_u8(0xEF, 0x44, 0x44),
                );
            }
            AbilityKind::HoneyMark => {
                mb.push_oriented_ellipsoid(
                    Vec3::new(0.0, -2.0 * s, sym_z),
                    Vec3::new(7.2 * s, 7.2 * s, 0.04),
                    0.0,
                    0.0,
                    0.0,
                    3,
                    10,
                    THEME.effects.honey_drop_core,
                );
                mb.push_tapered_cylinder(
                    Vec2::new(0.0, sym_z),
                    1.5 * s,
                    9.2 * s,
                    5.2 * s,
                    0.6 * s,
                    8,
                    THEME.effects.honey_drop_core,
                    true,
                );
                mb.push_box(
                    Vec3::new(sx(-2.0 * s), 1.0 * s, dz(0.03)),
                    Vec3::new(2.2 * s, 4.0 * s, 0.02),
                    Color::WHITE,
                );
            }
            AbilityKind::PollenMark => {
                for p in 0..5usize {
                    let a = (p as f32) * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
                    mb.push_oriented_ellipsoid(
                        Vec3::new(a.cos() * 5.2 * s, a.sin() * 5.2 * s, sym_z),
                        Vec3::new(3.4 * s, 3.4 * s, 0.03),
                        0.0,
                        0.0,
                        0.0,
                        2,
                        8,
                        THEME.ui.pale_yellow,
                    );
                }
                mb.push_faceted_gem(
                    Vec3::new(0.0, 0.0, dz(0.02)),
                    3.8 * s,
                    5.6 * s,
                    6,
                    Color::WHITE,
                    THEME.ui.gold,
                );
            }
            AbilityKind::Inspire => {
                let star_c = Color::srgb_u8(0xFD, 0xE0, 0x47);
                mb.push_box(Vec3::new(0.0, 0.0, sym_z), Vec3::new(16.0 * s, 4.4 * s, 0.03), star_c);
                mb.push_box(Vec3::new(0.0, 0.0, sym_z), Vec3::new(4.4 * s, 16.0 * s, 0.03), star_c);
                mb.push_faceted_gem(
                    Vec3::new(0.0, 0.0, dz(0.02)),
                    5.6 * s,
                    9.0 * s,
                    4,
                    Color::WHITE,
                    star_c,
                );
            }
            AbilityKind::TabbyLove => {
                let cat_c = Color::srgb_u8(0xFB, 0x92, 0x3C);
                mb.push_oriented_ellipsoid(
                    Vec3::new(0.0, -1.0 * s, sym_z),
                    Vec3::new(7.5 * s, 6.8 * s, 0.04),
                    0.0,
                    0.0,
                    0.0,
                    3,
                    10,
                    cat_c,
                );
                mb.push_capsule_segment(Vec3::new(-5.6 * s, 3.6 * s, sym_z), Vec3::new(-6.6 * s, 8.8 * s, sym_z), 2.4 * s, 0.5 * s, 6, cat_c);
                mb.push_capsule_segment(Vec3::new(5.6 * s, 3.6 * s, sym_z), Vec3::new(6.6 * s, 8.8 * s, sym_z), 2.4 * s, 0.5 * s, 6, cat_c);
                mb.push_oriented_ellipsoid(Vec3::new(-2.8 * s, 0.2 * s, dz(0.03)), Vec3::new(1.3 * s, 1.3 * s, 0.02), 0.0, 0.0, 0.0, 2, 6, INK_DARK);
                mb.push_oriented_ellipsoid(Vec3::new(2.8 * s, 0.2 * s, dz(0.03)), Vec3::new(1.3 * s, 1.3 * s, 0.02), 0.0, 0.0, 0.0, 2, 6, INK_DARK);
                mb.push_oriented_ellipsoid(Vec3::new(0.0, -2.0 * s, dz(0.03)), Vec3::new(1.5 * s, 1.2 * s, 0.02), 0.0, 0.0, 0.0, 2, 6, Color::srgb_u8(0xFB, 0x71, 0x85));
            }
            AbilityKind::Beamstorm => {
                for i in 0..3usize {
                    let a = (i as f32) * std::f32::consts::PI / 3.0;
                    mb.push_box(
                        Vec3::new(a.cos() * 4.5 * s, a.sin() * 4.5 * s, sym_z),
                        Vec3::new(14.5 * s, 2.4 * s, 0.03),
                        THEME.ui.pale_yellow,
                    );
                }
                mb.push_faceted_gem(
                    Vec3::new(0.0, 0.0, dz(0.02)),
                    4.4 * s,
                    7.2 * s,
                    6,
                    Color::WHITE,
                    THEME.ui.gold,
                );
            }
            AbilityKind::GumdropBarrage => {
                let pink = Color::srgb_u8(0xF4, 0x72, 0xB6);
                let teal = Color::srgb_u8(0x2D, 0xD4, 0xBF);
                mb.push_oriented_ellipsoid(Vec3::new(-4.5 * s, -2.5 * s, sym_z), Vec3::new(4.4 * s, 4.4 * s, 0.03), 0.0, 0.0, 0.0, 2, 8, pink);
                mb.push_oriented_ellipsoid(Vec3::new(4.5 * s, -2.5 * s, sym_z), Vec3::new(4.4 * s, 4.4 * s, 0.03), 0.0, 0.0, 0.0, 2, 8, pink);
                mb.push_oriented_ellipsoid(Vec3::new(0.0, 2.8 * s, dz(0.01)), Vec3::new(4.8 * s, 4.8 * s, 0.03), 0.0, 0.0, 0.0, 2, 8, teal);
            }
            AbilityKind::RedPulse | AbilityKind::BluePulse => {
                let col = if kind == AbilityKind::RedPulse {
                    Color::srgb_u8(0xFB, 0x71, 0x85)
                } else {
                    Color::srgb_u8(0x60, 0xA5, 0xFA)
                };
                mb.push_torus_arc(
                    Vec3::new(0.0, 0.0, sym_z),
                    8.4 * s,
                    1.5 * s,
                    0.0,
                    std::f32::consts::TAU,
                    18,
                    5,
                    0.0,
                    std::f32::consts::FRAC_PI_2,
                    0.0,
                    col,
                );
                mb.push_faceted_gem(
                    Vec3::new(0.0, 0.0, dz(0.02)),
                    4.8 * s,
                    7.6 * s,
                    6,
                    Color::WHITE,
                    col,
                );
            }
            AbilityKind::FestiveGift => {
                mb.push_box(Vec3::new(0.0, -1.5 * s, sym_z), Vec3::new(14.0 * s, 11.0 * s, 0.03), THEME.ui.danger);
                mb.push_box(Vec3::new(0.0, -1.5 * s, dz(0.02)), Vec3::new(3.6 * s, 11.0 * s, 0.02), THEME.ui.emerald);
                mb.push_box(Vec3::new(0.0, -1.5 * s, dz(0.02)), Vec3::new(14.0 * s, 3.0 * s, 0.02), THEME.ui.emerald);
                for side in [-1.0_f32, 1.0] {
                    mb.push_torus_arc(
                        Vec3::new(side * 3.0 * s, 6.0 * s, dz(0.02)),
                        2.8 * s,
                        1.0 * s,
                        0.0,
                        std::f32::consts::TAU,
                        12,
                        5,
                        0.0,
                        std::f32::consts::FRAC_PI_2,
                        0.0,
                        THEME.ui.gold,
                    );
                }
            }
            AbilityKind::MindHack => {
                let cyan = Color::srgb_u8(0x22, 0xD3, 0xEE);
                let mag = Color::srgb_u8(0xE8, 0x79, 0xF9);
                mb.push_box(Vec3::new(0.0, 0.0, sym_z), Vec3::new(14.0 * s, 14.0 * s, 0.025), cyan);
                mb.push_box(Vec3::new(sx(-2.5 * s), 2.5 * s, dz(0.02)), Vec3::new(4.5 * s, 4.5 * s, 0.025), mag);
                mb.push_box(Vec3::new(sx(2.5 * s), -2.5 * s, dz(0.02)), Vec3::new(4.5 * s, 4.5 * s, 0.025), cyan);
            }
            AbilityKind::BlueBoost | AbilityKind::RedBoost | AbilityKind::WhiteBoost => {
                mb.push_box(Vec3::new(0.0, -4.2 * s, sym_z), Vec3::new(5.4 * s, 7.6 * s, 0.03), token_color);
                mb.push_box(Vec3::new(0.0, 2.4 * s, sym_z), Vec3::new(14.2 * s, 4.4 * s, 0.03), token_color);
                mb.push_box(Vec3::new(0.0, 6.4 * s, dz(0.015)), Vec3::new(8.2 * s, 3.6 * s, 0.03), Color::WHITE);
            }
        }
    }

    mb.build()
}

fn build_disc_mesh_xz(radius: f32, y: f32, segs: usize, color: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = segs.max(8);
    let c = Vec3::new(0.0, y, 0.0);
    for i in 0..s {
        let a0 = (i as f32) * std::f32::consts::TAU / (s as f32);
        let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (s as f32);
        let p0 = Vec3::new(a0.cos() * radius, y, a0.sin() * radius);
        let p1 = Vec3::new(a1.cos() * radius, y, a1.sin() * radius);
        mb.push_tri_oriented(c, p1, p0, Vec3::Y, color);
    }
    mb.build()
}

fn build_ring_mesh_xz(inner_r: f32, outer_r: f32, y: f32, segs: usize, color: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    mb.push_ring_band(Vec3::new(0.0, y, 0.0), inner_r, outer_r, 0.02, segs, color);
    mb.build()
}

fn build_butterfly_mesh(wing_flap: f32) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    let span = (4.2 * wing_flap + 1.4) * s;
    mb.push_capsule_segment(Vec3::new(0.0, 0.0, -3.2 * s), Vec3::new(0.0, 0.2 * s, 3.2 * s), 0.85 * s, 1.0 * s, 6, INK_DARK);
    for side in [-1.0_f32, 1.0] {
        mb.push_capsule_segment(
            Vec3::new(0.0, 0.3 * s, 2.8 * s),
            Vec3::new(side * 1.8 * s, 2.0 * s, 5.2 * s),
            0.35 * s,
            0.2 * s,
            6,
            INK_DARK,
        );
        // Переднее и заднее крыло с декоративным пятнышком
        mb.push_oriented_ellipsoid(
            Vec3::new(side * span * 0.72, 0.06 * wing_flap, 0.4 * s),
            Vec3::new(span, 0.025, 2.5 * s),
            side * 0.35,
            0.0,
            -side * 0.25 * wing_flap,
            2,
            8,
            Color::WHITE,
        );
        mb.push_oriented_ellipsoid(
            Vec3::new(side * span * 0.56, 0.03 * wing_flap, -1.8 * s),
            Vec3::new(span * 0.72, 0.022, 1.8 * s),
            -side * 0.22,
            0.0,
            -side * 0.20 * wing_flap,
            2,
            8,
            ColorMeshBuilder::mix_color(Color::WHITE, THEME.effects.butterfly_spot, 0.25),
        );
        mb.push_oriented_ellipsoid(
            Vec3::new(side * span * 0.86, 0.09 * wing_flap, 0.5 * s),
            Vec3::new(span * 0.24, 0.032, 0.85 * s),
            side * 0.35,
            0.0,
            -side * 0.25 * wing_flap,
            2,
            6,
            THEME.effects.butterfly_spot,
        );
    }
    mb.build()
}

fn build_sprout_mesh(tier_color: Color, glow_color: Color, progress: f32) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    // Аура на поле и почвенный холмик
    mb.push_ring_band(Vec3::new(0.0, 0.03, 0.0), 34.0 * s, 42.0 * s, 0.04, 24, glow_color);
    mb.push_dome(Vec3::new(0.0, 0.01, 0.0), Vec3::new(14.5 * s, 5.2 * s, 12.5 * s), 0.0, 0.0, 0.0, 3, 12, Color::srgb_u8(0x78, 0x35, 0x0F));
    // Стебель, чашечка и три крупных изогнутых листа
    mb.push_tapered_cylinder(Vec2::ZERO, 0.02, 32.0 * s, 4.8 * s, 4.0 * s, 10, Color::srgb_u8(0x16, 0xA3, 0x4A), true);
    mb.push_tapered_cylinder(Vec2::ZERO, 24.0 * s, 30.0 * s, 5.5 * s, 11.5 * s, 10, Color::srgb_u8(0x15, 0x80, 0x3D), true);
    for ang in [-2.6_f32, -0.5_f32, 1.57_f32] {
        mb.push_petal_blade(
            Vec3::new(0.0, 14.0 * s, 0.0),
            ang,
            25.0 * s,
            10.5 * s,
            5.5 * s,
            -2.0 * s,
            Color::srgb_u8(0x15, 0x80, 0x3D),
            Color::srgb_u8(0x4A, 0xDE, 0x80),
        );
    }
    // Светящийся бутон ростка с гранёным кристаллом на макушке
    let bulb_r = (14.5 + progress * 4.5) * s;
    mb.push_oriented_ellipsoid(
        Vec3::new(0.0, 34.0 * s, 0.0),
        Vec3::splat(bulb_r),
        0.0,
        0.0,
        0.0,
        4,
        14,
        tier_color,
    );
    mb.push_faceted_gem(
        Vec3::new(0.0, 34.0 * s + bulb_r * 1.15, 0.0),
        bulb_r * 0.42,
        bulb_r * 0.90,
        6,
        THEME.effects.sprout_crystal_tip,
        tier_color,
    );
    mb.push_oriented_ellipsoid(
        Vec3::new(-bulb_r * 0.32, 34.0 * s + bulb_r * 0.42, bulb_r * 0.55),
        Vec3::splat(bulb_r * 0.25),
        0.0,
        0.0,
        0.0,
        2,
        8,
        THEME.characters.eye_glint,
    );
    // Светящиеся искры-росинки вокруг бутона ростка
    for i in 0..4usize {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_2 + 0.5;
        let orb_r = bulb_r * 1.48;
        mb.push_faceted_gem(
            Vec3::new(ang.cos() * orb_r, 34.0 * s + ((i % 2) as f32) * 5.0 * s, ang.sin() * orb_r),
            2.6 * s,
            4.6 * s,
            4,
            Color::WHITE,
            glow_color,
        );
    }
    mb.build()
}

fn build_honey_drop_mesh() -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    mb.push_oriented_ellipsoid(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(11.0 * s, 13.5 * s, 11.0 * s),
        0.0,
        0.0,
        0.0,
        4,
        12,
        THEME.effects.honey_drop_core,
    );
    mb.push_tapered_cylinder(
        Vec2::ZERO,
        6.0 * s,
        20.0 * s,
        8.5 * s,
        1.0 * s,
        10,
        THEME.effects.honey_drop_core,
        true,
    );
    mb.push_ring_band(
        Vec3::new(0.0, -9.5 * s, 0.0),
        9.5 * s,
        14.0 * s,
        2.2 * s,
        12,
        ColorMeshBuilder::mix_color(THEME.effects.honey_drop_core, THEME.effects.honey_drop_shine, 0.4),
    );
    mb.push_oriented_ellipsoid(
        Vec3::new(-3.2 * s, 3.0 * s, 6.0 * s),
        Vec3::new(3.0 * s, 5.0 * s, 2.5 * s),
        0.0,
        0.0,
        -0.3,
        2,
        6,
        THEME.effects.honey_drop_shine,
    );
    mb.build()
}

fn build_gumdrop_mesh(color: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    mb.push_tapered_cylinder(Vec2::ZERO, 0.0, 14.0 * s, 10.8 * s, 6.5 * s, 12, color, true);
    mb.push_dome(
        Vec3::new(0.0, 13.8 * s, 0.0),
        Vec3::new(6.6 * s, 5.4 * s, 6.6 * s),
        0.0,
        0.0,
        0.0,
        3,
        10,
        ColorMeshBuilder::mix_color(color, Color::WHITE, 0.18),
    );
    mb.push_ring_band(Vec3::new(0.0, 1.0 * s, 0.0), 9.2 * s, 11.6 * s, 2.0 * s, 12, ColorMeshBuilder::mix_color(color, Color::WHITE, 0.45));
    mb.push_oriented_ellipsoid(
        Vec3::new(-2.8 * s, 15.2 * s, 3.2 * s),
        Vec3::new(2.8 * s, 1.8 * s, 2.0 * s),
        0.0,
        0.0,
        0.0,
        2,
        6,
        Color::srgba(1.0, 1.0, 1.0, 0.72),
    );
    mb.build()
}

fn build_meteor_orb_mesh(landed: bool) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    if !landed {
        mb.push_oriented_ellipsoid(
            Vec3::ZERO,
            Vec3::splat(14.5 * s),
            0.0,
            0.0,
            0.0,
            4,
            12,
            THEME.effects.meteor_core,
        );
        mb.push_faceted_gem(Vec3::new(4.0 * s, 10.0 * s, 2.0 * s), 5.2 * s, 12.0 * s, 5, THEME.effects.meteor_glow, THEME.effects.meteor_core);
        mb.push_oriented_ellipsoid(
            Vec3::new(-3.5 * s, 3.5 * s, 6.0 * s),
            Vec3::splat(6.0 * s),
            0.0,
            0.0,
            0.0,
            2,
            6,
            THEME.effects.meteor_glow,
        );
    } else {
        // Кластер из гранёных кристаллов после приземления
        mb.push_faceted_gem(Vec3::ZERO, 13.5 * s, 32.0 * s, 6, THEME.effects.meteor_core, THEME.effects.meteor_glow);
        mb.push_faceted_gem(Vec3::new(-8.5 * s, -4.0 * s, 4.0 * s), 6.2 * s, 18.0 * s, 5, THEME.effects.meteor_glow, THEME.effects.meteor_core);
        mb.push_faceted_gem(Vec3::new(8.5 * s, -4.0 * s, -3.5 * s), 5.8 * s, 16.0 * s, 5, THEME.effects.meteor_glow, THEME.effects.meteor_core);
    }
    mb.build()
}

fn build_stick_totem_mesh(hit_flash: bool) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    let body_c = if hit_flash {
        THEME.characters.mob_hit_flash
    } else {
        THEME.effects.stick_totem_wood
    };
    mb.push_beveled_box(Vec3::new(0.0, 21.5 * s, 0.0), Vec3::new(24.0 * s, 43.0 * s, 20.0 * s), 2.4 * s, body_c);
    mb.push_beveled_box(Vec3::new(0.0, 42.5 * s, 0.0), Vec3::new(28.0 * s, 6.0 * s, 24.0 * s), 1.4 * s, Color::srgb_u8(0x15, 0x80, 0x3D));
    mb.push_faceted_gem(Vec3::new(0.0, 50.0 * s, 0.0), 5.2 * s, 11.0 * s, 6, Color::srgb_u8(0x86, 0xEF, 0xAC), THEME.effects.stick_totem_glow);
    for side in [-1.0_f32, 1.0] {
        mb.push_capsule_segment(Vec3::new(side * 11.0 * s, 26.0 * s, 0.0), Vec3::new(side * 19.0 * s, 33.0 * s, 0.0), 2.2 * s, 1.2 * s, 8, body_c);
        mb.push_petal_blade(
            Vec3::new(side * 18.0 * s, 33.5 * s, 0.0),
            if side > 0.0 { 0.0 } else { std::f32::consts::PI },
            11.0 * s,
            5.2 * s,
            2.2 * s,
            -0.5 * s,
            Color::srgb_u8(0x16, 0xA3, 0x4A),
            Color::srgb_u8(0x4A, 0xDE, 0x80),
        );
    }
    mb.push_oriented_ellipsoid(
        Vec3::new(0.0, 25.0 * s, 10.6 * s),
        Vec3::splat(6.5 * s),
        0.0,
        0.0,
        0.0,
        3,
        12,
        THEME.effects.stick_totem_glow,
    );
    mb.push_oriented_ellipsoid(
        Vec3::new(0.0, 25.0 * s, 15.8 * s),
        Vec3::splat(2.4 * s),
        0.0,
        0.0,
        0.0,
        2,
        8,
        THEME.characters.eye_glint,
    );
    mb.build()
}

fn build_stick_bug_mesh(hit_flash: bool, has_shield: bool) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    let body_c = if hit_flash {
        THEME.characters.mob_hit_flash
    } else {
        THEME.effects.stick_bug_body
    };
    let hi_c = if hit_flash {
        THEME.characters.mob_hit_flash
    } else {
        THEME.effects.stick_bug_highlight
    };
    if has_shield {
        mb.push_ring_band(
            Vec3::new(0.0, 0.06, 0.0),
            40.0 * s,
            45.0 * s,
            0.06,
            24,
            Color::srgba(132.0 / 255.0, 204.0 / 255.0, 22.0 / 255.0, 0.8),
        );
    }
    // Суставчатые ножки-веточки (6 штук)
    for (side, sz) in [(-1.0_f32, 12.0_f32), (1.0, 12.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, -12.0), (1.0, -12.0)] {
        let hip = Vec3::new(side * 7.0 * s, 14.0 * s, sz * s);
        let knee = Vec3::new(side * 19.0 * s, 17.0 * s, sz * 1.2 * s);
        let foot = Vec3::new(side * 25.0 * s, 2.0 * s, sz * 1.3 * s);
        mb.push_capsule_segment(hip, knee, 2.2 * s, 1.7 * s, 8, body_c);
        mb.push_capsule_segment(knee, foot, 1.7 * s, 0.8 * s, 8, body_c);
    }
    // Вытянутое сегментированное тело палочника + голова + суставчатые антенны
    mb.push_tapered_cylinder(Vec2::ZERO, 6.0 * s, 52.0 * s, 9.8 * s, 7.6 * s, 12, body_c, true);
    mb.push_ring_band(Vec3::new(0.0, 22.0 * s, 0.0), 8.2 * s, 10.2 * s, 2.2 * s, 12, hi_c);
    mb.push_ring_band(Vec3::new(0.0, 38.0 * s, 0.0), 7.6 * s, 9.4 * s, 2.2 * s, 12, hi_c);
    mb.push_tapered_cylinder(Vec2::ZERO, 50.0 * s, 68.0 * s, 6.4 * s, 5.6 * s, 10, hi_c, true);
    for side in [-1.0_f32, 1.0] {
        mb.push_capsule_segment(
            Vec3::new(side * 4.5 * s, 67.0 * s, 0.0),
            Vec3::new(side * 9.5 * s, 79.0 * s, 2.5 * s),
            1.3 * s,
            0.6 * s,
            8,
            hi_c,
        );
        mb.push_oriented_ellipsoid(Vec3::new(side * 9.5 * s, 79.5 * s, 2.5 * s), Vec3::splat(1.5 * s), 0.0, 0.0, 0.0, 2, 8, hi_c);
        // Жёлтые глазки с бликами
        mb.push_oriented_ellipsoid(Vec3::new(side * 3.8 * s, 60.0 * s, 5.5 * s), Vec3::splat(2.6 * s), 0.0, 0.0, 0.0, 3, 10, THEME.effects.stick_bug_eye);
        mb.push_oriented_ellipsoid(Vec3::new(side * 3.8 * s + 0.6 * s, 60.7 * s, 7.8 * s), Vec3::splat(0.85 * s), 0.0, 0.0, 0.0, 2, 6, THEME.characters.eye_glint);
    }
    // Изящные листики-маскировка сбоку
    mb.push_petal_blade(Vec3::new(-8.0 * s, 28.0 * s, 0.0), std::f32::consts::PI, 14.0 * s, 6.0 * s, 2.5 * s, -0.5 * s, Color::srgb_u8(0x16, 0xA3, 0x4A), Color::srgb_u8(0x4A, 0xDE, 0x80));
    mb.push_petal_blade(Vec3::new(8.0 * s, 40.0 * s, 0.0), 0.0, 12.0 * s, 5.2 * s, 2.2 * s, -0.5 * s, Color::srgb_u8(0x16, 0xA3, 0x4A), Color::srgb_u8(0x22, 0xC5, 0x5E));
    mb.build()
}

fn build_hive_arrow_mesh() -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let s = SIM_TO_WORLD;
    let gold = Color::srgb_u8(0xFA, 0xCC, 0x15);
    // Скруглённый хвост стрелки и объёмный наконечник (указывает в +X при rotation=0)
    mb.push_beveled_box(Vec3::new(-9.0 * s, 0.06, 0.0), Vec3::new(14.0 * s, 0.10, 7.0 * s), 0.03, gold);
    mb.push_tri_oriented(
        Vec3::new(18.0 * s, 0.11, 0.0),
        Vec3::new(-3.0 * s, 0.11, -12.0 * s),
        Vec3::new(-3.0 * s, 0.11, 12.0 * s),
        Vec3::Y,
        gold,
    );
    mb.push_tri_oriented(
        Vec3::new(18.0 * s, 0.02, 0.0),
        Vec3::new(-3.0 * s, 0.02, 12.0 * s),
        Vec3::new(-3.0 * s, 0.02, -12.0 * s),
        Vec3::NEG_Y,
        INK_DARK,
    );
    mb.build()
}

#[derive(Resource)]
pub struct EffectsStateResource {
    pub butterflies: Vec<ButterflyVfx>,
    pub particles: Vec<ParticleVfx>,
    pub shockwaves: Vec<ShockwaveVfx>,
    pub lightning_arcs: Vec<LightningArcVfx>,
    pub swing_arcs: Vec<SwingArcVfx>,
    pub floating_texts: Vec<FloatingTextVfx>,
    pub hive_flow_orbs: Vec<HiveFlowOrbVfx>,
    pub screen_honey_orbs: Vec<FlyingOrbVfx>,
    pub prng: u64,
    butterflies_seeded: bool,
}

impl Default for EffectsStateResource {
    fn default() -> Self {
        Self {
            butterflies: Vec::with_capacity(6),
            particles: Vec::with_capacity(128),
            shockwaves: Vec::with_capacity(16),
            lightning_arcs: Vec::with_capacity(16),
            swing_arcs: Vec::with_capacity(16),
            floating_texts: Vec::with_capacity(64),
            hive_flow_orbs: Vec::with_capacity(48),
            screen_honey_orbs: Vec::with_capacity(32),
            prng: 0x517C_C1B7_2722_0A95,
            butterflies_seeded: false,
        }
    }
}

#[derive(Resource, Default)]
struct EffectsAssetCache {
    initialized: bool,
    tool_mesh_cache: HashMap<(ToolId, bool), Handle<Mesh>>,
    token_mesh_cache: HashMap<(AbilityKind, u32), Handle<Mesh>>,
    sprout_mesh_cache: HashMap<(SproutTierId, u8), Handle<Mesh>>,
    gumdrop_mesh_cache: HashMap<u32, Handle<Mesh>>,
    unlit_mat_cache: HashMap<(u32, u8), Handle<StandardMaterial>>,
    emissive_mat_cache: HashMap<(u32, u8, u8), Handle<StandardMaterial>>,
    transient_world_meshes: Vec<Handle<Mesh>>,
    transient_vfx_meshes: Vec<Handle<Mesh>>,
    mat_vtx_opaque: Handle<StandardMaterial>,
    mat_vtx_unlit: Handle<StandardMaterial>,
    mat_vtx_transparent: Handle<StandardMaterial>,
    mesh_sphere_unit: Handle<Mesh>,
    mesh_ring_unit: Handle<Mesh>,
    mesh_unit_box: Handle<Mesh>,
    mesh_disc_unit: Handle<Mesh>,
    mesh_butterfly_open: Handle<Mesh>,
    mesh_honey_drop: Handle<Mesh>,
    mesh_meteor_fly: Handle<Mesh>,
    mesh_meteor_landed: Handle<Mesh>,
    mesh_totem_normal: Handle<Mesh>,
    mesh_totem_flash: Handle<Mesh>,
    mesh_stick_normal: Handle<Mesh>,
    mesh_stick_shield: Handle<Mesh>,
    mesh_stick_flash: Handle<Mesh>,
    mesh_hive_arrow: Handle<Mesh>,
    mat_honeystorm_streak: Handle<StandardMaterial>,
}

impl EffectsAssetCache {
    fn ensure_shared(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        self.mat_vtx_opaque = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.72,
            ..default()
        });
        self.mat_vtx_unlit = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        });
        self.mat_vtx_transparent = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.82),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });

        self.mesh_sphere_unit = meshes.add(Sphere::new(1.0));
        self.mesh_ring_unit = meshes.add(build_ring_mesh_xz(0.84, 1.0, 0.025, 24, Color::WHITE));
        self.mesh_unit_box = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        self.mesh_disc_unit = meshes.add(build_disc_mesh_xz(1.0, 0.02, 24, Color::WHITE));
        self.mesh_butterfly_open = meshes.add(build_butterfly_mesh(1.0));
        self.mesh_honey_drop = meshes.add(build_honey_drop_mesh());
        self.mesh_meteor_fly = meshes.add(build_meteor_orb_mesh(false));
        self.mesh_meteor_landed = meshes.add(build_meteor_orb_mesh(true));
        self.mesh_totem_normal = meshes.add(build_stick_totem_mesh(false));
        self.mesh_totem_flash = meshes.add(build_stick_totem_mesh(true));
        self.mesh_stick_normal = meshes.add(build_stick_bug_mesh(false, false));
        self.mesh_stick_shield = meshes.add(build_stick_bug_mesh(false, true));
        self.mesh_stick_flash = meshes.add(build_stick_bug_mesh(true, false));
        self.mesh_hive_arrow = meshes.add(build_hive_arrow_mesh());
        self.mat_honeystorm_streak = materials.add(StandardMaterial {
            base_color: THEME.effects.honeystorm_streak,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
    }

    fn get_unlit_material(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        color: Color,
        alpha: f32,
    ) -> Handle<StandardMaterial> {
        let rgba = Srgba::from(color).to_u8_array();
        let rgb_key = u32::from_be_bytes([rgba[0], rgba[1], rgba[2], 255]);
        let a_bucket = (alpha.clamp(0.0, 1.0) * 16.0).round() as u8;
        let q_alpha = (a_bucket as f32) / 16.0;
        self.unlit_mat_cache
            .entry((rgb_key, a_bucket))
            .or_insert_with(|| {
                let c = Color::srgba_u8(rgba[0], rgba[1], rgba[2], (q_alpha * 255.0).round() as u8);
                materials.add(StandardMaterial {
                    base_color: c,
                    alpha_mode: if a_bucket < 16 {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    unlit: true,
                    ..default()
                })
            })
            .clone()
    }

    fn get_emissive_material(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        color: Color,
        alpha: f32,
        emissive_mul: f32,
    ) -> Handle<StandardMaterial> {
        let rgba = Srgba::from(color).to_u8_array();
        let rgb_key = u32::from_be_bytes([rgba[0], rgba[1], rgba[2], 255]);
        let a_bucket = (alpha.clamp(0.0, 1.0) * 16.0).round() as u8;
        let e_bucket = (emissive_mul.clamp(0.0, 4.0) * 4.0).round() as u8;
        let q_alpha = (a_bucket as f32) / 16.0;
        self.emissive_mat_cache
            .entry((rgb_key, a_bucket, e_bucket))
            .or_insert_with(|| {
                let c = Color::srgba_u8(rgba[0], rgba[1], rgba[2], (q_alpha * 255.0).round() as u8);
                materials.add(StandardMaterial {
                    base_color: c,
                    emissive: LinearRgba::from(color) * emissive_mul,
                    alpha_mode: if a_bucket < 16 {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    unlit: true,
                    ..default()
                })
            })
            .clone()
    }
}

#[derive(Component)]
struct ToolZoneEntityMarker {
    last_tool: ToolId,
    last_full: bool,
}

#[derive(Component)]
struct HiveArrowEntityMarker;

#[derive(Component)]
struct AbilityTokenEntityMarker(u64);

#[derive(Component)]
struct DynamicWorldFxMarker;

#[derive(Component)]
struct FloatingTextUiSlot(usize);

#[derive(Component)]
struct ScreenHoneyOrbUiSlot(usize);

#[derive(Component)]
struct ElectricFlashOverlayUi;

const MAX_FLOAT_UI_SLOTS: usize = 40;
const MAX_SCREEN_ORB_SLOTS: usize = 24;

fn color_hash_key(c: Color) -> u32 {
    let rgba = Srgba::from(c).to_u8_array();
    u32::from_be_bytes(rgba)
}

fn spawn_float_ui_and_overlays(mut commands: Commands) {
    // Оверлей электрической вспышки
    commands.spawn((
        ElectricFlashOverlayUi,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba(
            186.0 / 255.0,
            230.0 / 255.0,
            253.0 / 255.0,
            0.0,
        )),
        Visibility::Hidden,
    ));

    // Пул 2D-UI слотов для летящих к счётчику мёда сфер
    for idx in 0..MAX_SCREEN_ORB_SLOTS {
        commands.spawn((
            ScreenHoneyOrbUiSlot(idx),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(10.0),
                height: Val::Px(10.0),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(THEME.ui.gold),
            Visibility::Hidden,
        ));
    }

    // Пул всплывающих чисел урона/пыльцы/мёда поверх Camera3d
    for idx in 0..MAX_FLOAT_UI_SLOTS {
        commands.spawn((
            FloatingTextUiSlot(idx),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                ..default()
            },
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(THEME.effects.routine_font_px),
                ..default()
            },
            TextColor(THEME.ui.cream_text),
            TextShadow {
                offset: Vec2::splat(THEME.scales.world_label_shadow_offset),
                color: THEME.effects.float_stroke,
            },
            Visibility::Hidden,
        ));
    }
}

fn resolve_float_y(existing: &[FloatingTextVfx], x: f64, base_y: f64, cam_y: f64) -> f64 {
    let mut y = base_y;
    for _pass in 0..3 {
        let mut shifted = false;
        for other in existing {
            if !other.active {
                continue;
            }
            if (other.x - x).abs() < 100.0 && (other.y - y).abs() < 26.0 {
                y -= 26.0;
                shifted = true;
            }
        }
        if !shifted {
            break;
        }
    }
    y.max(cam_y + 92.0)
}

fn push_or_merge_routine_text(
    fx: &mut EffectsStateResource,
    x: f64,
    y: f64,
    amount: f64,
    group_key: FloatGroupKey,
    color: Color,
    cam_y: f64,
) {
    let rounded = amount.round();
    if rounded <= 0.0 {
        return;
    }
    for existing in &mut fx.floating_texts {
        if existing.active
            && existing.priority == FloatingTextPriority::Routine
            && existing.group_key == group_key
            && existing.life > 0.15
        {
            existing.numeric_value += rounded;
            let val_i = existing.numeric_value.round() as i64;
            existing.text = if group_key == FloatGroupKey::Honey {
                format!("+{val_i} honey")
            } else {
                format!("+{val_i}")
            };
            existing.life = existing.max_life.min(existing.life + 0.35);
            existing.scale = (0.92 + (existing.numeric_value + 1.0).log10() * 0.12).min(1.25);
            existing.x = x;
            return;
        }
    }
    let resolved_y = resolve_float_y(&fx.floating_texts, x, y, cam_y);
    let val_i = rounded as i64;
    let text = if group_key == FloatGroupKey::Honey {
        format!("+{val_i} honey")
    } else {
        format!("+{val_i}")
    };
    let ft = FloatingTextVfx {
        active: true,
        x,
        y: resolved_y,
        vy: -34.0,
        text,
        color,
        life: 0.74,
        max_life: 0.74,
        scale: 0.95,
        priority: FloatingTextPriority::Routine,
        group_key,
        numeric_value: rounded,
    };
    if let Some(slot) = fx.floating_texts.iter_mut().find(|v| !v.active) {
        *slot = ft;
    } else if fx.floating_texts.len() < MAX_FLOAT_UI_SLOTS {
        fx.floating_texts.push(ft);
    }
}

/// Дренирует `PendingRenderEvents`, обновляет физику/время жизни VFX и бабочек.
fn sync_effects_drain_and_step_system(
    time: Res<Time>,
    sim: Res<SimEngineResource>,
    mut pending: ResMut<PendingRenderEvents>,
    mut fx: ResMut<EffectsStateResource>,
) {
    let dt = time.delta_secs_f64().clamp(0.0, 0.1);
    let w = sim.engine.world();
    let zoom = w.camera_zoom.max(0.25);
    let view_w = w.width / zoom;
    let view_h = w.height / zoom;

    if !fx.butterflies_seeded {
        fx.butterflies_seeded = true;
        let palette = THEME.effects.butterfly_colors;
        for i in 0..6usize {
            let rx = next_vfx_rand(&mut fx.prng);
            let ry = next_vfx_rand(&mut fx.prng);
            let rvy = next_vfx_rand(&mut fx.prng);
            fx.butterflies.push(ButterflyVfx {
                x: w.camera_x + rx * view_w,
                y: w.camera_y + ry * view_h,
                vx: (if i % 2 == 0 { 1.0 } else { -1.0 }) * (18.0 + ((i % 3) as f64) * 5.0),
                vy: (rvy - 0.5) * 14.0,
                wing_phase: (i as f64) * 1.4,
                color: palette[i % palette.len()],
            });
        }
    }

    // Дренируем события симуляции
    for p in pending.particles.drain(..) {
        if let Some(slot) = fx.particles.iter_mut().find(|v| !v.active) {
            *slot = p;
        } else if fx.particles.len() < 180 {
            fx.particles.push(p);
        }
    }
    for sw in pending.shockwaves.drain(..) {
        if let Some(slot) = fx.shockwaves.iter_mut().find(|v| !v.active) {
            *slot = sw;
        } else if fx.shockwaves.len() < 16 {
            fx.shockwaves.push(sw);
        }
    }
    for arc in pending.lightning_arcs.drain(..) {
        if let Some(slot) = fx.lightning_arcs.iter_mut().find(|v| !v.active) {
            *slot = arc;
        } else if fx.lightning_arcs.len() < 16 {
            fx.lightning_arcs.push(arc);
        }
    }
    for sa in pending.swing_arcs.drain(..) {
        if let Some(slot) = fx.swing_arcs.iter_mut().find(|v| !v.active) {
            *slot = sa;
        } else if fx.swing_arcs.len() < 16 {
            fx.swing_arcs.push(sa);
        }
    }
    for orb_pt in pending.honey_orbs.drain(..) {
        let sx = (orb_pt.x - w.camera_x) * zoom;
        let sy = (orb_pt.y - w.camera_y) * zoom;
        let jitter = (next_vfx_rand(&mut fx.prng) - 0.5) * 80.0;
        let gold_alt = next_vfx_rand(&mut fx.prng) < 0.5;
        let orb = FlyingOrbVfx {
            active: true,
            start_x: sx,
            start_y: sy,
            ctrl_x: (sx + 76.0) * 0.5 + jitter,
            ctrl_y: sy.min(44.0) - 50.0,
            target_x: 76.0,
            target_y: 38.0,
            progress: 0.0,
            duration: 0.5,
            color: if gold_alt {
                THEME.ui.amber_warm
            } else {
                THEME.ui.gold
            },
            radius: 5.0,
        };
        if let Some(slot) = fx.screen_honey_orbs.iter_mut().find(|v| !v.active) {
            *slot = orb;
        } else if fx.screen_honey_orbs.len() < MAX_SCREEN_ORB_SLOTS {
            fx.screen_honey_orbs.push(orb);
        }
    }
    for (start_pt, end_pt) in pending.hive_flow_orbs.drain(..) {
        let jx = (next_vfx_rand(&mut fx.prng) - 0.5) * 52.0;
        let gold_alt = next_vfx_rand(&mut fx.prng) < 0.4;
        let orb = HiveFlowOrbVfx {
            active: true,
            start_x: start_pt.x,
            start_y: start_pt.y,
            ctrl_x: (start_pt.x + end_pt.x) * 0.5 + jx,
            ctrl_y: start_pt.y.min(end_pt.y) - 42.0,
            target_x: end_pt.x,
            target_y: end_pt.y,
            progress: 0.0,
            duration: 0.38,
            color: if gold_alt {
                THEME.ui.amber
            } else {
                Color::srgb_u8(0xFD, 0xE0, 0x47)
            },
            radius: 4.6,
        };
        if let Some(slot) = fx.hive_flow_orbs.iter_mut().find(|v| !v.active) {
            *slot = orb;
        } else if fx.hive_flow_orbs.len() < 48 {
            fx.hive_flow_orbs.push(orb);
        }
    }

    let drained_texts: Vec<FloatingTextVfx> = pending.floating_texts.drain(..).collect();
    for ft in drained_texts {
        if ft.priority == FloatingTextPriority::Routine && ft.group_key != FloatGroupKey::None {
            push_or_merge_routine_text(
                &mut fx,
                ft.x,
                ft.y,
                ft.numeric_value,
                ft.group_key,
                ft.color,
                w.camera_y,
            );
        } else {
            let clamped_x = ft.x.clamp(w.camera_x + 90.0, w.camera_x + view_w - 90.0);
            let resolved_y = resolve_float_y(&fx.floating_texts, clamped_x, ft.y, w.camera_y);
            let mut next = ft;
            next.x = clamped_x;
            next.y = resolved_y;
            if let Some(slot) = fx.floating_texts.iter_mut().find(|v| !v.active) {
                *slot = next;
            } else if fx.floating_texts.len() < MAX_FLOAT_UI_SLOTS {
                fx.floating_texts.push(next);
            }
        }
    }

    // Обновляем бабочек
    let min_x = w.camera_x - 80.0;
    let min_y = w.camera_y - 80.0;
    let span_x = view_w + 160.0;
    let span_y = view_h + 160.0;
    for bf in &mut fx.butterflies {
        bf.wing_phase += dt * 15.0;
        bf.x = wrap_coord(bf.x + bf.vx * dt, min_x, span_x);
        bf.y = wrap_coord(
            bf.y + bf.vy * dt + (w.elapsed_sec * 2.5 + bf.wing_phase * 0.2).sin() * 14.0 * dt,
            min_y,
            span_y,
        );
    }

    // Обновляем частицы, орбы, волны, дуги, тексты и электрическую вспышку
    for p in &mut fx.particles {
        if !p.active {
            continue;
        }
        p.life -= dt;
        if p.life <= 0.0 {
            p.active = false;
            continue;
        }
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.z_height = (p.z_height + p.vz * dt).max(0.0);
        p.vz -= p.gravity * dt;
        if p.z_height <= 0.01 && p.vz < 0.0 {
            p.vz = -p.vz * 0.4;
        }
    }
    for orb in &mut fx.screen_honey_orbs {
        if !orb.active {
            continue;
        }
        orb.progress += dt / orb.duration.max(0.05);
        if orb.progress >= 1.0 {
            orb.active = false;
        }
    }
    for ft in &mut fx.floating_texts {
        if !ft.active {
            continue;
        }
        ft.life -= dt;
        if ft.life <= 0.0 {
            ft.active = false;
            continue;
        }
        ft.y += ft.vy * dt;
    }
    for sw in &mut fx.shockwaves {
        if !sw.active {
            continue;
        }
        sw.life -= dt;
        if sw.life <= 0.0 {
            sw.active = false;
            continue;
        }
        let prog = 1.0 - sw.life / sw.max_life.max(0.01);
        sw.radius = 14.0 + (sw.max_radius - 14.0) * prog;
    }
    for arc in &mut fx.lightning_arcs {
        if !arc.active {
            continue;
        }
        arc.life -= dt;
        if arc.life <= 0.0 {
            arc.active = false;
        }
    }
    let mut arrived_orbs = Vec::new();
    for orb in &mut fx.hive_flow_orbs {
        if !orb.active {
            continue;
        }
        orb.progress += dt / orb.duration.max(0.05);
        if orb.progress >= 1.0 {
            orb.active = false;
            arrived_orbs.push((orb.target_x, orb.target_y));
        }
    }
    for (tx, ty) in arrived_orbs {
        for idx in 0..2 {
            let ang = (idx as f64) * std::f64::consts::PI + 0.5;
            let p = ParticleVfx {
                active: true,
                x: tx,
                y: ty,
                z_height: 12.0,
                vx: ang.cos() * 60.0,
                vy: ang.sin() * 60.0,
                vz: 45.0,
                size: 4.5,
                color: THEME.ui.amber_warm,
                life: 0.35,
                max_life: 0.35,
                gravity: 160.0,
            };
            if let Some(slot) = fx.particles.iter_mut().find(|v| !v.active) {
                *slot = p;
            } else if fx.particles.len() < 180 {
                fx.particles.push(p);
            }
        }
    }
    for sa in &mut fx.swing_arcs {
        if !sa.active {
            continue;
        }
        sa.life -= dt;
        if sa.life <= 0.0 {
            sa.active = false;
        }
    }

    pending.electric_flash_alpha = (pending.electric_flash_alpha - dt * 3.5).max(0.0);
    pending.backpack_pulse = (pending.backpack_pulse - dt * 3.5).max(0.0);
}

fn sync_tool_zone_and_hive_arrow_system(
    mut commands: Commands,
    sim: Res<SimEngineResource>,
    mut cache: ResMut<EffectsAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tool_q: Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut Mesh3d,
            &mut ToolZoneEntityMarker,
        ),
        Without<HiveArrowEntityMarker>,
    >,
    mut arrow_q: Query<
        (&mut Transform, &mut Visibility, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>),
        With<HiveArrowEntityMarker>,
    >,
) {
    cache.ensure_shared(&mut meshes, &mut materials);
    let w = sim.engine.world();
    let save = sim.engine.save();
    let catalog = sim.engine.catalog();

    // 1) Индикатор зоны инструмента под игроком
    if let Ok(tool) = roymed_core::logic::get_current_tool(catalog, save) {
        let full = roymed_core::logic::is_backpack_full(catalog, save, Some(&w.buffs), w.elapsed_sec);
        let fill_c = if full {
            THEME.effects.tool_zone_full_fill
        } else {
            THEME.effects.tool_zone_ok_fill
        };
        let stroke_c = if full {
            THEME.effects.tool_zone_full_stroke
        } else {
            THEME.effects.tool_zone_ok_stroke
        };
        let mesh_handle = cache
            .tool_mesh_cache
            .entry((tool.id, full))
            .or_insert_with(|| meshes.add(build_tool_zone_mesh(tool, fill_c, stroke_c)))
            .clone();

        if let Ok((mut tf, mut vis, mut mesh3d, mut marker)) = tool_q.single_mut() {
            tf.translation = sim_to_world_xz(w.player_x, w.player_y, 0.015);
            tf.rotation = Quat::from_rotation_y(-(w.look_angle as f32));
            if marker.last_tool != tool.id || marker.last_full != full {
                marker.last_tool = tool.id;
                marker.last_full = full;
                mesh3d.0 = mesh_handle;
            }
            *vis = if w.phase == GamePhase::Playing {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        } else {
            commands.spawn((
                ToolZoneEntityMarker {
                    last_tool: tool.id,
                    last_full: full,
                },
                Mesh3d(mesh_handle),
                MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                Transform::from_translation(sim_to_world_xz(w.player_x, w.player_y, 0.015))
                    .with_rotation(Quat::from_rotation_y(-(w.look_angle as f32))),
                if w.phase == GamePhase::Playing {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ));
        }
    }

    // 2) Золотая стрелка возврата к улью при удалении >= 130px от площадки улья
    let plaza = &catalog.constants.hive_plaza;
    let dx = plaza.pad_x - w.player_x;
    let dy = plaza.pad_y - w.player_y;
    let dist = dx.hypot(dy);
    let show_arrow = w.phase == GamePhase::Playing && dist >= 130.0;
    let angle = dy.atan2(dx);
    let pulse = 74.0 + (w.elapsed_sec * 7.0).sin() * 6.0;
    let ax = w.player_x + angle.cos() * pulse;
    let ay = w.player_y + angle.sin() * pulse;
    let arrow_tf = Transform::from_translation(sim_to_world_xz(ax, ay, 0.35))
        .with_rotation(Quat::from_rotation_y(-(angle as f32)));
    let arrow_vis = if show_arrow {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    if let Ok((mut atf, mut avis, mut amesh, mut amat)) = arrow_q.single_mut() {
        if amesh.0 != cache.mesh_hive_arrow {
            amesh.0 = cache.mesh_hive_arrow.clone();
            amat.0 = cache.mat_vtx_unlit.clone();
        }
        *atf = arrow_tf;
        *avis = arrow_vis;
    } else {
        commands.spawn((
            HiveArrowEntityMarker,
            Mesh3d(cache.mesh_hive_arrow.clone()),
            MeshMaterial3d(cache.mat_vtx_unlit.clone()),
            arrow_tf,
            arrow_vis,
        ));
    }
}

fn sync_world_event_fx_entities_system(
    mut commands: Commands,
    sim: Res<SimEngineResource>,
    mut cache: ResMut<EffectsAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tokens_q: Query<(Entity, &AbilityTokenEntityMarker, &mut Transform)>,
    old_fx_q: Query<Entity, With<DynamicWorldFxMarker>>,
) {
    cache.ensure_shared(&mut meshes, &mut materials);
    for h in cache.transient_world_meshes.drain(..) {
        meshes.remove(&h);
    }
    let w = sim.engine.world();
    let catalog = sim.engine.catalog();
    let zoom = w.camera_zoom.max(0.25);
    let view_min_x = w.camera_x - 360.0;
    let view_max_x = w.camera_x + w.width / zoom + 360.0;
    let view_min_y = w.camera_y - 520.0;
    let view_max_y = w.camera_y + w.height / zoom + 360.0;

    // 1) Жетоны способностей (AbilityTokens) с дедупликацией по ID и 3D-вращением вокруг Y
    let mut active_token_ids = HashSet::new();
    let mut existing_tokens: HashMap<u64, Entity> = HashMap::new();
    for (ent, marker, mut tf) in &mut tokens_q {
        if let Some(tok) = sim.engine.tokens().tokens.iter().find(|t| t.id == marker.0) {
            if tok.x >= view_min_x && tok.x <= view_max_x && tok.y >= view_min_y && tok.y <= view_max_y
            {
                let hover = (tok.pulse.sin() * 4.5) as f32 * SIM_TO_WORLD;
                let spin = (w.elapsed_sec * 2.4 + tok.pulse * 0.5) as f32;
                tf.translation = sim_to_world_xz(tok.x, tok.y, 0.95 + hover);
                tf.rotation = Quat::from_rotation_y(spin);
                active_token_ids.insert(tok.id);
                existing_tokens.insert(tok.id, ent);
                continue;
            }
        }
        commands.entity(ent).despawn();
    }

    for tok in &sim.engine.tokens().tokens {
        if tok.x < view_min_x || tok.x > view_max_x || tok.y < view_min_y || tok.y > view_max_y {
            continue;
        }
        if existing_tokens.contains_key(&tok.id) {
            continue;
        }
        let t_color = parse_theme_color_or(&tok.color, THEME.effects.token_bg);
        let mesh_h = cache
            .token_mesh_cache
            .entry((tok.kind, color_hash_key(t_color)))
            .or_insert_with(|| meshes.add(build_ability_token_mesh(tok.kind, t_color)))
            .clone();
        let hover = (tok.pulse.sin() * 4.5) as f32 * SIM_TO_WORLD;
        let spin = (w.elapsed_sec * 2.4 + tok.pulse * 0.5) as f32;
        commands.spawn((
            AbilityTokenEntityMarker(tok.id),
            Mesh3d(mesh_h),
            MeshMaterial3d(cache.mat_vtx_unlit.clone()),
            Transform::from_translation(sim_to_world_xz(tok.x, tok.y, 0.95 + hover))
                .with_rotation(Quat::from_rotation_y(spin)),
        ));
    }

    // 2) Перерисовка динамических мировых FX (телеграфы, шипы, росток, капли мёда, тотемы, Stick Bug, метеоры, гамдропы)
    for ent in &old_fx_q {
        commands.entity(ent).despawn();
    }

    // Телеграфы атак боссов/мобов
    if w.phase == GamePhase::Playing {
        for s in &sim.engine.mobs_and_bosses().telegraphs {
            if !s.active {
                continue;
            }
            let shape = s.shape.unwrap_or(TelegraphShape::Circle);
            let p = (s.progress / s.duration.max(0.05)).clamp(0.0, 1.0) as f32;
            let rad = (s.radius as f32) * SIM_TO_WORLD;
            let base_col = parse_theme_color_or(&s.color, THEME.effects.telegraph_ring);
            let fill_col = if s.is_wind {
                THEME.effects.telegraph_wind_fill
            } else {
                THEME.effects.telegraph_fill
            };

            let mut mb = ColorMeshBuilder::new();
            match shape {
                TelegraphShape::Line => {
                    if let (Some(ex), Some(ey)) = (s.end_x, s.end_y) {
                        let dx = (ex - s.x) as f32 * SIM_TO_WORLD;
                        let dz = (ey - s.y) as f32 * SIM_TO_WORLD;
                        let len = dx.hypot(dz).max(1.0);
                        let lw = (s.width.unwrap_or(52.0) as f32) * SIM_TO_WORLD;
                        let ang = dz.atan2(dx);
                        mb.push_box(Vec3::new(len * 0.5, 0.025, 0.0), Vec3::new(len, 0.02, lw), fill_col);
                        mb.push_box(
                            Vec3::new(len * p * 0.5, 0.035, 0.0),
                            Vec3::new((len * p).max(0.4), 0.02, lw * 0.92),
                            base_col.with_alpha(0.42),
                        );
                        let mh = meshes.add(mb.build());
                        cache.transient_world_meshes.push(mh.clone());
                        commands.spawn((
                            DynamicWorldFxMarker,
                            Mesh3d(mh),
                            MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                            Transform::from_translation(sim_to_world_xz(s.x, s.y, 0.0))
                                .with_rotation(Quat::from_rotation_y(-ang)),
                        ));
                    }
                }
                TelegraphShape::Cross => {
                    let arm = rad * 0.94;
                    let lw = 26.0 * SIM_TO_WORLD;
                    for rot in [std::f32::consts::FRAC_PI_4, -std::f32::consts::FRAC_PI_4] {
                        let mut arm_mb = ColorMeshBuilder::new();
                        arm_mb.push_box(Vec3::new(0.0, 0.025, 0.0), Vec3::new(arm * 2.0, 0.02, lw), fill_col);
                        arm_mb.push_box(
                            Vec3::new(0.0, 0.035, 0.0),
                            Vec3::new(arm * 2.0 * p, 0.02, lw * 0.9),
                            base_col.with_alpha(0.42),
                        );
                        let mh = meshes.add(arm_mb.build());
                        cache.transient_world_meshes.push(mh.clone());
                        commands.spawn((
                            DynamicWorldFxMarker,
                            Mesh3d(mh),
                            MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                            Transform::from_translation(sim_to_world_xz(s.x, s.y, 0.0))
                                .with_rotation(Quat::from_rotation_y(rot)),
                        ));
                    }
                    mb.push_ring_band(Vec3::new(0.0, 0.03, 0.0), rad * 0.92, rad, 0.03, 24, THEME.effects.telegraph_ring);
                    let mh = meshes.add(mb.build());
                    cache.transient_world_meshes.push(mh.clone());
                    commands.spawn((
                        DynamicWorldFxMarker,
                        Mesh3d(mh),
                        MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                        Transform::from_translation(sim_to_world_xz(s.x, s.y, 0.0)),
                    ));
                }
                TelegraphShape::Ring => {
                    let cur_r = (rad * p).max(0.4);
                    mb.push_ring_band(Vec3::new(0.0, 0.025, 0.0), rad * 0.92, rad, 0.03, 24, base_col);
                    mb.push_ring_band(Vec3::new(0.0, 0.04, 0.0), (cur_r - 0.25).max(0.05), cur_r, 0.03, 24, base_col.with_alpha(0.75));
                    let mh = meshes.add(mb.build());
                    cache.transient_world_meshes.push(mh.clone());
                    commands.spawn((
                        DynamicWorldFxMarker,
                        Mesh3d(mh),
                        MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                        Transform::from_translation(sim_to_world_xz(s.x, s.y, 0.0)),
                    ));
                }
                TelegraphShape::Circle => {
                    let cur_r = (rad * p).max(0.2);
                    for seg_c in [(rad, fill_col), (cur_r, base_col.with_alpha(0.42))] {
                        for i in 0..20usize {
                            let a0 = (i as f32) * std::f32::consts::TAU / 20.0;
                            let a1 = ((i + 1) as f32) * std::f32::consts::TAU / 20.0;
                            mb.push_tri_oriented(
                                Vec3::new(0.0, 0.025, 0.0),
                                Vec3::new(a1.cos() * seg_c.0, 0.025, a1.sin() * seg_c.0),
                                Vec3::new(a0.cos() * seg_c.0, 0.025, a0.sin() * seg_c.0),
                                Vec3::Y,
                                seg_c.1,
                            );
                        }
                    }
                    mb.push_ring_band(Vec3::new(0.0, 0.04, 0.0), rad * 0.93, rad, 0.03, 24, base_col);
                    let mh = meshes.add(mb.build());
                    cache.transient_world_meshes.push(mh.clone());
                    commands.spawn((
                        DynamicWorldFxMarker,
                        Mesh3d(mh),
                        MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                        Transform::from_translation(sim_to_world_xz(s.x, s.y, 0.0)),
                    ));
                }
            }
        }
    }

    // Активный росток (Sprout)
    let events_ctrl = sim.engine.world_events();
    if let Some(sp) = &events_ctrl.active_sprout {
        if sp.x >= view_min_x - 80.0
            && sp.x <= view_max_x + 80.0
            && sp.y >= view_min_y - 80.0
            && sp.y <= view_max_y + 80.0
        {
            if let Some(tier) = catalog.sprout_tier_by_id.get(&sp.tier_id) {
                let progress = (1.0 - sp.pollen_remaining / sp.pollen_max.max(1.0)).clamp(0.0, 1.0);
                let bucket = (progress * 4.0).round() as u8;
                let t_col = parse_theme_color_or(&tier.color, THEME.ui.emerald);
                let g_col = parse_theme_color_or(&tier.glow_color, THEME.ui.gold);
                let mesh_h = cache
                    .sprout_mesh_cache
                    .entry((sp.tier_id, bucket))
                    .or_insert_with(|| meshes.add(build_sprout_mesh(t_col, g_col, progress as f32)))
                    .clone();
                let pulse = (1.0 + (w.elapsed_sec * 4.5 + sp.pulse).sin() * 0.06 + sp.pop_hit * 0.28) as f32 * 1.15;
                commands.spawn((
                    DynamicWorldFxMarker,
                    Mesh3d(mesh_h),
                    MeshMaterial3d(cache.mat_vtx_opaque.clone()),
                    Transform::from_translation(sim_to_world_xz(sp.x, sp.y, 0.0))
                        .with_rotation(Quat::from_rotation_y((w.elapsed_sec * 0.8 + sp.pulse) as f32))
                        .with_scale(Vec3::splat(pulse)),
                ));
            }
        }
    }

    // Медовый шторм + золотые капли мёда
    for drop in &events_ctrl.honey_drops {
        if drop.x < view_min_x || drop.x > view_max_x || drop.y < view_min_y || drop.y > view_max_y {
            continue;
        }
        let height_y = ((1.0 - drop.fall_progress) * 140.0
            + if drop.fall_progress >= 1.0 {
                drop.pulse.sin() * 3.5 + 16.0
            } else {
                0.0
            }) as f32
            * SIM_TO_WORLD;
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(cache.mesh_honey_drop.clone()),
            MeshMaterial3d(cache.mat_vtx_opaque.clone()),
            Transform::from_translation(sim_to_world_xz(drop.x, drop.y, height_y.max(0.3)))
                .with_rotation(Quat::from_rotation_y((w.elapsed_sec * 2.5 + drop.pulse) as f32)),
        ));
    }
    if events_ctrl.honeystorm_remaining_sec > 0.0 {
        let span_x = w.width / zoom;
        let span_y = w.height / zoom;
        for i in 0..18usize {
            let rx = w.camera_x + ((i as f64 * 197.0 + w.elapsed_sec * 120.0).rem_euclid(span_x.max(100.0)));
            let ry = w.camera_y + ((i as f64 * 251.0 + w.elapsed_sec * 460.0).rem_euclid(span_y.max(100.0)));
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_unit_box.clone()),
                MeshMaterial3d(cache.mat_honeystorm_streak.clone()),
                Transform::from_translation(sim_to_world_xz(rx, ry, 2.2))
                    .with_scale(Vec3::new(0.08, 1.1, 0.08))
                    .with_rotation(Quat::from_rotation_z(0.28)),
            ));
        }
    }

    // Тотемы защиты и Жук-палочник
    let mut has_shield = false;
    for t in &events_ctrl.stick_totems {
        if t.hp <= 0.0 {
            continue;
        }
        has_shield = true;
        if t.x < view_min_x || t.x > view_max_x || t.y < view_min_y || t.y > view_max_y {
            continue;
        }
        let mesh_h = if t.hit_flash > 0.0 {
            cache.mesh_totem_flash.clone()
        } else {
            cache.mesh_totem_normal.clone()
        };
        let totem_yaw = ((w.player_x - t.x) as f32).atan2((w.player_y - t.y) as f32);
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(mesh_h),
            MeshMaterial3d(cache.mat_vtx_opaque.clone()),
            Transform::from_translation(sim_to_world_xz(t.x, t.y, 0.0))
                .with_rotation(Quat::from_rotation_y(totem_yaw)),
        ));
    }
    if let Some(sb) = &events_ctrl.stick_bug {
        if sb.active
            && sb.x >= view_min_x - 80.0
            && sb.x <= view_max_x + 80.0
            && sb.y >= view_min_y - 80.0
            && sb.y <= view_max_y + 80.0
        {
            let sway = (w.elapsed_sec * 5.0).sin() as f32 * 0.08;
            let sb_yaw = ((w.player_x - sb.x) as f32).atan2((w.player_y - sb.y) as f32);
            let mesh_h = if sb.hit_flash > 0.0 {
                cache.mesh_stick_flash.clone()
            } else if has_shield {
                cache.mesh_stick_shield.clone()
            } else {
                cache.mesh_stick_normal.clone()
            };
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(mesh_h),
                MeshMaterial3d(cache.mat_vtx_opaque.clone()),
                Transform::from_translation(sim_to_world_xz(sb.x, sb.y, 0.0))
                    .with_rotation(Quat::from_rotation_y(sb_yaw) * Quat::from_rotation_z(sway)),
            ));
        }
    }

    // Метеоритный дождь
    for m in &events_ctrl.meteors {
        if m.x < view_min_x - 80.0
            || m.x > view_max_x + 80.0
            || m.y < view_min_y - 80.0
            || m.y > view_max_y + 80.0
        {
            continue;
        }
        if !m.landed {
            let p = m.fall_progress.clamp(0.0, 1.0) as f32;
            let rad = (m.radius as f32) * SIM_TO_WORLD;
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_ring_unit.clone()),
                MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                Transform::from_translation(sim_to_world_xz(m.x, m.y, 0.02))
                    .with_scale(Vec3::splat(rad * (0.35 + p * 0.65))),
            ));
            let drop_x = m.x + (1.0 - p as f64) * 60.0;
            let drop_h = ((1.0 - p) * 260.0) * SIM_TO_WORLD + 0.6;
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_meteor_fly.clone()),
                MeshMaterial3d(cache.mat_vtx_opaque.clone()),
                Transform::from_translation(sim_to_world_xz(drop_x, m.y, drop_h)),
            ));
        } else {
            let bob = ((w.elapsed_sec * 5.0 + m.pulse).sin() * 3.0 + 18.0) as f32 * SIM_TO_WORLD;
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_meteor_landed.clone()),
                MeshMaterial3d(cache.mat_vtx_opaque.clone()),
                Transform::from_translation(sim_to_world_xz(m.x, m.y, bob))
                    .with_rotation(Quat::from_rotation_y((w.elapsed_sec * 2.2) as f32)),
            ));
        }
    }

    // Ливень гамдропов
    for gd in &events_ctrl.gumdrops {
        if gd.x < view_min_x || gd.x > view_max_x || gd.y < view_min_y || gd.y > view_max_y {
            continue;
        }
        let col = parse_theme_color_or(&gd.color, THEME.effects.gumdrop_palette[0]);
        let gd_mesh = cache
            .gumdrop_mesh_cache
            .entry(color_hash_key(col))
            .or_insert_with(|| meshes.add(build_gumdrop_mesh(col)))
            .clone();
        let fall_y = ((1.0 - gd.fall_progress.min(1.0)) * 130.0) as f32 * SIM_TO_WORLD;
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(gd_mesh),
            MeshMaterial3d(cache.mat_vtx_opaque.clone()),
            Transform::from_translation(sim_to_world_xz(gd.x, gd.y, fall_y.max(0.05)))
                .with_rotation(Quat::from_rotation_y((w.elapsed_sec * 2.2 + gd.pulse) as f32)),
        ));
    }

    // Подавляем предупреждение неиспользуемого CombatAiState если понадобится дальше
    let _ = CombatAiState::Patrol;
}

fn sync_transient_vfx_meshes_system(
    mut commands: Commands,
    fx: Res<EffectsStateResource>,
    mut cache: ResMut<EffectsAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    cache.ensure_shared(&mut meshes, &mut materials);
    for h in cache.transient_vfx_meshes.drain(..) {
        meshes.remove(&h);
    }

    // 1) Бабочки
    for bf in &fx.butterflies {
        let flap = (bf.wing_phase.sin().abs() as f32).clamp(0.2, 1.0);
        let mat = cache.get_unlit_material(&mut materials, bf.color, 1.0);
        let bf_yaw = (bf.vx as f32).atan2(bf.vy as f32);
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(cache.mesh_butterfly_open.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(sim_to_world_xz(bf.x, bf.y, 1.35))
                .with_rotation(Quat::from_rotation_y(bf_yaw))
                .with_scale(Vec3::new(flap.max(0.35), 1.0, 1.0)),
        ));
    }

    // 2) Частицы
    for p in &fx.particles {
        if !p.active {
            continue;
        }
        let alpha = (p.life / p.max_life.max(0.01)).clamp(0.0, 1.0) as f32;
        let mat = cache.get_unlit_material(&mut materials, p.color, alpha);
        let r = (p.size as f32 * 0.55) * SIM_TO_WORLD;
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(cache.mesh_sphere_unit.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(sim_to_world_xz(
                p.x,
                p.y,
                (p.z_height as f32) * SIM_TO_WORLD + 0.15,
            ))
            .with_scale(Vec3::splat(r)),
        ));
    }

    // 3) Ударные волны
    for sw in &fx.shockwaves {
        if !sw.active {
            continue;
        }
        let alpha = ((sw.life / sw.max_life.max(0.01)) * 0.85).clamp(0.0, 1.0) as f32;
        let mat = cache.get_unlit_material(&mut materials, sw.color, alpha);
        let rad = (sw.radius as f32) * SIM_TO_WORLD;
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(cache.mesh_ring_unit.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(sim_to_world_xz(sw.x, sw.y, 0.04))
                .with_scale(Vec3::splat(rad.max(0.2))),
        ));
    }

    // 4) Дуги взмаха инструментом
    for sa in &fx.swing_arcs {
        if !sa.active {
            continue;
        }
        let p = (1.0 - sa.life / sa.max_life.max(0.01)).clamp(0.0, 1.0) as f32;
        let alpha = (1.0 - p) * 0.78;
        let cur_r = (sa.radius as f32) * (0.45 + p * 0.55) * SIM_TO_WORLD;
        if matches!(
            sa.shape,
            ToolZoneShape::MagnetCircle | ToolZoneShape::PulseRing
        ) {
            let mat = cache.get_unlit_material(&mut materials, sa.color, alpha);
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_ring_unit.clone()),
                MeshMaterial3d(mat),
                Transform::from_translation(sim_to_world_xz(sa.x, sa.y, 0.12))
                    .with_scale(Vec3::splat(cur_r.max(0.2))),
            ));
        } else {
            let mut mb = ColorMeshBuilder::new();
            let half_rad = ((sa.arc_deg as f32) * 0.5).to_radians().max(0.2);
            let r_in = (cur_r * 0.74).max(0.1);
            let col = sa.color.with_alpha(alpha);
            let segs = 14usize;
            for i in 0..segs {
                let t0 = (i as f32) / (segs as f32);
                let t1 = ((i + 1) as f32) / (segs as f32);
                let a0 = -half_rad + t0 * (half_rad * 2.0);
                let a1 = -half_rad + t1 * (half_rad * 2.0);
                mb.push_quad_oriented(
                    Vec3::new(a0.cos() * r_in, 0.14, a0.sin() * r_in),
                    Vec3::new(a0.cos() * cur_r, 0.14, a0.sin() * cur_r),
                    Vec3::new(a1.cos() * cur_r, 0.14, a1.sin() * cur_r),
                    Vec3::new(a1.cos() * r_in, 0.14, a1.sin() * r_in),
                    Vec3::Y,
                    col,
                );
            }
            let mh = meshes.add(mb.build());
            cache.transient_vfx_meshes.push(mh.clone());
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(mh),
                MeshMaterial3d(cache.mat_vtx_transparent.clone()),
                Transform::from_translation(sim_to_world_xz(sa.x, sa.y, 0.0))
                    .with_rotation(Quat::from_rotation_y(-(sa.look_angle as f32))),
            ));
        }
    }

    // 5) Разряды молний
    for arc in &fx.lightning_arcs {
        if !arc.active || arc.points.len() < 2 {
            continue;
        }
        let alpha = (arc.life / arc.max_life.max(0.01)).clamp(0.0, 1.0) as f32;
        let mat = cache.get_emissive_material(&mut materials, arc.color, alpha, 2.0);
        for pair in arc.points.windows(2) {
            let a = sim_to_world_xz(pair[0].x, pair[0].y, 0.65);
            let b = sim_to_world_xz(pair[1].x, pair[1].y, 0.65);
            let mid = (a + b) * 0.5;
            let len = a.distance(b).max(0.05);
            let ang = (b.z - a.z).atan2(b.x - a.x);
            commands.spawn((
                DynamicWorldFxMarker,
                Mesh3d(cache.mesh_unit_box.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(mid)
                    .with_rotation(Quat::from_rotation_y(-ang))
                    .with_scale(Vec3::new(len, 0.16, 0.16)),
            ));
        }
    }

    // 6) Летящие к улью сферы мёда
    for orb in &fx.hive_flow_orbs {
        if !orb.active {
            continue;
        }
        let pos_2d = bezier_quadratic_2d(
            Vec2::new(orb.start_x as f32, orb.start_y as f32),
            Vec2::new(orb.ctrl_x as f32, orb.ctrl_y as f32),
            Vec2::new(orb.target_x as f32, orb.target_y as f32),
            orb.progress.clamp(0.0, 1.0) as f32,
        );
        let mat = cache.get_emissive_material(&mut materials, orb.color, 1.0, 1.4);
        commands.spawn((
            DynamicWorldFxMarker,
            Mesh3d(cache.mesh_sphere_unit.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(Vec3::new(
                pos_2d.x * SIM_TO_WORLD,
                0.95 + (orb.progress as f32 * std::f32::consts::PI).sin() * 1.1,
                pos_2d.y * SIM_TO_WORLD,
            ))
            .with_scale(Vec3::splat((orb.radius as f32) * SIM_TO_WORLD * 1.4)),
        ));
    }
}

fn sync_floating_text_and_flash_ui_system(
    fx: Res<EffectsStateResource>,
    pending: Res<PendingRenderEvents>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut flash_q: Query<
        (&mut BackgroundColor, &mut Visibility),
        (
            With<ElectricFlashOverlayUi>,
            Without<FloatingTextUiSlot>,
            Without<ScreenHoneyOrbUiSlot>,
        ),
    >,
    mut orb_ui_q: Query<
        (
            &ScreenHoneyOrbUiSlot,
            &mut Node,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        (
            Without<ElectricFlashOverlayUi>,
            Without<FloatingTextUiSlot>,
        ),
    >,
    mut float_ui_q: Query<
        (
            &FloatingTextUiSlot,
            &mut Node,
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            &mut TextShadow,
            &mut Visibility,
        ),
        (
            Without<ElectricFlashOverlayUi>,
            Without<ScreenHoneyOrbUiSlot>,
        ),
    >,
) {
    // 1) Электрическая вспышка экрана
    if let Ok((mut bg, mut vis)) = flash_q.single_mut() {
        let a = (pending.electric_flash_alpha * 0.28).clamp(0.0, 0.45) as f32;
        if a > 0.008 {
            let (r, g, b) = THEME.effects.electric_flash_rgb;
            bg.0 = Color::srgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a);
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }

    // 2) Сферы мёда, летящие к HUD-счётчику
    for (slot, mut node, mut bg, mut vis) in &mut orb_ui_q {
        if let Some(orb) = fx.screen_honey_orbs.get(slot.0).filter(|o| o.active) {
            let pos = bezier_quadratic_2d(
                Vec2::new(orb.start_x as f32, orb.start_y as f32),
                Vec2::new(orb.ctrl_x as f32, orb.ctrl_y as f32),
                Vec2::new(orb.target_x as f32, orb.target_y as f32),
                orb.progress.clamp(0.0, 1.0) as f32,
            );
            node.left = Val::Px(pos.x);
            node.top = Val::Px(pos.y);
            if bg.0 != orb.color {
                bg.0 = orb.color;
            }
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }

    // 3) Проекция всплывающих чисел урона/пыльцы на экран поверх 3D
    let cam = cam_q.single().ok();
    for (slot, mut node, mut text, mut font, mut color, mut shadow, mut vis) in &mut float_ui_q {
        let Some((camera, cam_tf)) = cam else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        let Some(ft) = fx.floating_texts.get(slot.0).filter(|f| f.active) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        let world_pos = sim_to_world_xz(ft.x, ft.y, 1.45);
        if let Ok(vp) = camera.world_to_viewport(cam_tf, world_pos) {
            let life_ratio = (ft.life / ft.max_life.max(0.01)).clamp(0.0, 1.0) as f32;
            let alpha = if life_ratio < 0.25 {
                life_ratio / 0.25
            } else {
                1.0
            };
            let base_px = if ft.priority == FloatingTextPriority::Crit {
                THEME.effects.crit_font_px
            } else {
                THEME.effects.routine_font_px
            };
            node.left = Val::Px(vp.x - 24.0);
            node.top = Val::Px(vp.y - 12.0);
            let safe = normalize_vfx_text(&ft.text);
            if **text != safe {
                **text = safe;
            }
            let target_font = FontSize::Px((base_px * (ft.scale as f32)).clamp(11.0, 32.0));
            if font.font_size != target_font {
                font.font_size = target_font;
            }
            let target_col = ft.color.with_alpha(alpha);
            if color.0 != target_col {
                color.0 = target_col;
            }
            let target_shadow = THEME.effects.float_stroke.with_alpha(alpha * 0.92);
            if shadow.color != target_shadow {
                shadow.color = target_shadow;
            }
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

/// Bevy-плагин рендера всех эффектов поля, жетонов, телеграфов и мировых событий (`GAME-RENDER-EFFECTS`).
pub struct EffectsRenderPlugin;

impl Plugin for EffectsRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EffectsStateResource>()
            .init_resource::<EffectsAssetCache>()
            .add_systems(Startup, spawn_float_ui_and_overlays)
            .add_systems(
                Update,
                (
                    sync_effects_drain_and_step_system,
                    sync_tool_zone_and_hive_arrow_system,
                    sync_world_event_fx_entities_system,
                    sync_transient_vfx_meshes_system,
                )
                    .chain()
                    .in_set(GameUpdateSet::Render),
            )
            .add_systems(
                PostUpdate,
                sync_floating_text_and_flash_ui_system
                    .after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roymed_core::global_catalog;

    #[test]
    fn builds_meshes_for_all_tools_and_ability_tokens() {
        let cat = global_catalog().expect("catalog");
        for tool in &cat.equipment.tools {
            let mesh = build_tool_zone_mesh(
                tool,
                THEME.effects.tool_zone_ok_fill,
                THEME.effects.tool_zone_ok_stroke,
            );
            assert!(
                mesh.count_vertices() > 6,
                "empty tool zone mesh for {:?}",
                tool.id
            );
        }

        let abilities = [
            AbilityKind::Haste,
            AbilityKind::Focus,
            AbilityKind::Melody,
            AbilityKind::Bomb,
            AbilityKind::HoneyMark,
            AbilityKind::PollenMark,
            AbilityKind::Inspire,
            AbilityKind::BlueBoost,
            AbilityKind::RedBoost,
            AbilityKind::WhiteBoost,
            AbilityKind::TabbyLove,
            AbilityKind::Beamstorm,
            AbilityKind::GumdropBarrage,
            AbilityKind::RedPulse,
            AbilityKind::BluePulse,
            AbilityKind::FestiveGift,
            AbilityKind::MindHack,
        ];
        for kind in abilities {
            let mesh = build_ability_token_mesh(kind, THEME.ui.gold);
            assert!(mesh.count_vertices() >= 24, "empty token {:?}", kind);
        }
    }

    #[test]
    fn bezier_and_utf8_vfx_text_behave_cleanly() {
        let mid = bezier_quadratic_2d(
            Vec2::new(0.0, 0.0),
            Vec2::new(50.0, -100.0),
            Vec2::new(100.0, 0.0),
            0.5,
        );
        assert!((mid.x - 50.0).abs() < 1e-4);
        assert!((mid.y + 50.0).abs() < 1e-4);
        assert_eq!(normalize_vfx_text("КРИТ! +42\u{00a0}мёда"), "КРИТ! +42 мёда");
        assert_eq!(normalize_vfx_text("CRIT! +42 honey"), "CRIT! +42 honey");
    }
}
