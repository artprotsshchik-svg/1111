//! Вкладка «Магазин»: подвкладки (Gear, Equipment, Boosts).

use bevy::prelude::*;
use roymed_core::catalog::GameCatalog;
use roymed_core::i18n::{
    backpack_description, backpack_name, backpack_passive_desc, belt_description, belt_name,
    boots_description, boots_name, equipment_set_description, equipment_set_name,
    guard_description, guard_name, hotbar_item_description, hotbar_item_name, item_name,
    mask_description, mask_name, pick, pollen_color_label, special_shop_item_description,
    sprinkler_description, sprinkler_name, tool_name, tool_passive_desc, tool_shape_label,
};
use roymed_core::logic::{
    get_active_equipment_sets, get_gather_coefficient, get_item_count, get_player_stat_summary,
    resolve_equipped_guards,
};
use roymed_core::types::{
    AppLanguage, ConsumableItemId, GameSaveState, GuardSlotSide, HudSnapshot, ItemId,
    PollenColor, ToolId,
};

use crate::i18n::{branch_tag_label, format_num_ui};
use crate::theme::{parse_theme_color_or, THEME};

use super::common::{
    now_epoch_ms, pollen_color_ui, spawn_action_button, spawn_badge, spawn_gear_icon,
    spawn_label, spawn_resource_pip_icon, BtnVariant, GearIconKind, UiPalette,
};
use super::{ShopSubtab, UiAction, UiState};

pub fn spawn_shop_tab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    _snap: Option<&HudSnapshot>,
    ui: &UiState,
) {
    let lang = save.resolved_language();
    let d = THEME.ui_design;

    // 3 подвкладки магазина (Робо-терминал перенесён на станцию в мире)
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(d.space_2),
            row_gap: Val::Px(d.space_2),
            ..default()
        })
        .with_children(|tabs| {
            let defs: &[(ShopSubtab, &str)] = &[
                (
                    ShopSubtab::Gear,
                    pick(lang, "[*] Инструменты и Рюкзаки", "[*] Tools & Packs"),
                ),
                (
                    ShopSubtab::Equipment,
                    pick(lang, "[+] Броня и Сеты", "[+] Armor & Sets"),
                ),
                (
                    ShopSubtab::Boosts,
                    pick(lang, "[$] Билеты и Бусты", "[$] Tickets & Boosts"),
                ),
            ];
            for &(sub, title) in defs {
                spawn_action_button(
                    tabs,
                    UiAction::SetShopSubtab(sub),
                    title,
                    if ui.shop_subtab == sub {
                        BtnVariant::Buy
                    } else {
                        BtnVariant::Ghost
                    },
                    d.font_sm,
                    12.0,
                    7.0,
                );
            }
        });

    match ui.shop_subtab {
        ShopSubtab::Gear => spawn_gear_subtab(parent, catalog, save, lang),
        ShopSubtab::Equipment => spawn_equipment_subtab(parent, catalog, save, lang),
        ShopSubtab::Boosts => spawn_boosts_subtab(parent, catalog, save, lang),
    }
}

