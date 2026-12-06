//! Рендер цветов поля: 1:1 логика фаз/ключей (`src/game/render/flowers.ts` L1–1013)
//! + гибридная 3D-генерация low-poly мешей с вершинными цветами и оверлеями Bevy `0.20.1`.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use roymed_core::engine::FlowerEntity as SimFlowerEntity;
use roymed_core::logic::{
    get_active_buff_stacks, get_current_tool, is_backpack_full, is_point_in_tool_zone,
};
use roymed_core::types::{
    BuffId, FieldId, FlowerSpecialType, FlowerStyle, GamePhase, PollenColor,
};

use crate::app::SimEngineResource;
use crate::theme::{FlowerPalette, GraphicsSettings, THEME};

use super::mesh_builder::ColorMeshBuilder;
use super::types::{
    sim_to_world_xz, BillboardSprite, FlowerPhase, FlowerRenderState, FlowerToolHighlight,
    FlowerVisual, GameUpdateSet, SIM_TO_WORLD,
};

const FLOWER_FOLIAGE_GREEN: Color = Color::srgb_u8(0x16, 0xA3, 0x4A);
const FLOWER_FOLIAGE_LIGHT: Color = Color::srgb_u8(0x4A, 0xDE, 0x80);
const FLOWER_FOLIAGE_MID: Color = Color::srgb_u8(0x22, 0xC5, 0x5E);
const FLOWER_WILTED_GREEN: Color = Color::srgb_u8(0x94, 0xA3, 0xB8);
const FLOWER_SOIL_COLOR: Color = Color::srgba(101.0 / 255.0, 67.0 / 255.0, 33.0 / 255.0, 0.85);
const FLOWER_STUB_NEUTRAL: Color = Color::srgb_u8(0x85, 0x9E, 0x6E);
const FLOWER_STUB_MUSHROOM: Color = Color::srgb_u8(0xD6, 0xD3, 0xD1);
const MUSHROOM_STALK_CREAM: Color = Color::srgb_u8(0xFE, 0xF3, 0xC7);
const MUSHROOM_STALK_WILTED: Color = Color::srgb_u8(0xCB, 0xD5, 0xE1);
const SUNFLOWER_PETAL_YELLOW: Color = Color::srgb_u8(0xFD, 0xE0, 0x47);
const SUNFLOWER_PETAL_SHADE: Color = Color::srgb_u8(0xF5, 0x9E, 0x0B);
const SUNFLOWER_SEED_DOT: Color = Color::srgb_u8(0xB4, 0x53, 0x09);
const STRAWBERRY_BERRY_RED: Color = Color::srgb_u8(0xE1, 0x1D, 0x48);
const CACTUS_PAD_GREEN: Color = Color::srgb_u8(0x15, 0x80, 0x3D);
const PEPPER_HOT_CENTER: Color = Color::srgb_u8(0xFA, 0xCC, 0x15);
const BLOOMP_SPARKLE_COLOR: Color = Color::srgb_u8(0xFE, 0xF9, 0xC3);
const BLOOMP_RING_COLOR: Color = Color::srgba(254.0 / 255.0, 240.0 / 255.0, 138.0 / 255.0, 0.82);

#[inline]
pub fn flower_style_key(style: FlowerStyle) -> &'static str {
    match style {
        FlowerStyle::Dandelion => "dandelion",
        FlowerStyle::Sunflower => "sunflower",
        FlowerStyle::Mushroom => "mushroom",
        FlowerStyle::BlueFlower => "blue_flower",
        FlowerStyle::Clover => "clover",
        FlowerStyle::Spider => "spider",
        FlowerStyle::Strawberry => "strawberry",
        FlowerStyle::Bamboo => "bamboo",
        FlowerStyle::Pineapple => "pineapple",
        FlowerStyle::Stump => "stump",
        FlowerStyle::Pumpkin => "pumpkin",
        FlowerStyle::PineTree => "pine_tree",
        FlowerStyle::Cactus => "cactus",
        FlowerStyle::Rose => "rose",
        FlowerStyle::Coconut => "coconut",
        FlowerStyle::MountainTop => "mountain_top",
        FlowerStyle::Pepper => "pepper",
    }
}

#[inline]
pub fn pollen_color_key(color: PollenColor) -> &'static str {
    match color {
        PollenColor::White => "white",
        PollenColor::Blue => "blue",
        PollenColor::Red => "red",
    }
}

#[inline]
pub fn flower_special_key(special: FlowerSpecialType) -> &'static str {
    match special {
        FlowerSpecialType::Normal => "normal",
        FlowerSpecialType::Rich => "rich",
        FlowerSpecialType::Golden => "golden",
    }
}

#[inline]
pub fn flower_phase_key(phase: FlowerPhase) -> &'static str {
    match phase {
        FlowerPhase::Full => "full",
        FlowerPhase::Mid => "mid",
        FlowerPhase::Low => "low",
        FlowerPhase::Empty => "empty",
        FlowerPhase::Sprout => "sprout",
        FlowerPhase::Bud => "bud",
        FlowerPhase::BloomPop => "bloomPop",
    }
}

#[inline]
pub fn is_flower_active_phase(phase: FlowerPhase) -> bool {
    matches!(
        phase,
        FlowerPhase::Full | FlowerPhase::Mid | FlowerPhase::Low | FlowerPhase::BloomPop
    )
}

/// Возвращает базовый `drawSize` в пикселях TS-мира (`src/game/engine.ts` L834–839).
#[inline]
pub fn get_flower_draw_size(special_type: FlowerSpecialType) -> f64 {
    match special_type {
        FlowerSpecialType::Golden => THEME.scales.flower_draw_golden,
        FlowerSpecialType::Rich => THEME.scales.flower_draw_special,
        FlowerSpecialType::Normal => THEME.scales.flower_draw_normal,
    }
}

/// Вычисляет текущую фазу роста/сбора цветка (`src/game/render/flowers.ts` L671–687).
pub fn get_flower_phase(f: &SimFlowerEntity) -> FlowerPhase {
    if f.pollen > 0.5 && f.layers > 0 {
        if f.bloom_pop > 0.01 {
            return FlowerPhase::BloomPop;
        }
        let by_pollen = f.pollen / f.max_pollen.max(1.0);
        let by_layers = if f.max_layers > 0 {
            (f.layers as f64) / (f.max_layers as f64)
        } else {
            1.0
        };
        let ratio = by_pollen.max(by_layers);
        if ratio >= 0.67 {
            return FlowerPhase::Full;
        }
        if ratio >= 0.34 {
            return FlowerPhase::Mid;
        }
        return FlowerPhase::Low;
    }

    let regrow_progress =
        1.0 - (f.regrow_timer / f.regrow_duration.max(0.1)).clamp(0.0, 1.0);
    if regrow_progress < 0.32 {
        FlowerPhase::Empty
    } else if regrow_progress < 0.68 {
        FlowerPhase::Sprout
    } else {
        FlowerPhase::Bud
    }
}

/// Канонический ключ кеша визуала цветка (`src/game/render/flowers.ts` L689–702).
pub fn get_flower_phase_sprite_key(
    style: FlowerStyle,
    pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
) -> String {
    let tier_clamped = tier.min(2);
    let effective_style = if special_type == FlowerSpecialType::Golden {
        FlowerStyle::Dandelion
    } else {
        style
    };
    let phase_s = flower_phase_key(phase);
    let style_s = flower_style_key(effective_style);
    if matches!(phase, FlowerPhase::Empty | FlowerPhase::Sprout) {
        return format!("{phase_s}_{style_s}_k{tier_clamped}");
    }
    let effective_color = if special_type == FlowerSpecialType::Golden {
        PollenColor::White
    } else {
        pollen_color
    };
    let special_s = flower_special_key(special_type);
    let color_s = pollen_color_key(effective_color);
    format!("{phase_s}_{special_s}_{style_s}_{color_s}_k{tier_clamped}")
}

/// Вычисляет итоговый масштаб цветка (`src/game/render/flowers.ts` L823–866), с заметной разницей фаз и слоёв.
pub fn compute_flower_scale(
    f: &SimFlowerEntity,
    phase: FlowerPhase,
    is_tool_target: bool,
) -> f64 {
    let active = is_flower_active_phase(phase);
    let mut scale = if phase == FlowerPhase::BloomPop {
        1.06 + (f.bloom_pop.min(1.0) * std::f64::consts::PI).sin() * 0.26
    } else if active {
        let ratio = (f.pollen / f.max_pollen.max(1.0)).clamp(0.20, 1.0);
        let layer_ratio = if f.max_layers > 0 {
            ((f.layers as f64) / (f.max_layers as f64)).max(0.24)
        } else {
            1.0
        };
        let fullness = ratio.max(layer_ratio);
        let layer_bonus = ((f.layers.saturating_sub(1)).min(6) as f64) * 0.055;
        match phase {
            FlowerPhase::Low => 0.70 + 0.10 * fullness + layer_bonus * 0.25,
            FlowerPhase::Mid => 0.84 + 0.10 * fullness + layer_bonus * 0.6,
            _ => 0.94 + 0.10 * fullness + layer_bonus,
        }
    } else if phase == FlowerPhase::Empty {
        0.58
    } else if phase == FlowerPhase::Sprout {
        0.74
    } else {
        0.86
    };

    if is_tool_target {
        scale *= 1.045;
    }
    if f.special_type == FlowerSpecialType::Golden {
        scale *= THEME.scales.flower_golden_scale_bonus;
    }

    let bounce = if f.bounce > 0.01 { f.bounce } else { 0.0 };
    scale *= 1.0 + bounce * 0.16;
    scale
}

/// Вычисляет угол раскачивания стебля от ветра (`src/game/render/flowers.ts` L868).
#[inline]
pub fn compute_flower_sway_angle(id: u64, elapsed_sec: f64, active: bool) -> f64 {
    (elapsed_sec * 2.1 + (id as f64) * 0.67).sin()
        * if active { THEME.scales.flower_sway_active } else { THEME.scales.flower_sway_idle }
}

/// Высота подпрыгивания при сборе пыльцы в 2D-пикселях (положительная вверх для Bevy Y).
#[inline]
pub fn compute_flower_hop_px(bounce: f64) -> f64 {
    if bounce > 0.01 {
        bounce * 5.8
    } else {
        0.0
    }
}

/// Коэффициент перевода радиусов 64x64 канвас-штампа в мировые единицы Bevy при базовом `drawSize`.
#[inline]
fn stamp_px_to_world(draw_size_px: f64) -> f32 {
    ((draw_size_px / THEME.scales.flower_stamp_width) as f32) * SIM_TO_WORLD
}

fn blend_color(a: Color, b: Color, t: f32) -> Color {
    let sa = Srgba::from(a);
    let sb = Srgba::from(b);
    let u = t.clamp(0.0, 1.0);
    Color::srgba(
        sa.red + (sb.red - sa.red) * u,
        sa.green + (sb.green - sa.green) * u,
        sa.blue + (sb.blue - sa.blue) * u,
        sa.alpha + (sb.alpha - sa.alpha) * u,
    )
}

