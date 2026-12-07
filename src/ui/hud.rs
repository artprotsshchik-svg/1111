//! Постоянный игровой HUD (верхняя панель ресурсов, баффы, боссы/ивенты, контекстные кнопки и хотбар 1–0).

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiTransform;
use bevy::ui_widgets::Button as UiButton;
use roymed_core::catalog::GameCatalog;
use roymed_core::i18n::{
    amulet_meta_name, amulet_tier_name, backpack_name, backpack_passive_desc, belt_name,
    boots_name, guard_name, mask_name, pick, robo_upgrade_description, robo_upgrade_name,
    sprinkler_name, tool_name, tool_passive_desc, tool_shape_label,
};
use roymed_core::logic::{
    get_tab_badge_counts, hotbar_assignable_to_item_id, resolve_equipped_guards,
};
use roymed_core::types::{
    AppLanguage, EquipmentBonuses, GameSaveState, HudSnapshot, ItemId, RoboRunPhase,
};

use crate::app::RobloxControlsState;
use crate::audio::SoundEngineState;
use crate::i18n::{
    branch_badge_code, branch_tag_label, format_cooldown_ui, format_num_ui, hotbar_short_label,
};
use crate::theme::{parse_theme_color_or, THEME};

use super::common::{
    dominant_color_ui, format_amulet_bonus_lines, spawn_action_button, spawn_badge,
    spawn_bss_progress_bar, spawn_egg_icon, spawn_gear_icon, spawn_honey_drop_icon, spawn_label,
    spawn_label_shadowed, spawn_pollen_flower_icon, spawn_progress_bar, spawn_rank_crest_icon,
    spawn_resource_pip_icon, spawn_ticket_icon, BtnVariant, ButtonBaseBg, GearIconKind, UiPalette,
};
use super::{UiAction, UiState, WorkshopTab};

#[derive(Component, Clone)]
pub struct HudHoverTooltip {
    pub key: String,
    pub title: String,
    pub title_color: Color,
    pub lines: Vec<(String, Color)>,
}

#[derive(Component)]
pub struct HudTooltipOverlay;

fn append_gear_bonus_lines(
    lines: &mut Vec<(String, Color)>,
    b: &EquipmentBonuses,
    lang: AppLanguage,
) {
    let mut push = |v: f64, label: &str, color: Color| {
        if v.abs() > 1e-6 {
            lines.push((format!("+{:.0}% {label}", v * 100.0), color));
        }
    };
    push(b.capacity_bonus, pick(lang, "Вместимость", "Capacity"), UiPalette::ACCENT_GOLD);
    push(b.pollen_bonus, pick(lang, "Вся пыльца", "Total Pollen"), UiPalette::ACCENT_GOLD);
    push(
        b.white_pollen_bonus,
        pick(lang, "Белая пыльца", "White Pollen"),
        UiPalette::POLLEN_WHITE,
    );
    push(
        b.blue_pollen_bonus,
        pick(lang, "Синяя пыльца", "Blue Pollen"),
        UiPalette::POLLEN_BLUE,
    );
    push(
        b.red_pollen_bonus,
        pick(lang, "Красная пыльца", "Red Pollen"),
        UiPalette::POLLEN_RED,
    );
    push(b.convert_bonus, pick(lang, "Конвертация", "Convert Rate"), UiPalette::ACCENT_GOLD);
    push(b.speed_bonus, pick(lang, "Скорость", "Move Speed"), UiPalette::ACCENT_BLUE);
    push(b.attack_bonus, pick(lang, "Атака пчёл", "Bee Attack"), UiPalette::ACCENT_RED);
    push(b.defense_bonus, pick(lang, "Защита", "Defense"), UiPalette::ACCENT_GREEN);
}