fn shop_section(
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

fn format_buy_honey(amount: f64, lang: AppLanguage) -> String {
    match lang {
        AppLanguage::Ru => format!("Купить {} М", format_num_ui(amount, lang)),
        AppLanguage::En => format!("Buy {} H", format_num_ui(amount, lang)),
    }
}

fn format_buy_tickets(amount: f64, lang: AppLanguage) -> String {
    match lang {
        AppLanguage::Ru => format!("Купить {} Б", format_num_ui(amount, lang)),
        AppLanguage::En => format!("Buy {} T", format_num_ui(amount, lang)),
    }
}

fn shop_item_row(
    parent: &mut ChildSpawnerCommands,
    icon_kind: GearIconKind,
    name: &str,
    desc: &str,
    name_color: Color,
    owned: bool,
    equipped: bool,
    cost_label: String,
    can_buy: bool,
    action: UiAction,
    lang: AppLanguage,
) {
    let d = THEME.ui_design;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(d.space_2)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(d.space_2),
                column_gap: Val::Px(d.space_2),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                ..default()
            },
            BackgroundColor(if equipped {
                UiPalette::CARD_SUCCESS
            } else {
                UiPalette::PANEL_SUBTLE
            }),
            BorderColor::all(if equipped {
                UiPalette::BORDER_GREEN
            } else {
                UiPalette::BORDER_WOOD
            }),
        ))
        .with_children(|row| {
            row.spawn(Node {
                column_gap: Val::Px(d.space_2),
                align_items: AlignItems::Center,
                max_width: Val::Px(490.0),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Node {
                        width: Val::Px(36.0),
                        height: Val::Px(36.0),
                        flex_shrink: 0.0,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::PANEL_HEADER),
                    BorderColor::all(name_color),
                ))
                .with_children(|icon_frame| {
                    spawn_gear_icon(icon_frame, 24.0, icon_kind, name_color, UiPalette::ACCENT_GOLD);
                });
                left.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(d.space_1),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|info| {
                    spawn_label(info, name, d.font_body, name_color);
                    spawn_label(info, desc, d.font_xs, UiPalette::TEXT_MUTED);
                });
            });
            if equipped {
                spawn_badge(
                    row,
                    pick(lang, "НАДЕТО", "EQUIPPED"),
                    UiPalette::CARD_SUCCESS,
                    UiPalette::BORDER_GREEN,
                    UiPalette::ACCENT_GREEN,
                    d.font_xs,
                );
            } else if owned {
                spawn_action_button(
                    row,
                    action,
                    pick(lang, "Надеть", "Equip"),
                    BtnVariant::Info,
                    d.font_sm,
                    12.0,
                    6.0,
                );
            } else {
                spawn_action_button(
                    row,
                    action,
                    cost_label,
                    if can_buy {
                        BtnVariant::Buy
                    } else {
                        BtnVariant::Disabled
                    },
                    d.font_sm,
                    12.0,
                    6.0,
                );
            }
        });
}

