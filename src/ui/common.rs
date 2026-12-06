//! Общие примитивы Chunky Game UI, палитра, локализованные вспомогательные блоки
//! и локальное сохранение прогресса для `roymed_game`.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiTransform;
use bevy::ui_widgets::Button as UiButton;
use roymed_core::catalog::GameCatalog;
use roymed_core::i18n::{pick, token_label, token_short_desc};
use roymed_core::logic::{
    apply_offline_progress, compute_offline_summary, create_initial_save_state,
    deserialize_save_state, serialize_save_state, SAVE_STORAGE_KEY,
};
use roymed_core::types::{
    AbilityKind, AmuletKind, AppLanguage, BeeSpeciesDef, GameSaveState, OfflineSummary,
    PartialAmuletBonuses, RarityTier,
};

use crate::theme::{parse_theme_color_or, THEME};

/// Сбалансированная, комфортная для глаз палитра Chunky Game UI (тёплый эспрессо + сатиновые акценты).
pub struct UiPalette;

impl UiPalette {
    pub const PANEL_BG: Color = Color::srgb_u8(0x22, 0x1B, 0x16);
    pub const PANEL_HEADER: Color = Color::srgb_u8(0x1B, 0x15, 0x11);
    pub const PANEL_SUBTLE: Color = Color::srgb_u8(0x2A, 0x22, 0x1C);
    pub const CARD_BG: Color = Color::srgb_u8(0x2F, 0x26, 0x1F);
    pub const CARD_SUBTLE: Color = Color::srgb_u8(0x3A, 0x2F, 0x27);
    pub const CARD_GOLD: Color = Color::srgb_u8(0x3D, 0x30, 0x1B);
    pub const CARD_SUCCESS: Color = Color::srgb_u8(0x1D, 0x33, 0x26);
    pub const CARD_DANGER: Color = Color::srgb_u8(0x3B, 0x20, 0x22);
    pub const CARD_INFO: Color = Color::srgb_u8(0x1D, 0x2D, 0x3B);
    pub const CARD_MYTHIC: Color = Color::srgb_u8(0x2F, 0x21, 0x3B);

    pub const BORDER_GOLD: Color = Color::srgb_u8(0xC9, 0x97, 0x3E);
    pub const BORDER_WOOD: Color = Color::srgb_u8(0x59, 0x48, 0x3A);
    pub const BORDER_GREEN: Color = Color::srgb_u8(0x44, 0xA8, 0x6B);
    pub const BORDER_RED: Color = Color::srgb_u8(0xD4, 0x63, 0x66);
    pub const BORDER_BLUE: Color = Color::srgb_u8(0x52, 0x99, 0xCC);

    pub const TEXT: Color = Color::srgb_u8(0xF5, 0xEC, 0xDB);
    pub const TEXT_MUTED: Color = Color::srgb_u8(0xB8, 0xA7, 0x8F);
    pub const ACCENT_GOLD: Color = Color::srgb_u8(0xEB, 0xB8, 0x4D);
    pub const ACCENT_GREEN: Color = Color::srgb_u8(0x57, 0xC4, 0x7E);
    pub const CRIT_GREEN: Color = Color::srgb_u8(0x68, 0xD3, 0x8D);
    pub const ACCENT_TEAL: Color = Color::srgb_u8(0x4D, 0xC8, 0xC0);
    pub const ACCENT_RED: Color = Color::srgb_u8(0xE8, 0x6B, 0x6F);
    pub const ACCENT_BLUE: Color = Color::srgb_u8(0x68, 0xAD, 0xE8);
    pub const ACCENT_MYTHIC: Color = Color::srgb_u8(0xC4, 0x8B, 0xE8);
    pub const POLLEN_WHITE: Color = Color::srgb_u8(0xEE, 0xF1, 0xF5);
    pub const POLLEN_BLUE: Color = Color::srgb_u8(0x6C, 0xA8, 0xEB);
    pub const POLLEN_RED: Color = Color::srgb_u8(0xE8, 0x74, 0x84);

    pub const BTN_BUY_BG: Color = Color::srgb_u8(0xDC, 0xA5, 0x3B);
    pub const BTN_BUY_BORDER: Color = Color::srgb_u8(0x8A, 0x5E, 0x16);
    pub const BTN_BUY_TEXT: Color = Color::srgb_u8(0x1D, 0x14, 0x0B);