fn spawn_bottom_right_icon_tile(
    parent: &mut ChildSpawnerCommands,
    kind: GearIconKind,
    primary: Color,
    accent: Color,
    sub_tag: Option<&str>,
    bg: Color,
    border: Color,
    tooltip: HudHoverTooltip,
) {
    parent
        .spawn((
            Hovered::default(),
            tooltip,
            Node {
                min_width: Val::Px(42.0),
                height: Val::Px(44.0),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(1.0),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|tile| {
            let icon_sz = if sub_tag.is_some() { 19.0 } else { 24.0 };
            spawn_gear_icon(tile, icon_sz, kind, primary, accent);
            if let Some(sub) = sub_tag {
                spawn_label(tile, sub, THEME.ui_design.font_xs, UiPalette::TEXT_MUTED);
            }
        });
}

fn spawn_bss_nav_icon_btn<A: Component>(
    parent: &mut ChildSpawnerCommands,
    action: A,
    active: bool,
    badge_count: u32,
    tooltip: HudHoverTooltip,
    icon_builder: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let bg = if active {
        UiPalette::BSS_NAV_ACTIVE_BG
    } else {
        UiPalette::BSS_NAV_BG
    };
    let border = if active {
        UiPalette::BSS_PILL_GOLD
    } else {
        UiPalette::BSS_NAV_BORDER
    };
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            ButtonBaseBg(bg),
            UiTransform::default(),
            action,
            tooltip,
            Node {
                width: Val::Px(46.0),
                height: Val::Px(46.0),
                position_type: PositionType::Relative,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(3.5)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|btn| {
            icon_builder(btn);
            if badge_count > 0 {
                btn.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(-4.0),
                        top: Val::Px(-4.0),
                        min_width: Val::Px(18.0),
                        height: Val::Px(18.0),
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(0.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(UiPalette::BSS_OFF_BADGE),
                    BorderColor::all(Color::WHITE),
                ))
                .with_children(|dot| {
                    spawn_label(dot, format!("{badge_count}"), 10.0, Color::WHITE);
                });
            }
        });
}

pub fn spawn_hud_overlay(
    root: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    snap: Option<&HudSnapshot>,
    ui: &UiState,
    sound_state: &SoundEngineState,
    roblox_ctrl: &RobloxControlsState,
) {
    let lang = save.resolved_language();
    let badges = get_tab_badge_counts(catalog, save);
    let honey = snap.map(|s| s.honey).unwrap_or(save.honey);
    let pollen = snap.map(|s| s.pollen).unwrap_or(save.pollen);
    let capacity = snap.map(|s| s.capacity).unwrap_or(200.0).max(1.0);
    let tickets = snap.map(|s| s.tickets).unwrap_or(save.tickets);

    // Верхняя область в стиле BSS:
    // Слева: ряд белых иконок меню | Центр: мёд, пыльца и босс | Справа: зум, звук, пауза + [SHIFT LOCK] [AUTO SWING]
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            right: Val::Px(10.0),
            top: Val::Px(8.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexStart,
            column_gap: Val::Px(10.0),
            ..default()
        },
        ZIndex(65),
    ))
    .with_children(|top_bar| {
        // Левая колонка: белая панель иконок BSS + баффы (если дроуэр закрыт)
        top_bar
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|left_col| {
                left_col
                    .spawn(Node {
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|nav| {
                        // 1. Egg / Hive [H]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::Swarm),
                            ui.active_tab == Some(WorkshopTab::Swarm),
                            badges.swarm,
                            HudHoverTooltip {
                                key: format!("nav-swarm-{lang:?}"),
                                title: pick(lang, "Улей и Яйца [H]", "Hive & Eggs [H]").to_string(),
                                title_color: UiPalette::ACCENT_GOLD,
                                lines: vec![(
                                    pick(lang, "Соты, вылупление и осмотр пчёл", "Hive slots, eggs & bee inspector")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                spawn_egg_icon(
                                    btn,
                                    26.0,
                                    UiPalette::BSS_NAV_ICON,
                                    UiPalette::BSS_PILL_GOLD,
                                );
                            },
                        );

                        // 2. Map / Quests [G]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::Map),
                            ui.active_tab == Some(WorkshopTab::Map),
                            badges.map + badges.new_locations,
                            HudHoverTooltip {
                                key: format!("nav-map-{lang:?}"),
                                title: pick(lang, "Квесты и Карта [G]", "Quests & Map [G]").to_string(),
                                title_color: UiPalette::ACCENT_BLUE,
                                lines: vec![(
                                    pick(lang, "Поля, телепорты, события и мини-игры", "Fields, teleports, events & mini-games")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                btn.spawn((
                                    Node {
                                        width: Val::Px(26.0),
                                        height: Val::Px(22.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(UiPalette::BSS_NAV_ICON),
                                ))
                                .with_children(|q| {
                                    spawn_label(q, "?", 15.0, UiPalette::BSS_NAV_ICON);
                                });
                            },
                        );

                        // 3. Bee Index [J]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::BeeIndex),
                            ui.active_tab == Some(WorkshopTab::BeeIndex),
                            0,
                            HudHoverTooltip {
                                key: format!("nav-index-{lang:?}"),
                                title: pick(lang, "Индекс Пчёл [J]", "Bee Index [J]").to_string(),
                                title_color: UiPalette::ACCENT_GOLD,
                                lines: vec![(
                                    pick(lang, "Каталог видов и одарённых бонусов", "All bee species & gifted bonuses")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                btn.spawn((
                                    Node {
                                        width: Val::Px(24.0),
                                        height: Val::Px(22.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        border_radius: BorderRadius::all(Val::Px(5.0)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        row_gap: Val::Px(2.0),
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(UiPalette::BSS_NAV_ICON),
                                ))
                                .with_children(|face| {
                                    face.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        ..default()
                                    })
                                    .with_children(|eyes| {
                                        for _ in 0..2 {
                                            eyes.spawn((
                                                Node {
                                                    width: Val::Px(4.0),
                                                    height: Val::Px(5.0),
                                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(UiPalette::BSS_NAV_ICON),
                                            ));
                                        }
                                    });
                                    face.spawn((
                                        Node {
                                            width: Val::Px(10.0),
                                            height: Val::Px(3.0),
                                            border_radius: BorderRadius::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(UiPalette::BSS_NAV_ICON),
                                    ));
                                });
                            },
                        );

                        // 4. Badges / Ranks [K]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::Ranks),
                            ui.active_tab == Some(WorkshopTab::Ranks),
                            badges.ranks,
                            HudHoverTooltip {
                                key: format!("nav-ranks-{lang:?}"),
                                title: pick(lang, "Значки и Ранги [K]", "Badges & Ranks [K]").to_string(),
                                title_color: UiPalette::BSS_TIER_GRANDMASTER,
                                lines: vec![(
                                    pick(lang, "Значки полей, мастерство и стикеры", "Field badges, mastery & stickers")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                spawn_rank_crest_icon(btn, 24.0, UiPalette::BSS_NAV_ICON);
                            },
                        );

                        // 5. Settings / Pause [Esc]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::OpenPause,
                            false,
                            0,
                            HudHoverTooltip {
                                key: format!("nav-pause-{lang:?}"),
                                title: pick(lang, "Настройки и Пауза [Esc]", "Settings & Pause [Esc]").to_string(),
                                title_color: UiPalette::ACCENT_BLUE,
                                lines: vec![(
                                    pick(lang, "Графика, язык, управление и сохранение", "Graphics, language, controls & save")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                btn.spawn((
                                    Node {
                                        width: Val::Px(24.0),
                                        height: Val::Px(24.0),
                                        border: UiRect::all(Val::Px(3.5)),
                                        border_radius: BorderRadius::all(Val::Px(12.0)),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(UiPalette::BSS_NAV_ICON),
                                ))
                                .with_children(|cog| {
                                    cog.spawn((
                                        Node {
                                            width: Val::Px(8.0),
                                            height: Val::Px(8.0),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(UiPalette::BSS_NAV_ICON),
                                    ));
                                });
                            },
                        );

                        // 6. Shop [B]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::Shop),
                            ui.active_tab == Some(WorkshopTab::Shop),
                            badges.shop,
                            HudHoverTooltip {
                                key: format!("nav-shop-{lang:?}"),
                                title: pick(lang, "Магазин [B]", "Shop [B]").to_string(),
                                title_color: UiPalette::BSS_TIER_GRANDMASTER,
                                lines: vec![(
                                    pick(lang, "Инструменты, рюкзаки, броня и билеты", "Tools, backpacks, gear & boosts")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                btn.spawn((
                                    Node {
                                        width: Val::Px(24.0),
                                        height: Val::Px(22.0),
                                        border_radius: BorderRadius::px(6.0, 6.0, 4.0, 4.0),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::BSS_NAV_ICON),
                                ))
                                .with_children(|bag| {
                                    spawn_label(bag, "$", 14.0, Color::WHITE);
                                });
                            },
                        );

                        // 7. Bag / Inventory [I]
                        spawn_bss_nav_icon_btn(
                            nav,
                            UiAction::ToggleTab(WorkshopTab::Inventory),
                            ui.active_tab == Some(WorkshopTab::Inventory),
                            badges.inventory,
                            HudHoverTooltip {
                                key: format!("nav-inv-{lang:?}"),
                                title: pick(lang, "Сумка и Предметы [I]", "Inventory & Bag [I]").to_string(),
                                title_color: UiPalette::ACCENT_GOLD,
                                lines: vec![(
                                    pick(lang, "Ресурсы, хотбар и лакомства", "Items, hotbar & treats")
                                        .to_string(),
                                    UiPalette::TEXT,
                                )],
                            },
                            |btn| {
                                spawn_gear_icon(
                                    btn,
                                    22.0,
                                    GearIconKind::Backpack,
                                    UiPalette::BSS_NAV_ICON,
                                    UiPalette::BSS_PILL_GOLD,
                                );
                            },
                        );
                    });

                // Активные баффы отображаются под верхними кнопками, только когда левый дроуэр закрыт
                if ui.active_tab.is_none() {
                    if let Some(s) = snap {
                        if !s.buffs.is_empty() {
                            left_col
                                .spawn(Node {
                                    flex_wrap: FlexWrap::Wrap,
                                    column_gap: Val::Px(5.0),
                                    row_gap: Val::Px(5.0),
                                    max_width: Val::Px(380.0),
                                    ..default()
                                })
                                .with_children(|buffs_row| {
                                    for buff in s.buffs.iter().take(12) {
                                        let col =
                                            parse_theme_color_or(&buff.color, UiPalette::ACCENT_GOLD);
                                        let stack_part = if buff.stacks > 1 {
                                            format!(" x{}", buff.stacks)
                                        } else {
                                            String::new()
                                        };
                                        spawn_badge(
                                            buffs_row,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "{}{} ({:.0}с)",
                                                    buff.label,
                                                    stack_part,
                                                    buff.sec.ceil()
                                                ),
                                                AppLanguage::En => format!(
                                                    "{}{} ({:.0}s)",
                                                    buff.label,
                                                    stack_part,
                                                    buff.sec.ceil()
                                                ),
                                            },
                                            UiPalette::BSS_HUD_CHIP_BG,
                                            col,
                                            col,
                                            11.0,
                                        );
                                    }
                                });
                        }
                    }
                }
            });

        // Центральная колонка: Компактная карточка Мёда/Пыльцы/ХП + Баннер + Босс
        top_bar
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                min_width: Val::Px(290.0),
                max_width: Val::Px(420.0),
                ..default()
            })
            .with_children(|center| {
                // Верхний счётчик ресурсов + полоса пыльцы BSS
                center
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                            row_gap: Val::Px(5.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(UiPalette::BSS_HUD_CHIP_BG),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
                    ))
                    .with_children(|card| {
                        card.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0),
                            flex_wrap: FlexWrap::Wrap,
                            row_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|res_row| {
                            res_row
                                .spawn(Node {
                                    column_gap: Val::Px(10.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|vals| {
                                    vals.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|honey_blk| {
                                        spawn_honey_drop_icon(honey_blk, 18.0);
                                        spawn_label_shadowed(
                                            honey_blk,
                                            format_num_ui(honey, lang),
                                            THEME.ui_design.font_subtitle,
                                            UiPalette::ACCENT_GOLD,
                                        );
                                    });
                                    vals.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|tkt_blk| {
                                        spawn_ticket_icon(tkt_blk, 18.0);
                                        spawn_label_shadowed(
                                            tkt_blk,
                                            format_num_ui(tickets, lang),
                                            THEME.ui_design.font_body,
                                            UiPalette::ACCENT_BLUE,
                                        );
                                    });
                                });

                            if let Some(s) = snap {
                                res_row
                                    .spawn(Node {
                                        column_gap: Val::Px(6.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|right_meta| {
                                        if let Some(fid) = s.field_id {
                                            let field_col = catalog
                                                .field_by_id
                                                .get(&fid)
                                                .map(|f| dominant_color_ui(f.dominant_color))
                                                .unwrap_or(UiPalette::ACCENT_GOLD);
                                            spawn_pollen_flower_icon(right_meta, 13.0, field_col);
                                            spawn_label(
                                                right_meta,
                                                &s.field_color_label,
                                                THEME.ui_design.font_xs,
                                                field_col,
                                            );
                                        }
                                        spawn_label(
                                            right_meta,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "ХП {:.0}/{:.0}",
                                                    s.player_hp.max(0.0),
                                                    s.player_max_hp.max(1.0)
                                                ),
                                                AppLanguage::En => format!(
                                                    "HP {:.0}/{:.0}",
                                                    s.player_hp.max(0.0),
                                                    s.player_max_hp.max(1.0)
                                                ),
                                            },
                                            THEME.ui_design.font_xs,
                                            if s.player_hp < s.player_max_hp * 0.35 {
                                                UiPalette::ACCENT_RED
                                            } else {
                                                UiPalette::BSS_TIER_GRANDMASTER
                                            },
                                        );
                                    });
                            }
                        });

                        let ratio = (pollen / capacity).clamp(0.0, 1.0) as f32;
                        let is_full = snap.is_some_and(|s| s.is_backpack_full);
                        let is_converting = snap.is_some_and(|s| s.converting);
                        let status = if is_converting {
                            let rate = snap.map(|s| s.convert_rate).unwrap_or(0.0);
                            match lang {
                                AppLanguage::Ru => {
                                    format!(" [КОНВ. +{}/с]", format_num_ui(rate, lang))
                                }
                                AppLanguage::En => {
                                    format!(" [CONVERT +{}/s]", format_num_ui(rate, lang))
                                }
                            }
                        } else if is_full {
                            pick(lang, " [ПОЛН.]", " [FULL]").to_string()
                        } else {
                            String::new()
                        };
                        let pollen_bar_txt = match lang {
                            AppLanguage::Ru => format!(
                                "Пыльца: {} / {}{}",
                                format_num_ui(pollen, lang),
                                format_num_ui(capacity, lang),
                                status
                            ),
                            AppLanguage::En => format!(
                                "Pollen: {} / {}{}",
                                format_num_ui(pollen, lang),
                                format_num_ui(capacity, lang),
                                status
                            ),
                        };
                        spawn_bss_progress_bar(card, ratio, 20.0, pollen_bar_txt, 11.5);

                        if let Some(s) = snap {
                            let hp_ratio =
                                (s.player_hp / s.player_max_hp.max(1.0)).clamp(0.0, 1.0) as f32;
                            let hp_col = if hp_ratio < 0.35 {
                                UiPalette::ACCENT_RED
                            } else {
                                UiPalette::BSS_TIER_GRANDMASTER
                            };
                            spawn_progress_bar(card, hp_ratio, 5.0, hp_col, UiPalette::PANEL_HEADER);
                        }
                    });

                if let Some(ref toast) = ui.banner_toast {
                    center
                        .spawn((
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(UiPalette::BSS_TOOLTIP_BG),
                            BorderColor::all(toast.color),
                        ))
                        .with_children(|b| {
                            spawn_label(b, &toast.text, THEME.ui_design.font_body, toast.color);
                            if let Some(ref sub) = toast.subtext {
                                spawn_label(b, sub, THEME.ui_design.font_xs, UiPalette::TEXT_MUTED);
                            }
                        });
                }

                if let Some(s) = snap {
                    if let Some(ref boss) = s.boss_bar {
                        let col = parse_theme_color_or(&boss.color, UiPalette::ACCENT_RED);
                        center
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    padding: UiRect::all(Val::Px(8.0)),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(UiPalette::BSS_TOOLTIP_BG),
                                BorderColor::all(col),
                            ))
                            .with_children(|b| {
                                let rogue = if boss.is_rogue == Some(true) {
                                    pick(lang, " [БРОД.]", " [ROGUE]")
                                } else {
                                    ""
                                };
                                b.spawn(Node {
                                    column_gap: Val::Px(7.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|hdr| {
                                    spawn_rank_crest_icon(hdr, 18.0, col);
                                    spawn_label(
                                        hdr,
                                        match lang {
                                            AppLanguage::Ru => format!(
                                                "{} Ур.{}{} (Ф.{})",
                                                boss.name, boss.level, rogue, boss.phase
                                            ),
                                            AppLanguage::En => format!(
                                                "{} Lv.{}{} (Ph.{})",
                                                boss.name, boss.level, rogue, boss.phase
                                            ),
                                        },
                                        12.5,
                                        Color::WHITE,
                                    );
                                });
                                spawn_bss_progress_bar(
                                    b,
                                    (boss.hp / boss.max_hp.max(1.0)) as f32,
                                    18.0,
                                    format!(
                                        "{} / {}",
                                        format_num_ui(boss.hp.max(0.0), lang),
                                        format_num_ui(boss.max_hp.max(1.0), lang)
                                    ),
                                    11.0,
                                );
                            });
                    }
                }
            });

        // Правый верхний угол: Zoom -/+, Звук, Пауза + интерактивные статусы Shift Lock / Auto Swing
        top_bar
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|right_col| {
                right_col
                    .spawn(Node {
                        column_gap: Val::Px(6.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|right| {
                        let zoom = snap.map(|s| s.zoom_scale).unwrap_or(1.0);
                        spawn_action_button(
                            right,
                            UiAction::ZoomAdjust(-0.15),
                            "Z-",
                            BtnVariant::BssLight,
                            12.0,
                            8.0,
                            5.0,
                        );
                        spawn_badge(
                            right,
                            format!("{:.0}%", zoom * 100.0),
                            UiPalette::BSS_HUD_CHIP_BG,
                            Color::srgba(1.0, 1.0, 1.0, 0.25),
                            Color::WHITE,
                            11.5,
                        );
                        spawn_action_button(
                            right,
                            UiAction::ZoomAdjust(0.15),
                            "Z+",
                            BtnVariant::BssLight,
                            12.0,
                            8.0,
                            5.0,
                        );
                        spawn_action_button(
                            right,
                            UiAction::ToggleMute,
                            if sound_state.is_muted() {
                                pick(lang, "Звук: ВЫКЛ", "Sound: OFF")
                            } else {
                                pick(lang, "Звук: ВКЛ", "Sound: ON")
                            },
                            if sound_state.is_muted() {
                                BtnVariant::Danger
                            } else {
                                BtnVariant::BssLight
                            },
                            12.0,
                            9.0,
                            5.0,
                        );
                        spawn_action_button(
                            right,
                            UiAction::OpenPause,
                            if ui.active_tab.is_none() {
                                pick(lang, "Пауза [Esc]", "Pause [Esc]")
                            } else {
                                pick(lang, "Пауза", "Pause")
                            },
                            BtnVariant::Info,
                            12.0,
                            10.0,
                            5.0,
                        );
                    });

                right_col
                    .spawn(Node {
                        column_gap: Val::Px(6.0),
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    })
                    .with_children(|toggles| {
                        spawn_action_button(
                            toggles,
                            UiAction::ToggleShiftLock,
                            if roblox_ctrl.shift_lock {
                                pick(lang, "SHIFT LOCK: ВКЛ", "SHIFT LOCK: ON")
                            } else {
                                pick(lang, "SHIFT LOCK: ВЫКЛ", "SHIFT LOCK: OFF")
                            },
                            if roblox_ctrl.shift_lock {
                                BtnVariant::BssMint
                            } else {
                                BtnVariant::Ghost
                            },
                            11.0,
                            9.0,
                            4.0,
                        );
                        spawn_action_button(
                            toggles,
                            UiAction::ToggleAutoSwing,
                            if roblox_ctrl.auto_swing {
                                pick(lang, "AUTO SWING [T]: ВКЛ", "AUTO SWING [T]: ON")
                            } else {
                                pick(lang, "AUTO SWING [T]: ВЫКЛ", "AUTO SWING [T]: OFF")
                            },
                            if roblox_ctrl.auto_swing {
                                BtnVariant::BssBuyGold
                            } else {
                                BtnVariant::Ghost
                            },
                            11.0,
                            9.0,
                            4.0,
                        );
                    });
            });
    });

    // Нижняя панель: контекстные действия + 10-слотовый хотбар (1..0)

    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(12.0),
        right: Val::Px(12.0),
        bottom: Val::Px(12.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|bottom| {
        // Контекстные кнопки рядом со станциями / ульем
        if let Some(s) = snap {
            let show_convert = s.in_hive_zone && s.pollen > 0.5 && !s.converting;
            let show_blender = s.near_blender == Some(true);
            let show_robo = s.near_robo_station == Some(true);

            if show_convert || show_blender || show_robo {
                bottom
                    .spawn(Node {
                        column_gap: Val::Px(8.0),
                        row_gap: Val::Px(6.0),
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|ctx_row| {
                        if show_convert {
                            spawn_action_button(
                                ctx_row,
                                UiAction::ConvertPollen,
                                pick(
                                    lang,
                                    "[C] Переработать пыльцу в мёд",
                                    "[C] Convert Pollen to Honey",
                                ),
                                BtnVariant::Buy,
                                13.0,
                                12.0,
                                7.0,
                            );
                        }
                        if show_blender {
                            spawn_action_button(
                                ctx_row,
                                UiAction::OpenBlenderModal,
                                pick(lang, "[E] Открыть Блендер", "[E] Open Blender"),
                                BtnVariant::Info,
                                13.0,
                                12.0,
                                7.0,
                            );
                        }
                        if show_robo {
                            spawn_action_button(
                                ctx_row,
                                UiAction::OpenRoboTerminalModal,
                                pick(lang, "[E] Робо-Терминал", "[E] Robo Terminal"),
                                BtnVariant::Info,
                                13.0,
                                12.0,
                                7.0,
                            );
                        }
                    });
            }
        }

        // 10-слотовый хотбар: крупные слоты с клавишей сверху, названием и количеством
        if let Some(s) = snap {
            bottom
                .spawn((
                    Node {
                        padding: UiRect::all(Val::Px(THEME.ui_design.space_2)),
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        border: UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(4.0)),
                        border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_lg)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::HUD_GLASS),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|bar| {
                    for (idx, &slot_item) in s.hotbar_slots.iter().enumerate().take(10) {
                        let key_num = if idx == 9 { 0 } else { idx + 1 };
                        let count = s.hotbar_counts.get(&slot_item).copied().unwrap_or(0);
                        let is_sprinkler =
                            slot_item == roymed_core::types::HotbarAssignableId::Sprinkler;
                        let short = hotbar_short_label(catalog, slot_item, lang);
                        let count_str = if is_sprinkler {
                            format!("{}/{}", s.placed_sprinklers_count, s.max_sprinklers)
                        } else {
                            format!("x{count}")
                        };
                        let enabled = if is_sprinkler {
                            s.sprinkler_id.is_some()
                        } else {
                            count > 0
                        };
                        let (slot_bg, slot_border, name_col, count_col) = if enabled {
                            (
                                UiPalette::CARD_BG,
                                UiPalette::BORDER_GOLD,
                                UiPalette::TEXT,
                                UiPalette::ACCENT_GOLD,
                            )
                        } else {
                            (
                                UiPalette::BTN_DISABLED_BG,
                                UiPalette::BTN_DISABLED_BORDER,
                                UiPalette::BTN_DISABLED_TEXT,
                                UiPalette::BTN_DISABLED_TEXT,
                            )
                        };
                        bar.spawn((
                            UiButton,
                            Hovered::default(),
                            ButtonBaseBg(slot_bg),
                            UiTransform::default(),
                            UiAction::UseHotbarSlot(idx + 1),
                            Node {
                                min_width: Val::Px(78.0),
                                min_height: Val::Px(54.0),
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                row_gap: Val::Px(4.0),
                                border: UiRect::new(
                                    Val::Px(2.0),
                                    Val::Px(2.0),
                                    Val::Px(2.0),
                                    Val::Px(4.0),
                                ),
                                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                                ..default()
                            },
                            BackgroundColor(slot_bg),
                            BorderColor::all(slot_border),
                        ))
                        .with_children(|slot_node| {
                            slot_node
                                .spawn(Node {
                                    width: Val::Percent(100.0),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(6.0),
                                    ..default()
                                })
                                .with_children(|top_row| {
                                    top_row
                                        .spawn((
                                            Node {
                                                padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)),
                                                border: UiRect::all(Val::Px(1.0)),
                                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                                ..default()
                                            },
                                            BackgroundColor(UiPalette::PANEL_HEADER),
                                            BorderColor::all(UiPalette::BORDER_WOOD),
                                        ))
                                        .with_children(|kc| {
                                            spawn_label(
                                                kc,
                                                format!("{key_num}"),
                                                THEME.ui_design.font_xs,
                                                UiPalette::TEXT_MUTED,
                                            );
                                        });
                                    spawn_label_shadowed(
                                        top_row,
                                        count_str,
                                        THEME.ui_design.font_sm,
                                        count_col,
                                    );
                                });
                            slot_node
                                .spawn(Node {
                                    column_gap: Val::Px(5.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|lbl_row| {
                                    if is_sprinkler {
                                        let sp_col = s
                                            .sprinkler_id
                                            .and_then(|id| catalog.sprinkler_by_id.get(&id))
                                            .map(|sp| parse_theme_color_or(&sp.accent_color, UiPalette::ACCENT_BLUE))
                                            .unwrap_or(UiPalette::ACCENT_BLUE);
                                        spawn_gear_icon(
                                            lbl_row,
                                            16.0,
                                            GearIconKind::Sprinkler,
                                            sp_col,
                                            UiPalette::TEXT,
                                        );
                                    } else if let Some(iid) = hotbar_assignable_to_item_id(slot_item) {
                                        let item_col = catalog
                                            .equipment
                                            .unified_item_defs
                                            .get(&iid)
                                            .map(|d| parse_theme_color_or(&d.color, UiPalette::ACCENT_GOLD))
                                            .unwrap_or(UiPalette::ACCENT_GOLD);
                                        spawn_resource_pip_icon(lbl_row, 16.0, iid, item_col);
                                    }
                                    spawn_label(lbl_row, short, THEME.ui_design.font_sm, name_col);
                                });
                        });
                    }
                });
        }
    });

    // Компактная правая панель активных испытаний/событий (Робо-Челлендж, Муравьи, Палочник, Росток)
    if ui.active_tab.is_none() && !ui.is_modal_open() {
        if let Some(s) = snap {
            let has_robo = s.robo_challenge.as_ref().is_some_and(|r| r.active);
            let has_ant = s.ant_challenge.as_ref().is_some_and(|a| a.active);
            let has_sb = s.stick_bug_challenge.as_ref().is_some_and(|b| b.active);
            let has_sprout = s.active_sprout.is_some();

            if has_robo || has_ant || has_sb || has_sprout {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(12.0),
                        top: Val::Px(56.0),
                        width: Val::Px(296.0),
                        max_width: Val::Percent(36.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                    ZIndex(30),
                ))
                .with_children(|right_col| {
                    if let Some(ref robo) = s.robo_challenge {
                        if robo.active {
                            let cogs = s.cogs.unwrap_or(0);
                            let obj_met = robo.pollen_collected >= robo.target_pollen
                                && robo.mobs_defeated >= robo.target_mobs;
                            right_col
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::all(Val::Px(10.0)),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(6.0),
                                        border: UiRect::new(
                                            Val::Px(2.0),
                                            Val::Px(2.0),
                                            Val::Px(2.0),
                                            Val::Px(4.0),
                                        ),
                                        border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::HUD_GLASS),
                                    BorderColor::all(if obj_met || robo.phase == RoboRunPhase::UpgradeChoice {
                                        UiPalette::BORDER_GREEN
                                    } else {
                                        UiPalette::BORDER_BLUE
                                    }),
                                ))
                                .with_children(|card| {
                                    card.spawn(Node {
                                        width: Val::Percent(100.0),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|hdr| {
                                        hdr.spawn(Node {
                                            column_gap: Val::Px(6.0),
                                            align_items: AlignItems::Center,
                                            ..default()
                                        })
                                        .with_children(|t| {
                                            spawn_resource_pip_icon(t, 15.0, ItemId::GlitchedDrive, UiPalette::ACCENT_BLUE);
                                            spawn_label(
                                                t,
                                                match lang {
                                                    AppLanguage::Ru => {
                                                        format!("РОБО РАУНД {}/25", robo.round)
                                                    }
                                                    AppLanguage::En => {
                                                        format!("ROBO ROUND {}/25", robo.round)
                                                    }
                                                },
                                                THEME.ui_design.font_sm,
                                                UiPalette::ACCENT_BLUE,
                                            );
                                        });
                                        spawn_badge(
                                            hdr,
                                            if robo.phase == RoboRunPhase::UpgradeChoice {
                                                pick(lang, "ПЕРЕРЫВ", "BREAK").to_string()
                                            } else {
                                                format_cooldown_ui(robo.remaining_sec, lang)
                                            },
                                            UiPalette::CARD_SUBTLE,
                                            UiPalette::BORDER_BLUE,
                                            if robo.phase == RoboRunPhase::Round && robo.remaining_sec <= 12.0 {
                                                UiPalette::ACCENT_RED
                                            } else {
                                                UiPalette::TEXT
                                            },
                                            THEME.ui_design.font_xs,
                                        );
                                    });

                                    card.spawn(Node {
                                        width: Val::Percent(100.0),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|meta_row| {
                                        spawn_label(
                                            meta_row,
                                            match lang {
                                                AppLanguage::Ru => {
                                                    format!("Поле: {}", robo.target_field_name)
                                                }
                                                AppLanguage::En => {
                                                    format!("Field: {}", robo.target_field_name)
                                                }
                                            },
                                            THEME.ui_design.font_xs,
                                            UiPalette::TEXT_MUTED,
                                        );
                                        spawn_label(
                                            meta_row,
                                            match lang {
                                                AppLanguage::Ru => {
                                                    format!("Шестерни: {} (+{})", cogs, robo.cogs_in_run)
                                                }
                                                AppLanguage::En => {
                                                    format!("Cogs: {} (+{})", cogs, robo.cogs_in_run)
                                                }
                                            },
                                            THEME.ui_design.font_xs,
                                            UiPalette::ACCENT_GOLD,
                                        );
                                    });

                                    if robo.phase == RoboRunPhase::Round {
                                        let pol_ratio = (robo.pollen_collected / robo.target_pollen.max(1.0)).clamp(0.0, 1.0) as f32;
                                        spawn_label(
                                            card,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "Пыльца: {} / {}",
                                                    format_num_ui(robo.pollen_collected, lang),
                                                    format_num_ui(robo.target_pollen, lang)
                                                ),
                                                AppLanguage::En => format!(
                                                    "Pollen: {} / {}",
                                                    format_num_ui(robo.pollen_collected, lang),
                                                    format_num_ui(robo.target_pollen, lang)
                                                ),
                                            },
                                            THEME.ui_design.font_xs,
                                            if robo.pollen_collected >= robo.target_pollen {
                                                UiPalette::ACCENT_GREEN
                                            } else {
                                                UiPalette::TEXT
                                            },
                                        );
                                        spawn_progress_bar(
                                            card,
                                            pol_ratio,
                                            8.0,
                                            if robo.pollen_collected >= robo.target_pollen {
                                                UiPalette::ACCENT_GREEN
                                            } else {
                                                UiPalette::ACCENT_GOLD
                                            },
                                            UiPalette::PANEL_HEADER,
                                        );

                                        let mob_ratio = if robo.target_mobs > 0 {
                                            (f64::from(robo.mobs_defeated) / f64::from(robo.target_mobs)).clamp(0.0, 1.0) as f32
                                        } else {
                                            1.0
                                        };
                                        spawn_label(
                                            card,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "Робо-мобы: {} / {}",
                                                    robo.mobs_defeated, robo.target_mobs
                                                ),
                                                AppLanguage::En => format!(
                                                    "Robo Mobs: {} / {}",
                                                    robo.mobs_defeated, robo.target_mobs
                                                ),
                                            },
                                            THEME.ui_design.font_xs,
                                            if robo.mobs_defeated >= robo.target_mobs {
                                                UiPalette::ACCENT_GREEN
                                            } else {
                                                UiPalette::TEXT
                                            },
                                        );
                                        spawn_progress_bar(
                                            card,
                                            mob_ratio,
                                            8.0,
                                            if robo.mobs_defeated >= robo.target_mobs {
                                                UiPalette::ACCENT_GREEN
                                            } else {
                                                UiPalette::ACCENT_BLUE
                                            },
                                            UiPalette::PANEL_HEADER,
                                        );

                                        if obj_met {
                                            spawn_action_button(
                                                card,
                                                UiAction::CompleteRoboRound,
                                                pick(lang, "Завершить раунд", "Complete Round"),
                                                BtnVariant::Primary,
                                                THEME.ui_design.font_sm,
                                                10.0,
                                                6.0,
                                            );
                                        }
                                    } else if !robo.offered_upgrades.is_empty() {
                                        spawn_label(
                                            card,
                                            pick(
                                                lang,
                                                "Выберите 1 модуль (или пропустите):",
                                                "Pick 1 Module (or Skip):",
                                            ),
                                            THEME.ui_design.font_sm,
                                            UiPalette::ACCENT_GOLD,
                                        );
                                        for &uid in &robo.offered_upgrades {
                                            if let Some(up) = catalog.robo_upgrade_by_id.get(&uid) {
                                                let up_name = robo_upgrade_name(catalog, uid, lang);
                                                let up_desc =
                                                    robo_upgrade_description(catalog, uid, lang);
                                                spawn_action_button(
                                                    card,
                                                    UiAction::BuyRoboUpgrade(uid),
                                                    match lang {
                                                        AppLanguage::Ru => format!(
                                                            "{up_name} ({} шест.)\n{up_desc}",
                                                            up.cog_cost
                                                        ),
                                                        AppLanguage::En => format!(
                                                            "{up_name} ({} Cogs)\n{up_desc}",
                                                            up.cog_cost
                                                        ),
                                                    },
                                                    if cogs >= up.cog_cost {
                                                        BtnVariant::Buy
                                                    } else {
                                                        BtnVariant::Disabled
                                                    },
                                                    THEME.ui_design.font_xs,
                                                    8.0,
                                                    5.0,
                                                );
                                            }
                                        }
                                        card.spawn(Node {
                                            flex_wrap: FlexWrap::Wrap,
                                            column_gap: Val::Px(6.0),
                                            row_gap: Val::Px(4.0),
                                            ..default()
                                        })
                                        .with_children(|r_btns| {
                                            spawn_action_button(
                                                r_btns,
                                                UiAction::RerollRoboUpgrades,
                                                match lang {
                                                    AppLanguage::Ru => {
                                                        format!("Реролл ({})", robo.reroll_cost)
                                                    }
                                                    AppLanguage::En => {
                                                        format!("Reroll ({})", robo.reroll_cost)
                                                    }
                                                },
                                                if cogs >= robo.reroll_cost {
                                                    BtnVariant::Info
                                                } else {
                                                    BtnVariant::Disabled
                                                },
                                                THEME.ui_design.font_xs,
                                                8.0,
                                                5.0,
                                            );
                                            spawn_action_button(
                                                r_btns,
                                                UiAction::StartNextRoboRound,
                                                pick(
                                                    lang,
                                                    "Пропустить -> След. раунд",
                                                    "Skip -> Next Round",
                                                ),
                                                BtnVariant::Ghost,
                                                THEME.ui_design.font_xs,
                                                8.0,
                                                5.0,
                                            );
                                        });
                                    } else {
                                        spawn_label(
                                            card,
                                            pick(
                                                lang,
                                                "Модуль готов! Запускайте следующий раунд.",
                                                "Module ready! Launch the next round when ready.",
                                            ),
                                            THEME.ui_design.font_xs,
                                            UiPalette::ACCENT_GREEN,
                                        );
                                        spawn_action_button(
                                            card,
                                            UiAction::StartNextRoboRound,
                                            pick(lang, "Начать след. раунд", "Start Next Round"),
                                            BtnVariant::Primary,
                                            THEME.ui_design.font_sm,
                                            10.0,
                                            6.0,
                                        );
                                    }

                                    spawn_action_button(
                                        card,
                                        UiAction::AbandonRoboChallenge,
                                        pick(lang, "Завершить забег", "End Run"),
                                        BtnVariant::Danger,
                                        THEME.ui_design.font_xs,
                                        8.0,
                                        5.0,
                                    );
                                });
                        }
                    }

                    if let Some(ref ant) = s.ant_challenge {
                        if ant.active {
                            right_col
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::all(Val::Px(8.0)),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(4.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::CARD_DANGER),
                                    BorderColor::all(UiPalette::BORDER_RED),
                                ))
                                .with_children(|b| {
                                    b.spawn(Node {
                                        column_gap: Val::Px(6.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|hdr| {
                                        spawn_resource_pip_icon(hdr, 15.0, ItemId::AntPass, UiPalette::ACCENT_RED);
                                        spawn_label(
                                            hdr,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "Волна муравьёв {} ({})",
                                                    ant.wave,
                                                    format_cooldown_ui(ant.remaining_sec, lang)
                                                ),
                                                AppLanguage::En => format!(
                                                    "Ant Wave {} ({})",
                                                    ant.wave,
                                                    format_cooldown_ui(ant.remaining_sec, lang)
                                                ),
                                            },
                                            THEME.ui_design.font_sm,
                                            UiPalette::ACCENT_RED,
                                        );
                                    });
                                    spawn_label(
                                        b,
                                        match lang {
                                            AppLanguage::Ru => format!(
                                                "Очки: {} | Мобов живо: {}",
                                                format_num_ui(ant.score, lang),
                                                ant.mobs_alive
                                            ),
                                            AppLanguage::En => format!(
                                                "Score: {} | Alive Mobs: {}",
                                                format_num_ui(ant.score, lang),
                                                ant.mobs_alive
                                            ),
                                        },
                                        THEME.ui_design.font_xs,
                                        UiPalette::TEXT,
                                    );
                                });
                        }
                    }

                    if let Some(ref sb) = s.stick_bug_challenge {
                        if sb.active {
                            right_col
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::all(Val::Px(8.0)),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(4.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::CARD_SUCCESS),
                                    BorderColor::all(UiPalette::BORDER_GREEN),
                                ))
                                .with_children(|b| {
                                    b.spawn(Node {
                                        column_gap: Val::Px(6.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|hdr| {
                                        spawn_pollen_flower_icon(hdr, 14.0, UiPalette::ACCENT_GREEN);
                                        spawn_label(
                                            hdr,
                                            match lang {
                                                AppLanguage::Ru => format!(
                                                    "Палочник @ {} ({})",
                                                    sb.field_name,
                                                    format_cooldown_ui(sb.remaining_sec, lang)
                                                ),
                                                AppLanguage::En => format!(
                                                    "Stick Bug @ {} ({})",
                                                    sb.field_name,
                                                    format_cooldown_ui(sb.remaining_sec, lang)
                                                ),
                                            },
                                            THEME.ui_design.font_sm,
                                            UiPalette::ACCENT_GREEN,
                                        );
                                    });
                                    spawn_progress_bar(
                                        b,
                                        (sb.hp / sb.max_hp.max(1.0)).clamp(0.0, 1.0) as f32,
                                        7.0,
                                        UiPalette::ACCENT_GREEN,
                                        UiPalette::PANEL_HEADER,
                                    );
                                    spawn_label(
                                        b,
                                        match lang {
                                            AppLanguage::Ru => format!(
                                                "ХП {}/{} | Урон {} | Тотемы {}",
                                                format_num_ui(sb.hp, lang),
                                                format_num_ui(sb.max_hp, lang),
                                                format_num_ui(sb.total_damage, lang),
                                                sb.totems_alive,
                                            ),
                                            AppLanguage::En => format!(
                                                "HP {}/{} | Dmg {} | Totems {}",
                                                format_num_ui(sb.hp, lang),
                                                format_num_ui(sb.max_hp, lang),
                                                format_num_ui(sb.total_damage, lang),
                                                sb.totems_alive,
                                            ),
                                        },
                                        THEME.ui_design.font_xs,
                                        UiPalette::TEXT_MUTED,
                                    );
                                });
                        }
                    }

                    if let Some(ref sprout) = s.active_sprout {
                        let col = parse_theme_color_or(&sprout.color, UiPalette::ACCENT_GREEN);
                        let progress = if sprout.pollen_max > 0.0 {
                            (1.0 - sprout.pollen_remaining / sprout.pollen_max).clamp(0.0, 1.0) as f32
                        } else {
                            1.0
                        };
                        right_col
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    padding: UiRect::all(Val::Px(8.0)),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                                    ..default()
                                },
                                BackgroundColor(UiPalette::CARD_SUCCESS),
                                BorderColor::all(col),
                            ))
                            .with_children(|b| {
                                b.spawn(Node {
                                    column_gap: Val::Px(6.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|hdr| {
                                    spawn_pollen_flower_icon(hdr, 14.0, col);
                                    spawn_label(
                                        hdr,
                                        format!(
                                            "{} @ {} ({})",
                                            sprout.tier_name,
                                            sprout.field_name,
                                            format_cooldown_ui(sprout.remaining_sec, lang),
                                        ),
                                        THEME.ui_design.font_sm,
                                        col,
                                    );
                                });
                                spawn_progress_bar(b, progress, 7.0, col, UiPalette::PANEL_HEADER);
                                spawn_label(
                                    b,
                                    match lang {
                                        AppLanguage::Ru => format!(
                                            "Осталось: {}/{}",
                                            format_num_ui(sprout.pollen_remaining, lang),
                                            format_num_ui(sprout.pollen_max, lang),
                                        ),
                                        AppLanguage::En => format!(
                                            "Remaining: {}/{}",
                                            format_num_ui(sprout.pollen_remaining, lang),
                                            format_num_ui(sprout.pollen_max, lang),
                                        ),
                                    },
                                    THEME.ui_design.font_xs,
                                    UiPalette::TEXT_MUTED,
                                );
                            });
                    }
                });
            }
        }
    }

    // Нижний правый угол: экипированные амулеты и текущая экипировка с тултипом по наведению
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            bottom: Val::Px(12.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: Val::Px(5.0),
            max_width: Val::Px(360.0),
            ..default()
        },
        ZIndex(25),
    ))
    .with_children(|br| {
        // Ряд экипированных амулетов
        let equipped_amulets = save.amulets.as_ref();
        let has_amulets = equipped_amulets.is_some_and(|m| !m.is_empty());
        if has_amulets {
            br.spawn((
                Node {
                    padding: UiRect::all(Val::Px(5.0)),
                    column_gap: Val::Px(5.0),
                    row_gap: Val::Px(5.0),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::FlexEnd,
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                    ..default()
                },
                BackgroundColor(UiPalette::HUD_GLASS),
                BorderColor::all(UiPalette::BORDER_GOLD),
            ))
            .with_children(|row| {
                if let Some(map) = equipped_amulets {
                    for &kind in &catalog.amulets.amulet_kinds {
                        let Some(entry) = map.get(&kind) else {
                            continue;
                        };
                        let meta = catalog.amulets.amulet_meta.get(&kind);
                        let accent = meta
                            .map(|m| parse_theme_color_or(&m.accent_color, UiPalette::ACCENT_GOLD))
                            .unwrap_or(UiPalette::ACCENT_GOLD);
                        let bg = meta
                            .map(|m| parse_theme_color_or(&m.color, UiPalette::CARD_GOLD))
                            .unwrap_or(UiPalette::CARD_GOLD)
                            .with_alpha(0.32);
                        let title = format!(
                            "{} ({})",
                            amulet_meta_name(catalog, kind, lang),
                            amulet_tier_name(kind, entry.tier, &entry.tier_name, lang)
                        );
                        let mut lines = vec![(
                            match lang {
                                AppLanguage::Ru => {
                                    format!("Ранг {} | Попыток: {}", entry.tier, entry.rolls)
                                }
                                AppLanguage::En => {
                                    format!("Tier {} | Rolls: {}", entry.tier, entry.rolls)
                                }
                            },
                            UiPalette::TEXT_MUTED,
                        )];
                        lines.extend(format_amulet_bonus_lines(&entry.bonuses, lang));
                        let tier_tag = format!("T{}", entry.tier);
                        let base_col = meta
                            .map(|m| parse_theme_color_or(&m.color, accent))
                            .unwrap_or(accent);
                        spawn_bottom_right_icon_tile(
                            row,
                            GearIconKind::Amulet,
                            base_col,
                            accent,
                            Some(&tier_tag),
                            bg,
                            accent,
                            HudHoverTooltip {
                                key: format!(
                                    "amulet-{kind:?}-{}-{}-{lang:?}",
                                    entry.tier, entry.rolls
                                ),
                                title,
                                title_color: accent,
                                lines,
                            },
                        );
                    }
                }
            });
        }

        // Ряд экипировки (Tool, Backpack, Mask, Boots, Belt, Guard, Sprinkler)
        br.spawn((
            Node {
                padding: UiRect::all(Val::Px(5.0)),
                column_gap: Val::Px(5.0),
                row_gap: Val::Px(5.0),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::FlexEnd,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                ..default()
            },
            BackgroundColor(UiPalette::HUD_GLASS),
            BorderColor::all(UiPalette::BORDER_WOOD),
        ))
        .with_children(|gear_row| {
            if let Some(tool) = catalog.tool_by_id.get(&save.tool_id) {
                let col = parse_theme_color_or(&tool.color, UiPalette::ACCENT_GOLD);
                let mut lines = vec![
                    (
                        match lang {
                            AppLanguage::Ru => format!(
                                "Сила: {} | Слои: {} | КД: {:.2}с",
                                format_num_ui(tool.power, lang),
                                tool.layer_break.unwrap_or(1),
                                tool.cooldown
                            ),
                            AppLanguage::En => format!(
                                "Power: {} | Layers: {} | CD: {:.2}s",
                                format_num_ui(tool.power, lang),
                                tool.layer_break.unwrap_or(1),
                                tool.cooldown
                            ),
                        },
                        UiPalette::TEXT,
                    ),
                    (
                        tool_shape_label(catalog, tool.id, lang).to_string(),
                        UiPalette::TEXT_MUTED,
                    ),
                ];
                if let Some(p) = tool_passive_desc(catalog, tool.id, lang) {
                    lines.push((
                        format!("{}: {p}", pick(lang, "Пассив", "Passive")),
                        UiPalette::ACCENT_GOLD,
                    ));
                }
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Tool,
                    col,
                    UiPalette::ACCENT_GOLD,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("tool-{:?}-{lang:?}", tool.id),
                        title: tool_name(catalog, tool.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            if let Some(pack) = catalog.backpack_by_id.get(&save.backpack_id) {
                let col = parse_theme_color_or(&pack.accent_color, UiPalette::ACCENT_GOLD);
                let mut lines = vec![(
                    match lang {
                        AppLanguage::Ru => {
                            format!("Вместимость: {}", format_num_ui(pack.capacity, lang))
                        }
                        AppLanguage::En => {
                            format!("Capacity: {}", format_num_ui(pack.capacity, lang))
                        }
                    },
                    UiPalette::ACCENT_GOLD,
                )];
                if let Some(p) = backpack_passive_desc(catalog, pack.id, lang) {
                    lines.push((
                        format!("{}: {p}", pick(lang, "Пассив", "Passive")),
                        UiPalette::ACCENT_GREEN,
                    ));
                }
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Backpack,
                    col,
                    UiPalette::ACCENT_GOLD,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("pack-{:?}-{lang:?}", pack.id),
                        title: backpack_name(catalog, pack.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            if let Some(mask) = save.mask_id.and_then(|id| catalog.mask_by_id.get(&id)) {
                let col = parse_theme_color_or(&mask.accent_color, UiPalette::ACCENT_GOLD);
                let mut lines = Vec::new();
                append_gear_bonus_lines(&mut lines, &mask.bonuses, lang);
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Mask,
                    UiPalette::CARD_BG,
                    col,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("mask-{:?}-{lang:?}", mask.id),
                        title: mask_name(catalog, mask.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            if let Some(boots) = save.boots_id.and_then(|id| catalog.boots_by_id.get(&id)) {
                let col = parse_theme_color_or(&boots.accent_color, UiPalette::ACCENT_BLUE);
                let mut lines = Vec::new();
                append_gear_bonus_lines(&mut lines, &boots.bonuses, lang);
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Boots,
                    col,
                    UiPalette::TEXT,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("boots-{:?}-{lang:?}", boots.id),
                        title: boots_name(catalog, boots.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            if let Some(belt) = save.belt_id.and_then(|id| catalog.belt_by_id.get(&id)) {
                let col = parse_theme_color_or(&belt.accent_color, UiPalette::ACCENT_GOLD);
                let mut lines = Vec::new();
                append_gear_bonus_lines(&mut lines, &belt.bonuses, lang);
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Belt,
                    THEME.characters.leather_dark,
                    col,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("belt-{:?}-{lang:?}", belt.id),
                        title: belt_name(catalog, belt.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            let branch_col = |branch: roymed_core::types::EquipmentColorBranch| -> Color {
                match branch {
                    roymed_core::types::EquipmentColorBranch::White => UiPalette::POLLEN_WHITE,
                    roymed_core::types::EquipmentColorBranch::Blue => UiPalette::POLLEN_BLUE,
                    roymed_core::types::EquipmentColorBranch::Red => UiPalette::POLLEN_RED,
                    roymed_core::types::EquipmentColorBranch::Mixed => UiPalette::ACCENT_GOLD,
                }
            };
            let (left_guard_id, right_guard_id) = resolve_equipped_guards(catalog, save);
            if let Some(guard) = left_guard_id.and_then(|id| catalog.guard_by_id.get(&id)) {
                let col = parse_theme_color_or(&guard.accent_color, UiPalette::ACCENT_BLUE);
                let b_tag = branch_badge_code(guard.branch, lang);
                let b_col = branch_col(guard.branch);
                let mut lines = vec![(
                    match lang {
                        AppLanguage::Ru => format!(
                            "Слот: Левое плечо | Ветка: {}",
                            branch_tag_label(guard.branch, lang)
                        ),
                        AppLanguage::En => format!(
                            "Slot: Left Shoulder | Branch: {}",
                            branch_tag_label(guard.branch, lang)
                        ),
                    },
                    b_col,
                )];
                append_gear_bonus_lines(&mut lines, &guard.bonuses, lang);
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Guard,
                    col,
                    b_col,
                    Some(b_tag),
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("lguard-{:?}-{lang:?}", guard.id),
                        title: guard_name(catalog, guard.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }
            if let Some(guard) = right_guard_id.and_then(|id| catalog.guard_by_id.get(&id)) {
                let col = parse_theme_color_or(&guard.accent_color, UiPalette::ACCENT_RED);
                let b_tag = branch_badge_code(guard.branch, lang);
                let b_col = branch_col(guard.branch);
                let mut lines = vec![(
                    match lang {
                        AppLanguage::Ru => format!(
                            "Слот: Правое плечо | Ветка: {}",
                            branch_tag_label(guard.branch, lang)
                        ),
                        AppLanguage::En => format!(
                            "Slot: Right Shoulder | Branch: {}",
                            branch_tag_label(guard.branch, lang)
                        ),
                    },
                    b_col,
                )];
                append_gear_bonus_lines(&mut lines, &guard.bonuses, lang);
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Guard,
                    col,
                    b_col,
                    Some(b_tag),
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("rguard-{:?}-{lang:?}", guard.id),
                        title: guard_name(catalog, guard.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }

            if let Some(sp) = save
                .sprinkler_id
                .and_then(|id| catalog.sprinkler_by_id.get(&id))
            {
                let col = parse_theme_color_or(&sp.accent_color, UiPalette::ACCENT_BLUE);
                let preserve_pct = (sp.layer_preserve_chance.unwrap_or(0.0) * 100.0).round();
                let lines = vec![
                    (
                        match lang {
                            AppLanguage::Ru => format!(
                                "Макс.: {} | Сила: {}/с | Радиус: {:.0}",
                                sp.max_placed,
                                format_num_ui(sp.power_per_sec, lang),
                                sp.radius
                            ),
                            AppLanguage::En => format!(
                                "Max: {} | Power: {}/s | Radius: {:.0}",
                                sp.max_placed,
                                format_num_ui(sp.power_per_sec, lang),
                                sp.radius
                            ),
                        },
                        UiPalette::TEXT,
                    ),
                    (
                        match lang {
                            AppLanguage::Ru => format!("Сохр. слоя: {:.0}%", preserve_pct),
                            AppLanguage::En => format!("Preserve Layer: {:.0}%", preserve_pct),
                        },
                        UiPalette::CRIT_GREEN,
                    ),
                ];
                spawn_bottom_right_icon_tile(
                    gear_row,
                    GearIconKind::Sprinkler,
                    col,
                    UiPalette::TEXT,
                    None,
                    UiPalette::CARD_SUBTLE,
                    col,
                    HudHoverTooltip {
                        key: format!("sprk-{:?}-{lang:?}", sp.id),
                        title: sprinkler_name(catalog, sp.id, lang).to_string(),
                        title_color: col,
                        lines,
                    },
                );
            }
        });
    });
}
