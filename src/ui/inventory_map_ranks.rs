//! Вкладки «Сумка и Хотбар», «Карта и Ивенты» и «Ранги и Значки».

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiTransform;
use bevy::ui_widgets::Button as UiButton;
use roymed_core::catalog::{get_sticker_def_ticket_price, GameCatalog};
use roymed_core::i18n::{
    badge_name, badge_tier_bonus_label, field_color_label, field_short_name, item_description,
    item_name, item_short_name, mastery_rank_title, memory_match_tier_name,
    memory_match_tier_subtitle, meta_milestone_description, meta_milestone_title,
    mountain_zone_label, pick, sticker_name, sticker_rarity_label, sticker_source_hint,
    sticker_stack_bonus_label,
};
use roymed_core::logic::{
    can_play_memory_match, can_start_ant_challenge, can_teleport_to_field,
    compute_mountain_map_layout, get_ant_pass_free_cooldown_remaining_sec, get_badge_bonuses,
    get_badge_views, get_collection_progress, get_field_base_flower_layers,
    get_field_flower_richness_mult, get_hotbar_slots, get_item_count, get_mastery_rank_summary,
    get_meta_milestone_views, get_mountain_zone_summary, get_scheduled_event_progress_ratio,
    get_scheduled_events_status, get_sticker_count, get_sticker_stack_bonuses,
    get_uniform_bee_level_preview, get_world_event_card_meta_localized,
    hotbar_assignable_to_item_id, is_sticker_stacked, item_id_to_hotbar_assignable,
    ActiveWorldEventFlags, ACTIVE_USABLE_ITEMS, RESOURCE_ITEMS,
};
use roymed_core::types::{
    AppLanguage, GameSaveState, HudSnapshot, ItemId, ScheduledWorldEventId,
};

use crate::i18n::{format_cooldown_ui, format_num_ui, hotbar_short_label};
use crate::theme::{parse_theme_color_or, THEME};

use super::common::{
    dominant_color_ui, now_epoch_ms, spawn_action_button, spawn_badge, spawn_gear_icon,
    spawn_honey_drop_icon, spawn_label, spawn_pollen_flower_icon, spawn_progress_bar,
    spawn_rank_crest_icon, spawn_resource_pip_icon, spawn_sticker_icon, BtnVariant, ButtonBaseBg,
    GearIconKind, UiPalette,
};
use super::{DraggableBagItem, HotbarSlotDropTarget, UiAction, UiState};

fn section_box(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let d = THEME.ui_design;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(d.space_3)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(d.space_2),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(d.radius_md)),
                ..default()
            },
            BackgroundColor(UiPalette::CARD_BG),
            BorderColor::all(UiPalette::BORDER_WOOD),
        ))
        .with_children(|card| {
            spawn_label(card, title, d.font_subtitle, UiPalette::ACCENT_GOLD);
            build(card);
        });
}

// ---------------------------------------------------------------------------
// 1. Вкладка «Сумка и Хотбар»
// ---------------------------------------------------------------------------