fn blend_flower_palette(a: FlowerPalette, b: FlowerPalette, t: f32) -> FlowerPalette {
    FlowerPalette {
        petal: blend_color(a.petal, b.petal, t),
        highlight: blend_color(a.highlight, b.highlight, t),
        shade: blend_color(a.shade, b.shade, t),
        core: blend_color(a.core, b.core, t),
        core_shine: blend_color(a.core_shine, b.core_shine, t),
    }
}

fn pick_flower_palette(pollen_color: PollenColor, special_type: FlowerSpecialType) -> FlowerPalette {
    if special_type == FlowerSpecialType::Golden {
        THEME.flowers.palettes.golden
    } else {
        THEME.flowers.palettes.by_pollen_color(pollen_color)
    }
}

fn core_color_for(
    style: FlowerStyle,
    pal: FlowerPalette,
    special_type: FlowerSpecialType,
    is_wilted: bool,
) -> Color {
    if is_wilted {
        return pal.core;
    }
    match special_type {
        FlowerSpecialType::Rich => THEME.flowers.special_cores.rich,
        _ => match style {
            FlowerStyle::Sunflower => THEME.flowers.special_cores.sunflower,
            FlowerStyle::Pumpkin => THEME.flowers.special_cores.pumpkin,
            FlowerStyle::Pineapple => THEME.flowers.special_cores.pineapple,
            FlowerStyle::Cactus => THEME.flowers.special_cores.cactus,
            FlowerStyle::Coconut => THEME.flowers.special_cores.coconut,
            FlowerStyle::Pepper => THEME.flowers.special_cores.pepper,
            _ => pal.core,
        },
    }
}

/// Добавляет 3D-бутон (`drawBudHead` из `flowers.ts` L531–564).
fn append_bud_3d(
    mb: &mut ColorMeshBuilder,
    center: Vec3,
    r: f32,
    style: FlowerStyle,
    pal: FlowerPalette,
) {
    // Зелёная звёздочка чашелистика у основания бутона
    for i in 0..4usize {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_2 + 0.35;
        mb.push_petal_blade(
            center + Vec3::new(0.0, -r * 0.24, 0.0),
            ang,
            r * 0.68,
            r * 0.26,
            r * 0.14,
            r * 0.08,
            FLOWER_FOLIAGE_GREEN,
            FLOWER_FOLIAGE_LIGHT,
        );
    }
    mb.push_oriented_ellipsoid(
        center + Vec3::new(0.0, -r * 0.22, 0.0),
        Vec3::new(r * 0.56, r * 0.28, r * 0.56),
        0.0,
        0.0,
        0.0,
        3,
        8,
        FLOWER_FOLIAGE_GREEN,
    );
    // Закрытый набухающий бутон с плавным переходом оттенка
    let outer_c = if style == FlowerStyle::Mushroom {
        pal.petal
    } else {
        pal.shade
    };
    mb.push_oriented_ellipsoid(
        center + Vec3::new(0.0, r * 0.16, 0.0),
        Vec3::new(r * 0.54, r * 0.72, r * 0.54),
        0.0,
        0.0,
        0.0,
        4,
        12,
        outer_c,
    );
    mb.push_dome(
        center + Vec3::new(0.0, r * 0.18, 0.0),
        Vec3::new(r * 0.44, r * 0.62, r * 0.44),
        0.0,
        0.0,
        0.0,
        3,
        10,
        pal.petal,
    );
    mb.push_oriented_ellipsoid(
        center + Vec3::new(-r * 0.12, r * 0.48, r * 0.16),
        Vec3::new(r * 0.16, r * 0.22, r * 0.16),
        0.0,
        0.0,
        0.0,
        2,
        6,
        pal.highlight,
    );
}