fn spawn_gear_subtab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    lang: AppLanguage,
) {
    let p_stats = get_player_stat_summary(catalog, save, None, 0.0, None, now_epoch_ms());
    let cur_gather_coeff = get_gather_coefficient(catalog, save);

    shop_section(
        parent,
        pick(lang, "Инструменты сбора", "Harvesting Tools"),
        |sec| {
            for tool in &catalog.equipment.tools {
                let owned = save.unlocked_tools.contains(&tool.id);
                let equipped = save.tool_id == tool.id;
                let layers = tool.layer_break.unwrap_or(1);
                let swing_hz = 1.0 / tool.cooldown.max(0.05);
                let per_layer_pollen =
                    tool.power * cur_gather_coeff * catalog.constants.player_swing_yield_mult;
                let (w_bonus, b_bonus, r_bonus) = match tool.id {
                    ToolId::BubbleWand => (1.0, 1.5, 1.0),
                    ToolId::Scythe => (1.0, 1.0, 1.5),
                    ToolId::PorcelainDipper => (1.35, 1.35, 1.35),
                    ToolId::TidePopper => (1.0, 2.2, 1.0),
                    ToolId::DarkScythe => (1.0, 1.0, 2.2),
                    ToolId::Gummyballer => (1.8, 1.0, 1.0),
                    _ => (1.0, 1.0, 1.0),
                };
                let w_mult = p_stats.white_mult * w_bonus;
                let b_mult = p_stats.blue_mult * b_bonus;
                let r_mult = p_stats.red_mult * r_bonus;
                let tool_col = parse_theme_color_or(&tool.color, UiPalette::ACCENT_GOLD);

                let d = THEME.ui_design;
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(d.space_2)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(d.space_2),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(if equipped {
                        UiPalette::CARD_SUCCESS
                    } else {
                        UiPalette::PANEL_SUBTLE
                    }),
                    BorderColor::all(if equipped {
                        UiPalette::BORDER_GREEN
                    } else {
                        UiPalette::BORDER_WOOD
                    }),
                ))
                .with_children(|row| {
                    row.spawn(Node {
                        column_gap: Val::Px(d.space_2),
                        align_items: AlignItems::Center,
                        max_width: Val::Px(510.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Node {
                                width: Val::Px(40.0),
                                height: Val::Px(40.0),
                                flex_shrink: 0.0,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                            BorderColor::all(tool_col),
                        ))
                        .with_children(|icon_frame| {
                            spawn_gear_icon(
                                icon_frame,
                                28.0,
                                GearIconKind::Tool,
                                tool_col,
                                UiPalette::ACCENT_GOLD,
                            );
                        });
                        left.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(d.space_1),
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|info| {
                            spawn_label(info, tool_name(catalog, tool.id, lang), d.font_body, tool_col);
                        let stats_line = match lang {
                            AppLanguage::Ru => format!(
                                "Пыльца/слой: ~{} (Сила {}) | Слои: {} | Взмах: {:.2}/с ({:.2}с) | {}",
                                format_num_ui(per_layer_pollen, lang),
                                format_num_ui(tool.power, lang),
                                layers,
                                swing_hz,
                                tool.cooldown,
                                tool_shape_label(catalog, tool.id, lang),
                            ),
                            AppLanguage::En => format!(
                                "Pollen/Layer: ~{} (Pwr {}) | Layers: {} | Swing: {:.2}/s ({:.2}s) | {}",
                                format_num_ui(per_layer_pollen, lang),
                                format_num_ui(tool.power, lang),
                                layers,
                                swing_hz,
                                tool.cooldown,
                                tool_shape_label(catalog, tool.id, lang),
                            ),
                        };
                        spawn_label(info, stats_line, d.font_xs, UiPalette::TEXT);

                        info.spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(d.space_2),
                            row_gap: Val::Px(d.space_1),
                            ..default()
                        })
                        .with_children(|mults| {
                            spawn_label(
                                mults,
                                format!(
                                    "{} x{:.2}",
                                    pollen_color_label(catalog, PollenColor::White, lang),
                                    w_mult
                                ),
                                d.font_xs,
                                pollen_color_ui(PollenColor::White),
                            );
                            spawn_label(
                                mults,
                                format!(
                                    "{} x{:.2}",
                                    pollen_color_label(catalog, PollenColor::Blue, lang),
                                    b_mult
                                ),
                                d.font_xs,
                                pollen_color_ui(PollenColor::Blue),
                            );
                            spawn_label(
                                mults,
                                format!(
                                    "{} x{:.2}",
                                    pollen_color_label(catalog, PollenColor::Red, lang),
                                    r_mult
                                ),
                                d.font_xs,
                                pollen_color_ui(PollenColor::Red),
                            );
                        });

                        if let Some(p) = tool_passive_desc(catalog, tool.id, lang) {
                            spawn_label(
                                info,
                                format!("{}: {p}", pick(lang, "Пассивно", "Passive")),
                                d.font_xs,
                                UiPalette::ACCENT_GOLD,
                            );
                        }
                        });
                    });
                    if equipped {
                        spawn_badge(
                            row,
                            pick(lang, "НАДЕТО", "EQUIPPED"),
                            UiPalette::CARD_SUCCESS,
                            UiPalette::BORDER_GREEN,
                            UiPalette::ACCENT_GREEN,
                            d.font_xs,
                        );
                    } else if owned {
                        spawn_action_button(
                            row,
                            UiAction::BuyOrEquipTool(tool.id),
                            pick(lang, "Надеть", "Equip"),
                            BtnVariant::Info,
                            d.font_sm,
                            12.0,
                            6.0,
                        );
                    } else {
                        spawn_action_button(
                            row,
                            UiAction::BuyOrEquipTool(tool.id),
                            format_buy_honey(tool.cost, lang),
                            if save.honey >= tool.cost {
                                BtnVariant::Buy
                            } else {
                                BtnVariant::Disabled
                            },
                            d.font_sm,
                            12.0,
                            6.0,
                        );
                    }
                });
            }
        },
    );

    shop_section(parent, pick(lang, "Рюкзаки", "Backpacks"), |sec| {
        for pack in &catalog.equipment.backpacks {
            let owned = save.unlocked_backpacks.contains(&pack.id);
            let equipped = save.backpack_id == pack.id;
            let passive_line = backpack_passive_desc(catalog, pack.id, lang)
                .map(|p| format!(" | {}: {p}", pick(lang, "Пассивно", "Passive")))
                .unwrap_or_default();
            let desc = format!(
                "{}: {} | {}{}",
                pick(lang, "Вместимость", "Capacity"),
                format_num_ui(pack.capacity, lang),
                backpack_description(catalog, pack.id, lang),
                passive_line
            );
            shop_item_row(
                sec,
                GearIconKind::Backpack,
                backpack_name(catalog, pack.id, lang),
                &desc,
                parse_theme_color_or(&pack.accent_color, UiPalette::ACCENT_GOLD),
                owned,
                equipped,
                format_buy_honey(pack.cost, lang),
                save.honey >= pack.cost,
                UiAction::BuyOrEquipBackpack(pack.id),
                lang,
            );
        }
    });

    shop_section(
        parent,
        pick(
            lang,
            "Спринклеры (клавиша [R] на поле)",
            "Sprinklers (Press [R] on a field)",
        ),
        |sec| {
            for sp in &catalog.equipment.sprinklers {
                let owned = save.unlocked_sprinklers.contains(&sp.id);
                let equipped = save.sprinkler_id == Some(sp.id);
                let preserve_pct = (sp.layer_preserve_chance.unwrap_or(0.0) * 100.0).round();
                let desc = match lang {
                    AppLanguage::Ru => format!(
                        "Макс: {} | Сила: {}/с | Радиус: {:.0} | Сохр. слоя: {:.0}% | {}",
                        sp.max_placed,
                        format_num_ui(sp.power_per_sec, lang),
                        sp.radius,
                        preserve_pct,
                        sprinkler_description(catalog, sp.id, lang)
                    ),
                    AppLanguage::En => format!(
                        "Max: {} | Power: {}/s | Radius: {:.0} | Preserve Layer: {:.0}% | {}",
                        sp.max_placed,
                        format_num_ui(sp.power_per_sec, lang),
                        sp.radius,
                        preserve_pct,
                        sprinkler_description(catalog, sp.id, lang)
                    ),
                };
                shop_item_row(
                    sec,
                    GearIconKind::Sprinkler,
                    sprinkler_name(catalog, sp.id, lang),
                    &desc,
                    parse_theme_color_or(&sp.accent_color, UiPalette::ACCENT_BLUE),
                    owned,
                    equipped,
                    format_buy_honey(sp.cost, lang),
                    save.honey >= sp.cost,
                    UiAction::BuyOrEquipSprinkler(sp.id),
                    lang,
                );
            }
        },
    );
}