pub fn spawn_inventory_tab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    ui: &UiState,
) {
    let lang = save.resolved_language();

    // Настройка слотов хотбара (только активные применяемые предметы)
    let slots = get_hotbar_slots(catalog, save);
    section_box(parent, pick(lang, "Хотбар", "Hotbar"), |sec| {
        if let Some(picked) = ui.hotbar_assign_item {
            spawn_label(
                sec,
                match lang {
                    AppLanguage::Ru => {
                        format!("Выбрано [{}]", hotbar_short_label(catalog, picked, lang))
                    }
                    AppLanguage::En => {
                        format!("Picked [{}]", hotbar_short_label(catalog, picked, lang))
                    }
                },
                THEME.ui_design.font_xs,
                UiPalette::ACCENT_BLUE,
            );
        }
        sec.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(6.0),
            row_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|row| {
            for (idx, &slot_id) in slots.iter().enumerate().take(10) {
                let key = if idx == 9 { 0 } else { idx + 1 };
                let cnt = hotbar_assignable_to_item_id(slot_id)
                    .map(|iid| get_item_count(catalog, save, iid))
                    .unwrap_or(0);
                let variant = if ui.hotbar_assign_item.is_some()
                    || ui.bag_drag.is_some_and(|d| d.active && d.assignable_id.is_some())
                {
                    BtnVariant::Info
                } else {
                    BtnVariant::Ghost
                };
                let (bg, border, fg) = variant.colors();
                let d = THEME.ui_design;
                row.spawn((
                    UiButton,
                    Hovered::default(),
                    UiTransform::default(),
                    ButtonBaseBg(bg),
                    UiAction::AssignOrSwapHotbarSlot(idx),
                    HotbarSlotDropTarget(idx),
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        column_gap: Val::Px(6.0),
                        border: UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(4.0)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|btn| {
                    if let Some(iid) = hotbar_assignable_to_item_id(slot_id) {
                        let item_col = catalog
                            .equipment
                            .unified_item_defs
                            .get(&iid)
                            .map(|def| parse_theme_color_or(&def.color, UiPalette::ACCENT_GOLD))
                            .unwrap_or(UiPalette::ACCENT_GOLD);
                        spawn_resource_pip_icon(btn, 16.0, iid, item_col);
                    } else {
                        spawn_gear_icon(
                            btn,
                            16.0,
                            GearIconKind::Sprinkler,
                            UiPalette::ACCENT_BLUE,
                            UiPalette::TEXT,
                        );
                    }
                    btn.spawn((
                        Text::new(format!(
                            "[{key}] {} ({cnt})",
                            hotbar_short_label(catalog, slot_id, lang)
                        )),
                        TextFont {
                            font_size: FontSize::Px(d.font_sm),
                            ..default()
                        },
                        TextColor(fg),
                    ));
                });
            }
        });

        sec.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(THEME.ui_design.space_2),
            row_gap: Val::Px(THEME.ui_design.space_2),
            ..default()
        })
        .with_children(|choices| {
            let d = THEME.ui_design;
            for &cand in &catalog.equipment.hotbar_assignable_items {
                let active = ui.hotbar_assign_item == Some(cand);
                spawn_action_button(
                    choices,
                    UiAction::PickHotbarAssignItem(if active { None } else { Some(cand) }),
                    hotbar_short_label(catalog, cand, lang),
                    if active {
                        BtnVariant::Buy
                    } else {
                        BtnVariant::Ghost
                    },
                    d.font_xs,
                    8.0,
                    5.0,
                );
            }
        });
    });

    // Тритовая станция в сумке: покупка произвольного количества + равномерная прокачка роя
    let treats_owned = get_item_count(catalog, save, ItemId::Treat);
    let star_treats_owned = get_item_count(catalog, save, ItemId::StarTreat);
    let qty = ui.custom_treat_amount;
    let custom_cost = (qty as f64) * catalog.constants.treat_cost_honey;
    let prev_same = get_uniform_bee_level_preview(catalog, save, false);
    let prev_plus = get_uniform_bee_level_preview(catalog, save, true);
    let min_lvl = save.bees.iter().map(|b| b.level).min().unwrap_or(1);

    section_box(
        parent,
        &match lang {
            AppLanguage::Ru => format!(
                "Лакомства и ровная прокачка роя (Лакомства: {} | Звёздные: {})",
                format_num_ui(treats_owned as f64, lang),
                format_num_ui(star_treats_owned as f64, lang)
            ),
            AppLanguage::En => format!(
                "Treats & Uniform Swarm Leveling (Treats: {} | Star Treats: {})",
                format_num_ui(treats_owned as f64, lang),
                format_num_ui(star_treats_owned as f64, lang)
            ),
        },
        |sec| {
            spawn_label(
                sec,
                match lang {
                    AppLanguage::Ru => format!(
                        "Уровни улья: Ур. {min_lvl} .. Ур. {} (Макс. Ур. {}) | {} мёда / лакомство",
                        prev_same.highest_level,
                        catalog.constants.max_bee_level,
                        format_num_ui(catalog.constants.treat_cost_honey, lang)
                    ),
                    AppLanguage::En => format!(
                        "Hive Level Range: Lvl {min_lvl} .. Lvl {} (Max Lvl {}) | {} Honey / Treat",
                        prev_same.highest_level,
                        catalog.constants.max_bee_level,
                        format_num_ui(catalog.constants.treat_cost_honey, lang)
                    ),
                },
                THEME.ui_design.font_xs,
                UiPalette::TEXT_MUTED,
            );
            sec.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(5.0),
                row_gap: Val::Px(5.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                spawn_action_button(
                    row,
                    UiAction::ToggleTreatInputActive,
                    if ui.treat_input_active {
                        match lang {
                            AppLanguage::Ru => format!("Кол-во: [{qty}_] (ввод 0-9)"),
                            AppLanguage::En => format!("Qty: [{qty}_] (Type 0-9)"),
                        }
                    } else {
                        match lang {
                            AppLanguage::Ru => format!("Кол-во: {qty} (нажмите для ввода)"),
                            AppLanguage::En => format!("Qty: {qty} (Click to type)"),
                        }
                    },
                    if ui.treat_input_active {
                        BtnVariant::Info
                    } else {
                        BtnVariant::Ghost
                    },
                    11.5,
                    8.0,
                    5.0,
                );
                for &(delta, label) in &[
                    (-100, "-100"),
                    (-10, "-10"),
                    (-1, "-1"),
                    (1, "+1"),
                    (10, "+10"),
                    (100, "+100"),
                    (1000, pick(lang, "+1т", "+1k")),
                ] {
                    spawn_action_button(
                        row,
                        UiAction::AdjustCustomTreatAmount(delta),
                        label,
                        BtnVariant::Ghost,
                        11.0,
                        6.0,
                        4.0,
                    );
                }
                spawn_action_button(
                    row,
                    UiAction::SetMaxAffordableTreatAmount,
                    pick(lang, "Макс", "Max"),
                    BtnVariant::Ghost,
                    11.0,
                    7.0,
                    4.0,
                );
                spawn_action_button(
                    row,
                    UiAction::BuyTreatsAmount(qty),
                    match lang {
                        AppLanguage::Ru => format!(
                            "Купить {} лак. ({} мёда)",
                            format_num_ui(qty as f64, lang),
                            format_num_ui(custom_cost, lang)
                        ),
                        AppLanguage::En => format!(
                            "Buy {} Treats ({} H)",
                            format_num_ui(qty as f64, lang),
                            format_num_ui(custom_cost, lang)
                        ),
                    },
                    if qty > 0 && save.honey >= custom_cost {
                        BtnVariant::Buy
                    } else {
                        BtnVariant::Disabled
                    },
                    11.5,
                    9.0,
                    5.0,
                );
            });

            sec.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                let same_label = if prev_same.treats_needed == 0 {
                    match lang {
                        AppLanguage::Ru => format!("Все пчёлы Ур. {}", prev_same.highest_level),
                        AppLanguage::En => format!("All Bees at Lvl {}", prev_same.highest_level),
                    }
                } else {
                    match lang {
                        AppLanguage::Ru => format!(
                            "Подтянуть всех до Ур. {} ({} пчёл | Нужно {} лак.)",
                            prev_same.target_level,
                            prev_same.bees_affected,
                            format_num_ui(prev_same.treats_needed as f64, lang)
                        ),
                        AppLanguage::En => format!(
                            "Level All to Lvl {} ({} bees | Need {} Treats)",
                            prev_same.target_level,
                            prev_same.bees_affected,
                            format_num_ui(prev_same.treats_needed as f64, lang)
                        ),
                    }
                };
                let same_variant = if prev_same.treats_needed == 0 || treats_owned == 0 {
                    BtnVariant::Disabled
                } else if treats_owned >= prev_same.treats_needed {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Info
                };
                spawn_action_button(
                    row,
                    UiAction::LevelBeesUniformly(false),
                    same_label,
                    same_variant,
                    11.5,
                    9.0,
                    5.0,
                );

                let plus_label = if prev_plus.treats_needed == 0 {
                    match lang {
                        AppLanguage::Ru => format!("Макс. уровень пчёл {}", prev_plus.target_level),
                        AppLanguage::En => format!("Max Bee Lvl {}", prev_plus.target_level),
                    }
                } else {
                    match lang {
                        AppLanguage::Ru => format!(
                            "Поднять всех до Ур. {} +1 ({} пчёл | Нужно {} лак.)",
                            prev_plus.target_level,
                            prev_plus.bees_affected,
                            format_num_ui(prev_plus.treats_needed as f64, lang)
                        ),
                        AppLanguage::En => format!(
                            "Level All to Lvl {} +1 ({} bees | Need {} Treats)",
                            prev_plus.target_level,
                            prev_plus.bees_affected,
                            format_num_ui(prev_plus.treats_needed as f64, lang)
                        ),
                    }
                };
                let plus_variant = if prev_plus.treats_needed == 0 || treats_owned == 0 {
                    BtnVariant::Disabled
                } else if treats_owned >= prev_plus.treats_needed {
                    BtnVariant::Buy
                } else {
                    BtnVariant::Info
                };
                spawn_action_button(
                    row,
                    UiAction::LevelBeesUniformly(true),
                    plus_label,
                    plus_variant,
                    11.5,
                    9.0,
                    5.0,
                );
            });
        },
    );

    // Активные применяемые предметы (активация перетаскиванием на свободный экран, назначение в хотбар)
    section_box(
        parent,
        pick(
            lang,
            "Активные предметы (перетащите за панель для применения / на слот хотбара)",
            "Active Items (Drag outside panel to Use / onto Hotbar slot)",
        ),
        |sec| {
            for &item_id in &ACTIVE_USABLE_ITEMS {
                let count = get_item_count(catalog, save, item_id);
                let name = item_name(catalog, item_id, lang);
                let desc = item_description(catalog, item_id, lang);
                let assignable_id = item_id_to_hotbar_assignable(item_id);
                let is_dragging = ui.bag_drag.is_some_and(|d| d.item_id == item_id);
                let is_picked =
                    assignable_id.is_some_and(|aid| ui.hotbar_assign_item == Some(aid));
                sec.spawn((
                    DraggableBagItem {
                        item_id,
                        assignable_id,
                        can_use: count > 0,
                    },
                    Hovered::default(),
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(7.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(4.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(if is_dragging || is_picked {
                        UiPalette::CARD_GOLD
                    } else {
                        UiPalette::PANEL_SUBTLE
                    }),
                    BorderColor::all(if is_dragging || is_picked {
                        UiPalette::BORDER_GOLD
                    } else if count > 0 {
                        UiPalette::BORDER_WOOD
                    } else {
                        UiPalette::PANEL_HEADER
                    }),
                ))
                .with_children(|row| {
                    let item_col = catalog
                        .equipment
                        .unified_item_defs
                        .get(&item_id)
                        .map(|def| parse_theme_color_or(&def.color, UiPalette::ACCENT_GOLD))
                        .unwrap_or(UiPalette::ACCENT_GOLD);
                    row.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        max_width: Val::Px(540.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Node {
                                width: Val::Px(32.0),
                                height: Val::Px(32.0),
                                flex_shrink: 0.0,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                            BorderColor::all(if count > 0 {
                                item_col
                            } else {
                                UiPalette::BORDER_WOOD
                            }),
                        ))
                        .with_children(|icon_frame| {
                            spawn_resource_pip_icon(icon_frame, 22.0, item_id, item_col);
                        });
                        left.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|info| {
                            let d = THEME.ui_design;
                            spawn_label(
                                info,
                                format!("{name} x{count}"),
                                d.font_body,
                                if count > 0 {
                                    UiPalette::ACCENT_GOLD
                                } else {
                                    UiPalette::TEXT_MUTED
                                },
                            );
                            spawn_label(info, desc, d.font_xs, UiPalette::TEXT_MUTED);
                        });
                    });
                    if count > 0 {
                        spawn_badge(
                            row,
                            pick(lang, "Тяни -> Применить", "Drag -> Use"),
                            UiPalette::CARD_SUCCESS,
                            UiPalette::BORDER_GREEN,
                            UiPalette::ACCENT_GREEN,
                            THEME.ui_design.font_xs,
                        );
                    } else {
                        spawn_badge(
                            row,
                            "0",
                            UiPalette::PANEL_HEADER,
                            UiPalette::BORDER_WOOD,
                            UiPalette::TEXT_MUTED,
                            THEME.ui_design.font_xs,
                        );
                    }
                });
            }
        },
    );

    // Ресурсы (еда, триты, ягоды, яйца, желе, материалы, пропуска)
    section_box(
        parent,
        pick(
            lang,
            "Ресурсы (еда, лакомства, яйца и пропуска)",
            "Resources (Food, Treats, Eggs & Passes)",
        ),
        |sec| {
            sec.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|bag| {
                for &item_id in &RESOURCE_ITEMS {
                    let count = get_item_count(catalog, save, item_id);
                    if count > 0 {
                        let def = catalog.equipment.unified_item_defs.get(&item_id);
                        let col = def
                            .map(|d| parse_theme_color_or(&d.color, UiPalette::ACCENT_GOLD))
                            .unwrap_or(UiPalette::ACCENT_GOLD);
                        let short = item_short_name(catalog, item_id, lang);
                        bag.spawn((
                            Node {
                                padding: UiRect::axes(
                                    Val::Px(THEME.ui_design.space_2),
                                    Val::Px(3.0),
                                ),
                                column_gap: Val::Px(5.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(
                                    THEME.ui_design.radius_sm,
                                )),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_SUBTLE),
                            BorderColor::all(col),
                        ))
                        .with_children(|chip| {
                            spawn_resource_pip_icon(chip, 16.0, item_id, col);
                            spawn_label(chip, format!("{short}: {count}"), 11.5, UiPalette::TEXT);
                        });
                    }
                }
            });
        },
    );
}