    pub const BTN_PRIMARY_BG: Color = Color::srgb_u8(0x2D, 0x87, 0x52);
    pub const BTN_PRIMARY_BORDER: Color = Color::srgb_u8(0x1C, 0x57, 0x35);

    pub const BTN_INFO_BG: Color = Color::srgb_u8(0x2E, 0x64, 0xA8);
    pub const BTN_INFO_BORDER: Color = Color::srgb_u8(0x1E, 0x43, 0x73);

    pub const BTN_DANGER_BG: Color = Color::srgb_u8(0xB5, 0x3D, 0x42);
    pub const BTN_DANGER_BORDER: Color = Color::srgb_u8(0x7A, 0x23, 0x27);

    pub const BTN_GHOST_BG: Color = Color::srgb_u8(0x3E, 0x32, 0x29);
    pub const BTN_GHOST_BORDER: Color = Color::srgb_u8(0x5C, 0x4A, 0x3C);

    pub const BTN_DISABLED_BG: Color = Color::srgb_u8(0x2C, 0x24, 0x1E);
    pub const BTN_DISABLED_BORDER: Color = Color::srgb_u8(0x20, 0x19, 0x15);
    pub const BTN_DISABLED_TEXT: Color = Color::srgb_u8(0x87, 0x78, 0x66);

    pub const BACKDROP: Color = Color::srgba(0.05, 0.04, 0.03, 0.74);
    pub const HUD_GLASS: Color = Color::srgba(0.13, 0.10, 0.08, 0.88);
}

pub fn pollen_color_ui(c: roymed_core::types::PollenColor) -> Color {
    match c {
        roymed_core::types::PollenColor::White => UiPalette::POLLEN_WHITE,
        roymed_core::types::PollenColor::Blue => UiPalette::POLLEN_BLUE,
        roymed_core::types::PollenColor::Red => UiPalette::POLLEN_RED,
    }
}

pub fn dominant_color_ui(c: roymed_core::types::DominantColor) -> Color {
    match c {
        roymed_core::types::DominantColor::White => UiPalette::POLLEN_WHITE,
        roymed_core::types::DominantColor::Blue => UiPalette::POLLEN_BLUE,
        roymed_core::types::DominantColor::Red => UiPalette::POLLEN_RED,
        roymed_core::types::DominantColor::Mixed => UiPalette::ACCENT_GOLD,
    }
}

pub fn bee_color_ui(c: roymed_core::types::BeeColor) -> Color {
    match c {
        roymed_core::types::BeeColor::White => UiPalette::POLLEN_WHITE,
        roymed_core::types::BeeColor::Blue => UiPalette::POLLEN_BLUE,
        roymed_core::types::BeeColor::Red => UiPalette::POLLEN_RED,
        roymed_core::types::BeeColor::Neutral => UiPalette::ACCENT_GOLD,
    }
}

/// Единая цветовая шкала редкостей для всех окон (улей, индекс, инкубация, сувениры).
pub fn rarity_color(rarity: RarityTier) -> Color {
    let d = THEME.ui_design;
    match rarity {
        RarityTier::Common => d.rarity_common,
        RarityTier::Rare => d.rarity_rare,
        RarityTier::Epic => d.rarity_epic,
        RarityTier::Legendary => d.rarity_legendary,
        RarityTier::Mythic => d.rarity_mythic,
        RarityTier::Event => d.rarity_event,
    }
}

/// Приглушённый фон карточек под редкость пчелы.
pub fn rarity_card_bg(rarity: RarityTier) -> Color {
    let d = THEME.ui_design;
    match rarity {
        RarityTier::Common => d.rarity_bg_common,
        RarityTier::Rare => d.rarity_bg_rare,
        RarityTier::Epic => d.rarity_bg_epic,
        RarityTier::Legendary => d.rarity_bg_legendary,
        RarityTier::Mythic => d.rarity_bg_mythic,
        RarityTier::Event => d.rarity_bg_event,
    }
}

