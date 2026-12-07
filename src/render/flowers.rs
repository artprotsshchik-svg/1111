//! Рендер цветов поля в эталонном стиле BSS:
//! квадратные ступенчатые травяные кубики с процедурной 64x64 top-down текстурой цветка сверху
//! и 1:1 логикой фаз/ключей (`src/game/render/flowers.ts` L1–1013).

use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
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

const BLOCK_SIDE_ACTIVE: Color = Color::srgb_u8(0x16, 0x65, 0x34);
const BLOCK_SIDE_WILTED: Color = Color::srgb_u8(0x1E, 0x4D, 0x32);
const BLOCK_SIDE_EMPTY: Color = Color::srgb_u8(0x14, 0x53, 0x2D);
const BLOCK_SIDE_GOLDEN: Color = Color::srgb_u8(0x85, 0x5E, 0x12);
const BLOCK_PLINTH_ACTIVE: Color = Color::srgb_u8(0x14, 0x53, 0x2D);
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

/// Вычисляет множитель высоты кубика-ступеньки для плавной анимации истощения пыльцы/слоёв.
#[inline]
pub fn compute_flower_step_y_scale(f: &SimFlowerEntity, phase: FlowerPhase) -> f32 {
    let active = is_flower_active_phase(phase);
    let bounce_add = if f.bounce > 0.01 {
        (f.bounce as f32) * 0.08
    } else {
        0.0
    };
    if !active {
        return 1.0 + bounce_add;
    }
    let ratio = (f.pollen / f.max_pollen.max(1.0)).clamp(0.15, 1.0) as f32;
    let layer_bonus = ((f.layers.saturating_sub(1)).min(6) as f32) * 0.09;
    let fine = match phase {
        FlowerPhase::Low => 0.78 + 0.24 * ratio + layer_bonus * 0.35,
        FlowerPhase::Mid => 0.86 + 0.20 * ratio + layer_bonus * 0.65,
        FlowerPhase::BloomPop => 1.06 + (f.bloom_pop.min(1.0) as f32) * 0.16 + layer_bonus,
        _ => 0.92 + 0.14 * ratio + layer_bonus,
    };
    fine + bounce_add
}

/// Вычисляет угол раскачивания стебля от ветра (`src/game/render/flowers.ts` L868).
#[inline]
pub fn compute_flower_sway_angle(id: u64, elapsed_sec: f64, active: bool) -> f64 {
    (elapsed_sec * 2.1 + (id as f64) * 0.67).sin()
        * if active {
            THEME.scales.flower_sway_active
        } else {
            THEME.scales.flower_sway_idle
        }
}

/// Высота подпрыгивания при сборе пыльцы в 2D-пикселях (положительная вверх для Bevy Y).
#[inline]
pub fn compute_flower_hop_px(bounce: f64) -> f64 {
    if bounce > 0.01 {
        bounce * 5.2
    } else {
        0.0
    }
}