/// Добавляет скульптурный 3D-цветок по стилю (`drawBlossomShape` из `flowers.ts` L9–461).
fn append_blossom_3d(
    mb: &mut ColorMeshBuilder,
    center: Vec3,
    r: f32,
    style: FlowerStyle,
    pal: FlowerPalette,
    special_type: FlowerSpecialType,
    is_wilted: bool,
) {
    let core_c = core_color_for(style, pal, special_type, is_wilted);

    // Скульптурные листики-основание под соцветием (кроме гриба и кактуса)
    if !matches!(style, FlowerStyle::Mushroom | FlowerStyle::Cactus) {
        let leaf_base = if is_wilted {
            FLOWER_WILTED_GREEN
        } else {
            FLOWER_FOLIAGE_GREEN
        };
        let leaf_tip = if is_wilted {
            FLOWER_WILTED_GREEN
        } else {
            FLOWER_FOLIAGE_LIGHT
        };
        for ang in [-2.65_f32, -0.48_f32] {
            mb.push_petal_blade(
                center + Vec3::new(0.0, -r * 0.26, r * 0.08),
                ang,
                r * 0.96,
                r * 0.36,
                r * 0.12,
                -r * 0.06,
                leaf_base,
                leaf_tip,
            );
        }
    }

    match style {
        FlowerStyle::Mushroom => {
            let stalk_c = if is_wilted {
                MUSHROOM_STALK_WILTED
            } else {
                MUSHROOM_STALK_CREAM
            };
            mb.push_tapered_cylinder(
                Vec2::new(center.x, center.z),
                center.y - r * 0.54,
                center.y + r * 0.08,
                r * 0.34,
                r * 0.23,
                12,
                stalk_c,
                false,
            );
            mb.push_ring_band(
                center + Vec3::new(0.0, -r * 0.16, 0.0),
                r * 0.23,
                r * 0.36,
                r * 0.08,
                10,
                ColorMeshBuilder::shade_color(stalk_c, 0.92),
            );
            // Пластинки под шляпкой
            mb.push_oriented_ellipsoid(
                center + Vec3::new(0.0, r * 0.03, 0.0),
                Vec3::new(r * 0.92, r * 0.16, r * 0.92),
                0.0,
                0.0,
                0.0,
                4,
                14,
                pal.shade,
            );
            // Пышный купол шляпки с плотным основанием
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.04, 0.0),
                Vec3::new(r * 1.0, r * 0.72, r * 1.0),
                0.0,
                0.0,
                0.0,
                5,
                16,
                pal.petal,
            );
            // Пятнышки на шляпке
            let dot_c = if is_wilted {
                pal.highlight
            } else if pal.petal == Color::WHITE || pal.petal == THEME.flowers.palettes.white.petal
            {
                THEME.flowers.special_cores.mushroom_dot_on_white
            } else {
                THEME.flowers.special_cores.mushroom_dot_default
            };
            for (dx, dy, dz, dr) in [
                (-0.46_f32, 0.38_f32, 0.34_f32, 0.20_f32),
                (0.42, 0.36, 0.28, 0.18),
                (0.02, 0.64, -0.24, 0.17),
                (-0.34, 0.44, -0.38, 0.15),
                (0.28, 0.54, -0.30, 0.14),
            ] {
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(dx * r, dy * r, dz * r),
                    Vec3::splat(r * dr),
                    0.0,
                    0.0,
                    0.0,
                    3,
                    8,
                    dot_c,
                );
            }
        }
        FlowerStyle::Sunflower => {
            let white_ref = THEME.flowers.palettes.white.petal;
            let outer_color = if is_wilted {
                pal.petal
            } else if pal.petal == white_ref {
                SUNFLOWER_PETAL_YELLOW
            } else {
                pal.petal
            };
            let outer_shade = if is_wilted {
                pal.shade
            } else if pal.petal == white_ref {
                SUNFLOWER_PETAL_SHADE
            } else {
                pal.shade
            };
            let petals = 14usize;
            for p in 0..petals {
                let ang = (p as f32) * std::f32::consts::TAU / (petals as f32);
                let base_col = if p % 2 == 0 { outer_shade } else { ColorMeshBuilder::shade_color(outer_shade, 0.90) };
                mb.push_petal_blade(
                    center + Vec3::new(ang.cos() * r * 0.26, r * 0.05, ang.sin() * r * 0.26),
                    ang,
                    r * 0.82,
                    r * 0.30,
                    r * 0.12,
                    -r * 0.04,
                    base_col,
                    outer_color,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.06, 0.0),
                Vec3::new(r * 0.48, r * 0.28, r * 0.48),
                0.0,
                0.0,
                0.0,
                4,
                14,
                core_c,
            );
            let seed_c = if is_wilted {
                pal.core_shine
            } else {
                SUNFLOWER_SEED_DOT
            };
            for i in 0..6usize {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(a.cos() * r * 0.24, r * 0.26, a.sin() * r * 0.24),
                    Vec3::splat(r * 0.075),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    6,
                    seed_c,
                );
            }
            mb.push_oriented_ellipsoid(
                center + Vec3::new(0.0, r * 0.32, 0.0),
                Vec3::splat(r * 0.09),
                0.0,
                0.0,
                0.0,
                2,
                6,
                pal.core_shine,
            );
        }
        FlowerStyle::Clover => {
            for p in 0..4usize {
                let ang = (p as f32) * std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_4;
                for lobe in [-0.20_f32, 0.20] {
                    mb.push_petal_blade(
                        center + Vec3::new(0.0, r * 0.04, 0.0),
                        ang + lobe,
                        r * 0.84,
                        r * 0.42,
                        r * 0.14,
                        -r * 0.04,
                        pal.shade,
                        pal.petal,
                    );
                }
                let px = ang.cos() * r * 0.38;
                let pz = ang.sin() * r * 0.38;
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(px, r * 0.18, pz),
                    Vec3::new(r * 0.14, r * 0.06, r * 0.14),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    6,
                    pal.highlight,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.14, 0.0),
                Vec3::new(r * 0.25, r * 0.18, r * 0.25),
                0.0,
                0.0,
                0.0,
                3,
                10,
                core_c,
            );
        }
        FlowerStyle::Spider | FlowerStyle::MountainTop => {
            let pts = if style == FlowerStyle::MountainTop {
                12
            } else {
                16
            };
            let inner_r = if style == FlowerStyle::MountainTop {
                0.42
            } else {
                0.34
            };
            mb.push_star_prism(
                center + Vec3::new(0.0, r * 0.07, 0.0),
                pts,
                r,
                r * inner_r,
                r * 0.16,
                -std::f32::consts::FRAC_PI_2,
                pal.petal,
                pal.shade,
            );
            for p in 0..(pts / 2) {
                let ang = (p as f32) * std::f32::consts::TAU / ((pts / 2) as f32);
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.14, 0.0),
                    ang,
                    r * 0.72,
                    r * 0.22,
                    r * 0.18,
                    r * 0.04,
                    pal.petal,
                    pal.highlight,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.16, 0.0),
                Vec3::new(r * 0.28, r * 0.18, r * 0.28),
                0.0,
                0.0,
                0.0,
                3,
                8,
                core_c,
            );
            if style == FlowerStyle::MountainTop && !is_wilted {
                mb.push_faceted_gem(
                    center + Vec3::new(0.0, r * 0.42, 0.0),
                    r * 0.16,
                    r * 0.34,
                    6,
                    pal.core_shine,
                    core_c,
                );
            } else {
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(-r * 0.08, r * 0.32, -r * 0.06),
                    Vec3::splat(r * 0.1),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    5,
                    pal.core_shine,
                );
            }
        }
        FlowerStyle::Rose => {
            mb.push_oriented_ellipsoid(
                center + Vec3::new(0.0, r * 0.02, 0.0),
                Vec3::new(r * 0.88, r * 0.14, r * 0.84),
                0.0,
                0.0,
                0.0,
                3,
                10,
                pal.shade,
            );
            for p in 0..5usize {
                let ang = (p as f32) * std::f32::consts::TAU / 5.0;
                mb.push_petal_blade(
                    center + Vec3::new(ang.cos() * r * 0.14, r * 0.08, ang.sin() * r * 0.14),
                    ang,
                    r * 0.86,
                    r * 0.56,
                    r * 0.22,
                    r * 0.06,
                    pal.shade,
                    pal.petal,
                );
            }
            for p in 0..5usize {
                let ang = (p as f32) * std::f32::consts::TAU / 5.0 + 0.42;
                mb.push_petal_blade(
                    center + Vec3::new(ang.cos() * r * 0.08, r * 0.20, ang.sin() * r * 0.08),
                    ang,
                    r * 0.56,
                    r * 0.38,
                    r * 0.24,
                    r * 0.16,
                    pal.petal,
                    pal.highlight,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.26, 0.0),
                Vec3::new(r * 0.26, r * 0.24, r * 0.26),
                0.0,
                0.0,
                0.0,
                3,
                8,
                core_c,
            );
        }
        FlowerStyle::Strawberry => {
            for p in 0..5usize {
                let ang = (p as f32) * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.06, 0.0),
                    ang,
                    r * 0.82,
                    r * 0.46,
                    r * 0.14,
                    0.0,
                    pal.petal,
                    pal.highlight,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.12, 0.0),
                Vec3::new(r * 0.28, r * 0.20, r * 0.28),
                0.0,
                0.0,
                0.0,
                3,
                8,
                core_c,
            );
            if !is_wilted {
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(r * 0.52, r * 0.12, r * 0.36),
                    Vec3::new(r * 0.22, r * 0.26, r * 0.22),
                    0.0,
                    0.0,
                    0.0,
                    3,
                    8,
                    STRAWBERRY_BERRY_RED,
                );
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(r * 0.52, r * 0.35, r * 0.36),
                    Vec3::new(r * 0.17, r * 0.07, r * 0.17),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    6,
                    FLOWER_FOLIAGE_MID,
                );
                for (sx, sy, sz) in [(-0.10_f32, 0.06_f32, 0.18_f32), (0.09, -0.02, 0.17), (0.0, 0.16, 0.19)] {
                    mb.push_oriented_ellipsoid(
                        center + Vec3::new(r * (0.52 + sx), r * (0.12 + sy), r * (0.36 + sz)),
                        Vec3::splat(r * 0.045),
                        0.0,
                        0.0,
                        0.0,
                        2,
                        5,
                        SUNFLOWER_PETAL_YELLOW,
                    );
                }
            }
        }
        FlowerStyle::Bamboo => {
            for ang in [-2.2_f32, -0.9, 0.35, 1.55] {
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.06, 0.0),
                    ang,
                    r * 0.90,
                    r * 0.30,
                    r * 0.16,
                    -r * 0.05,
                    pal.shade,
                    pal.petal,
                );
            }
            let shoot_c = if is_wilted { FLOWER_WILTED_GREEN } else { FLOWER_FOLIAGE_MID };
            mb.push_tapered_cylinder(
                Vec2::new(center.x, center.z),
                center.y + r * 0.05,
                center.y + r * 0.50,
                r * 0.19,
                r * 0.15,
                8,
                shoot_c,
                true,
            );
            mb.push_ring_band(
                center + Vec3::new(0.0, r * 0.24, 0.0),
                r * 0.15,
                r * 0.22,
                r * 0.06,
                8,
                core_c,
            );
            mb.push_ring_band(
                center + Vec3::new(0.0, r * 0.42, 0.0),
                r * 0.14,
                r * 0.20,
                r * 0.05,
                8,
                core_c,
            );
        }
        FlowerStyle::PineTree => {
            for ang in [-2.2_f32, -0.9, 0.35, 1.65] {
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.06, 0.0),
                    ang,
                    r * 0.82,
                    r * 0.34,
                    r * 0.12,
                    -r * 0.04,
                    pal.shade,
                    pal.petal,
                );
            }
            mb.push_tapered_cylinder(
                Vec2::new(center.x, center.z),
                center.y + r * 0.06,
                center.y + r * 0.36,
                r * 0.34,
                r * 0.10,
                8,
                core_c,
                true,
            );
            mb.push_tapered_cylinder(
                Vec2::new(center.x, center.z),
                center.y + r * 0.26,
                center.y + r * 0.56,
                r * 0.24,
                r * 0.05,
                8,
                pal.highlight,
                true,
            );
            mb.push_faceted_gem(
                center + Vec3::new(0.0, r * 0.62, 0.0),
                r * 0.10,
                r * 0.20,
                5,
                pal.core_shine,
                pal.highlight,
            );
        }
        FlowerStyle::Pumpkin => {
            for p in 0..6usize {
                let ang = (p as f32) * std::f32::consts::TAU / 6.0;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.05, 0.0),
                    ang,
                    r * 0.84,
                    r * 0.40,
                    r * 0.10,
                    -r * 0.04,
                    pal.shade,
                    pal.petal,
                );
            }
            for rib in 0..6usize {
                let ang = (rib as f32) * std::f32::consts::TAU / 6.0;
                let lobe_col = if rib % 2 == 0 { core_c } else { pal.shade };
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(ang.cos() * r * 0.14, r * 0.24, ang.sin() * r * 0.14),
                    Vec3::new(r * 0.26, r * 0.26, r * 0.28),
                    -ang,
                    0.0,
                    0.0,
                    3,
                    8,
                    lobe_col,
                );
            }
            let tendril_c = if is_wilted { FLOWER_WILTED_GREEN } else { FLOWER_FOLIAGE_GREEN };
            mb.push_capsule_segment(
                center + Vec3::new(0.0, r * 0.44, 0.0),
                center + Vec3::new(r * 0.08, r * 0.64, -r * 0.05),
                r * 0.08,
                r * 0.045,
                6,
                tendril_c,
            );
            mb.push_torus_arc(
                center + Vec3::new(r * 0.16, r * 0.56, -r * 0.08),
                r * 0.12,
                r * 0.032,
                0.0,
                std::f32::consts::PI * 1.35,
                8,
                5,
                0.4,
                0.3,
                0.0,
                FLOWER_FOLIAGE_LIGHT,
            );
        }
        FlowerStyle::Pineapple => {
            for p in 0..6usize {
                let ang = (p as f32) * std::f32::consts::TAU / 6.0;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.05, 0.0),
                    ang,
                    r * 0.84,
                    r * 0.36,
                    r * 0.10,
                    -r * 0.04,
                    pal.shade,
                    pal.petal,
                );
            }
            mb.push_oriented_ellipsoid(
                center + Vec3::new(0.0, r * 0.24, 0.0),
                Vec3::new(r * 0.36, r * 0.30, r * 0.35),
                0.0,
                0.0,
                0.0,
                4,
                10,
                core_c,
            );
            mb.push_ring_band(
                center + Vec3::new(0.0, r * 0.22, 0.0),
                r * 0.30,
                r * 0.38,
                r * 0.06,
                8,
                THEME.flowers.special_cores.pineapple,
            );
            let crown_c = if is_wilted { FLOWER_WILTED_GREEN } else { FLOWER_FOLIAGE_LIGHT };
            for i in 0..5usize {
                let ang = (i as f32) * std::f32::consts::TAU / 5.0 + 0.25;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.48, 0.0),
                    ang,
                    r * 0.44,
                    r * 0.16,
                    r * 0.28,
                    r * 0.22,
                    FLOWER_FOLIAGE_GREEN,
                    crown_c,
                );
            }
        }
        FlowerStyle::Cactus => {
            let pad_c = if is_wilted {
                FLOWER_WILTED_GREEN
            } else {
                CACTUS_PAD_GREEN
            };
            mb.push_dome(
                center + Vec3::new(0.0, -r * 0.16, 0.0),
                Vec3::new(r * 0.80, r * 0.46, r * 0.72),
                0.0,
                0.0,
                0.0,
                4,
                12,
                pad_c,
            );
            mb.push_star_prism(
                center + Vec3::new(0.0, r * 0.26, 0.0),
                10,
                r * 0.86,
                r * 0.45,
                r * 0.16,
                -std::f32::consts::FRAC_PI_2,
                pal.petal,
                pal.shade,
            );
            for p in 0..5usize {
                let ang = (p as f32) * std::f32::consts::TAU / 5.0;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.32, 0.0),
                    ang,
                    r * 0.56,
                    r * 0.26,
                    r * 0.16,
                    r * 0.08,
                    pal.petal,
                    pal.highlight,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.34, 0.0),
                Vec3::new(r * 0.28, r * 0.20, r * 0.28),
                0.0,
                0.0,
                0.0,
                3,
                8,
                core_c,
            );
        }
        FlowerStyle::Coconut => {
            for p in 0..5usize {
                let ang = (p as f32) * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.07, 0.0),
                    ang,
                    r * 0.92,
                    r * 0.34,
                    r * 0.18,
                    -r * 0.08,
                    pal.shade,
                    pal.petal,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.08, 0.0),
                Vec3::new(r * 0.34, r * 0.32, r * 0.34),
                0.0,
                0.0,
                0.0,
                4,
                12,
                core_c,
            );
            for (dx, dz) in [(-0.08_f32, 0.12_f32), (0.08, 0.12), (0.0, 0.21)] {
                mb.push_oriented_ellipsoid(
                    center + Vec3::new(dx * r, r * 0.36, dz * r),
                    Vec3::splat(r * 0.048),
                    0.0,
                    0.0,
                    0.0,
                    2,
                    5,
                    THEME.world.coconut_fruit,
                );
            }
        }
        FlowerStyle::Pepper => {
            for p in 0..4usize {
                let ang = (p as f32) * std::f32::consts::FRAC_PI_2;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.06, 0.0),
                    ang,
                    r * 0.80,
                    r * 0.42,
                    r * 0.14,
                    -r * 0.04,
                    pal.shade,
                    pal.petal,
                );
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.12, 0.0),
                Vec3::new(r * 0.32, r * 0.22, r * 0.30),
                0.0,
                0.0,
                0.0,
                3,
                8,
                core_c,
            );
            mb.push_capsule_segment(
                center + Vec3::new(-r * 0.18, r * 0.22, 0.0),
                center + Vec3::new(r * 0.26, r * 0.36, r * 0.18),
                r * 0.14,
                r * 0.04,
                8,
                PEPPER_HOT_CENTER,
            );
            mb.push_oriented_ellipsoid(
                center + Vec3::new(0.0, r * 0.34, 0.0),
                Vec3::splat(r * 0.13),
                0.0,
                0.0,
                0.0,
                2,
                6,
                PEPPER_HOT_CENTER,
            );
        }
        FlowerStyle::Dandelion | FlowerStyle::Stump | FlowerStyle::BlueFlower => {
            let petals = match style {
                FlowerStyle::Dandelion => 10usize,
                FlowerStyle::Stump => 6usize,
                _ => 5usize,
            };
            let p_len = if style == FlowerStyle::Dandelion {
                r * 0.88
            } else {
                r * 0.90
            };
            let p_w = if style == FlowerStyle::Dandelion {
                r * 0.28
            } else {
                r * 0.44
            };
            for p in 0..petals {
                let ang =
                    (p as f32) * std::f32::consts::TAU / (petals as f32) - std::f32::consts::FRAC_PI_2;
                mb.push_petal_blade(
                    center + Vec3::new(0.0, r * 0.05, 0.0),
                    ang,
                    p_len,
                    p_w,
                    r * 0.16,
                    r * 0.02,
                    pal.shade,
                    pal.petal,
                );
            }
            if style == FlowerStyle::BlueFlower {
                mb.push_ring_band(
                    center + Vec3::new(0.0, r * 0.18, 0.0),
                    r * 0.24,
                    r * 0.44,
                    r * 0.12,
                    12,
                    pal.highlight,
                );
            } else if style == FlowerStyle::Dandelion {
                for p in 0..6usize {
                    let ang = (p as f32) * std::f32::consts::TAU / 6.0 + 0.26;
                    mb.push_petal_blade(
                        center + Vec3::new(0.0, r * 0.14, 0.0),
                        ang,
                        r * 0.58,
                        r * 0.22,
                        r * 0.18,
                        r * 0.12,
                        pal.petal,
                        pal.highlight,
                    );
                }
            }
            mb.push_dome(
                center + Vec3::new(0.0, r * 0.15, 0.0),
                Vec3::new(r * 0.34, r * 0.22, r * 0.34),
                0.0,
                0.0,
                0.0,
                3,
                10,
                core_c,
            );
            mb.push_oriented_ellipsoid(
                center + Vec3::new(-r * 0.09, r * 0.35, -r * 0.06),
                Vec3::splat(r * 0.11),
                0.0,
                0.0,
                0.0,
                2,
                6,
                pal.core_shine,
            );
        }
    }

    if special_type == FlowerSpecialType::Rich && !is_wilted {
        mb.push_faceted_gem(
            center + Vec3::new(0.0, r * 0.56, 0.0),
            r * 0.14,
            r * 0.28,
            6,
            pal.core_shine,
            core_c,
        );
    }
}