/// Вычисляет адаптивный `UiScale` по высоте окна (эталон 1080p).
pub fn compute_ui_scale_for_height(height_px: f32) -> f32 {
    if !height_px.is_finite() || height_px <= 0.0 {
        return 1.0;
    }
    let d = THEME.ui_design;
    (height_px / d.ui_ref_height).clamp(d.ui_scale_min, d.ui_scale_max)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnVariant {
    Primary,
    Buy,
    Info,
    Danger,
    Ghost,
    Disabled,
}

impl BtnVariant {
    pub fn colors(self) -> (Color, Color, Color) {
        match self {
            BtnVariant::Primary => (
                UiPalette::BTN_PRIMARY_BG,
                UiPalette::BTN_PRIMARY_BORDER,
                UiPalette::TEXT,
            ),
            BtnVariant::Buy => (
                UiPalette::BTN_BUY_BG,
                UiPalette::BTN_BUY_BORDER,
                UiPalette::BTN_BUY_TEXT,
            ),
            BtnVariant::Info => (
                UiPalette::BTN_INFO_BG,
                UiPalette::BTN_INFO_BORDER,
                UiPalette::TEXT,
            ),
            BtnVariant::Danger => (
                UiPalette::BTN_DANGER_BG,
                UiPalette::BTN_DANGER_BORDER,
                UiPalette::TEXT,
            ),
            BtnVariant::Ghost => (
                UiPalette::BTN_GHOST_BG,
                UiPalette::BTN_GHOST_BORDER,
                UiPalette::TEXT,
            ),
            BtnVariant::Disabled => (
                UiPalette::BTN_DISABLED_BG,
                UiPalette::BTN_DISABLED_BORDER,
                UiPalette::BTN_DISABLED_TEXT,
            ),
        }
    }
}

/// Текущая epoch-метка в миллисекундах.
pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1_700_000_000_000, |d| d.as_millis() as u64)
}

pub fn amulet_short_glyph(kind: AmuletKind) -> &'static str {
    match kind {
        AmuletKind::Star => "STR",
        AmuletKind::Moon => "MON",
        AmuletKind::KingBeetle => "KBG",
        AmuletKind::StickBug => "STK",
        AmuletKind::Cog => "COG",
        AmuletKind::Ant => "ANT",
        AmuletKind::Shell => "SHL",
    }
}

pub fn format_amulet_bonus_lines(
    bonuses: &PartialAmuletBonuses,
    lang: AppLanguage,
) -> Vec<(String, Color)> {
    let mut lines = Vec::new();
    let mut push = |val: Option<f64>, ru: &str, en: &str, color: Color| {
        if let Some(v) = val {
            if v.abs() > 1e-6 && !v.is_nan() {
                let pct = v * 100.0;
                let label = pick(lang, ru, en);
                let formatted = if (pct - pct.round()).abs() >= 0.05 {
                    format!("+{pct:.1}% {label}")
                } else {
                    format!("+{:.0}% {label}", pct.round())
                };
                lines.push((formatted, color));
            }
        }
    };

    push(bonuses.capacity_bonus, "Вместимость", "Capacity", UiPalette::ACCENT_GOLD);
    push(bonuses.pollen_bonus, "Вся пыльца", "Total Pollen", UiPalette::ACCENT_GOLD);
    push(bonuses.white_pollen_bonus, "Белая пыльца", "White Pollen", UiPalette::POLLEN_WHITE);
    push(bonuses.blue_pollen_bonus, "Синяя пыльца", "Blue Pollen", UiPalette::POLLEN_BLUE);
    push(bonuses.red_pollen_bonus, "Красная пыльца", "Red Pollen", UiPalette::POLLEN_RED);
    push(bonuses.convert_bonus, "Конверсия мёда", "Convert Rate", UiPalette::ACCENT_GOLD);
    push(bonuses.attack_bonus, "Атака пчёл", "Bee Attack", UiPalette::ACCENT_RED);
    push(bonuses.defense_bonus, "Защита", "Defense", UiPalette::ACCENT_GREEN);
    push(bonuses.speed_bonus, "Скорость", "Move Speed", UiPalette::ACCENT_BLUE);
    push(bonuses.crit_chance_bonus, "Шанс крита", "Crit Chance", UiPalette::CRIT_GREEN);
    push(bonuses.crit_power_bonus, "Сила крита", "Crit Power", UiPalette::CRIT_GREEN);
    push(bonuses.instant_convert_ratio, "Мгновенный мёд", "Instant Honey", UiPalette::ACCENT_GOLD);

    if lines.is_empty() {
        lines.push((
            pick(lang, "Нет активных бонусов", "No active bonuses").to_string(),
            UiPalette::TEXT_MUTED,
        ));
    }
    lines
}