fn spawn_equipment_subtab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    lang: AppLanguage,
) {
    let active_sets = get_active_equipment_sets(catalog, Some(save));
    if !active_sets.is_empty() {
        shop_section(
            parent,
            pick(lang, "Активные бонусы сетов экипировки", "Active Equipment Set Bonuses"),
            |sec| {
                for set in active_sets {
                    spawn_label(
                        sec,
                        format!(
                            "* {} — {}",
                            equipment_set_name(catalog, set.id, lang),
                            equipment_set_description(catalog, set.id, lang)
                        ),
                        12.0,
                        parse_theme_color_or(&set.color, UiPalette::ACCENT_GREEN),
                    );
                }
            },
        );
    }

    shop_section(
        parent,
        pick(lang, "Маски (Цветовые ветки)", "Masks (Color Branches)"),
        |sec| {
            for item in &catalog.equipment.masks {
                let title = format!(
                    "{} [{}]",
                    mask_name(catalog, item.id, lang),
                    branch_tag_label(item.branch, lang)
                );
                shop_item_row(
                    sec,
                    GearIconKind::Mask,
                    &title,
                    mask_description(catalog, item.id, lang),
                    parse_theme_color_or(&item.accent_color, UiPalette::ACCENT_GOLD),
                    save.unlocked_masks.contains(&item.id),
                    save.mask_id == Some(item.id),
                    format_buy_honey(item.cost, lang),
                    save.honey >= item.cost,
                    UiAction::BuyOrEquipMask(item.id),
                    lang,
                );
            }
        },
    );

    shop_section(
        parent,
        pick(lang, "Ботинки (Цветовые ветки)", "Boots (Color Branches)"),
        |sec| {
            for item in &catalog.equipment.boots {
                let title = format!(
                    "{} [{}]",
                    boots_name(catalog, item.id, lang),
                    branch_tag_label(item.branch, lang)
                );
                shop_item_row(
                    sec,
                    GearIconKind::Boots,
                    &title,
                    boots_description(catalog, item.id, lang),
                    parse_theme_color_or(&item.accent_color, UiPalette::ACCENT_GOLD),
                    save.unlocked_boots.contains(&item.id),
                    save.boots_id == Some(item.id),
                    format_buy_honey(item.cost, lang),
                    save.honey >= item.cost,
                    UiAction::BuyOrEquipBoots(item.id),
                    lang,
                );
            }
        },
    );

    shop_section(
        parent,
        pick(lang, "Пояса (Цветовые ветки)", "Belts (Color Branches)"),
        |sec| {
            for item in &catalog.equipment.belts {
                let title = format!(
                    "{} [{}]",
                    belt_name(catalog, item.id, lang),
                    branch_tag_label(item.branch, lang)
                );
                shop_item_row(
                    sec,
                    GearIconKind::Belt,
                    &title,
                    belt_description(catalog, item.id, lang),
                    parse_theme_color_or(&item.accent_color, UiPalette::ACCENT_GOLD),
                    save.unlocked_belts.contains(&item.id),
                    save.belt_id == Some(item.id),
                    format_buy_honey(item.cost, lang),
                    save.honey >= item.cost,
                    UiAction::BuyOrEquipBelt(item.id),
                    lang,
                );
            }
        },
    );

    let unlocked_guards = save.unlocked_guards.as_deref().unwrap_or(&[]);
    let (left_guard_id, right_guard_id) = resolve_equipped_guards(catalog, save);

    shop_section(
        parent,
        pick(lang, "Левые наплечники (Левый слот)", "Left Shoulder Guards (Left Slot)"),
        |sec| {
            for item in catalog
                .equipment
                .guards
                .iter()
                .filter(|g| g.slot == GuardSlotSide::Left)
            {
                let title = format!(
                    "{} [{}]",
                    guard_name(catalog, item.id, lang),
                    branch_tag_label(item.branch, lang)
                );
                shop_item_row(
                    sec,
                    GearIconKind::Guard,
                    &title,
                    guard_description(catalog, item.id, lang),
                    parse_theme_color_or(&item.accent_color, UiPalette::ACCENT_BLUE),
                    unlocked_guards.contains(&item.id),
                    left_guard_id == Some(item.id),
                    format_buy_honey(item.cost, lang),
                    save.honey >= item.cost,
                    UiAction::BuyOrEquipGuard(item.id),
                    lang,
                );
            }
        },
    );

    shop_section(
        parent,
        pick(lang, "Правые наплечники (Правый слот)", "Right Shoulder Guards (Right Slot)"),
        |sec| {
            for item in catalog
                .equipment
                .guards
                .iter()
                .filter(|g| g.slot == GuardSlotSide::Right)
            {
                let title = format!(
                    "{} [{}]",
                    guard_name(catalog, item.id, lang),
                    branch_tag_label(item.branch, lang)
                );
                shop_item_row(
                    sec,
                    GearIconKind::Guard,
                    &title,
                    guard_description(catalog, item.id, lang),
                    parse_theme_color_or(&item.accent_color, UiPalette::ACCENT_RED),
                    unlocked_guards.contains(&item.id),
                    right_guard_id == Some(item.id),
                    format_buy_honey(item.cost, lang),
                    save.honey >= item.cost,
                    UiAction::BuyOrEquipGuard(item.id),
                    lang,
                );
            }
        },
    );
}