/// Строит полный 3D low-poly меш цветка для `(style, pollen_color, tier, special_type, phase)`.
pub fn build_flower_mesh_for_spec(
    style: FlowerStyle,
    pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
) -> Mesh {
    build_flower_mesh_for_spec_layered(style, pollen_color, tier, special_type, phase, 1)
}

/// Строит полный 3D low-poly меш цветка с учётом базовой многослойности `max_layers` (пышные соцветия на сложных полях).
pub fn build_flower_mesh_for_spec_layered(
    style: FlowerStyle,
    pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
    max_layers: u32,
) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let effective_style = if special_type == FlowerSpecialType::Golden {
        FlowerStyle::Dandelion
    } else {
        style
    };
    let tier = tier.min(2);
    let lush_layers = max_layers.clamp(1, 7);
    let draw_size = get_flower_draw_size(special_type);
    let px_to_world = stamp_px_to_world(draw_size);

    match phase {
        FlowerPhase::Empty => {
            // Почвенный холмик + обломанный стебелёк
            let mound_r = (8.0 + (tier as f32) * 1.4) * px_to_world;
            mb.push_dome(
                Vec3::new(0.0, 0.01, 0.0),
                Vec3::new(mound_r, 0.10, mound_r * 0.78),
                0.0,
                0.0,
                0.0,
                2,
                8,
                FLOWER_SOIL_COLOR,
            );
            let stub_c = if effective_style == FlowerStyle::Mushroom {
                FLOWER_STUB_MUSHROOM
            } else {
                FLOWER_STUB_NEUTRAL
            };
            mb.push_tapered_cylinder(
                Vec2::ZERO,
                0.05,
                0.30,
                2.2 * px_to_world,
                1.8 * px_to_world,
                6,
                stub_c,
                true,
            );
            if effective_style != FlowerStyle::Cactus {
                for ang in [-2.6_f32, -0.5_f32] {
                    mb.push_petal_blade(
                        Vec3::new(0.0, 0.14, 0.03),
                        ang,
                        7.8 * px_to_world,
                        2.8 * px_to_world,
                        0.05,
                        -0.02,
                        FLOWER_WILTED_GREEN,
                        FLOWER_WILTED_GREEN,
                    );
                }
            }
            return mb.build();
        }
        FlowerPhase::Sprout => {
            let mound_r = (9.0 + (tier as f32) * 1.4) * px_to_world;
            mb.push_dome(
                Vec3::new(0.0, 0.01, 0.0),
                Vec3::new(mound_r, 0.11, mound_r * 0.80),
                0.0,
                0.0,
                0.0,
                2,
                8,
                FLOWER_SOIL_COLOR,
            );
            let shoot_c = if effective_style == FlowerStyle::Cactus {
                FLOWER_FOLIAGE_MID
            } else {
                FLOWER_FOLIAGE_GREEN
            };
            mb.push_tapered_cylinder(
                Vec2::ZERO,
                0.06,
                0.46,
                2.3 * px_to_world,
                1.9 * px_to_world,
                6,
                shoot_c,
                true,
            );
            let leaf_span = (8.8 + (tier as f32) * 1.4) * px_to_world;
            mb.push_petal_blade(
                Vec3::new(0.0, 0.34, 0.01),
                -2.65,
                leaf_span,
                4.2 * px_to_world,
                0.09,
                0.01,
                FLOWER_FOLIAGE_GREEN,
                FLOWER_FOLIAGE_LIGHT,
            );
            mb.push_petal_blade(
                Vec3::new(0.0, 0.34, 0.01),
                -0.48,
                leaf_span,
                4.2 * px_to_world,
                0.09,
                0.01,
                FLOWER_FOLIAGE_MID,
                FLOWER_FOLIAGE_LIGHT,
            );
            return mb.build();
        }
        _ => {}
    }

    let base_pal = pick_flower_palette(pollen_color, special_type);
    let (pal, is_wilted, stem_top_y, phase_scale) = match phase {
        FlowerPhase::Low => (
            blend_flower_palette(base_pal, THEME.flowers.wilted_palette, 0.58),
            true,
            0.46_f32,
            0.66_f32,
        ),
        FlowerPhase::Mid => (
            blend_flower_palette(base_pal, THEME.flowers.wilted_palette, 0.22),
            false,
            0.53_f32,
            0.84_f32,
        ),
        FlowerPhase::BloomPop => (base_pal, false, 0.64_f32, 1.08_f32),
        _ => (base_pal, false, 0.60_f32, 1.0_f32),
    };

    let stem_color = if is_wilted {
        FLOWER_WILTED_GREEN
    } else {
        FLOWER_FOLIAGE_GREEN
    };

    // Скульптурный зелёный стебель
    mb.push_tapered_cylinder(
        Vec2::ZERO,
        0.02,
        stem_top_y,
        2.6 * px_to_world,
        2.2 * px_to_world,
        7,
        stem_color,
        true,
    );

    if phase == FlowerPhase::Bud {
        if !matches!(
            effective_style,
            FlowerStyle::Mushroom | FlowerStyle::Cactus
        ) {
            for ang in [-2.65_f32, -0.48_f32] {
                mb.push_petal_blade(
                    Vec3::new(0.0, 0.25, 0.03),
                    ang,
                    10.5 * px_to_world,
                    4.2 * px_to_world,
                    0.08,
                    -0.02,
                    FLOWER_FOLIAGE_GREEN,
                    FLOWER_FOLIAGE_LIGHT,
                );
            }
        }
        match tier {
            0 => append_bud_3d(
                &mut mb,
                Vec3::new(0.0, 0.64, 0.0),
                11.8 * px_to_world,
                effective_style,
                pal,
            ),
            1 => {
                append_bud_3d(
                    &mut mb,
                    Vec3::new(-5.0 * px_to_world, 0.52, 3.0 * px_to_world),
                    9.8 * px_to_world,
                    effective_style,
                    pal,
                );
                append_bud_3d(
                    &mut mb,
                    Vec3::new(4.8 * px_to_world, 0.70, -2.5 * px_to_world),
                    10.8 * px_to_world,
                    effective_style,
                    pal,
                );
            }
            _ => {
                append_bud_3d(
                    &mut mb,
                    Vec3::new(-7.4 * px_to_world, 0.50, 3.2 * px_to_world),
                    9.2 * px_to_world,
                    effective_style,
                    pal,
                );
                append_bud_3d(
                    &mut mb,
                    Vec3::new(7.4 * px_to_world, 0.50, 3.2 * px_to_world),
                    9.2 * px_to_world,
                    effective_style,
                    pal,
                );
                append_bud_3d(
                    &mut mb,
                    Vec3::new(0.0, 0.74, -3.0 * px_to_world),
                    12.0 * px_to_world,
                    effective_style,
                    pal,
                );
            }
        }
        return mb.build();
    }

    let head_offset = stem_top_y - 0.58;
    match tier {
        0 => append_blossom_3d(
            &mut mb,
            Vec3::new(0.0, 0.60 + head_offset, 0.0),
            13.8 * phase_scale * px_to_world,
            effective_style,
            pal,
            special_type,
            is_wilted,
        ),
        1 => {
            append_blossom_3d(
                &mut mb,
                Vec3::new(-5.5 * px_to_world, 0.50 + head_offset, 3.0 * px_to_world),
                11.4 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
            append_blossom_3d(
                &mut mb,
                Vec3::new(5.2 * px_to_world, 0.70 + head_offset, -2.5 * px_to_world),
                12.6 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
        }
        _ => {
            append_blossom_3d(
                &mut mb,
                Vec3::new(-8.2 * px_to_world, 0.48 + head_offset, 3.5 * px_to_world),
                10.6 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
            append_blossom_3d(
                &mut mb,
                Vec3::new(8.2 * px_to_world, 0.48 + head_offset, 3.5 * px_to_world),
                10.6 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
            append_blossom_3d(
                &mut mb,
                Vec3::new(0.0, 0.78 + head_offset, -3.5 * px_to_world),
                14.2 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
        }
    }

    // Дополнительная плотность и многоярусная пышность для многослойных цветов старших полей (2..7 слоёв)
    if lush_layers >= 2 {
        let extra_rings = (lush_layers - 1).min(4);
        let ring_count = (4 + extra_rings * 2) as usize;
        let ring_radius = (8.8 + (extra_rings as f32) * 1.4) * phase_scale * px_to_world;
        let leaf_c = if is_wilted {
            FLOWER_WILTED_GREEN
        } else {
            FLOWER_FOLIAGE_LIGHT
        };
        for l_idx in 0..4usize {
            let ang = (l_idx as f32) * std::f32::consts::FRAC_PI_2 + 0.4;
            mb.push_petal_blade(
                Vec3::new(0.0, 0.16 + head_offset * 0.2, 0.0),
                ang,
                14.0 * px_to_world,
                4.8 * px_to_world,
                0.10,
                -0.02,
                stem_color,
                leaf_c,
            );
        }
        if lush_layers >= 3 {
            for p_idx in 0..ring_count {
                let ang = (p_idx as f32) * std::f32::consts::TAU / (ring_count as f32);
                mb.push_petal_blade(
                    Vec3::new(
                        ang.cos() * ring_radius * 0.45,
                        0.52 + head_offset + ((p_idx % 2) as f32) * 0.08,
                        ang.sin() * ring_radius * 0.45,
                    ),
                    ang,
                    ring_radius * 0.92,
                    5.2 * phase_scale * px_to_world,
                    0.12,
                    0.02,
                    pal.shade,
                    if p_idx % 2 == 0 { pal.petal } else { pal.highlight },
                );
            }
        }
        if lush_layers >= 5 {
            append_blossom_3d(
                &mut mb,
                Vec3::new(0.0, 0.96 + head_offset, 0.0),
                9.8 * phase_scale * px_to_world,
                effective_style,
                pal,
                special_type,
                is_wilted,
            );
        }
    }

    if phase == FlowerPhase::BloomPop {
        mb.push_ring_band(
            Vec3::new(0.0, 0.68, 0.0),
            18.5 * px_to_world,
            22.0 * px_to_world,
            0.07,
            20,
            BLOOMP_RING_COLOR,
        );
        mb.push_star_prism(
            Vec3::new(0.0, 0.72, 0.0),
            16,
            20.0 * px_to_world,
            13.5 * px_to_world,
            0.04,
            0.0,
            BLOOMP_SPARKLE_COLOR,
            BLOOMP_RING_COLOR,
        );
        for (sx, sy, sz, sr) in [
            (-0.82_f32, 1.00_f32, 0.45_f32, 0.14_f32),
            (0.80, 0.96, 0.35, 0.13),
            (-0.64, 0.84, -0.52, 0.12),
            (0.68, 0.90, -0.45, 0.13),
        ] {
            mb.push_faceted_gem(
                Vec3::new(sx, sy, sz),
                sr * 0.75,
                sr * 1.5,
                4,
                Color::WHITE,
                BLOOMP_SPARKLE_COLOR,
            );
        }
    }

    mb.build()
}

fn build_ground_disc_mesh(rx: f32, rz: f32, y: f32, segments: usize, color: Color) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let segs = segments.max(10);
    let c = Vec3::new(0.0, y, 0.0);
    for i in 0..segs {
        let a0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
        let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
        let p0 = Vec3::new(a0.cos() * rx, y, a0.sin() * rz);
        let p1 = Vec3::new(a1.cos() * rx, y, a1.sin() * rz);
        mb.push_tri_oriented(c, p1, p0, Vec3::Y, color);
    }
    mb.build()
}

fn build_ground_ring_mesh(
    inner_rx: f32,
    inner_rz: f32,
    outer_rx: f32,
    outer_rz: f32,
    y: f32,
    segments: usize,
    color: Color,
) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let segs = segments.max(12);
    for i in 0..segs {
        let a0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
        let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let i0 = Vec3::new(c0 * inner_rx, y, s0 * inner_rz);
        let i1 = Vec3::new(c1 * inner_rx, y, s1 * inner_rz);
        let o0 = Vec3::new(c0 * outer_rx, y, s0 * outer_rz);
        let o1 = Vec3::new(c1 * outer_rx, y, s1 * outer_rz);
        mb.push_quad_oriented(i0, o0, o1, i1, Vec3::Y, color);
    }
    mb.build()
}

fn build_star_sparkle_billboard_mesh() -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let pts = 8usize;
    let c = Vec3::ZERO;
    for i in 0..pts {
        let a0 = (i as f32) * std::f32::consts::TAU / (pts as f32);
        let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (pts as f32);
        let r0 = if i % 2 == 0 { 1.45 } else { 0.42 };
        let r1 = if (i + 1) % 2 == 0 { 1.45 } else { 0.42 };
        let p0 = Vec3::new(a0.cos() * r0, a0.sin() * r0, 0.0);
        let p1 = Vec3::new(a1.cos() * r1, a1.sin() * r1, 0.0);
        mb.push_tri_oriented(c, p0, p1, Vec3::Z, Color::WHITE);
    }
    mb.build()
}

/// Кеш общих 3D-мешей и материалов цветов (`FlowerAssetCache`).
#[derive(Resource, Default)]
pub struct FlowerAssetCache {
    initialized_shared: bool,
    meshes_by_key: HashMap<String, Handle<Mesh>>,
    mat_flower_opaque: Handle<StandardMaterial>,
    mat_flower_golden: Handle<StandardMaterial>,
    mat_flower_low_alpha: Handle<StandardMaterial>,
    mesh_shadow_disc: Handle<Mesh>,
    mat_shadow: Handle<StandardMaterial>,
    mesh_ring_unit: Handle<Mesh>,
    mat_tool_ok: Handle<StandardMaterial>,
    mat_tool_full: Handle<StandardMaterial>,
    mat_sprinkler_ring: Handle<StandardMaterial>,
    mat_boost_ring: Handle<StandardMaterial>,
    mat_halo_white: Handle<StandardMaterial>,
    mat_halo_blue: Handle<StandardMaterial>,
    mat_halo_red: Handle<StandardMaterial>,
    mesh_sparkle: Handle<Mesh>,
    mat_sparkle_golden: Handle<StandardMaterial>,
    mat_sparkle_rich: Handle<StandardMaterial>,
    mat_sparkle_boost: Handle<StandardMaterial>,
    mesh_droplet: Handle<Mesh>,
    mat_droplet_1: Handle<StandardMaterial>,
    mat_droplet_2: Handle<StandardMaterial>,
    mesh_pip: Handle<Mesh>,
    mat_pip_white: Handle<StandardMaterial>,
    mat_pip_blue: Handle<StandardMaterial>,
    mat_pip_red: Handle<StandardMaterial>,
    mat_pip_golden: Handle<StandardMaterial>,
}

impl FlowerAssetCache {
    /// Материал тела цветка: прозрачный для фазы Low, светящийся для золотых, иначе обычный.
    fn body_material(&self, special: FlowerSpecialType, phase: FlowerPhase) -> Handle<StandardMaterial> {
        if phase == FlowerPhase::Low {
            self.mat_flower_low_alpha.clone()
        } else if special == FlowerSpecialType::Golden {
            self.mat_flower_golden.clone()
        } else {
            self.mat_flower_opaque.clone()
        }
    }

    fn ensure_shared(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        if self.initialized_shared {
            return;
        }
        self.initialized_shared = true;

        self.mat_flower_opaque = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.78,
            ..default()
        });
        let golden_glow = Color::srgb_u8(0xFF, 0xC8, 0x3A);
        self.mat_flower_golden = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::from(golden_glow) * THEME.scales.flower_golden_emissive,
            perceptual_roughness: 0.6,
            ..default()
        });
        self.mat_flower_low_alpha = materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.92, 0.94, 0.68),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.84,
            ..default()
        });

        self.mesh_shadow_disc = meshes.add(build_ground_disc_mesh(
            13.0 * SIM_TO_WORLD,
            9.0 * SIM_TO_WORLD,
            0.008,
            16,
            Color::WHITE,
        ));
        self.mat_shadow = materials.add(StandardMaterial {
            base_color: THEME.flowers.shadow,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });

        self.mesh_ring_unit = meshes.add(build_ground_ring_mesh(
            12.2 * SIM_TO_WORLD,
            9.0 * SIM_TO_WORLD,
            14.8 * SIM_TO_WORLD,
            10.8 * SIM_TO_WORLD,
            0.015,
            20,
            Color::WHITE,
        ));
        self.mat_tool_ok = materials.add(StandardMaterial {
            base_color: Color::srgba(250.0 / 255.0, 204.0 / 255.0, 21.0 / 255.0, 0.72),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_tool_full = materials.add(StandardMaterial {
            base_color: Color::srgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.65),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_sprinkler_ring = materials.add(StandardMaterial {
            base_color: Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.56),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_boost_ring = materials.add(StandardMaterial {
            base_color: Color::srgba(74.0 / 255.0, 222.0 / 255.0, 128.0 / 255.0, 0.68),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_halo_white = materials.add(StandardMaterial {
            base_color: Color::srgba(250.0 / 255.0, 204.0 / 255.0, 21.0 / 255.0, 0.60),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_halo_blue = materials.add(StandardMaterial {
            base_color: Color::srgba(59.0 / 255.0, 130.0 / 255.0, 246.0 / 255.0, 0.58),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_halo_red = materials.add(StandardMaterial {
            base_color: Color::srgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.58),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });

        self.mesh_sparkle = meshes.add(build_star_sparkle_billboard_mesh());
        self.mat_sparkle_golden = materials.add(StandardMaterial {
            base_color: THEME.flowers.sparkles.golden,
            emissive: LinearRgba::from(THEME.flowers.sparkles.golden) * 1.6,
            unlit: true,
            ..default()
        });
        self.mat_sparkle_rich = materials.add(StandardMaterial {
            base_color: THEME.flowers.sparkles.rich,
            emissive: LinearRgba::from(THEME.flowers.sparkles.rich) * 1.4,
            unlit: true,
            ..default()
        });
        self.mat_sparkle_boost = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0x86, 0xEF, 0xAC),
            emissive: LinearRgba::rgb(0.4, 0.95, 0.6) * 1.3,
            unlit: true,
            ..default()
        });

        self.mesh_droplet = meshes.add(Sphere::new(0.08));
        self.mat_droplet_1 = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xBA, 0xE6, 0xFD),
            unlit: true,
            ..default()
        });
        self.mat_droplet_2 = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xE0, 0xF2, 0xFE),
            unlit: true,
            ..default()
        });

        self.mesh_pip = meshes.add(Sphere::new(0.115));
        self.mat_pip_white = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xFE, 0xF0, 0x8A),
            emissive: LinearRgba::rgb(0.85, 0.78, 0.35),
            perceptual_roughness: 0.35,
            ..default()
        });
        self.mat_pip_blue = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0x60, 0xA5, 0xFA),
            emissive: LinearRgba::rgb(0.25, 0.55, 0.95),
            perceptual_roughness: 0.35,
            ..default()
        });
        self.mat_pip_red = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xF8, 0x71, 0x71),
            emissive: LinearRgba::rgb(0.92, 0.30, 0.35),
            perceptual_roughness: 0.35,
            ..default()
        });
        self.mat_pip_golden = materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xFA, 0xCC, 0x15),
            emissive: LinearRgba::rgb(0.95, 0.75, 0.15),
            perceptual_roughness: 0.25,
            ..default()
        });
    }

    fn get_or_create_flower_mesh(
        &mut self,
        meshes: &mut Assets<Mesh>,
        f: &SimFlowerEntity,
        phase: FlowerPhase,
    ) -> (String, Handle<Mesh>) {
        let base_key =
            get_flower_phase_sprite_key(f.style, f.pollen_color, f.tier, f.special_type, phase);
        let lush = f.max_layers.clamp(1, 7);
        let key = format!("{base_key}_l{lush}");
        if let Some(existing) = self.meshes_by_key.get(&key) {
            return (key, existing.clone());
        }
        let handle = meshes.add(build_flower_mesh_for_spec_layered(
            f.style,
            f.pollen_color,
            f.tier,
            f.special_type,
            phase,
            lush,
        ));
        self.meshes_by_key.insert(key.clone(), handle.clone());
        (key, handle)
    }
}