/// Путь локального файла сохранения.
pub fn local_save_file_path() -> PathBuf {
    PathBuf::from(format!("{SAVE_STORAGE_KEY}.json"))
}

/// Загружает сохранение с диска (если есть), применяет оффлайн-прогресс.
pub fn load_save_from_disk(
    catalog: &GameCatalog,
    now_ms: u64,
) -> (GameSaveState, bool, Option<OfflineSummary>) {
    let path = local_save_file_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (create_initial_save_state(catalog, now_ms), false, None);
    };
    let parsed = deserialize_save_state(catalog, Some(&raw));
    let progressed = apply_offline_progress(catalog, &parsed, now_ms);
    let summary = compute_offline_summary(catalog, &parsed, &progressed, now_ms);
    let has_saved = progressed.stats.total_pollen > 0.0 || progressed.honey > 0.0;
    (progressed, has_saved, summary)
}

/// Сохраняет текущее состояние в локальный JSON-файл.
pub fn save_state_to_disk(
    catalog: &GameCatalog,
    state: &GameSaveState,
    now_ms: u64,
) -> Result<String, String> {
    let json =
        serialize_save_state(catalog, state, now_ms).map_err(|e| format!("Serialize error: {e}"))?;
    let path = local_save_file_path();
    std::fs::write(&path, &json).map_err(|e| format!("Write error: {e}"))?;
    Ok(path.display().to_string())
}

#[derive(Component, Clone, Copy)]
pub struct ButtonBaseBg(pub Color);

/// Вычисляет цвет текста для UI-подсказок на базе THEME.
pub fn text_style(size: f32, color: Color) -> (TextFont, TextColor) {
    (
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

/// Вспомогательный конструктор текстового узла.
pub fn spawn_label(parent: &mut ChildSpawnerCommands, text: impl Into<String>, size: f32, color: Color) {
    parent.spawn((
        Text::new(text.into()),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    ));
}

/// Текстовый узел с читаемой тенью (для крупных чисел HUD, заголовков и портретных меток).
pub fn spawn_label_shadowed(
    parent: &mut ChildSpawnerCommands,
    text: impl Into<String>,
    size: f32,
    color: Color,
) {
    parent.spawn((
        Text::new(text.into()),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::new(1.5, 1.5),
            color: Color::srgba(0.05, 0.03, 0.02, 0.92),
        },
    ));
}

/// Компактный ключевой стат-тайл для карточек пчёл и сводок.
pub fn spawn_key_stat_tile(
    parent: &mut ChildSpawnerCommands,
    label: impl Into<String>,
    value: impl Into<String>,
    accent: Color,
) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: Val::Px(84.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(THEME.ui_design.space_2), Val::Px(6.0)),
                row_gap: Val::Px(2.0),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                ..default()
            },
            BackgroundColor(UiPalette::PANEL_HEADER),
            BorderColor::all(UiPalette::BORDER_WOOD),
        ))
        .with_children(|tile| {
            spawn_label(tile, label, THEME.ui_design.font_xs, UiPalette::TEXT_MUTED);
            spawn_label_shadowed(tile, value, THEME.ui_design.font_subtitle, accent);
        });
}