fn spawn_boosts_subtab(
    parent: &mut ChildSpawnerCommands,
    catalog: &GameCatalog,
    save: &GameSaveState,
    lang: AppLanguage,
) {
    let d = THEME.ui_design;
    shop_section(
        parent,
        pick(
            lang,
            "Расходники за билеты (Фрукты полей и Жала)",
            "Ticket Consumables (Field Fruits & Stingers)",
        ),
        |sec| {
            for def in &catalog.equipment.hotbar_items {
                let Some(cost) = def.ticket_cost else {
                    continue;
                };
                let cid = match def.id {
                    roymed_core::types::HotbarItemId::Strawberry => Some(ConsumableItemId::Strawberry),
                    roymed_core::types::HotbarItemId::Blueberry => Some(ConsumableItemId::Blueberry),
                    roymed_core::types::HotbarItemId::Pineapple => Some(ConsumableItemId::Pineapple),
                    roymed_core::types::HotbarItemId::SunflowerSeed => {
                        Some(ConsumableItemId::SunflowerSeed)
                    }
                    roymed_core::types::HotbarItemId::Stinger => Some(ConsumableItemId::Stinger),
                    _ => None,
                };
                let Some(cid) = cid else {
                    continue;
                };
                let owned = get_item_count(catalog, save, ItemId::from(cid));
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(d.space_2)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(d.space_2),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::PANEL_SUBTLE),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|row| {
                    let iid = ItemId::from(cid);
                    let item_col = catalog
                        .equipment
                        .unified_item_defs
                        .get(&iid)
                        .map(|u| parse_theme_color_or(&u.color, UiPalette::ACCENT_GOLD))
                        .unwrap_or(UiPalette::ACCENT_GOLD);
                    row.spawn(Node {
                        column_gap: Val::Px(d.space_2),
                        align_items: AlignItems::Center,
                        max_width: Val::Px(460.0),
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
                                border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                            BorderColor::all(item_col),
                        ))
                        .with_children(|icon_frame| {
                            spawn_resource_pip_icon(icon_frame, 22.0, iid, item_col);
                        });
                        spawn_label(
                            left,
                            format!(
                                "{} ({}: {owned}) — {}",
                                hotbar_item_name(catalog, def.id, lang),
                                pick(lang, "В наличии", "Owned"),
                                hotbar_item_description(catalog, def.id, lang)
                            ),
                            d.font_sm,
                            UiPalette::TEXT,
                        );
                    });
                    row.spawn(Node {
                        column_gap: Val::Px(d.space_2),
                        ..default()
                    })
                    .with_children(|btns| {
                        let t_unit = pick(lang, "Б", "T");
                        spawn_action_button(
                            btns,
                            UiAction::BuyTicketConsumable(cid, 1),
                            format!("x1 ({} {t_unit})", format_num_ui(cost, lang)),
                            if save.tickets >= cost {
                                BtnVariant::Buy
                            } else {
                                BtnVariant::Disabled
                            },
                            d.font_sm,
                            10.0,
                            6.0,
                        );
                        spawn_action_button(
                            btns,
                            UiAction::BuyTicketConsumable(cid, 5),
                            format!("x5 ({} {t_unit})", format_num_ui(cost * 5.0, lang)),
                            if save.tickets >= cost * 5.0 {
                                BtnVariant::Info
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

    shop_section(
        parent,
        pick(
            lang,
            "Особая лавка (Желе, Ягоды, Бустеры)",
            "Special Shop (Jelly, Berries, Boosters)",
        ),
        |sec| {
            for item in &catalog.events.special_shop_items {
                let owned = get_item_count(catalog, save, item.id);
                let honey_cost = item.honey_cost.unwrap_or(0.0);
                let ticket_cost = item.ticket_cost.unwrap_or(0.0);
                let can_buy = save.honey >= honey_cost && save.tickets >= ticket_cost;
                let price_txt = if ticket_cost > 0.0 {
                    format_buy_tickets(ticket_cost, lang)
                } else {
                    format_buy_honey(honey_cost, lang)
                };
                sec.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(d.space_2)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(d.space_2),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                        ..default()
                    },
                    BackgroundColor(UiPalette::PANEL_SUBTLE),
                    BorderColor::all(UiPalette::BORDER_WOOD),
                ))
                .with_children(|row| {
                    let item_col = parse_theme_color_or(&item.color, UiPalette::ACCENT_GOLD);
                    row.spawn(Node {
                        column_gap: Val::Px(d.space_2),
                        align_items: AlignItems::Center,
                        max_width: Val::Px(480.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Node {
                                width: Val::Px(34.0),
                                height: Val::Px(34.0),
                                flex_shrink: 0.0,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(d.radius_sm)),
                                ..default()
                            },
                            BackgroundColor(UiPalette::PANEL_HEADER),
                            BorderColor::all(item_col),
                        ))
                        .with_children(|icon_frame| {
                            spawn_resource_pip_icon(icon_frame, 24.0, item.id, item_col);
                        });
                        left.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(d.space_1),
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|info| {
                            spawn_label(
                                info,
                                format!(
                                    "{} ({}: {owned})",
                                    item_name(catalog, item.id, lang),
                                    pick(lang, "В наличии", "Owned")
                                ),
                                d.font_body,
                                item_col,
                            );
                            spawn_label(
                                info,
                                special_shop_item_description(catalog, item.id, lang),
                                d.font_xs,
                                UiPalette::TEXT_MUTED,
                            );
                        });
                    });
                    spawn_action_button(
                        row,
                        UiAction::BuySpecialShopItem(item.id),
                        price_txt,
                        if can_buy {
                            BtnVariant::Buy
                        } else {
                            BtnVariant::Disabled
                        },
                        d.font_sm,
                        12.0,
                        6.0,
                    );
                });
            }
        },
    );
}