#[inline]
fn color_to_rgba8(c: Color) -> [u8; 4] {
    let s = Srgba::from(c);
    [
        (s.red.clamp(0.0, 1.0) * 255.0).round() as u8,
        (s.green.clamp(0.0, 1.0) * 255.0).round() as u8,
        (s.blue.clamp(0.0, 1.0) * 255.0).round() as u8,
        (s.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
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

#[inline]
fn set_px(buf: &mut [u8], x: i32, y: i32, col: [u8; 4]) {
    if (0..62).contains(&x) && (0..62).contains(&y) {
        let idx = ((y as usize) * 64 + (x as usize)) * 4;
        buf[idx..idx + 4].copy_from_slice(&col);
    }
}

fn fill_circle(buf: &mut [u8], cx: f32, cy: f32, r: f32, col: [u8; 4]) {
    let r_sq = r * r;
    let x0 = (cx - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32) + 0.5 - cx;
            let dy = (y as f32) + 0.5 - cy;
            if dx * dx + dy * dy <= r_sq {
                set_px(buf, x, y, col);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_top_blossom(
    buf: &mut [u8],
    cx: f32,
    cy: f32,
    radius: f32,
    style: FlowerStyle,
    petal_rgba: [u8; 4],
    shade_rgba: [u8; 4],
    hi_rgba: [u8; 4],
    core_rgba: [u8; 4],
) {
    let petal_count: usize = match style {
        FlowerStyle::Sunflower => 8,
        FlowerStyle::Spider | FlowerStyle::MountainTop => 6,
        FlowerStyle::Clover | FlowerStyle::Bamboo | FlowerStyle::Pepper => 4,
        FlowerStyle::Mushroom => 1,
        _ => 5,
    };

    if petal_count == 1 {
        // Шляпка гриба с пятнышками сверху
        fill_circle(buf, cx, cy, radius * 1.02, shade_rgba);
        fill_circle(buf, cx, cy, radius * 0.90, petal_rgba);
        fill_circle(buf, cx - radius * 0.34, cy - radius * 0.28, radius * 0.22, hi_rgba);
        fill_circle(buf, cx + radius * 0.34, cy - radius * 0.22, radius * 0.18, hi_rgba);
        fill_circle(buf, cx - radius * 0.12, cy + radius * 0.36, radius * 0.20, hi_rgba);
        fill_circle(buf, cx + radius * 0.30, cy + radius * 0.30, radius * 0.15, hi_rgba);
        return;
    }

    let lobe_dist = radius * 0.52;
    let lobe_r = match petal_count {
        8 => radius * 0.38,
        6 => radius * 0.40,
        4 => radius * 0.48,
        _ => radius * 0.46,
    };
    let angle_base = -std::f32::consts::FRAC_PI_2;

    // Контурная тень под лепестками
    for i in 0..petal_count {
        let a = angle_base + (i as f32) * std::f32::consts::TAU / (petal_count as f32);
        fill_circle(
            buf,
            cx + a.cos() * lobe_dist,
            cy + a.sin() * lobe_dist,
            lobe_r + 1.15,
            shade_rgba,
        );
    }
    // Основная форма лепестков
    for i in 0..petal_count {
        let a = angle_base + (i as f32) * std::f32::consts::TAU / (petal_count as f32);
        fill_circle(
            buf,
            cx + a.cos() * lobe_dist,
            cy + a.sin() * lobe_dist,
            lobe_r,
            petal_rgba,
        );
    }
    // Светлые блики на лепестках
    for i in 0..petal_count {
        let a = angle_base + (i as f32) * std::f32::consts::TAU / (petal_count as f32);
        fill_circle(
            buf,
            cx + a.cos() * lobe_dist * 0.82,
            cy + a.sin() * lobe_dist * 0.82,
            lobe_r * 0.42,
            hi_rgba,
        );
    }

    // Центр цветка
    let core_r = (radius * 0.36).max(2.2);
    fill_circle(buf, cx, cy, core_r + 0.9, shade_rgba);
    fill_circle(buf, cx, cy, core_r, core_rgba);
    fill_circle(buf, cx - core_r * 0.25, cy - core_r * 0.25, (core_r * 0.38).max(1.0), hi_rgba);
}

/// Генерирует 64x64 RGBA процедурную текстуру верхней грани травяного кубика с видом сверху на цветок.
/// Область `0..62 x 0..62` — трава и соцветие; пиксель `(63, 63)` чисто белый для окраски боковых стенок вершинным цветом.
pub fn generate_flower_top_texture_bytes(
    style: FlowerStyle,
    pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
) -> Vec<u8> {
    let effective_style = if special_type == FlowerSpecialType::Golden {
        FlowerStyle::Dandelion
    } else {
        style
    };
    let tier = tier.min(2);
    let base_pal = pick_flower_palette(pollen_color, special_type);
    let (pal, is_wilted) = match phase {
        FlowerPhase::Low => (
            blend_flower_palette(base_pal, THEME.flowers.wilted_palette, 0.42),
            true,
        ),
        FlowerPhase::Mid => (
            blend_flower_palette(base_pal, THEME.flowers.wilted_palette, 0.14),
            false,
        ),
        _ => (base_pal, false),
    };

    let (grass_main, grass_alt, grass_rim) = match (special_type, phase) {
        (FlowerSpecialType::Golden, ph) if is_flower_active_phase(ph) => (
            [0x6A, 0xB8, 0x2E, 255],
            [0x7C, 0xC8, 0x38, 255],
            [0x4C, 0x91, 0x20, 255],
        ),
        (_, FlowerPhase::Empty) => (
            [0x24, 0x7A, 0x34, 255],
            [0x2A, 0x86, 0x3B, 255],
            [0x1A, 0x5E, 0x27, 255],
        ),
        (_, FlowerPhase::Low) => (
            [0x2B, 0x8F, 0x3F, 255],
            [0x33, 0x9C, 0x48, 255],
            [0x1F, 0x6F, 0x2F, 255],
        ),
        _ => (
            [0x32, 0xAD, 0x48, 255],
            [0x3D, 0xBC, 0x54, 255],
            [0x25, 0x89, 0x37, 255],
        ),
    };

    let mut buf = vec![0u8; 64 * 64 * 4];
    for y in 0..64i32 {
        for x in 0..64i32 {
            let idx = ((y as usize) * 64 + (x as usize)) * 4;
            let checker = ((x / 4 + y / 4) % 2) == 0;
            let col = if x == 0 || y == 0 || x == 61 || y == 61 {
                grass_rim
            } else if checker {
                grass_main
            } else {
                grass_alt
            };
            buf[idx..idx + 4].copy_from_slice(&col);
        }
    }

    // Чисто белые угловые тексели (63, 63) для вершинного цвета боковых стенок
    for by in 62..64usize {
        for bx in 62..64usize {
            let idx = (by * 64 + bx) * 4;
            buf[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }

    let petal_rgba = color_to_rgba8(pal.petal);
    let shade_rgba = color_to_rgba8(pal.shade);
    let hi_rgba = color_to_rgba8(pal.highlight);
    let core_rgba = color_to_rgba8(core_color_for(effective_style, pal, special_type, is_wilted));

    match phase {
        FlowerPhase::Empty => {
            fill_circle(&mut buf, 30.5, 30.5, 4.2, [0x4B, 0x36, 0x21, 255]);
            fill_circle(&mut buf, 30.5, 30.5, 2.0, [0x78, 0x55, 0x33, 255]);
        }
        FlowerPhase::Sprout => {
            let leaf_hi = [0x6E, 0xE7, 0x87, 255];
            let leaf_lo = [0x15, 0x80, 0x3D, 255];
            fill_circle(&mut buf, 25.5, 30.5, 5.0, leaf_lo);
            fill_circle(&mut buf, 35.5, 30.5, 5.0, leaf_lo);
            fill_circle(&mut buf, 25.5, 30.5, 3.6, leaf_hi);
            fill_circle(&mut buf, 35.5, 30.5, 3.6, leaf_hi);
            fill_circle(&mut buf, 30.5, 30.5, 2.5, [0xBB, 0xF7, 0xD0, 255]);
        }
        FlowerPhase::Bud => {
            let sepal = [0x15, 0x80, 0x3D, 255];
            fill_circle(&mut buf, 24.5, 30.5, 4.5, sepal);
            fill_circle(&mut buf, 36.5, 30.5, 4.5, sepal);
            fill_circle(&mut buf, 30.5, 24.5, 4.5, sepal);
            fill_circle(&mut buf, 30.5, 36.5, 4.5, sepal);
            fill_circle(&mut buf, 30.5, 30.5, 7.2, shade_rgba);
            fill_circle(&mut buf, 30.5, 30.5, 5.6, petal_rgba);
            fill_circle(&mut buf, 28.5, 28.5, 2.4, hi_rgba);
        }
        _ => {
            // Активные фазы: четкий вид сверху на 1, 2 или крупный цветок
            let scale_f = match phase {
                FlowerPhase::Low => 0.80,
                FlowerPhase::Mid => 0.92,
                FlowerPhase::BloomPop => 1.08,
                _ => 1.0,
            };
            if special_type == FlowerSpecialType::Rich {
                let gem = [0x6E, 0xE7, 0xB7, 255];
                fill_circle(&mut buf, 10.0, 10.0, 2.8, gem);
                fill_circle(&mut buf, 51.0, 10.0, 2.8, gem);
                fill_circle(&mut buf, 10.0, 51.0, 2.8, gem);
                fill_circle(&mut buf, 51.0, 51.0, 2.8, gem);
            } else if special_type == FlowerSpecialType::Golden {
                let gold_dot = [0xFE, 0xF0, 0x8A, 255];
                fill_circle(&mut buf, 9.0, 9.0, 3.0, gold_dot);
                fill_circle(&mut buf, 52.0, 52.0, 3.0, gold_dot);
            }

            match tier {
                0 => {
                    draw_top_blossom(
                        &mut buf,
                        30.5,
                        30.5,
                        15.0 * scale_f,
                        effective_style,
                        petal_rgba,
                        shade_rgba,
                        hi_rgba,
                        core_rgba,
                    );
                }
                1 => {
                    draw_top_blossom(
                        &mut buf,
                        20.0,
                        21.0,
                        11.5 * scale_f,
                        effective_style,
                        petal_rgba,
                        shade_rgba,
                        hi_rgba,
                        core_rgba,
                    );
                    draw_top_blossom(
                        &mut buf,
                        41.0,
                        40.0,
                        11.5 * scale_f,
                        effective_style,
                        petal_rgba,
                        shade_rgba,
                        hi_rgba,
                        core_rgba,
                    );
                }
                _ => {
                    // Уровень 2: 3 компактных цветка треугольником или один пышный с листиками
                    if matches!(
                        effective_style,
                        FlowerStyle::Sunflower | FlowerStyle::Rose | FlowerStyle::Cactus
                    ) {
                        let leaf = [0x15, 0x80, 0x3D, 255];
                        fill_circle(&mut buf, 13.0, 48.0, 6.0, leaf);
                        fill_circle(&mut buf, 48.0, 14.0, 6.0, leaf);
                        draw_top_blossom(
                            &mut buf,
                            30.5,
                            30.5,
                            19.5 * scale_f,
                            effective_style,
                            petal_rgba,
                            shade_rgba,
                            hi_rgba,
                            core_rgba,
                        );
                    } else {
                        draw_top_blossom(
                            &mut buf,
                            18.5,
                            20.0,
                            9.6 * scale_f,
                            effective_style,
                            petal_rgba,
                            shade_rgba,
                            hi_rgba,
                            core_rgba,
                        );
                        draw_top_blossom(
                            &mut buf,
                            42.5,
                            21.0,
                            9.6 * scale_f,
                            effective_style,
                            petal_rgba,
                            shade_rgba,
                            hi_rgba,
                            core_rgba,
                        );
                        draw_top_blossom(
                            &mut buf,
                            30.5,
                            41.5,
                            10.8 * scale_f,
                            effective_style,
                            petal_rgba,
                            shade_rgba,
                            hi_rgba,
                            core_rgba,
                        );
                    }
                }
            }
        }
    }

    buf
}

/// Строит полный 3D-меш кубика цветка для `(style, pollen_color, tier, special_type, phase)`.
pub fn build_flower_mesh_for_spec(
    style: FlowerStyle,
    pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
) -> Mesh {
    build_flower_mesh_for_spec_layered(style, pollen_color, tier, special_type, phase, 1)
}

/// Строит ступенчатый зелёный кубик цветка с плоским текстурированным верхом и чёткой высотой по фазе.
pub fn build_flower_mesh_for_spec_layered(
    _style: FlowerStyle,
    _pollen_color: PollenColor,
    tier: u8,
    special_type: FlowerSpecialType,
    phase: FlowerPhase,
    max_layers: u32,
) -> Mesh {
    let mut mb = ColorMeshBuilder::new();
    let _tier = tier.min(2);
    let lush_layers = max_layers.clamp(1, 7);

    let w = (THEME.scales.flower_cube_width_sim as f32) * SIM_TO_WORLD;
    let h_full = (THEME.scales.flower_cube_height_full_sim as f32) * SIM_TO_WORLD;
    let phase_height_ratio = match phase {
        FlowerPhase::Empty => 0.14_f32,
        FlowerPhase::Sprout => 0.26,
        FlowerPhase::Bud => 0.38,
        FlowerPhase::Low => 0.48,
        FlowerPhase::Mid => 0.72,
        FlowerPhase::Full => 1.00,
        FlowerPhase::BloomPop => 1.08,
    };
    let tier_h_bonus = 1.0 + (_tier as f32) * 0.05;
    let total_h = h_full * phase_height_ratio * tier_h_bonus;

    let side_col = if special_type == FlowerSpecialType::Golden && is_flower_active_phase(phase) {
        BLOCK_SIDE_GOLDEN
    } else if phase == FlowerPhase::Empty {
        BLOCK_SIDE_EMPTY
    } else if phase == FlowerPhase::Low {
        BLOCK_SIDE_WILTED
    } else {
        BLOCK_SIDE_ACTIVE
    };

    if lush_layers >= 2 && is_flower_active_phase(phase) {
        let plinth_h = (total_h * 0.22).max(0.08);
        mb.push_textured_top_box(
            Vec3::new(0.0, plinth_h * 0.5, 0.0),
            Vec3::new(w * 1.02, plinth_h, w * 1.02),
            BLOCK_PLINTH_ACTIVE,
            BLOCK_PLINTH_ACTIVE,
        );
        if lush_layers >= 4 {
            let mid_h = total_h * 0.14;
            mb.push_textured_top_box(
                Vec3::new(0.0, plinth_h + mid_h * 0.5, 0.0),
                Vec3::new(w * 1.01, mid_h, w * 1.01),
                ColorMeshBuilder::shade_color(side_col, 0.92),
                side_col,
            );
        }
    }

    mb.push_textured_top_box(
        Vec3::new(0.0, total_h * 0.5, 0.0),
        Vec3::new(w, total_h, w),
        side_col,
        Color::WHITE,
    );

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

/// Кеш общих 3D-мешей и процедурных 64x64 top-down текстур цветов (`FlowerAssetCache`).
#[derive(Resource, Default)]
pub struct FlowerAssetCache {
    initialized_shared: bool,
    meshes_by_key: HashMap<String, Handle<Mesh>>,
    mats_by_tex_key: HashMap<String, Handle<StandardMaterial>>,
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
    fn ensure_shared(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        if self.initialized_shared {
            return;
        }
        self.initialized_shared = true;

        self.mesh_shadow_disc = meshes.add(build_ground_disc_mesh(
            15.5 * SIM_TO_WORLD,
            15.5 * SIM_TO_WORLD,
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
            15.0 * SIM_TO_WORLD,
            15.0 * SIM_TO_WORLD,
            17.2 * SIM_TO_WORLD,
            17.2 * SIM_TO_WORLD,
            0.015,
            16,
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
            base_color: Color::srgba(250.0 / 255.0, 204.0 / 255.0, 21.0 / 255.0, 0.55),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_halo_blue = materials.add(StandardMaterial {
            base_color: Color::srgba(59.0 / 255.0, 130.0 / 255.0, 246.0 / 255.0, 0.55),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        self.mat_halo_red = materials.add(StandardMaterial {
            base_color: Color::srgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.55),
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

        self.mesh_pip = meshes.add(Sphere::new(0.11));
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

    fn get_or_create_flower_visual_assets(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        images: &mut Assets<Image>,
        f: &SimFlowerEntity,
        phase: FlowerPhase,
    ) -> (String, Handle<Mesh>, Handle<StandardMaterial>) {
        let base_key =
            get_flower_phase_sprite_key(f.style, f.pollen_color, f.tier, f.special_type, phase);
        let lush = f.max_layers.clamp(1, 7);
        let mesh_key = format!("{base_key}_l{lush}");

        let mesh_handle = if let Some(existing) = self.meshes_by_key.get(&mesh_key) {
            existing.clone()
        } else {
            let handle = meshes.add(build_flower_mesh_for_spec_layered(
                f.style,
                f.pollen_color,
                f.tier,
                f.special_type,
                phase,
                lush,
            ));
            self.meshes_by_key.insert(mesh_key.clone(), handle.clone());
            handle
        };

        let mat_handle = if let Some(existing) = self.mats_by_tex_key.get(&base_key) {
            existing.clone()
        } else {
            let rgba = generate_flower_top_texture_bytes(
                f.style,
                f.pollen_color,
                f.tier,
                f.special_type,
                phase,
            );
            let mut img = Image::new(
                Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            img.sampler = ImageSampler::nearest();
            let tex_handle = images.add(img);
            let mat = materials.add(StandardMaterial {
                base_color: if phase == FlowerPhase::Low {
                    Color::srgba(0.94, 0.94, 0.96, 0.88)
                } else {
                    Color::WHITE
                },
                base_color_texture: Some(tex_handle),
                emissive: if f.special_type == FlowerSpecialType::Golden
                    && is_flower_active_phase(phase)
                {
                    LinearRgba::from(Color::srgb_u8(0xFF, 0xC8, 0x3A))
                        * THEME.scales.flower_golden_emissive
                } else {
                    LinearRgba::BLACK
                },
                alpha_mode: if phase == FlowerPhase::Low {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                perceptual_roughness: 0.86,
                ..default()
            });
            self.mats_by_tex_key.insert(base_key, mat.clone());
            mat
        };

        (mesh_key, mesh_handle, mat_handle)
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
    last_xz_scale: f32,
    last_y_scale: f32,
    last_hop_y: f32,
    last_vis_mask: u16,
    last_tool_full: bool,
    last_pip_count: u8,
}

impl Default for FlowerSyncCache {
    fn default() -> Self {
        Self {
            initialized: false,
            last_xz_scale: -1.0,
            last_y_scale: -1.0,
            last_hop_y: -1.0,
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
    body_mat: Handle<StandardMaterial>,
) -> Entity {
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
                    Transform::from_xyz(0.0, 0.004, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            tool_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_tool_ok.clone()),
                    Transform::from_xyz(0.0, 0.012, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            sprinkler_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_sprinkler_ring.clone()),
                    Transform::from_xyz(0.0, 0.016, 0.0),
                    Visibility::Hidden,
                ))
                .id();

            boost_ring = parent
                .spawn((
                    FlowerPartNode,
                    Mesh3d(assets.mesh_ring_unit.clone()),
                    MeshMaterial3d(assets.mat_boost_ring.clone()),
                    Transform::from_xyz(0.0, 0.020, 0.0),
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
                    Transform::from_xyz(0.0, 0.024, 0.0),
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
/// и анимирует ступенчатую высоту, подпрыгивание, кольца, капли воды, блестки и индикаторы слоёв.
pub fn sync_flower_entities_system(
    mut commands: Commands,
    sim: Res<SimEngineResource>,
    flower_state: Res<FlowerRenderState>,
    graphics: Res<GraphicsSettings>,
    mut index: ResMut<FlowerEntityIndex>,
    mut assets: ResMut<FlowerAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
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
    // Расширенный запас видимости для 3D-перспективы камеры (исключает исчезновение дальних грядок)
    let view_min_x = w.camera_x - 360.0;
    let view_max_x = w.camera_x + view_w + 360.0;
    let view_min_y = w.camera_y - 520.0;
    let view_max_y = w.camera_y + view_h + 360.0;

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

    let h_full_world = (THEME.scales.flower_cube_height_full_sim as f32) * SIM_TO_WORLD;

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

        let xz_scale = 1.0_f32
            + if is_tool_target { 0.03 } else { 0.0 }
            + (f.bounce.max(0.0) as f32) * 0.05;
        let y_scale = compute_flower_step_y_scale(f, phase);
        let hop_y = (compute_flower_hop_px(f.bounce) as f32) * SIM_TO_WORLD;

        let phase_h_factor = match phase {
            FlowerPhase::Empty => 0.14_f32,
            FlowerPhase::Sprout => 0.26,
            FlowerPhase::Bud => 0.38,
            FlowerPhase::Low => 0.48,
            FlowerPhase::Mid => 0.72,
            FlowerPhase::Full => 1.00,
            FlowerPhase::BloomPop => 1.08,
        };
        let block_top_y = hop_y + h_full_world * phase_h_factor * y_scale;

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
                    let (_, next_mesh, next_mat) = assets.get_or_create_flower_visual_assets(
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        f,
                        phase,
                    );
                    if let Ok((mut mesh3d, mut mat3d)) = q_mesh_mat.get_mut(parts.body) {
                        mesh3d.0 = next_mesh;
                        mat3d.0 = next_mat;
                    }
                    cached_key.0 = next_key;
                }

                let force = !sync_cache.initialized;
                let xz_changed = force || (xz_scale - sync_cache.last_xz_scale).abs() > 1e-4;
                let y_changed = force || (y_scale - sync_cache.last_y_scale).abs() > 1e-4;
                let hop_changed = force || (hop_y - sync_cache.last_hop_y).abs() > 1e-4;

                // 1) Кубик цветка со ступенчатой высотой (без наклонного шатания)
                if xz_changed || y_changed || hop_changed {
                    if let Ok((mut b_tf, _)) = q_part.get_mut(parts.body) {
                        if hop_changed {
                            b_tf.translation.y = hop_y;
                        }
                        b_tf.scale = Vec3::new(xz_scale, y_scale, xz_scale);
                    }
                }

                let prev_mask = sync_cache.last_vis_mask;

                // 2) Подсветка зоны инструмента вокруг кубика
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
                    if !was_tool || xz_changed || y_changed {
                        if let Ok((mut tr_tf, mut tr_vis)) = q_part.get_mut(parts.tool_ring) {
                            tr_tf.translation.y = block_top_y + 0.02;
                            tr_tf.scale = Vec3::new(xz_scale * 1.05, 1.0, xz_scale * 1.05);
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

                // 3) Кольцо влажности спринклера
                let was_spr = (prev_mask & MASK_SPRINKLER) != 0;
                if under_sprinkler {
                    if !was_spr || xz_changed || y_changed {
                        if let Ok((mut sr_tf, mut sr_vis)) = q_part.get_mut(parts.sprinkler_ring) {
                            sr_tf.translation.y = block_top_y + 0.015;
                            sr_tf.scale = Vec3::splat(xz_scale * 1.02);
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

                // 4) Пульсирующее кольцо field_boost
                let was_boost = (prev_mask & MASK_BOOST) != 0;
                if is_field_boosted {
                    if let Ok((mut br_tf, mut br_vis)) = q_part.get_mut(parts.boost_ring) {
                        let pulse =
                            1.04 + 0.06 * ((elapsed * 3.8 + (f.id as f64) * 0.5).sin() as f32);
                        br_tf.translation.y = block_top_y + 0.025;
                        br_tf.scale = Vec3::splat(xz_scale * pulse);
                        if *br_vis != Visibility::Inherited {
                            *br_vis = Visibility::Inherited;
                        }
                    }
                } else if was_boost {
                    if let Ok((_, mut br_vis)) = q_part.get_mut(parts.boost_ring) {
                        *br_vis = Visibility::Hidden;
                    }
                }

                // 5) Многослойный ореол (layers >= 2)
                let show_halo = active && f.layers >= 2;
                let was_halo = (prev_mask & MASK_HALO) != 0;
                if show_halo {
                    if !was_halo
                        || xz_changed
                        || y_changed
                        || sync_cache.last_pip_count != (f.layers as u8)
                    {
                        if let Ok((mut hr_tf, mut hr_vis)) = q_part.get_mut(parts.halo_ring) {
                            let layer_expand =
                                1.02 + ((f.layers.saturating_sub(2)).min(4) as f32) * 0.03;
                            hr_tf.translation.y = 0.028;
                            hr_tf.scale = Vec3::splat(xz_scale * layer_expand);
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

                // 6) Блески для golden / rich (отключаются в низком пресете)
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
                            let sx = ((p + kf * 0.7).cos() * (8.5 + kf * 1.6)) as f32 * SIM_TO_WORLD;
                            let sy = block_top_y + 0.25 + ((p * 1.3).sin() as f32) * 0.14;
                            let sz = ((p + kf * 0.7).sin() * (8.5 + kf * 1.6)) as f32 * SIM_TO_WORLD;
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

                // 7) Водяные капли от спринклера
                let was_drop0 = (prev_mask & MASK_DROP0) != 0;
                let dx_offset = (((f.id % 3) as f32) - 1.0) * 5.2 * SIM_TO_WORLD;
                if under_sprinkler {
                    let drop_phase_1 = ((elapsed * 1.9 + (f.id as f64) * 0.37) % 1.0) as f32;
                    if let Ok((mut d1_tf, mut d1_vis)) = q_part.get_mut(parts.drops[0]) {
                        let y = block_top_y + 0.45 - drop_phase_1 * 0.35;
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

                let show_drop_2 =
                    under_sprinkler && ((f.id + (elapsed * 4.0).floor() as u64) % 2 == 0);
                let was_drop1 = (prev_mask & MASK_DROP1) != 0;
                if show_drop_2 {
                    let drop_phase_2 =
                        ((elapsed * 2.3 + (f.id as f64) * 0.61 + 0.45) % 1.0) as f32;
                    if let Ok((mut d2_tf, mut d2_vis)) = q_part.get_mut(parts.drops[1]) {
                        let y = block_top_y + 0.40 - drop_phase_2 * 0.32;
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

                // 8) Восходящая искра field_boost
                let show_boost_sparkle = !graphics.low_preset
                    && is_field_boosted
                    && ((f.id + (elapsed * 3.0).floor() as u64) % 3 == 0);
                let was_boost_sparkle = (prev_mask & MASK_BOOST_SPARKLE) != 0;
                if show_boost_sparkle {
                    if let Ok((mut bs_tf, mut bs_vis)) = q_part.get_mut(parts.boost_sparkle) {
                        let rise_phase = ((elapsed * 1.35 + (f.id as f64) * 0.29) % 1.0) as f32;
                        let gx =
                            ((rise_phase as f64 * std::f64::consts::TAU + (f.id as f64)).sin()
                                * 4.5) as f32
                                * SIM_TO_WORLD;
                        let gy = block_top_y + 0.16 + rise_phase * 0.55;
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

                // 9) Индикаторы слоёв над верхней гранью блока
                let pip_count = if active && f.max_layers > 1 && f.layers > 0 {
                    (f.layers as usize).min(7)
                } else {
                    0
                };
                let pip_count_u8 = pip_count as u8;
                if force
                    || sync_cache.last_pip_count != pip_count_u8
                    || (pip_count > 0 && (y_changed || hop_changed))
                {
                    let spacing = 5.0 * SIM_TO_WORLD;
                    let start_x = -((pip_count.saturating_sub(1) as f32) * spacing) * 0.5;
                    let base_y = block_top_y + 0.14;
                    for (p_idx, &pip_ent) in parts.pips.iter().enumerate() {
                        if let Ok((mut pip_tf, mut pip_vis)) = q_part.get_mut(pip_ent) {
                            if p_idx < pip_count {
                                pip_tf.translation = Vec3::new(
                                    start_x + (p_idx as f32) * spacing,
                                    base_y,
                                    10.5 * SIM_TO_WORLD,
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
                if xz_changed {
                    sync_cache.last_xz_scale = xz_scale;
                }
                if y_changed {
                    sync_cache.last_y_scale = y_scale;
                }
                if hop_changed {
                    sync_cache.last_hop_y = hop_y;
                }
                sync_cache.last_vis_mask = next_mask;
                sync_cache.last_tool_full = t_full;
                sync_cache.last_pip_count = pip_count_u8;
                let _ = parts.shadow;
            }
        } else {
            let (sprite_key, body_mesh, body_mat) = assets.get_or_create_flower_visual_assets(
                &mut meshes,
                &mut materials,
                &mut images,
                f,
                phase,
            );
            let root = spawn_flower_entity(
                &mut commands,
                &assets,
                f,
                phase,
                sprite_key,
                body_mesh,
                body_mat,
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