/// Стилизованный портрет пчелы в рамке редкости (тело + полоска + глаза + одарённая звезда).
pub fn spawn_bee_portrait(
    parent: &mut ChildSpawnerCommands,
    sp: &BeeSpeciesDef,
    is_gifted: bool,
    size_px: f32,
) {
    let rarity_col = rarity_color(sp.rarity);
    let card_bg = rarity_card_bg(sp.rarity);
    let body_col = parse_theme_color_or(&sp.body_color, UiPalette::ACCENT_GOLD);
    let stripe_col = parse_theme_color_or(&sp.stripe_color, UiPalette::PANEL_HEADER);
    let border_col = if is_gifted {
        UiPalette::ACCENT_GOLD
    } else {
        rarity_col
    };

    parent
        .spawn((
            Node {
                width: Val::Px(size_px),
                height: Val::Px(size_px),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(if is_gifted { 2.5 } else { 2.0 })),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor::all(border_col),
        ))
        .with_children(|frame| {
            // Мини-силуэт пчелы: округлый корпус, центральная полоса и два глаза
            let body_w = (size_px * 0.62).max(20.0);
            let body_h = (size_px * 0.44).max(15.0);
            frame
                .spawn((
                    Node {
                        width: Val::Px(body_w),
                        height: Val::Px(body_h),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(body_h * 0.48)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(Val::Px(3.0), Val::Px(0.0)),
                        ..default()
                    },
                    BackgroundColor(body_col),
                    BorderColor::all(UiPalette::PANEL_HEADER),
                ))
                .with_children(|body| {
                    body.spawn((
                        Node {
                            width: Val::Px((body_w * 0.24).max(5.0)),
                            height: Val::Percent(100.0),
                            margin: UiRect::left(Val::Px(body_w * 0.14)),
                            ..default()
                        },
                        BackgroundColor(stripe_col),
                    ));
                    body.spawn(Node {
                        column_gap: Val::Px(2.0),
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    })
                    .with_children(|eyes| {
                        for _ in 0..2 {
                            eyes.spawn((
                                Node {
                                    width: Val::Px(3.5),
                                    height: Val::Px(4.5),
                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(UiPalette::PANEL_HEADER),
                            ));
                        }
                    });
                });

            if is_gifted {
                frame
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(2.0),
                            top: Val::Px(1.0),
                            ..default()
                        },
                    ))
                    .with_children(|star| {
                        spawn_label_shadowed(star, "*", THEME.ui_design.font_body, UiPalette::ACCENT_GOLD);
                    });
            }
        });
}

/// Строит кнопку Chunky Game UI с привязанным `UiAction`.
pub fn spawn_action_button<A: Component>(
    parent: &mut ChildSpawnerCommands,
    action: A,
    label: impl Into<String>,
    variant: BtnVariant,
    font_size: f32,
    pad_x: f32,
    pad_y: f32,
) {
    let (bg, border, fg) = variant.colors();
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            ButtonBaseBg(bg),
            UiTransform::default(),
            action,
            Node {
                padding: UiRect::axes(Val::Px(pad_x), Val::Px(pad_y)),
                border: UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(4.0)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label.into()),
                TextFont {
                    font_size: FontSize::Px(font_size),
                    ..default()
                },
                TextColor(fg),
            ));
        });
}

/// Строит бейдж.
pub fn spawn_badge(
    parent: &mut ChildSpawnerCommands,
    label: impl Into<String>,
    bg: Color,
    border: Color,
    fg: Color,
    font_size: f32,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(THEME.ui_design.space_2), Val::Px(3.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|b| {
            spawn_label(b, label, font_size, fg);
        });
}

/// Строит горизонтальную полосу прогресса.
pub fn spawn_progress_bar(
    parent: &mut ChildSpawnerCommands,
    ratio: f32,
    height_px: f32,
    fill_color: Color,
    bg_color: Color,
) {
    let pct = (ratio.clamp(0.0, 1.0)) * 100.0;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height_px),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(height_px * 0.5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(bg_color),
            BorderColor::all(UiPalette::BORDER_WOOD),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: Val::Percent(pct),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(height_px * 0.5)),
                    ..default()
                },
                BackgroundColor(fill_color),
            ));
        });
}

pub struct AbilityIconMeta {
    pub glyph: &'static str,
    pub default_label: &'static str,
    pub accent: Color,
}