// ---------------------------------------------------------------------------
// 2. Вкладка «Карта, Поля и События»
// ---------------------------------------------------------------------------

pub fn spawn_map_tab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    snap: Option<&HudSnapshot>,
) {
    let lang = save.resolved_language();
    let now_ms = now_epoch_ms();
    let cur_field = snap.and_then(|s| s.field_id);
    let map_layout = compute_mountain_map_layout(catalog, save, cur_field);

    // 1. Интерактивный 2D Атлас Горы (быстрый обзор всех 17 полей и телепорт по клику)
    section_box(
        parent,
        &match lang {
            AppLanguage::Ru => format!(
                "Горный атлас и быстрый телепорт (открыто {}/{})",
                save.discovered_fields.len(),
                catalog.world.fields.len()
            ),
            AppLanguage::En => format!(
                "Mountain Atlas & Fast Teleport ({}/{} discovered)",
                save.discovered_fields.len(),
                catalog.world.fields.len()
            ),
        },
        |sec| {
            // Верхняя полоса быстрого телепорта к улью и сводки пыльцы
            sec.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(6.0),
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                spawn_action_button(
                    row,
                    UiAction::TeleportToHive,
                    pick(lang, "Телепорт: Площадь Улья", "Teleport: Hive Plaza"),
                    BtnVariant::Buy,
                    12.0,
                    11.0,
                    5.0,
                );
                row.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(6.0),
                    row_gap: Val::Px(4.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|pol| {
                    for (txt, bg, col) in [
                        (
                            format!(
                                "{}: {}",
                                pick(lang, "Б", "W"),
                                format_num_ui(save.stats.pollen_by_color.white, lang)
                            ),
                            UiPalette::PANEL_SUBTLE,
                            UiPalette::POLLEN_WHITE,
                        ),
                        (
                            format!(
                                "{}: {}",
                                pick(lang, "С", "B"),
                                format_num_ui(save.stats.pollen_by_color.blue, lang)
                            ),
                            UiPalette::CARD_INFO,
                            UiPalette::POLLEN_BLUE,
                        ),
                        (
                            format!(
                                "{}: {}",
                                pick(lang, "К", "R"),
                                format_num_ui(save.stats.pollen_by_color.red, lang)
                            ),
                            UiPalette::CARD_DANGER,
                            UiPalette::POLLEN_RED,
                        ),
                    ] {
                        pol.spawn((
                            Node {
                                padding: UiRect::axes(
                                    Val::Px(THEME.ui_design.space_2),
                                    Val::Px(3.0),
                                ),
                                column_gap: Val::Px(4.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(
                                    THEME.ui_design.radius_sm,
                                )),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(bg),
                            BorderColor::all(col),
                        ))
                        .with_children(|chip| {
                            spawn_pollen_flower_icon(chip, 14.0, col);
                            spawn_label(chip, txt, 11.0, col);
                        });
                    }
                });
            });

            // Легенда карты
            sec.spawn(Node {
                width: Val::Percent(100.0),
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|leg| {
                let d = THEME.ui_design;
                spawn_label(
                    leg,
                    pick(
                        lang,
                        "Нажмите на любую плитку поля на карте для телепорта:",
                        "Click any field tile on the map to teleport:",
                    ),
                    d.font_xs,
                    UiPalette::TEXT_MUTED,
                );
                spawn_badge(
                    leg,
                    pick(lang, "ВЫ", "YOU"),
                    UiPalette::CARD_GOLD,
                    UiPalette::ACCENT_GOLD,
                    UiPalette::ACCENT_GOLD,
                    d.font_xs,
                );
                spawn_badge(
                    leg,
                    pick(lang, "БУСТ", "BOOST"),
                    UiPalette::CARD_SUCCESS,
                    UiPalette::BORDER_GREEN,
                    UiPalette::ACCENT_GREEN,
                    d.font_xs,
                );
                spawn_badge(
                    leg,
                    pick(lang, "ЗАКР.", "LOCKED"),
                    UiPalette::BTN_DISABLED_BG,
                    UiPalette::BORDER_WOOD,
                    UiPalette::BTN_DISABLED_TEXT,
                    d.font_xs,
                );
            });

            // Полотно горной мини-карты
            sec.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(370.0),
                    position_type: PositionType::Relative,
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_md)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(0x13, 0x22, 0x17)),
                BorderColor::all(UiPalette::BORDER_GOLD),
            ))
            .with_children(|canvas| {
                // Подписи сторон света / высот горы
                for (lbl, top, left) in [
                    (
                        pick(lang, "С — Вершина горы (35 пчёл)", "N - Mountain Peak (35 Bees)"),
                        Some(Val::Px(6.0)),
                        Some(Val::Px(10.0)),
                    ),
                    (
                        pick(lang, "Ю — Нижние луга", "S - Lower Meadows"),
                        Some(Val::Px(348.0)),
                        Some(Val::Px(10.0)),
                    ),
                ] {
                    canvas.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            top: top.unwrap_or(Val::Auto),
                            left: left.unwrap_or(Val::Auto),
                            ..default()
                        },
                    ))
                    .with_children(|n| {
                        spawn_label(n, lbl, 10.0, Color::srgba(0.85, 0.78, 0.62, 0.68));
                    });
                }

                // Дороги
                for road in &map_layout.roads {
                    canvas.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(road.left_pct),
                            top: Val::Percent(road.top_pct),
                            width: Val::Percent(road.width_pct),
                            height: Val::Percent(road.height_pct),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.68, 0.58, 0.43, 0.42)),
                    ));
                }

                // Площадь улья (кликабельный телепорт домой)
                let hp = map_layout.hive_plaza;
                let hive_bg = Color::srgb_u8(0x70, 0x4E, 0x18);
                canvas
                    .spawn((
                        UiButton,
                        Hovered::default(),
                        UiTransform::default(),
                        ButtonBaseBg(hive_bg),
                        UiAction::TeleportToHive,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(hp.left_pct),
                            top: Val::Percent(hp.top_pct),
                            width: Val::Percent(hp.width_pct),
                            height: Val::Percent(hp.height_pct),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            flex_direction: FlexDirection::Column,
                            ..default()
                        },
                        BackgroundColor(hive_bg),
                        BorderColor::all(UiPalette::ACCENT_GOLD),
                    ))
                    .with_children(|h| {
                        spawn_honey_drop_icon(h, 15.0);
                        spawn_label(h, pick(lang, "УЛЕЙ", "HIVE"), 10.5, UiPalette::ACCENT_GOLD);
                    });

                // Все 17 полей на карте
                for pin in &map_layout.fields {
                    let f = pin.field;
                    let lawn = parse_theme_color_or(&f.lawn_color, UiPalette::PANEL_SUBTLE);
                    let accent = parse_theme_color_or(&f.accent_color, UiPalette::BORDER_GOLD);
                    let bg = if pin.unlocked {
                        lawn
                    } else {
                        Color::srgba(0.16, 0.16, 0.16, 0.90)
                    };
                    let border_col = if pin.is_current {
                        UiPalette::ACCENT_GOLD
                    } else if pin.boost_mult.is_some() {
                        UiPalette::ACCENT_GREEN
                    } else if pin.unlocked {
                        accent
                    } else {
                        UiPalette::BORDER_WOOD
                    };
                    let border_w = if pin.is_current { 3.0 } else { 1.8 };
                    let dom_col = dominant_color_ui(f.dominant_color);

                    canvas
                        .spawn((
                            UiButton,
                            Hovered::default(),
                            UiTransform::default(),
                            ButtonBaseBg(bg),
                            UiAction::TeleportToField(f.id),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Percent(pin.rect.left_pct),
                                top: Val::Percent(pin.rect.top_pct),
                                width: Val::Percent(pin.rect.width_pct),
                                height: Val::Percent(pin.rect.height_pct),
                                padding: UiRect::axes(Val::Px(3.0), Val::Px(2.0)),
                                border: UiRect::all(Val::Px(border_w)),
                                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(1.0),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(bg),
                            BorderColor::all(border_col),
                        ))
                        .with_children(|tile| {
                            // Верхний индикатор цвета поля и статуса
                            tile.spawn(Node {
                                column_gap: Val::Px(3.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|top| {
                                top.spawn((
                                    Node {
                                        width: Val::Px(8.0),
                                        height: Val::Px(8.0),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        ..default()
                                    },
                                    BackgroundColor(dom_col),
                                ));
                                if pin.is_current {
                                    spawn_label(
                                        top,
                                        pick(lang, "ВЫ", "YOU"),
                                        8.5,
                                        UiPalette::ACCENT_GOLD,
                                    );
                                } else if let Some(mult) = pin.boost_mult {
                                    spawn_label(
                                        top,
                                        format!("x{mult:.0}"),
                                        8.5,
                                        UiPalette::ACCENT_GREEN,
                                    );
                                } else if !pin.unlocked {
                                    spawn_label(
                                        top,
                                        match lang {
                                            AppLanguage::Ru => format!("{}П", f.required_bees),
                                            AppLanguage::En => format!("{}B", f.required_bees),
                                        },
                                        8.5,
                                        UiPalette::ACCENT_RED,
                                    );
                                }
                            });
                            spawn_label(
                                tile,
                                field_short_name(catalog, f.id, lang),
                                9.5,
                                if pin.unlocked {
                                    UiPalette::TEXT
                                } else {
                                    UiPalette::TEXT_MUTED
                                },
                            );
                        });
                }
            });
        },
    );

    // 2. Структурированный каталог полей по ярусам горы (с пропорциями пыльцы и слоями цветков)
    let zones = get_mountain_zone_summary(catalog, save);
    section_box(
        parent,
        pick(
            lang,
            "Ярусы горы и справочник полей",
            "Mountain Tiers & Field Directory",
        ),
        |sec| {
        for zone in zones {
            let zcol = parse_theme_color_or(&zone.tier.accent_color, UiPalette::ACCENT_GOLD);
            sec.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|hdr| {
                spawn_label(
                    hdr,
                    match lang {
                        AppLanguage::Ru => format!(
                            "{} (Ворота {} пчёл | Высота {}%)",
                            mountain_zone_label(catalog, zone.tier.tier_bees, lang),
                            zone.tier.tier_bees,
                            zone.tier.elevation_pct as u32
                        ),
                        AppLanguage::En => format!(
                            "{} ({} Bees Gate | Alt {}%)",
                            mountain_zone_label(catalog, zone.tier.tier_bees, lang),
                            zone.tier.tier_bees,
                            zone.tier.elevation_pct as u32
                        ),
                    },
                    12.5,
                    zcol,
                );
                spawn_badge(
                    hdr,
                    if zone.unlocked {
                        pick(lang, "ОТКРЫТО", "OPEN")
                    } else {
                        pick(lang, "ЗАКРЫТО", "LOCKED")
                    },
                    if zone.unlocked {
                        UiPalette::CARD_SUCCESS
                    } else {
                        UiPalette::BTN_DISABLED_BG
                    },
                    if zone.unlocked {
                        UiPalette::BORDER_GREEN
                    } else {
                        UiPalette::BORDER_WOOD
                    },
                    if zone.unlocked {
                        UiPalette::ACCENT_GREEN
                    } else {
                        UiPalette::TEXT_MUTED
                    },
                    10.0,
                );
            });

            sec.spawn(Node {
                width: Val::Percent(100.0),
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|grid| {
                for entry in zone.fields {
                    let f = entry.field;
                    let can_tp = can_teleport_to_field(catalog, save, f.id).ok;
                    let is_here = cur_field == Some(f.id);
                    let is_boosted = save.field_booster_field_id == Some(f.id)
                        || save.field_booster_extra_field_id == Some(f.id);
                    let boost_mult = save
                        .field_booster_mult
                        .unwrap_or(catalog.constants.field_boost_default_mult);
                    let layers = get_field_base_flower_layers(f);
                    let richness = get_field_flower_richness_mult(f);
                    let dom_col = dominant_color_ui(f.dominant_color);

                    let total_w = (f.color_weights.white + f.color_weights.blue + f.color_weights.red).max(0.01);
                    let w_pct = ((f.color_weights.white / total_w) * 100.0) as f32;
                    let b_pct = ((f.color_weights.blue / total_w) * 100.0) as f32;
                    let r_pct = ((f.color_weights.red / total_w) * 100.0) as f32;

                    grid.spawn((
                        Node {
                            width: Val::Px(244.0),
                            padding: UiRect::all(Val::Px(8.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(5.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(if is_here {
                            UiPalette::CARD_GOLD
                        } else if is_boosted {
                            UiPalette::CARD_SUCCESS
                        } else {
                            UiPalette::PANEL_SUBTLE
                        }),
                        BorderColor::all(if is_here {
                            UiPalette::ACCENT_GOLD
                        } else if is_boosted {
                            UiPalette::BORDER_GREEN
                        } else {
                            UiPalette::BORDER_WOOD
                        }),
                    ))
                    .with_children(|card| {
                        card.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn(Node {
                                column_gap: Val::Px(5.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|fname| {
                                spawn_pollen_flower_icon(fname, 13.0, dom_col);
                                spawn_label(
                                    fname,
                                    field_short_name(catalog, f.id, lang),
                                    THEME.ui_design.font_sm,
                                    dom_col,
                                );
                            });
                            top.spawn(Node {
                                column_gap: Val::Px(4.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|tags| {
                                if is_boosted {
                                    spawn_badge(
                                        tags,
                                        format!("x{boost_mult:.0}"),
                                        UiPalette::CARD_SUCCESS,
                                        UiPalette::BORDER_GREEN,
                                        UiPalette::ACCENT_GREEN,
                                        THEME.ui_design.font_xs,
                                    );
                                }
                                spawn_badge(
                                    tags,
                                    match lang {
                                        AppLanguage::Ru => format!("С{layers} | x{richness:.2}"),
                                        AppLanguage::En => format!("L{layers} | x{richness:.2}"),
                                    },
                                    UiPalette::PANEL_HEADER,
                                    UiPalette::BORDER_WOOD,
                                    UiPalette::TEXT_MUTED,
                                    THEME.ui_design.font_xs,
                                );
                            });
                        });

                        // Пропорциональная полоса цветов пыльцы (White / Blue / Red)
                        card.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(6.0),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                        ))
                        .with_children(|bar| {
                            if w_pct > 0.5 {
                                bar.spawn((
                                    Node {
                                        width: Val::Percent(w_pct),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::POLLEN_WHITE),
                                ));
                            }
                            if b_pct > 0.5 {
                                bar.spawn((
                                    Node {
                                        width: Val::Percent(b_pct),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::POLLEN_BLUE),
                                ));
                            }
                            if r_pct > 0.5 {
                                bar.spawn((
                                    Node {
                                        width: Val::Percent(r_pct),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(UiPalette::POLLEN_RED),
                                ));
                            }
                        });

                        card.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|bot| {
                            spawn_label(
                                bot,
                                field_color_label(catalog, f.id, lang),
                                THEME.ui_design.font_xs,
                                UiPalette::TEXT_MUTED,
                            );
                            spawn_action_button(
                                bot,
                                UiAction::TeleportToField(f.id),
                                if is_here {
                                    pick(lang, "ТУТ", "HERE").to_string()
                                } else if can_tp {
                                    pick(lang, "Телепорт", "Teleport").to_string()
                                } else {
                                    match lang {
                                        AppLanguage::Ru => format!("Нужно {}П", f.required_bees),
                                        AppLanguage::En => format!("Need {}B", f.required_bees),
                                    }
                                },
                                if is_here {
                                    BtnVariant::Primary
                                } else if can_tp {
                                    BtnVariant::Buy
                                } else {
                                    BtnVariant::Disabled
                                },
                                THEME.ui_design.font_xs,
                                9.0,
                                5.0,
                            );
                        });
                    });
                }
            });
        }
    });

    // 3. Мировые события с иконками, полосами прогресса и статусами
    let active_flags = ActiveWorldEventFlags {
        sprout_active: snap.and_then(|s| s.active_sprout.as_ref()).is_some(),
        sprout_remaining_sec: snap
            .and_then(|s| s.active_sprout.as_ref())
            .map(|sp| sp.remaining_sec)
            .unwrap_or(0.0),
        honeystorm_remaining_sec: snap.and_then(|s| s.honeystorm_remaining_sec).unwrap_or(0.0),
        meteor_shower_remaining_sec: snap.and_then(|s| s.meteor_shower_remaining_sec).unwrap_or(0.0),
        gumdrop_rain_remaining_sec: snap.and_then(|s| s.gumdrop_rain_remaining_sec).unwrap_or(0.0),
        stick_bug_remaining_sec: snap
            .and_then(|s| s.stick_bug_challenge.as_ref())
            .map(|sb| sb.remaining_sec)
            .unwrap_or(0.0),
        mondo_chick_active: false,
    };
    let events = get_scheduled_events_status(catalog, save, &active_flags, now_ms);
    let magic_beans = get_item_count(catalog, save, ItemId::MagicBean);

    section_box(
        parent,
        pick(lang, "Мировые события и призывы", "World Events & Summons"),
        |sec| {
        for ev in events {
            let meta = get_world_event_card_meta_localized(ev.id, lang);
            let ev_col = parse_theme_color_or(&ev.color, UiPalette::ACCENT_GOLD);
            let progress = get_scheduled_event_progress_ratio(catalog, &ev) as f32;
            let (status_txt, status_bg, status_border, status_fg) = if ev.active {
                (
                    match lang {
                        AppLanguage::Ru => format!(
                            "АКТИВНО {}",
                            format_cooldown_ui(ev.active_remaining_sec, lang)
                        ),
                        AppLanguage::En => format!(
                            "ACTIVE {}",
                            format_cooldown_ui(ev.active_remaining_sec, lang)
                        ),
                    },
                    UiPalette::CARD_SUCCESS,
                    UiPalette::BORDER_GREEN,
                    UiPalette::ACCENT_GREEN,
                )
            } else if !ev.unlocked {
                (
                    match lang {
                        AppLanguage::Ru => format!("ЗАКРЫТО ({})", ev.unlock_hint),
                        AppLanguage::En => format!("LOCKED ({})", ev.unlock_hint),
                    },
                    UiPalette::BTN_DISABLED_BG,
                    UiPalette::BORDER_WOOD,
                    UiPalette::TEXT_MUTED,
                )
            } else if ev.ready {
                (
                    pick(lang, "ГОТОВО", "READY").to_string(),
                    UiPalette::CARD_GOLD,
                    UiPalette::BORDER_GOLD,
                    UiPalette::ACCENT_GOLD,
                )
            } else {
                (
                    match lang {
                        AppLanguage::Ru => format!(
                            "КД {}",
                            format_cooldown_ui(ev.remaining_cooldown_sec, lang)
                        ),
                        AppLanguage::En => format!(
                            "CD {}",
                            format_cooldown_ui(ev.remaining_cooldown_sec, lang)
                        ),
                    },
                    UiPalette::PANEL_HEADER,
                    UiPalette::BORDER_WOOD,
                    UiPalette::TEXT_MUTED,
                )
            };

            sec.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(if ev.active {
                    UiPalette::CARD_SUCCESS
                } else {
                    UiPalette::PANEL_SUBTLE
                }),
                BorderColor::all(if ev.active || ev.ready {
                    ev_col
                } else {
                    UiPalette::BORDER_WOOD
                }),
            ))
            .with_children(|card| {
                card.spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: Val::Px(6.0),
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(Node {
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|left| {
                        // Квадратный значок события
                        left.spawn((
                            Node {
                                width: Val::Px(36.0),
                                height: Val::Px(36.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                            BorderColor::all(ev_col),
                        ))
                        .with_children(|ic| {
                            spawn_label(ic, meta.glyph, THEME.ui_design.font_xs, ev_col);
                        });

                        left.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn(Node {
                                column_gap: Val::Px(6.0),
                                align_items: AlignItems::Center,
                                flex_wrap: FlexWrap::Wrap,
                                ..default()
                            })
                            .with_children(|title_row| {
                                let d = THEME.ui_design;
                                spawn_label(title_row, &ev.name, d.font_body, ev_col);
                                spawn_badge(
                                    title_row,
                                    status_txt,
                                    status_bg,
                                    status_border,
                                    status_fg,
                                    d.font_xs,
                                );
                            });
                            spawn_label(
                                info,
                                meta.reward_summary,
                                THEME.ui_design.font_xs,
                                UiPalette::TEXT_MUTED,
                            );
                        });
                    });

                    match ev.id {
                        ScheduledWorldEventId::Sprout => {
                            spawn_action_button(
                                row,
                                UiAction::PlantMagicBean,
                                match lang {
                                    AppLanguage::Ru => format!("Посадить боб ({magic_beans})"),
                                    AppLanguage::En => format!("Plant Bean ({magic_beans})"),
                                },
                                if magic_beans > 0 && cur_field.is_some() {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Disabled
                                },
                                11.0,
                                9.0,
                                5.0,
                            );
                        }
                        ScheduledWorldEventId::Honeystorm => {
                            spawn_action_button(
                                row,
                                UiAction::StartHoneystorm,
                                pick(lang, "Вызвать медовый шторм", "Summon Honeystorm"),
                                if ev.ready {
                                    BtnVariant::Buy
                                } else {
                                    BtnVariant::Disabled
                                },
                                11.0,
                                9.0,
                                5.0,
                            );
                        }
                        ScheduledWorldEventId::StickBug => {
                            spawn_action_button(
                                row,
                                UiAction::StartStickBug,
                                pick(lang, "Начать бой с Палочником", "Start Stick Bug"),
                                if ev.ready {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Disabled
                                },
                                11.0,
                                9.0,
                                5.0,
                            );
                        }
                        ScheduledWorldEventId::MeteorShower => {
                            spawn_action_button(
                                row,
                                UiAction::StartMeteorShower,
                                pick(lang, "Вызвать метеоритный дождь", "Call Meteor Shower"),
                                if ev.ready {
                                    BtnVariant::Info
                                } else {
                                    BtnVariant::Disabled
                                },
                                11.0,
                                9.0,
                                5.0,
                            );
                        }
                        ScheduledWorldEventId::GumdropRain => {
                            spawn_action_button(
                                row,
                                UiAction::StartGumdropRain,
                                pick(lang, "Вызвать ливень гамдропов", "Call Gumdrop Rain"),
                                if ev.ready {
                                    BtnVariant::Info
                                } else {
                                    BtnVariant::Disabled
                                },
                                11.0,
                                9.0,
                                5.0,
                            );
                        }
                        ScheduledWorldEventId::MondoChick => {
                            spawn_badge(
                                row,
                                pick(lang, "Вершина горы (35 пчёл)", "Mountain Top (35B)"),
                                UiPalette::CARD_GOLD,
                                UiPalette::BORDER_GOLD,
                                UiPalette::ACCENT_GOLD,
                                10.5,
                            );
                        }
                    }
                });

                spawn_progress_bar(card, progress, 5.0, ev_col, UiPalette::PANEL_HEADER);
            });
        }
    });

    // 4. Mini-Games: Memory Match & Ant Challenge в виде отдельных карточек
    let ant_passes = get_item_count(catalog, save, ItemId::AntPass);
    let free_ant_cd = get_ant_pass_free_cooldown_remaining_sec(catalog, save, now_ms);
    let can_ant = can_start_ant_challenge(catalog, save).ok;

    section_box(
        parent,
        pick(
            lang,
            "Мини-игры: Парные карточки и Испытание муравьёв",
            "Mini-Games: Memory Match & Ant Challenge",
        ),
        |sec| {
        sec.spawn(Node {
            width: Val::Percent(100.0),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(8.0),
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|mm_grid| {
            for tier in &catalog.events.memory_match_tiers {
                let Ok(check) = can_play_memory_match(catalog, save, tier.id, now_ms) else {
                    continue;
                };
                let tcol = parse_theme_color_or(&tier.accent_color, UiPalette::ACCENT_BLUE);
                let btn_lbl = if check.ok {
                    match lang {
                        AppLanguage::Ru => {
                            format!("Играть ({} мёда)", format_num_ui(tier.honey_cost, lang))
                        }
                        AppLanguage::En => {
                            format!("Play ({} H)", format_num_ui(tier.honey_cost, lang))
                        }
                    }
                } else if check.remaining_sec > 0.0 {
                    match lang {
                        AppLanguage::Ru => {
                            format!("КД {}", format_cooldown_ui(check.remaining_sec, lang))
                        }
                        AppLanguage::En => {
                            format!("CD {}", format_cooldown_ui(check.remaining_sec, lang))
                        }
                    }
                } else {
                    match lang {
                        AppLanguage::Ru => format!("Нужно {} пчёл", tier.required_bees),
                        AppLanguage::En => format!("Need {} Bees", tier.required_bees),
                    }
                };

                mm_grid
                    .spawn((
                        Node {
                            width: Val::Px(244.0),
                            padding: UiRect::all(Val::Px(8.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(5.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(UiPalette::PANEL_SUBTLE),
                        BorderColor::all(if check.ok { tcol } else { UiPalette::BORDER_WOOD }),
                    ))
                    .with_children(|card| {
                        let d = THEME.ui_design;
                        spawn_label(
                            card,
                            memory_match_tier_name(catalog, tier.id, lang),
                            d.font_body,
                            tcol,
                        );
                        spawn_label(
                            card,
                            memory_match_tier_subtitle(catalog, tier.id, lang),
                            d.font_xs,
                            UiPalette::TEXT_MUTED,
                        );
                        spawn_action_button(
                            card,
                            UiAction::StartMemoryMatch(tier.id),
                            btn_lbl,
                            if check.ok {
                                BtnVariant::Buy
                            } else {
                                BtnVariant::Disabled
                            },
                            d.font_sm,
                            10.0,
                            6.0,
                        );
                    });
            }
        });

        sec.spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(THEME.ui_design.space_2)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(THEME.ui_design.space_2),
                column_gap: Val::Px(THEME.ui_design.space_2),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(THEME.ui_design.radius_sm)),
                ..default()
            },
            BackgroundColor(UiPalette::CARD_DANGER),
            BorderColor::all(UiPalette::BORDER_RED),
        ))
        .with_children(|ant_card| {
            ant_card
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(THEME.ui_design.space_1),
                    ..default()
                })
                .with_children(|info| {
                    let d = THEME.ui_design;
                    spawn_label(
                        info,
                        match lang {
                            AppLanguage::Ru => {
                                format!("Испытание муравьёв (Пропуска: {ant_passes})")
                            }
                            AppLanguage::En => {
                                format!("Ant Challenge (Passes: {ant_passes})")
                            }
                        },
                        d.font_body,
                        UiPalette::ACCENT_RED,
                    );
                    spawn_label(
                        info,
                        match lang {
                            AppLanguage::Ru => format!(
                                "Арена 65с | Треб.: {} пчёл | Награда: Амулет муравья и мёд",
                                catalog.events.ant_challenge_required_bees
                            ),
                            AppLanguage::En => format!(
                                "65s Arena | Req: {} Bees | Reward: Ant Amulet & Honey",
                                catalog.events.ant_challenge_required_bees
                            ),
                        },
                        d.font_xs,
                        UiPalette::TEXT_MUTED,
                    );
                });
            ant_card
                .spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(6.0),
                    row_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|btns| {
                    spawn_action_button(
                        btns,
                        UiAction::ClaimFreeAntPass,
                        if free_ant_cd > 0.0 {
                            match lang {
                                AppLanguage::Ru => format!(
                                    "Беспл. пропуск ({})",
                                    format_cooldown_ui(free_ant_cd, lang)
                                ),
                                AppLanguage::En => format!(
                                    "Free Pass ({})",
                                    format_cooldown_ui(free_ant_cd, lang)
                                ),
                            }
                        } else {
                            pick(lang, "Взять беспл. пропуск", "Claim Free Pass").to_string()
                        },
                        if free_ant_cd <= 0.0 {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                        11.0,
                        8.0,
                        5.0,
                    );
                    spawn_action_button(
                        btns,
                        UiAction::BuyAntPass(true),
                        match lang {
                            AppLanguage::Ru => format!(
                                "Купить пропуск ({} бил.)",
                                format_num_ui(catalog.events.ant_pass_ticket_cost, lang)
                            ),
                            AppLanguage::En => format!(
                                "Buy Pass ({} T)",
                                format_num_ui(catalog.events.ant_pass_ticket_cost, lang)
                            ),
                        },
                        if save.tickets >= catalog.events.ant_pass_ticket_cost {
                            BtnVariant::Info
                        } else {
                            BtnVariant::Disabled
                        },
                        11.0,
                        8.0,
                        5.0,
                    );
                    spawn_action_button(
                        btns,
                        UiAction::StartAntChallenge,
                        pick(lang, "Начать испытание", "Start Ant Challenge"),
                        if can_ant {
                            BtnVariant::Danger
                        } else {
                            BtnVariant::Disabled
                        },
                        11.5,
                        9.0,
                        5.0,
                    );
                });
        });
    });
}