#[derive(Resource, Default)]
pub struct FlowerEntityIndex {
    by_key: HashMap<String, (Entity, u64)>,
    frame_gen: u64,
    vis_sprinklers_buf: Vec<(FieldId, f64, f64, f64)>,
    boosted_fields_buf: HashSet<FieldId>,
    stale_keys_buf: Vec<String>,
}

#[derive(Component)]
pub struct FlowerPartNode;

#[derive(Component)]
pub struct FlowerRenderParts {
    body: Entity,
    shadow: Entity,
    tool_ring: Entity,
    sprinkler_ring: Entity,
    boost_ring: Entity,
    halo_ring: Entity,
    sparkles: [Entity; 3],
    drops: [Entity; 2],
    boost_sparkle: Entity,
    pips: [Entity; 7],
}

#[derive(Component)]
pub struct FlowerSyncCache {
    initialized: bool,
    last_scale: f32,
    last_hop_y: f32,
    last_sway: f32,
    last_vis_mask: u16,
    last_tool_full: bool,
    last_pip_count: u8,
}

impl Default for FlowerSyncCache {
    fn default() -> Self {
        Self {
            initialized: false,
            last_scale: -1.0,
            last_hop_y: -1.0,
            last_sway: 100.0,
            last_vis_mask: 0,
            last_tool_full: false,
            last_pip_count: 0,
        }
    }
}