pub fn ability_icon_meta(kind: AbilityKind) -> AbilityIconMeta {
    match kind {
        AbilityKind::Haste => AbilityIconMeta {
            glyph: ">>",
            default_label: "Haste",
            accent: Color::srgb_u8(0xFA, 0xCC, 0x15),
        },
        AbilityKind::Focus => AbilityIconMeta {
            glyph: "(+)",
            default_label: "Focus",
            accent: Color::srgb_u8(0xA3, 0xE6, 0x35),
        },
        AbilityKind::Melody => AbilityIconMeta {
            glyph: "d/",
            default_label: "Melody",
            accent: Color::srgb_u8(0xF4, 0x72, 0xB6),
        },
        AbilityKind::Bomb => AbilityIconMeta {
            glyph: "(*)",
            default_label: "Bomb",
            accent: Color::srgb_u8(0xFB, 0x92, 0x3C),
        },
        AbilityKind::HoneyMark => AbilityIconMeta {
            glyph: "[H]",
            default_label: "Honey Mark",
            accent: Color::srgb_u8(0xF5, 0x9E, 0x0B),
        },
        AbilityKind::PollenMark => AbilityIconMeta {
            glyph: "[P]",
            default_label: "Pollen Mark",
            accent: Color::srgb_u8(0xFE, 0xF0, 0x8A),
        },
        AbilityKind::Inspire => AbilityIconMeta {
            glyph: "*+*",
            default_label: "Inspire",
            accent: Color::srgb_u8(0xFD, 0xE0, 0x47),
        },
        AbilityKind::BlueBoost => AbilityIconMeta {
            glyph: "^B",
            default_label: "Blue Boost",
            accent: Color::srgb_u8(0x60, 0xA5, 0xFA),
        },
        AbilityKind::RedBoost => AbilityIconMeta {
            glyph: "^R",
            default_label: "Red Boost",
            accent: Color::srgb_u8(0xFB, 0x71, 0x85),
        },
        AbilityKind::WhiteBoost => AbilityIconMeta {
            glyph: "^W",
            default_label: "White Boost",
            accent: Color::srgb_u8(0xF8, 0xFA, 0xFC),
        },
        AbilityKind::TabbyLove => AbilityIconMeta {
            glyph: "=^=",
            default_label: "Tabby Love",
            accent: Color::srgb_u8(0xFB, 0x92, 0x3C),
        },
        AbilityKind::Beamstorm => AbilityIconMeta {
            glyph: "\\|/",
            default_label: "Beamstorm",
            accent: Color::srgb_u8(0xFE, 0xF0, 0x8A),
        },
        AbilityKind::GumdropBarrage => AbilityIconMeta {
            glyph: "oOo",
            default_label: "Gumdrop Barrage",
            accent: Color::srgb_u8(0xF4, 0x72, 0xB6),
        },
        AbilityKind::RedPulse => AbilityIconMeta {
            glyph: "(R)",
            default_label: "Red Pulse",
            accent: Color::srgb_u8(0xEF, 0x44, 0x44),
        },
        AbilityKind::BluePulse => AbilityIconMeta {
            glyph: "(B)",
            default_label: "Blue Pulse",
            accent: Color::srgb_u8(0x3B, 0x82, 0xF6),
        },
        AbilityKind::FestiveGift => AbilityIconMeta {
            glyph: "[G]",
            default_label: "Festive Gift",
            accent: Color::srgb_u8(0x22, 0xC5, 0x5E),
        },
        AbilityKind::MindHack => AbilityIconMeta {
            glyph: "[#]",
            default_label: "Mind Hack",
            accent: Color::srgb_u8(0x22, 0xD3, 0xEE),
        },
    }
}