// ---------------------------------------------------------------------------
// 3. Вкладка «Ранги, Вехи и Значки»
// ---------------------------------------------------------------------------

pub fn spawn_ranks_tab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
) {
    let lang = save.resolved_language();

    if let Ok(mastery) = get_mastery_rank_summary(catalog, Some(save)) {
        let progress = get_collection_progress(catalog, Some(save));
        section_box(
            parent,
            pick(
                lang,
                "Ранг мастерства и индекс коллекции",
                "Mastery Rank & Collection Index",
            ),
            |sec| {
            let col = parse_theme_color_or(&mastery.rank.color, UiPalette::ACCENT_GOLD);
            sec.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|hdr| {
                spawn_rank_crest_icon(hdr, 28.0, col);
                spawn_label(
                    hdr,
                    match lang {
                        AppLanguage::Ru => format!(
                            "Ранг {}: {} ({} очк.{})",
                            mastery.rank.rank,
                            mastery_rank_title(catalog, mastery.rank.rank, lang),
                            format_num_ui(mastery.points, lang),
                            mastery
                                .next_rank
                                .as_ref()
                                .map(|n| format!(
                                    " / След.: {}",
                                    format_num_ui(n.required_points, lang)
                                ))
                                .unwrap_or_default()
                        ),
                        AppLanguage::En => format!(
                            "Rank {}: {} ({} pts{})",
                            mastery.rank.rank,
                            mastery_rank_title(catalog, mastery.rank.rank, lang),
                            format_num_ui(mastery.points, lang),
                            mastery
                                .next_rank
                                .as_ref()
                                .map(|n| format!(
                                    " / Next: {}",
                                    format_num_ui(n.required_points, lang)
                                ))
                                .unwrap_or_default()
                        ),
                    },
                    13.5,
                    col,
                );
            });
            spawn_progress_bar(
                sec,
                mastery.progress_ratio as f32,
                9.0,
                col,
                UiPalette::PANEL_HEADER,
            );
            spawn_label(
                sec,
                match lang {
                    AppLanguage::Ru => format!(
                        "Бонусы ранга: +{:.0}% Пыльца | +{:.0}% Вмест. | +{:.0}% Перераб. | +{:.0}% Атака",
                        mastery.bonuses.pollen_bonus * 100.0,
                        mastery.bonuses.capacity_bonus * 100.0,
                        mastery.bonuses.convert_bonus * 100.0,
                        mastery.bonuses.attack_bonus * 100.0
                    ),
                    AppLanguage::En => format!(
                        "Mastery Bonuses: +{:.0}% Pollen | +{:.0}% Cap | +{:.0}% Conv | +{:.0}% Atk",
                        mastery.bonuses.pollen_bonus * 100.0,
                        mastery.bonuses.capacity_bonus * 100.0,
                        mastery.bonuses.convert_bonus * 100.0,
                        mastery.bonuses.attack_bonus * 100.0
                    ),
                },
                11.5,
                UiPalette::ACCENT_GREEN,
            );
            spawn_label(
                sec,
                match lang {
                    AppLanguage::Ru => format!(
                        "Коллекция ({:.0}%): Пчёлы {}/{} (Одар. {}) | Поля {}/{} | Снаряж. {}/{} | Амулеты {}/{} | Значки {}/{} | Стикеры {}/{}",
                        progress.overall_percent,
                        progress.unique_bees_owned,
                        progress.total_bees_species,
                        progress.unique_gifted_owned,
                        progress.unlocked_fields_count,
                        progress.total_fields_count,
                        progress.unlocked_gear_count,
                        progress.total_gear_count,
                        progress.amulets_owned,
                        progress.total_amulets,
                        progress.claimed_badge_tiers,
                        progress.total_badge_tiers,
                        progress.stacked_stickers,
                        progress.total_stickers
                    ),
                    AppLanguage::En => format!(
                        "Collection ({:.0}%): Bees {}/{} (Gifted {}) | Fields {}/{} | Gear {}/{} | Amulets {}/{} | Badges {}/{} | Stickers {}/{}",
                        progress.overall_percent,
                        progress.unique_bees_owned,
                        progress.total_bees_species,
                        progress.unique_gifted_owned,
                        progress.unlocked_fields_count,
                        progress.total_fields_count,
                        progress.unlocked_gear_count,
                        progress.total_gear_count,
                        progress.amulets_owned,
                        progress.total_amulets,
                        progress.claimed_badge_tiers,
                        progress.total_badge_tiers,
                        progress.stacked_stickers,
                        progress.total_stickers
                    ),
                },
                11.0,
                UiPalette::TEXT_MUTED,
            );
        });
    }

    let stack = get_sticker_stack_bonuses(catalog, Some(save));
    section_box(
        parent,
        &match lang {
            AppLanguage::Ru => format!(
                "Стек стикеров ({}/{}) | Свободных в сумке: {}",
                stack.stacked_count,
                catalog.stickers.stickers.len(),
                stack.total_owned_count
            ),
            AppLanguage::En => format!(
                "Sticker Stack ({}/{}) | Owned Loose: {}",
                stack.stacked_count,
                catalog.stickers.stickers.len(),
                stack.total_owned_count
            ),
        },
        |sec| {
            spawn_label(
                sec,
                match lang {
                    AppLanguage::Ru => format!(
                        "Бонусы стека: +{:.0}% Пыльца | +{:.0}% Вмест. | +{:.0}% Перераб. | +{:.0}% Атака",
                        stack.pollen_bonus * 100.0,
                        stack.capacity_bonus * 100.0,
                        stack.convert_bonus * 100.0,
                        stack.attack_bonus * 100.0
                    ),
                    AppLanguage::En => format!(
                        "Stack Bonuses: +{:.0}% Pollen | +{:.0}% Cap | +{:.0}% Convert | +{:.0}% Atk",
                        stack.pollen_bonus * 100.0,
                        stack.capacity_bonus * 100.0,
                        stack.convert_bonus * 100.0,
                        stack.attack_bonus * 100.0
                    ),
                },
                12.0,
                UiPalette::ACCENT_GREEN,
            );
            for st in &catalog.stickers.stickers {
                let owned = get_sticker_count(Some(save), st.id);
                let stacked = is_sticker_stacked(Some(save), st.id);
                let cost = get_sticker_def_ticket_price(catalog, st);
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(if stacked {
                        UiPalette::CARD_SUCCESS
                    } else {
                        UiPalette::PANEL_SUBTLE
                    }),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|row| {
                    let st_accent = parse_theme_color_or(&st.accent_color, UiPalette::ACCENT_GOLD);
                    row.spawn(Node {
                        column_gap: Val::Px(10.0),
                        align_items: AlignItems::Center,
                        max_width: Val::Px(460.0),
                        ..default()
                    })
                    .with_children(|left| {
                        spawn_sticker_icon(left, 34.0, st.id, st_accent);
                        left.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            max_width: Val::Px(400.0),
                            ..default()
                        })
                        .with_children(|info| {
                            let d = THEME.ui_design;
                            spawn_label(
                                info,
                                match lang {
                                    AppLanguage::Ru => format!(
                                        "{} [{}] (В наличии: {owned})",
                                        sticker_name(catalog, st.id, lang),
                                        sticker_rarity_label(st.rarity, lang)
                                    ),
                                    AppLanguage::En => format!(
                                        "{} [{}] (Owned: {owned})",
                                        sticker_name(catalog, st.id, lang),
                                        sticker_rarity_label(st.rarity, lang)
                                    ),
                                },
                                d.font_body,
                                st_accent,
                            );
                            spawn_label(
                                info,
                                match lang {
                                    AppLanguage::Ru => format!(
                                        "Стек: {} | Источник: {}",
                                        sticker_stack_bonus_label(catalog, st.id, lang),
                                        sticker_source_hint(catalog, st.id, lang)
                                    ),
                                    AppLanguage::En => format!(
                                        "Stack: {} | Source: {}",
                                        sticker_stack_bonus_label(catalog, st.id, lang),
                                        sticker_source_hint(catalog, st.id, lang)
                                    ),
                                },
                                d.font_xs,
                                UiPalette::TEXT_MUTED,
                            );
                        });
                    });
                    row.spawn(Node {
                        column_gap: Val::Px(THEME.ui_design.space_2),
                        ..default()
                    })
                    .with_children(|btns| {
                        let d = THEME.ui_design;
                        if stacked {
                            spawn_badge(
                                btns,
                                pick(lang, "В СТЕКЕ", "STACKED"),
                                UiPalette::CARD_SUCCESS,
                                UiPalette::BORDER_GREEN,
                                UiPalette::ACCENT_GREEN,
                                d.font_xs,
                            );
                        } else if owned > 0 {
                            spawn_action_button(
                                btns,
                                UiAction::StackSticker(st.id),
                                pick(lang, "Добавить в стек", "Add to Stack"),
                                BtnVariant::Primary,
                                d.font_sm,
                                10.0,
                                6.0,
                            );
                        }
                        spawn_action_button(
                            btns,
                            UiAction::BuySticker(st.id),
                            match lang {
                                AppLanguage::Ru => format!("Купить {} б.", format_num_ui(cost, lang)),
                                AppLanguage::En => format!("Buy {} T", format_num_ui(cost, lang)),
                            },
                            if save.tickets >= cost {
                                BtnVariant::Buy
                            } else {
                                BtnVariant::Disabled
                            },
                            d.font_sm,
                            10.0,
                            6.0,
                        );
                    });
                });
            }
        },
    );

    if let Ok(milestones) = get_meta_milestone_views(catalog, Some(save)) {
        section_box(
            parent,
            pick(
                lang,
                "Вехи мета-прогресса (15)",
                "Meta Progression Milestones (15)",
            ),
            |sec| {
            let d = THEME.ui_design;
            for v in milestones {
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(d.space_2)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(d.space_1),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(if v.claimed {
                        UiPalette::CARD_SUCCESS
                    } else {
                        UiPalette::PANEL_SUBTLE
                    }),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|card| {
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(d.space_1),
                        ..default()
                    })
                    .with_children(|top| {
                        spawn_label(
                            top,
                            match lang {
                                AppLanguage::Ru => format!(
                                    "{} ({}/{}) +{} очк., +{} б.",
                                    meta_milestone_title(catalog, v.def.id, lang),
                                    format_num_ui(v.value, lang),
                                    format_num_ui(v.def.target, lang),
                                    format_num_ui(v.def.mastery_points, lang),
                                    format_num_ui(v.def.reward_tickets, lang)
                                ),
                                AppLanguage::En => format!(
                                    "{} ({}/{}) +{} pts, +{} T",
                                    meta_milestone_title(catalog, v.def.id, lang),
                                    format_num_ui(v.value, lang),
                                    format_num_ui(v.def.target, lang),
                                    format_num_ui(v.def.mastery_points, lang),
                                    format_num_ui(v.def.reward_tickets, lang)
                                ),
                            },
                            d.font_sm,
                            parse_theme_color_or(&v.def.color, UiPalette::ACCENT_GOLD),
                        );
                        if v.claimed {
                            spawn_badge(
                                top,
                                pick(lang, "ПОЛУЧЕНО", "CLAIMED"),
                                UiPalette::CARD_SUCCESS,
                                UiPalette::BORDER_GREEN,
                                UiPalette::ACCENT_GREEN,
                                d.font_xs,
                            );
                        } else if v.reached {
                            spawn_action_button(
                                top,
                                UiAction::ClaimMetaMilestone(v.def.id),
                                pick(lang, "Забрать", "Claim"),
                                BtnVariant::Buy,
                                d.font_xs,
                                10.0,
                                5.0,
                            );
                        }
                    });
                    spawn_label(
                        card,
                        meta_milestone_description(catalog, v.def.id, lang),
                        d.font_xs,
                        UiPalette::TEXT_MUTED,
                    );
                    spawn_progress_bar(
                        card,
                        v.ratio as f32,
                        6.0,
                        UiPalette::ACCENT_GOLD,
                        UiPalette::PANEL_HEADER,
                    );
                });
            }
        });
    }

    let badge_bonuses = get_badge_bonuses(catalog, Some(save));
    let badge_views = get_badge_views(catalog, Some(save));
    section_box(
        parent,
        &match lang {
            AppLanguage::Ru => format!(
                "Значки ({} получ. уровней | +{:.0}% Пыльца | +{:.0}% Вмест.)",
                badge_bonuses.claimed_tiers_count,
                badge_bonuses.pollen_bonus * 100.0,
                badge_bonuses.capacity_bonus * 100.0
            ),
            AppLanguage::En => format!(
                "Badges ({} claimed tiers | +{:.0}% Pollen | +{:.0}% Cap)",
                badge_bonuses.claimed_tiers_count,
                badge_bonuses.pollen_bonus * 100.0,
                badge_bonuses.capacity_bonus * 100.0
            ),
        },
        |sec| {
            let d = THEME.ui_design;
            for bv in badge_views {
                let bcol = parse_theme_color_or(&bv.badge.color, UiPalette::ACCENT_GOLD);
                let target_val = bv
                    .next_claimable_tier
                    .or(bv.next_target_tier)
                    .map(|t| t.target)
                    .unwrap_or(1.0);
                let ratio = (bv.value / target_val.max(1.0)).clamp(0.0, 1.0) as f32;
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(d.space_2)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(d.space_1),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::PANEL_SUBTLE),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|card| {
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(d.space_1),
                        ..default()
                    })
                    .with_children(|top| {
                        top.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|title_row| {
                            spawn_rank_crest_icon(title_row, 20.0, bcol);
                            spawn_label(
                                title_row,
                                match lang {
                                    AppLanguage::Ru => format!(
                                        "{} (Ур. {}/5 | {} / {})",
                                        badge_name(catalog, bv.badge.id, lang),
                                        bv.claimed_tier,
                                        format_num_ui(bv.value, lang),
                                        format_num_ui(target_val, lang),
                                    ),
                                    AppLanguage::En => format!(
                                        "{} (Tier {}/5 | {} / {})",
                                        badge_name(catalog, bv.badge.id, lang),
                                        bv.claimed_tier,
                                        format_num_ui(bv.value, lang),
                                        format_num_ui(target_val, lang),
                                    ),
                                },
                                d.font_sm,
                                bcol,
                            );
                        });
                        if let Some(next_cl) = bv.next_claimable_tier {
                            spawn_action_button(
                                top,
                                UiAction::ClaimBadge(bv.badge.id),
                                match lang {
                                    AppLanguage::Ru => format!(
                                        "Забрать ур. {} (+{} б.)",
                                        next_cl.tier,
                                        format_num_ui(next_cl.reward_tickets, lang)
                                    ),
                                    AppLanguage::En => format!(
                                        "Claim Tier {} (+{} T)",
                                        next_cl.tier,
                                        format_num_ui(next_cl.reward_tickets, lang)
                                    ),
                                },
                                BtnVariant::Buy,
                                d.font_xs,
                                10.0,
                                5.0,
                            );
                        } else if let Some(act) = bv.active_tier_def {
                            spawn_badge(
                                top,
                                badge_tier_bonus_label(catalog, bv.badge.id, act.tier, lang),
                                UiPalette::CARD_SUCCESS,
                                UiPalette::BORDER_GREEN,
                                UiPalette::ACCENT_GREEN,
                                d.font_xs,
                            );
                        }
                    });
                    spawn_progress_bar(card, ratio, 6.0, bcol, UiPalette::PANEL_HEADER);
                });
            }
        },
    );
}