const MASK_TOOL: u16 = 1 << 0;
const MASK_SPRINKLER: u16 = 1 << 1;
const MASK_BOOST: u16 = 1 << 2;
const MASK_HALO: u16 = 1 << 3;
const MASK_SPARKLES: u16 = 1 << 4;
const MASK_DROP0: u16 = 1 << 5;
const MASK_DROP1: u16 = 1 << 6;
const MASK_BOOST_SPARKLE: u16 = 1 << 7;

/// Синхронизирует `FlowerRenderState` из `SimEngineResource` (`boosted_fields`, спринклеры, тул-хайлайт).
pub fn sync_flowers_state_system(
    sim: Res<SimEngineResource>,
    mut flower_state: ResMut<FlowerRenderState>,
    mut index: ResMut<FlowerEntityIndex>,
) {
    let w = sim.engine.world();
    let save = sim.engine.save();
    let catalog = sim.engine.catalog();

    flower_state.placed_sprinklers.clear();
    flower_state
        .placed_sprinklers
        .extend(sim.engine.sprinklers().placed_sprinklers.iter().cloned());

    index.boosted_fields_buf.clear();
    if get_active_buff_stacks(Some(&w.buffs), BuffId::FieldBoost, w.elapsed_sec) > 0 {
        if let Some(fid) = save.field_booster_field_id {
            index.boosted_fields_buf.insert(fid);
        }
        if let Some(extra) = save.field_booster_extra_field_id {
            index.boosted_fields_buf.insert(extra);
        }
    }
    flower_state.boosted_field_ids.clear();
    flower_state
        .boosted_field_ids
        .extend(index.boosted_fields_buf.iter().copied());

    if let Ok(tool) = get_current_tool(catalog, save) {
        let backpack_full = is_backpack_full(catalog, save, Some(&w.buffs), w.elapsed_sec);
        flower_state.tool_highlight = Some(FlowerToolHighlight {
            active: w.phase == GamePhase::Playing && !w.converting,
            player_x: w.player_x,
            player_y: w.player_y,
            look_angle: w.look_angle,
            tool: tool.clone(),
            backpack_full,
        });
    } else {
        flower_state.tool_highlight = None;
    }
}