/// Компактная стилизованная иконка жетона способности пчелы (в стиле 3D-токенов поля).
pub fn spawn_ability_token_icon(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    kind: AbilityKind,
    size_px: f32,
) {
    let meta = ability_icon_meta(kind);
    let token_color = catalog
        .bees
        .token_meta
        .get(&kind)
        .map(|t| parse_theme_color_or(&t.color, meta.accent))
        .unwrap_or(meta.accent);

    parent
        .spawn((
            Node {
                width: Val::Px(size_px),
                height: Val::Px(size_px),
                padding: UiRect::all(Val::Px(2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(if size_px <= 26.0 {
                    4.0
                } else {
                    THEME.ui_design.radius_sm
                })),
                ..default()
            },
            BackgroundColor(UiPalette::PANEL_HEADER),
            BorderColor::all(token_color),
        ))
        .with_children(|tile| {
            spawn_label(tile, meta.glyph, (size_px * 0.44).clamp(10.0, 14.0), token_color);
        });
}

/// Ряд с иконкой способности, названием и кратким описанием (для карточки пчелы и индекса).
pub fn spawn_ability_token_chips(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    pool: &[AbilityKind],
    show_descriptions: bool,
    lang: AppLanguage,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(6.0),
            row_gap: Val::Px(5.0),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            for &kind in pool {
                let meta = ability_icon_meta(kind);
                let token_def = catalog.bees.token_meta.get(&kind);
                let token_color = token_def
                    .map(|t| parse_theme_color_or(&t.color, meta.accent))
                    .unwrap_or(meta.accent);
                let label = token_label(catalog, kind, lang);
                let desc = token_short_desc(catalog, kind, lang);

                row.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                        column_gap: Val::Px(6.0),
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::PANEL_SUBTLE),
                    BorderColor::all(token_color),
                ))
                .with_children(|chip| {
                    spawn_ability_token_icon(chip, catalog, kind, 24.0);
                    chip.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(1.0),
                        ..default()
                    })
                    .with_children(|txt| {
                        spawn_label(txt, label, THEME.ui_design.font_sm, token_color);
                        if show_descriptions && !desc.is_empty() {
                            spawn_label(txt, desc, THEME.ui_design.font_xs, UiPalette::TEXT_MUTED);
                        }
                    });
                });
            }
        });
}

pub fn safe_theme_bg() -> Color {
    THEME.ui.cream_text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srgb_luminance(c: Color) -> f32 {
        let s = Srgba::from(c);
        0.2126 * s.red + 0.7152 * s.green + 0.0722 * s.blue
    }

    #[test]
    fn ui_palette_keeps_readable_contrast_and_semantic_distinction() {
        let panel_lum = srgb_luminance(UiPalette::PANEL_BG);
        let text_lum = srgb_luminance(UiPalette::TEXT);
        let muted_lum = srgb_luminance(UiPalette::TEXT_MUTED);
        assert!(text_lum - panel_lum > 0.65);
        assert!(muted_lum - panel_lum > 0.40);
        assert_ne!(UiPalette::POLLEN_RED, UiPalette::POLLEN_BLUE);
        assert_ne!(UiPalette::POLLEN_RED, UiPalette::CRIT_GREEN);
        assert_ne!(UiPalette::ACCENT_GOLD, UiPalette::ACCENT_GREEN);
    }

    #[test]
    fn ability_icon_meta_covers_all_17_abilities_with_unique_glyphs() {
        use std::collections::HashSet;
        let all = [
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
        let mut glyphs = HashSet::new();
        for kind in all {
            let m = ability_icon_meta(kind);
            assert!(!m.default_label.is_empty());
            assert!(glyphs.insert(m.glyph), "duplicate glyph for {kind:?}: {}", m.glyph);
        }
    }

    #[test]
    fn amulet_bonus_lines_respect_ru_and_en_languages() {
        let mut bonuses = PartialAmuletBonuses::default();
        bonuses.pollen_bonus = Some(0.15);
        bonuses.crit_chance_bonus = Some(0.04);

        let ru = format_amulet_bonus_lines(&bonuses, AppLanguage::Ru);
        assert_eq!(ru[0].0, "+15% Вся пыльца");

        let en = format_amulet_bonus_lines(&bonuses, AppLanguage::En);
        assert_eq!(en[0].0, "+15% Total Pollen");
        assert!(!en
            .iter()
            .any(|(s, _)| s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))));
    }

    #[test]
    fn ui_scale_and_rarity_palette_are_consistent() {
        assert_eq!(compute_ui_scale_for_height(1080.0), 1.0);
        assert_eq!(compute_ui_scale_for_height(0.0), 1.0);
        assert_eq!(compute_ui_scale_for_height(f32::NAN), 1.0);
        assert!(compute_ui_scale_for_height(720.0) >= THEME.ui_design.ui_scale_min);
        assert!(compute_ui_scale_for_height(2160.0) <= THEME.ui_design.ui_scale_max);
        assert_ne!(rarity_color(RarityTier::Epic), rarity_color(RarityTier::Legendary));
        assert_ne!(rarity_color(RarityTier::Legendary), rarity_color(RarityTier::Event));
        assert_ne!(rarity_card_bg(RarityTier::Rare), rarity_card_bg(RarityTier::Mythic));
    }
}