fn spawn_flower_entity(
    commands: &mut Commands,
    assets: &FlowerAssetCache,
    f: &SimFlowerEntity,
    phase: FlowerPhase,
    sprite_key: String,
    body_mesh: Handle<Mesh>,
) -> Entity {
    let body_mat = assets.body_material(f.special_type, phase);

    let mut body = Entity::PLACEHOLDER;
    let mut shadow = Entity::PLACEHOLDER;
    let mut tool_ring = Entity::PLACEHOLDER;
    let mut sprinkler_ring = Entity::PLACEHOLDER;
    let mut boost_ring = Entity::PLACEHOLDER;
    let mut halo_ring = Entity::PLACEHOLDER;
    let mut sparkles = [Entity::PLACEHOLDER; 3];
    let mut drops = [Entity::PLACEHOLDER; 2];
    let mut boost_sparkle = Entity::PLACEHOLDER;
    let mut pips = [Entity::PLACEHOLDER; 7];

    let root = commands
        .spawn((
            FlowerVisual {
                key: f.key.clone(),
                id: f.id,
                field_id: f.field_id,
                style: f.style,
                tier: f.tier,
                pollen_color: f.pollen_color,
                special_type: f.special_type,
                phase,
                draw_size: get_flower_draw_size(f.special_type),
                bounce: f.bounce,
                bloom_pop: f.bloom_pop,
            },
            Transform::from_translation(sim_to_world_xz(f.x, f.y, 0.0)),
            Visibility::Inherited,
        ))
        .with_children(|parent| {
            body = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(body_mesh),
                    MeshMaterial3d(body_mat),
                    Transform::default(),
                    Visibility::Inherited,
                ))
                .id();

            shadow = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_shadow_disc.clone()),
                    MeshMaterial3d(assets.mat_shadow.clone()),
                    Transform::from_xyz(0.0, 0.005, 0.12 * SIM_TO_WORLD),
                    Visibility::Inherited,
                ))
                .id();

            tool_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_tool_ok.clone()),
                    Transform::from_xyz(0.0, 0.008, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            sprinkler_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_sprinkler_ring.clone()),
                    Transform::from_xyz(0.0, 0.012, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            boost_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_boost_ring.clone()),
                    Transform::from_xyz(0.0, 0.016, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            let halo_mat = match f.pollen_color {
                PollenColor::Blue => assets.mat_halo_blue.clone(),
                PollenColor::Red => assets.mat_halo_red.clone(),
                PollenColor::White => assets.mat_halo_white.clone(),
            };
            halo_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(halo_mat),
                    Transform::from_xyz(0.0, 0.020, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            let sparkle_mat = match f.special_type {
                FlowerSpecialType::Golden => assets.mat_sparkle_golden.clone(),
                FlowerSpecialType::Rich | FlowerSpecialType::Normal => {
                    assets.mat_sparkle_rich.clone()
                }
            };
            for slot in &mut sparkles {
                *slot = parent
                    .spawn((
                        FlowerPartNode,
                        BillboardSprite,
                        Mesh3d(assets.mesh_sparkle.clone()),
                        MeshMaterial3d(sparkle_mat.clone()),
                        Transform::default(),
                        Visibility::Hidden,
                    ))
                    .id();
            }

            drops[0] = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_droplet.clone()),
                    MeshMaterial3d(assets.mat_droplet_1.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            drops[1] = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_droplet.clone()),
                    MeshMaterial3d(assets.mat_droplet_2.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();

            boost_sparkle = parent
                .spawn((
                    FlowerPartNode,
                    BillboardSprite,
                    Mesh3d(assets.mesh_sparkle.clone()),
                    MeshMaterial3d(assets.mat_sparkle_boost.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();

            let pip_mat = if f.special_type == FlowerSpecialType::Golden {
                assets.mat_pip_golden.clone()
            } else {
                match f.pollen_color {
                    PollenColor::Blue => assets.mat_pip_blue.clone(),
                    PollenColor::Red => assets.mat_pip_red.clone(),
                    PollenColor::White => assets.mat_pip_white.clone(),
                }
            };
            for pip in &mut pips {
                *pip = parent
                    .spawn((
                        FlowerPartNode,
                        Mesh3d(assets.mesh_pip.clone()),
                        MeshMaterial3d(pip_mat.clone()),
                        Transform::default(),
                        Visibility::Hidden,
                    ))
                    .id();
            }
        })
        .insert(FlowerCachedKey(sprite_key))
        .insert(FlowerSyncCache::default())
        .insert(FlowerRenderParts {
            body,
            shadow,
            tool_ring,
            sprinkler_ring,
            boost_ring,
            halo_ring,
            sparkles,
            drops,
            boost_sparkle,
            pips,
        })
        .id();

    root
}

#[derive(Component, Clone, PartialEq, Eq)]
pub struct FlowerCachedKey(String);

/// Синхронизирует пул Bevy-сущностей цветов с `SimEngineResource.world().active_flower_keys`
/// и анимирует покачивание, подпрыгивание, кольца, капли воды, блестки и индикаторы слоёв.
pub fn sync_flower_entities_system(
    mut commands: Commands,
    sim: Res<SimEngineResource>,
    flower_state: Res<FlowerRenderState>,
    graphics: Res<GraphicsSettings>,
    mut index: ResMut<FlowerEntityIndex>,
    mut assets: ResMut<FlowerAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q_root: Query<(
        &mut FlowerVisual,
        &mut FlowerCachedKey,
        &mut FlowerSyncCache,
        &FlowerRenderParts,
    )>,
    mut q_part: Query<
        (&mut Transform, &mut Visibility),
        (With<FlowerPartNode>, Without<FlowerVisual>),
    >,
    mut q_mesh_mat: Query<
        (&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>),
        (With<FlowerPartNode>, Without<FlowerVisual>),
    >,
) {
    assets.ensure_shared(&mut meshes, &mut materials);

    let w = sim.engine.world();
    let catalog = sim.engine.catalog();
    let zoom = w.camera_zoom.max(0.25);
    let view_w = w.width / zoom;
    let view_h = w.height / zoom;
    let view_min_x = w.camera_x - 80.0;
    let view_max_x = w.camera_x + view_w + 80.0;
    let view_min_y = w.camera_y - 80.0;
    let view_max_y = w.camera_y + view_h + 80.0;

    // Фильтруем видимые спринклеры
    index.vis_sprinklers_buf.clear();
    for sp in &flower_state.placed_sprinklers {
        let Some(def) = catalog.sprinkler_by_id.get(&sp.sprinkler_id) else {
            continue;
        };
        if sp.x + def.radius < view_min_x
            || sp.x - def.radius > view_max_x
            || sp.y + def.radius < view_min_y
            || sp.y - def.radius > view_max_y
        {
            continue;
        }
        index
            .vis_sprinklers_buf
            .push((sp.field_id, sp.x, sp.y, def.radius * def.radius));
    }

    let tool_hi = flower_state.tool_highlight.as_ref();
    let tool_active = tool_hi.is_some_and(|t| t.active);
    let tx = tool_hi.map_or(0.0, |t| t.player_x);
    let ty = tool_hi.map_or(0.0, |t| t.player_y);
    let t_angle = tool_hi.map_or(0.0, |t| t.look_angle);
    let t_range = tool_hi.map_or(0.0, |t| t.tool.range);
    let t_full = tool_hi.is_some_and(|t| t.backpack_full);

    let idx = &mut *index;
    idx.frame_gen = idx.frame_gen.wrapping_add(1);
    let current_gen = idx.frame_gen;
    let elapsed = w.elapsed_sec;

    for key in &w.active_flower_keys {
        let Some(f) = w.flowers.get(key) else {
            continue;
        };
        if f.x < view_min_x || f.x > view_max_x || f.y < view_min_y || f.y > view_max_y {
            continue;
        }
        let phase = get_flower_phase(f);
        let active = is_flower_active_phase(phase);

        let is_tool_target = active
            && tool_active
            && tool_hi.is_some_and(|th| {
                (f.x - tx).abs() <= t_range
                    && (f.y - ty).abs() <= t_range
                    && is_point_in_tool_zone(tx, ty, t_angle, &th.tool, f.x, f.y)
            });

        let under_sprinkler = idx.vis_sprinklers_buf.iter().any(|&(fid, sx, sy, r_sq)| {
            fid == f.field_id && {
                let dx = f.x - sx;
                let dy = f.y - sy;
                dx * dx + dy * dy <= r_sq
            }
        });

        let is_field_boosted = active && idx.boosted_fields_buf.contains(&f.field_id);

        let scale = compute_flower_scale(f, phase, is_tool_target) as f32;
        let hop_y = (compute_flower_hop_px(f.bounce) as f32) * SIM_TO_WORLD;
        let sway_angle = compute_flower_sway_angle(f.id, elapsed, active) as f32;

        if let Some(entry) = idx.by_key.get_mut(key) {
            entry.1 = current_gen;
            let root_ent = entry.0;
            if let Ok((mut vis, mut cached_key, mut sync_cache, parts)) = q_root.get_mut(root_ent) {
                vis.phase = phase;
                vis.bounce = f.bounce;
                vis.bloom_pop = f.bloom_pop;

                let base_key = get_flower_phase_sprite_key(
                    f.style,
                    f.pollen_color,
                    f.tier,
                    f.special_type,
                    phase,
                );
                let next_key = format!("{base_key}_l{}", f.max_layers.clamp(1, 7));
                if cached_key.0 != next_key {
                    let (_, next_mesh) = assets.get_or_create_flower_mesh(&mut meshes, f, phase);
                    if let Ok((mut mesh3d, mut mat3d)) = q_mesh_mat.get_mut(parts.body) {
                        mesh3d.0 = next_mesh;
                        mat3d.0 = assets.body_material(f.special_type, phase);
                    }
                    cached_key.0 = next_key;
                }

                let force = !sync_cache.initialized;
                let scale_changed = force || (scale - sync_cache.last_scale).abs() > 1e-4;
                let hop_changed = force || (hop_y - sync_cache.last_hop_y).abs() > 1e-4;
                let sway_changed = force || (sway_angle - sync_cache.last_sway).abs() > 0.0025;

                // 1) Основной 3D-меш цветка (обновляем Transform только при реальном изменении)
                if scale_changed || hop_changed || sway_changed {
                    if let Ok((mut b_tf, _)) = q_part.get_mut(parts.body) {
                        if hop_changed {
                            b_tf.translation.y = hop_y;
                        }
                        if sway_changed {
                            b_tf.rotation = Quat::from_rotation_z(-sway_angle);
                        }
                        if scale_changed {
                            b_tf.scale = Vec3::splat(scale);
                        }
                    }
                }

                // 2) Мягкая тень на газоне (translation выставлен при спавне)
                if scale_changed {
                    if let Ok((mut s_tf, _)) = q_part.get_mut(parts.shadow) {
                        s_tf.scale = Vec3::new(scale, 1.0, scale);
                    }
                }

                let prev_mask = sync_cache.last_vis_mask;

                // 3) Подсветка зоны инструмента
                let was_tool = (prev_mask & MASK_TOOL) != 0;
                if is_tool_target {
                    if !was_tool || sync_cache.last_tool_full != t_full {
                        if let Ok((_, mut tr_mat)) = q_mesh_mat.get_mut(parts.tool_ring) {
                            tr_mat.0 = if t_full {
                                assets.mat_tool_full.clone()
                            } else {
                                assets.mat_tool_ok.clone()
                            };
                        }
                    }
                    if !was_tool || scale_changed {
                        if let Ok((mut tr_tf, mut tr_vis)) = q_part.get_mut(parts.tool_ring) {
                            tr_tf.scale = Vec3::splat(scale * 1.12);
                            if *tr_vis != Visibility::Inherited {
                                *tr_vis = Visibility::Inherited;
                            }
                        }
                    }
                } else if was_tool {
                    if let Ok((_, mut tr_vis)) = q_part.get_mut(parts.tool_ring) {
                        *tr_vis = Visibility::Hidden;
                    }
                }

                // 4) Кольцо влажности спринклера
                let was_spr = (prev_mask & MASK_SPRINKLER) != 0;
                if under_sprinkler {
                    if !was_spr || scale_changed {
                        if let Ok((mut sr_tf, mut sr_vis)) = q_part.get_mut(parts.sprinkler_ring) {
                            sr_tf.scale = Vec3::splat(scale * 1.04);
                            if *sr_vis != Visibility::Inherited {
                                *sr_vis = Visibility::Inherited;
                            }
                        }
                    }
                } else if was_spr {
                    if let Ok((_, mut sr_vis)) = q_part.get_mut(parts.sprinkler_ring) {
                        *sr_vis = Visibility::Hidden;
                    }
                }

                // 5) Пульсирующее кольцо field_boost
                let was_boost = (prev_mask & MASK_BOOST) != 0;
                if is_field_boosted {
                    if let Ok((mut br_tf, mut br_vis)) = q_part.get_mut(parts.boost_ring) {
                        let pulse = 1.08 + 0.08 * ((elapsed * 3.8 + (f.id as f64) * 0.5).sin() as f32);
                        br_tf.scale = Vec3::splat(scale * pulse);
                        if *br_vis != Visibility::Inherited {
                            *br_vis = Visibility::Inherited;
                        }
                    }
                } else if was_boost {
                    if let Ok((_, mut br_vis)) = q_part.get_mut(parts.boost_ring) {
                        *br_vis = Visibility::Hidden;
                    }
                }

                // 6) Многослойный ореол (layers >= 2 — заметнее с ростом слоёв)
                let show_halo = active && f.layers >= 2;
                let was_halo = (prev_mask & MASK_HALO) != 0;
                if show_halo {
                    if !was_halo || scale_changed || sync_cache.last_pip_count != (f.layers as u8) {
                        if let Ok((mut hr_tf, mut hr_vis)) = q_part.get_mut(parts.halo_ring) {
                            let layer_expand = 1.04 + ((f.layers.saturating_sub(2)).min(4) as f32) * 0.05;
                            hr_tf.translation.y = 0.032;
                            hr_tf.scale = Vec3::splat(scale * layer_expand);
                            if *hr_vis != Visibility::Inherited {
                                *hr_vis = Visibility::Inherited;
                            }
                        }
                    }
                } else if was_halo {
                    if let Ok((_, mut hr_vis)) = q_part.get_mut(parts.halo_ring) {
                        *hr_vis = Visibility::Hidden;
                    }
                }

                // 7) 3 орбитальных звёздных блеска для golden / rich / buff (отключаются в низком пресете)
                let show_special_sparkles =
                    !graphics.low_preset && active && f.special_type != FlowerSpecialType::Normal;
                let was_sparkles = (prev_mask & MASK_SPARKLES) != 0;
                if show_special_sparkles {
                    let base_phase = elapsed * 3.2 + (f.id as f64) * 1.17;
                    for (k, &sp_ent) in parts.sparkles.iter().enumerate() {
                        if let Ok((mut sp_tf, mut sp_vis)) = q_part.get_mut(sp_ent) {
                            let kf = k as f64;
                            let p = base_phase + kf * 2.094;
                            let pulse = 0.5 + 0.5 * (p * 1.9).sin();
                            let sr = ((if k == 0 { 2.1 } else { 1.5 }) + 1.25 * pulse) as f32;
                            let sx = ((p + kf * 0.7).cos() * (8.5 + kf * 1.6)) as f32 * scale * SIM_TO_WORLD;
                            let sy = hop_y
                                + ((8.5 + kf * 2.2) as f32 * scale + (p * 1.3).sin() as f32 * 3.0)
                                    * SIM_TO_WORLD
                                + 0.35;
                            let sz = ((p + kf * 0.7).sin() * (8.5 + kf * 1.6)) as f32 * scale * SIM_TO_WORLD;
                            sp_tf.translation = Vec3::new(sx, sy, sz);
                            sp_tf.scale = Vec3::splat(sr * 0.045);
                            if *sp_vis != Visibility::Inherited {
                                *sp_vis = Visibility::Inherited;
                            }
                        }
                    }
                } else if was_sparkles {
                    for &sp_ent in &parts.sparkles {
                        if let Ok((_, mut sp_vis)) = q_part.get_mut(sp_ent) {
                            *sp_vis = Visibility::Hidden;
                        }
                    }
                }

                // 8) Водяные капли от спринклера
                let was_drop0 = (prev_mask & MASK_DROP0) != 0;
                let dx_offset = (((f.id % 3) as f32) - 1.0) * 5.2 * SIM_TO_WORLD;
                if under_sprinkler {
                    let drop_phase_1 = ((elapsed * 1.9 + (f.id as f64) * 0.37) % 1.0) as f32;
                    if let Ok((mut d1_tf, mut d1_vis)) = q_part.get_mut(parts.drops[0]) {
                        let y = hop_y + (12.0 * scale - drop_phase_1 * 10.0) * SIM_TO_WORLD + 0.35;
                        d1_tf.translation = Vec3::new(dx_offset, y, 0.15);
                        if *d1_vis != Visibility::Inherited {
                            *d1_vis = Visibility::Inherited;
                        }
                    }
                } else if was_drop0 {
                    if let Ok((_, mut d1_vis)) = q_part.get_mut(parts.drops[0]) {
                        *d1_vis = Visibility::Hidden;
                    }
                }

                let show_drop_2 = under_sprinkler && ((f.id + (elapsed * 4.0).floor() as u64) % 2 == 0);
                let was_drop1 = (prev_mask & MASK_DROP1) != 0;
                if show_drop_2 {
                    let drop_phase_2 = ((elapsed * 2.3 + (f.id as f64) * 0.61 + 0.45) % 1.0) as f32;
                    if let Ok((mut d2_tf, mut d2_vis)) = q_part.get_mut(parts.drops[1]) {
                        let y = hop_y + (10.0 * scale - drop_phase_2 * 9.0) * SIM_TO_WORLD + 0.35;
                        d2_tf.translation = Vec3::new(-dx_offset * 0.85, y, -0.1);
                        if *d2_vis != Visibility::Inherited {
                            *d2_vis = Visibility::Inherited;
                        }
                    }
                } else if was_drop1 {
                    if let Ok((_, mut d2_vis)) = q_part.get_mut(parts.drops[1]) {
                        *d2_vis = Visibility::Hidden;
                    }
                }

                // 9) Восходящая искра field_boost (отключается в низком пресете)
                let show_boost_sparkle = !graphics.low_preset
                    && is_field_boosted
                    && ((f.id + (elapsed * 3.0).floor() as u64) % 3 == 0);
                let was_boost_sparkle = (prev_mask & MASK_BOOST_SPARKLE) != 0;
                if show_boost_sparkle {
                    if let Ok((mut bs_tf, mut bs_vis)) = q_part.get_mut(parts.boost_sparkle) {
                        let rise_phase = ((elapsed * 1.35 + (f.id as f64) * 0.29) % 1.0) as f32;
                        let gx = ((rise_phase as f64 * std::f64::consts::TAU + (f.id as f64)).sin() * 4.5)
                            as f32
                            * SIM_TO_WORLD;
                        let gy = hop_y + (4.0 + rise_phase * 14.0) * SIM_TO_WORLD + 0.35;
                        bs_tf.translation = Vec3::new(gx, gy, 0.15);
                        bs_tf.scale = Vec3::splat((2.2 * (1.0 - rise_phase * 0.45)) * 0.045);
                        if *bs_vis != Visibility::Inherited {
                            *bs_vis = Visibility::Inherited;
                        }
                    }
                } else if was_boost_sparkle {
                    if let Ok((_, mut bs_vis)) = q_part.get_mut(parts.boost_sparkle) {
                        *bs_vis = Visibility::Hidden;
                    }
                }

                // 10) Крупные светящиеся индикаторы оставшихся слоёв дугой перед/над цветком
                let pip_count = if active && f.max_layers > 1 && f.layers > 0 {
                    (f.layers as usize).min(7)
                } else {
                    0
                };
                let pip_count_u8 = pip_count as u8;
                if force
                    || sync_cache.last_pip_count != pip_count_u8
                    || (pip_count > 0 && (scale_changed || hop_changed))
                {
                    let spacing = 5.4 * SIM_TO_WORLD;
                    let start_x = -((pip_count.saturating_sub(1) as f32) * spacing) * 0.5;
                    let base_y = hop_y + 0.44 * scale + 0.14;
                    for (p_idx, &pip_ent) in parts.pips.iter().enumerate() {
                        if let Ok((mut pip_tf, mut pip_vis)) = q_part.get_mut(pip_ent) {
                            if p_idx < pip_count {
                                let arch = 0.08 * ((p_idx as f32) * 0.65).sin().abs();
                                pip_tf.translation = Vec3::new(
                                    start_x + (p_idx as f32) * spacing,
                                    base_y + arch,
                                    11.5 * SIM_TO_WORLD,
                                );
                                *pip_vis = Visibility::Inherited;
                            } else {
                                *pip_vis = Visibility::Hidden;
                            }
                        }
                    }
                }

                let mut next_mask = 0u16;
                if is_tool_target {
                    next_mask |= MASK_TOOL;
                }
                if under_sprinkler {
                    next_mask |= MASK_SPRINKLER | MASK_DROP0;
                }
                if is_field_boosted {
                    next_mask |= MASK_BOOST;
                }
                if show_halo {
                    next_mask |= MASK_HALO;
                }
                if show_special_sparkles {
                    next_mask |= MASK_SPARKLES;
                }
                if show_drop_2 {
                    next_mask |= MASK_DROP1;
                }
                if show_boost_sparkle {
                    next_mask |= MASK_BOOST_SPARKLE;
                }

                sync_cache.initialized = true;
                if scale_changed {
                    sync_cache.last_scale = scale;
                }
                if hop_changed {
                    sync_cache.last_hop_y = hop_y;
                }
                if sway_changed {
                    sync_cache.last_sway = sway_angle;
                }
                sync_cache.last_vis_mask = next_mask;
                sync_cache.last_tool_full = t_full;
                sync_cache.last_pip_count = pip_count_u8;
            }
        } else {
            let (sprite_key, body_mesh) = assets.get_or_create_flower_mesh(&mut meshes, f, phase);
            let root = spawn_flower_entity(
                &mut commands,
                &assets,
                f,
                phase,
                sprite_key,
                body_mesh,
            );
            idx.by_key.insert(key.clone(), (root, current_gen));
        }
    }

    idx.stale_keys_buf.clear();
    for (k, &(_, last_gen)) in &idx.by_key {
        if last_gen != current_gen {
            idx.stale_keys_buf.push(k.clone());
        }
    }
    for key in idx.stale_keys_buf.drain(..) {
        if let Some((ent, _)) = idx.by_key.remove(&key) {
            commands.entity(ent).despawn();
        }
    }
}

/// Bevy-плагин рендера цветов полей (`GAME-RENDER-FLOWERS`).
pub struct FlowerRenderPlugin;

impl Plugin for FlowerRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FlowerRenderState>()
            .init_resource::<FlowerAssetCache>()
            .init_resource::<FlowerEntityIndex>()
            .add_systems(
                Update,
                (sync_flowers_state_system, sync_flower_entities_system)
                    .chain()
                    .in_set(GameUpdateSet::Render),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_flower() -> SimFlowerEntity {
        SimFlowerEntity {
            key: "0,0:1".to_string(),
            id: 42,
            field_id: FieldId::Sunflower,
            style: FlowerStyle::Sunflower,
            tier: 2,
            pollen_color: PollenColor::Red,
            x: 100.0,
            y: 200.0,
            pollen: 30.0,
            max_pollen: 30.0,
            layers: 3,
            max_layers: 3,
            pollen_scale: 1.0,
            special_type: FlowerSpecialType::Normal,
            regrow_timer: 0.0,
            regrow_duration: 6.0,
            bounce: 0.0,
            bloom_pop: 0.0,
        }
    }

    #[test]
    fn flower_phases_and_sprite_keys_match_ts() {
        let mut f = sample_flower();
        assert_eq!(get_flower_phase(&f), FlowerPhase::Full);

        f.bloom_pop = 0.5;
        assert_eq!(get_flower_phase(&f), FlowerPhase::BloomPop);
        f.bloom_pop = 0.0;

        f.pollen = 12.0;
        f.layers = 1;
        assert_eq!(get_flower_phase(&f), FlowerPhase::Mid);

        f.pollen = 4.0;
        f.layers = 1;
        assert_eq!(get_flower_phase(&f), FlowerPhase::Low);

        // Истощённый цветок: цикл регенерации
        f.pollen = 0.0;
        f.layers = 0;
        f.regrow_timer = 5.0; // progress = 1 - 5/6 = 0.166 < 0.32 -> empty
        assert_eq!(get_flower_phase(&f), FlowerPhase::Empty);
        f.regrow_timer = 3.0; // progress = 0.50 -> sprout
        assert_eq!(get_flower_phase(&f), FlowerPhase::Sprout);
        f.regrow_timer = 1.0; // progress = 0.833 -> bud
        assert_eq!(get_flower_phase(&f), FlowerPhase::Bud);

        // Ключи кеша совпадают с TS 1:1
        assert_eq!(
            get_flower_phase_sprite_key(
                FlowerStyle::Rose,
                PollenColor::Red,
                2,
                FlowerSpecialType::Golden,
                FlowerPhase::Empty
            ),
            "empty_dandelion_k2"
        );
        assert_eq!(
            get_flower_phase_sprite_key(
                FlowerStyle::Rose,
                PollenColor::Red,
                1,
                FlowerSpecialType::Golden,
                FlowerPhase::Full
            ),
            "full_golden_dandelion_white_k1"
        );
        assert_eq!(
            get_flower_phase_sprite_key(
                FlowerStyle::BlueFlower,
                PollenColor::Blue,
                0,
                FlowerSpecialType::Rich,
                FlowerPhase::Mid
            ),
            "mid_rich_blue_flower_blue_k0"
        );
    }

    #[test]
    fn builds_non_empty_3d_meshes_for_all_styles_and_phases() {
        let styles = [
            FlowerStyle::Dandelion,
            FlowerStyle::Sunflower,
            FlowerStyle::Mushroom,
            FlowerStyle::BlueFlower,
            FlowerStyle::Clover,
            FlowerStyle::Spider,
            FlowerStyle::Strawberry,
            FlowerStyle::Bamboo,
            FlowerStyle::Pineapple,
            FlowerStyle::Stump,
            FlowerStyle::Pumpkin,
            FlowerStyle::PineTree,
            FlowerStyle::Cactus,
            FlowerStyle::Rose,
            FlowerStyle::Coconut,
            FlowerStyle::MountainTop,
            FlowerStyle::Pepper,
        ];
        for style in styles {
            for phase in [
                FlowerPhase::Empty,
                FlowerPhase::Sprout,
                FlowerPhase::Bud,
                FlowerPhase::Low,
                FlowerPhase::Mid,
                FlowerPhase::Full,
                FlowerPhase::BloomPop,
            ] {
                let mesh = build_flower_mesh_for_spec(
                    style,
                    PollenColor::Blue,
                    2,
                    FlowerSpecialType::Normal,
                    phase,
                );
                assert!(
                    mesh.count_vertices() > 12,
                    "empty mesh for {:?} {:?}",
                    style,
                    phase
                );
            }
        }
    }

    #[test]
    fn phase_and_layer_scales_are_clearly_differentiated() {
        let mut f = sample_flower();
        let s_full_3 = compute_flower_scale(&f, FlowerPhase::Full, false);
        f.layers = 1;
        f.pollen = 30.0;
        let s_full_1 = compute_flower_scale(&f, FlowerPhase::Full, false);
        assert!(s_full_3 > s_full_1);

        f.pollen = 15.0;
        let s_mid = compute_flower_scale(&f, FlowerPhase::Mid, false);
        f.pollen = 4.0;
        let s_low = compute_flower_scale(&f, FlowerPhase::Low, false);
        let s_empty = compute_flower_scale(&f, FlowerPhase::Empty, false);
        let s_sprout = compute_flower_scale(&f, FlowerPhase::Sprout, false);
        let s_bud = compute_flower_scale(&f, FlowerPhase::Bud, false);

        assert!(s_empty < s_sprout);
        assert!(s_sprout < s_bud);
        assert!(s_low < s_mid);
        assert!(s_mid < s_full_1);
    }

    #[test]
    fn high_layer_flowers_build_denser_3d_meshes() {
        let single_layer = build_flower_mesh_for_spec_layered(
            FlowerStyle::Pepper,
            PollenColor::Red,
            1,
            FlowerSpecialType::Normal,
            FlowerPhase::Full,
            1,
        );
        let five_layer = build_flower_mesh_for_spec_layered(
            FlowerStyle::Pepper,
            PollenColor::Red,
            1,
            FlowerSpecialType::Normal,
            FlowerPhase::Full,
            5,
        );
        assert!(five_layer.count_vertices() > single_layer.count_vertices());
    }
}
