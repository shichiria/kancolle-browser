//! Game UI event detection from click coordinates and screen state.
//!
//! Maps `(screen, click_x, click_y)` → semantic `UiEvent`.
//! The screen is identified separately (e.g., by header pixel matching);
//! this module handles the coordinate → event mapping.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ShipFilter {
    All,
    Battleship,
    Carrier,
    HeavyCruiser,
    LightCruiser,
    Destroyer,
    CoastDefense,
    Submarine,
    Auxiliary,
    Operation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ShipPageAction {
    First,
    Previous,
    Number(u32),
    Next,
    Last,
}

/// Known game screens.
// GetScreen intentionally ends with "Screen" — it names the in-game "GET画面".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[allow(dead_code, clippy::enum_variant_names)]
pub enum Screen {
    /// 起動画面 — "GAME START" before entering the port
    GameStart,
    /// 母港 — main hub with navigation buttons
    Homeport,
    /// 出撃メニュー — sortie/exercise/expedition mode selection
    SortieMenu,
    /// 演習 — opponent selection
    PracticeOpponentSelect,
    /// 海域選択 — area not yet classified
    SortieSelect,
    /// 海域選択 — 鎮守府海域 (area 1)
    SortieSelectChinjufu,
    /// 海域選択 — 南西諸島海域 (area 2)
    SortieSelectSouthwestIslands,
    /// 海域選択 — 北方海域 (area 3)
    SortieSelectNorthern,
    /// 海域選択 — 南西海域 (area 7)
    SortieSelectSouthwestern,
    /// 海域選択 — 西方海域 (area 4)
    SortieSelectWestern,
    /// 海域選択 — 南方海域 (area 5)
    SortieSelectSouthern,
    /// 海域選択 — 中部海域 (area 6)
    SortieSelectCentral,
    /// 海域選択 — 期間限定海域
    SortieSelectEvent,
    /// 基地航空隊 — event-map air-base organization/supply panel
    AirBaseSupply,
    /// 基地航空隊 — 第一基地航空隊
    AirBaseSupply1,
    /// 基地航空隊 — 第二基地航空隊
    AirBaseSupply2,
    /// 基地航空隊 — 第三基地航空隊
    AirBaseSupply3,
    /// 出撃中 — map advance and battle screens
    SortieInProgress,
    /// 出撃 - 艦隊選択
    SortieFleetSelect,
    /// 陣形選択
    FormationSelection,
    /// 夜戦選択
    NightBattlePrompt,
    /// 進撃・撤退
    AdvanceRetreat,
    /// 戦果報告
    BattleResult,
    /// 遠征選択 — expedition list with area tabs
    ExpeditionSelect,
    /// 遠征帰投通知
    ExpeditionReturn,
    /// 遠征結果・報酬
    ExpeditionResult,
    /// 編成 — fleet composition (6 ship slots)
    FleetComposition,
    /// 編成 - 編成展開
    FleetPresetDeployment,
    /// 編成 - 艦船選択 — ship selection list
    ShipSelection,
    /// 編成 - 変更確認 — ship change confirmation
    ShipChangeConfirm,
    /// 遠征 - 艦隊選択 — fleet selection sub-screen of ExpeditionSelect.
    /// Has its own fleet-tab strip at x≈565-745, y≈175-220.
    ExpeditionFleetSelect,
    /// 改装 — modernization / equipment / remodel screen.
    /// Shares the fleet-tab area with 編成 (x≈70-170, y≈120-140) but has a
    /// distinct ship-list / equipment layout.
    Remodel,
    /// 改装 - 装備展開
    RemodelEquipmentDeployment,
    /// 改装 - 装備記録
    RemodelEquipmentRecord,
    /// 改装 - 装備選択 — equipment candidate list
    RemodelEquipmentSelect,
    /// 改装 - 装備種別選択 — equipment-type drop-down
    RemodelEquipmentFilter,
    /// 改装 - 装備変更確認 — before/after equipment confirmation
    RemodelEquipmentConfirm,
    /// 改装 - 近代化改修
    RemodelModernization,
    /// 改装 - 近代化改修の素材艦選択
    RemodelModernizationMaterialSelect,
    /// 補給 — resupply screen
    Resupply,
    /// 入渠 - ドック選択 — repair dock selection
    RepairDockSelect,
    /// 入渠 - 艦船選択 — repair ship selection
    RepairShipSelect,
    /// 工廠 — factory main menu
    Factory,
    /// 工廠 - 開発 — equipment development
    FactoryDevelop,
    /// 任務 — quest list
    QuestList,
    /// 図鑑表示 — ship/equipment encyclopedia
    Encyclopedia,
    /// アイテム一覧 - 保有アイテム
    ItemListHeld,
    /// アイテム一覧 - 購入済みアイテム
    ItemListPurchased,
    /// アイテム一覧 - 拡張アイテム
    ItemListExpansion,
    /// アイテム屋 - レギュラーコーナー
    ItemShopRegular,
    /// アイテム屋 - 特選コーナー
    ItemShopSpecial,
    /// 模様替え — furniture placement and room preview
    FurnitureChange,
    /// 家具屋 — furniture category selection
    FurnitureShopCategory,
    /// 家具一覧 — purchasable furniture in one category
    FurnitureShopList,
    /// GET画面 — equipment/ship acquisition result
    GetScreen,
    /// 不明
    Unknown,
}

impl Screen {
    pub(crate) fn is_sortie_select(self) -> bool {
        matches!(
            self,
            Self::SortieSelect
                | Self::SortieSelectChinjufu
                | Self::SortieSelectSouthwestIslands
                | Self::SortieSelectNorthern
                | Self::SortieSelectSouthwestern
                | Self::SortieSelectWestern
                | Self::SortieSelectSouthern
                | Self::SortieSelectCentral
                | Self::SortieSelectEvent
        )
    }

    pub(crate) fn is_air_base_supply(self) -> bool {
        matches!(
            self,
            Self::AirBaseSupply
                | Self::AirBaseSupply1
                | Self::AirBaseSupply2
                | Self::AirBaseSupply3
        )
    }
}

/// Screen shown before the first game API request is sent.
pub const INITIAL_SCREEN: Screen = Screen::GameStart;

/// A semantic UI event derived from screen + click position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[allow(dead_code)]
pub enum UiEvent {
    /// Enter the port from the GAME START screen
    StartGame,
    /// Return to the homeport through the common top-left button
    ReturnHomeport,
    /// Navigate from homeport to another screen
    Navigate { target: String },
    /// Select sortie mode (出撃/演習/遠征)
    SelectMode { mode: String },
    /// Switch the sortie map-selection area
    SortieAreaSelect { area: String },
    /// Select one of the visible sortie map cards
    SortieMapSelect { slot: u32 },
    /// Open or close the Extra Operation page
    SortieExtraOperation { open: bool },
    /// Confirm the selected sortie map
    SortieMapDecide,
    /// Return from sortie fleet selection to map selection
    SortieFleetBack,
    /// Start a sortie with the selected fleet
    SortieStart,
    /// Advance a full-screen result/notice surface
    AdvanceScreen,
    /// Open the event-map air-base organization/supply panel
    OpenAirBaseSupply,
    /// Switch the selected base in the air-base organization/supply panel
    AirBaseSelect { base: u32 },
    /// Switch expedition area tab
    ExpeditionTab { area: String },
    /// Select an expedition from the list
    ExpeditionSelect { row: u32 },
    /// Start or recall expedition
    ExpeditionAction { action: String },
    /// Scroll the expedition list down
    ExpeditionScrollDown,
    /// Select fleet tab (1-4)
    FleetSelect { fleet: u32 },
    /// Open fleet preset deployment
    FleetPresetOpen,
    /// Select or apply a fleet preset row
    FleetPresetAction { action: String, row: u32 },
    /// Navigate inside fleet preset deployment
    FleetPresetNavigate { action: String },
    /// Select a ship in the remodel screen's left list
    RemodelShipSelect { row: u32 },
    /// Open one of the selected ship's equipment slots
    RemodelEquipmentSlot { slot: u32 },
    /// Open equipment preset deployment or recording
    RemodelPresetOpen { mode: String },
    /// Select or apply an equipment preset column
    RemodelPresetAction {
        mode: String,
        action: String,
        column: u32,
    },
    /// Close an equipment preset dialog
    RemodelPresetDone,
    /// Open the equipment-type filter
    RemodelEquipmentFilterOpen,
    /// Select an equipment type from the open filter
    RemodelEquipmentCategorySelect,
    /// Select equipment from the candidate list
    RemodelEquipmentSelect { row: u32 },
    /// Confirm an equipment change
    RemodelEquipmentChangeConfirm,
    /// Open a modernization material slot
    RemodelModernizationMaterialOpen { slot: u32 },
    /// Select a material ship from the list
    RemodelModernizationMaterialSelect { row: u32 },
    /// Cancel or execute modernization
    RemodelModernizationAction { action: String },
    /// Start changing a ship in a fleet slot
    FleetChangeStart { slot: u32 },
    /// View ship detail in a fleet slot
    ShipDetail { slot: u32 },
    /// Change ship type filter in ship selection
    ShipFilterChange { filter: ShipFilter },
    /// Select a ship from the list
    ShipSelect { row: u32 },
    /// Change sort order in ship list
    ShipSort,
    /// Navigate ship list page
    ShipListPage { action: ShipPageAction },
    /// Confirm ship change
    FleetChangeConfirm,
    /// Select fleet tab in resupply screen
    SupplyFleetSelect { fleet: u32 },
    /// Toggle all ships in resupply
    SupplySelectAll,
    /// Toggle ship selection in resupply
    SupplyShipToggle { row: u32 },
    /// Execute resupply
    SupplyExecute,
    /// Execute aircraft-only or whole-fleet resupply
    SupplyAuxiliaryAction { action: String },
    /// Select a repair dock
    RepairDockSelect { dock: u32 },
    /// Select a ship for repair
    RepairShipSelect { row: u32 },
    /// Use instant repair
    RepairInstant,
    /// Select factory mode (建造/解体/開発/廃棄)
    FactorySelect { mode: String },
    /// Start development
    DevelopStart,
    /// Use instant construction
    FactoryInstantBuild { dock: u32 },
    /// Select left-side quest period filter (全/遂行中/Daily/Weekly/Monthly/単/他/Others)
    QuestFilter { filter: String },
    /// Select top-row quest category filter (出撃/演習/遠征/編成/その他)
    QuestCategoryFilter { category: String },
    /// Select a quest
    QuestSelect { row: u32 },
    /// Switch held/purchased tabs in the item inventory
    ItemInventoryTab { tab: String },
    /// Open the expansion-items panel from held items
    ItemExpansionOpen,
    /// Select one of the item/furniture screens from the left menu
    ItemMenuSelect { target: String },
    /// Switch between the regular and special item-shop corners
    ItemShopCornerSwitch { corner: String },
    /// Switch the furniture category shown on the remodel-room screen
    FurnitureChangeCategory { category: String },
    /// Open the furniture shop from the remodel-room screen
    FurnitureChangeOpenShop,
    /// Return from the remodel-room screen to the port
    FurnitureChangeReturnHomeport,
    /// Select a furniture category
    FurnitureCategorySelect { category: String },
    /// Return from a furniture list to its category selector
    FurnitureListBack,
    /// Return from the item/furniture area to the port
    ItemReturnHomeport,
    /// Dismiss GET screen
    GetScreenDismiss,
    /// Click on left side menu
    SideMenuClick { target: String },
    /// Click on top menu bar
    TopMenuClick { target: String },
    /// Unrecognized click
    UnknownClick { x: i32, y: i32 },
}

/// A rectangular hit region on the game canvas.
struct HitRegion {
    x_min: i32,
    x_max: i32,
    y_min: i32,
    y_max: i32,
}

impl HitRegion {
    const fn new(x_min: i32, y_min: i32, x_max: i32, y_max: i32) -> Self {
        Self {
            x_min,
            x_max,
            y_min,
            y_max,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x_min && x <= self.x_max && y >= self.y_min && y <= self.y_max
    }
}

/// Detect a UI event from the current screen and click coordinates.
pub fn detect_event(screen: Screen, x: i32, y: i32) -> UiEvent {
    if !(0..=1200).contains(&x) || !(0..=720).contains(&y) {
        return UiEvent::UnknownClick { x, y };
    }

    if has_homeport_button(screen) && HitRegion::new(0, 0, 170, 180).contains(x, y) {
        return UiEvent::ReturnHomeport;
    }

    // Check common regions first. Item/furniture screens have a different
    // left-side menu, while the start screen has neither menu.
    if has_standard_side_menu(screen) {
        if let Some(event) = check_side_menu(x, y) {
            return event;
        }
    }
    if !matches!(
        screen,
        Screen::GameStart
            | Screen::SortieInProgress
            | Screen::FormationSelection
            | Screen::NightBattlePrompt
            | Screen::AdvanceRetreat
            | Screen::BattleResult
            | Screen::FurnitureChange
            | Screen::ExpeditionReturn
            | Screen::ExpeditionResult
    ) {
        if let Some(event) = check_top_menu(x, y) {
            return event;
        }
    }

    match screen {
        Screen::GameStart => detect_game_start(x, y),
        Screen::Homeport => detect_homeport(x, y),
        Screen::SortieMenu => detect_sortie_menu(x, y),
        Screen::PracticeOpponentSelect => UiEvent::UnknownClick { x, y },
        screen if screen.is_sortie_select() => detect_sortie_select(screen, x, y),
        screen if screen.is_air_base_supply() => detect_air_base_supply(x, y),
        Screen::SortieFleetSelect => detect_sortie_fleet_select(x, y),
        Screen::ExpeditionReturn | Screen::ExpeditionResult => UiEvent::AdvanceScreen,
        Screen::ExpeditionSelect => detect_expedition_select(x, y),
        Screen::FleetComposition => detect_fleet_composition(x, y),
        Screen::FleetPresetDeployment => detect_fleet_preset_deployment(x, y),
        Screen::ShipSelection => detect_ship_selection(x, y),
        Screen::ShipChangeConfirm => detect_ship_change_confirm(x, y),
        Screen::ExpeditionFleetSelect => detect_expedition_fleet_select(x, y),
        Screen::Remodel => detect_remodel(x, y),
        Screen::RemodelEquipmentDeployment => detect_remodel_preset(x, y, "展開"),
        Screen::RemodelEquipmentRecord => detect_remodel_preset(x, y, "記録"),
        Screen::RemodelEquipmentSelect => detect_remodel_equipment_select(x, y),
        Screen::RemodelEquipmentFilter => detect_remodel_equipment_filter(x, y),
        Screen::RemodelEquipmentConfirm => detect_remodel_equipment_confirm(x, y),
        Screen::RemodelModernization => detect_remodel_modernization(x, y),
        Screen::RemodelModernizationMaterialSelect => detect_remodel_modernization_material(x, y),
        Screen::Resupply => detect_resupply(x, y),
        Screen::RepairDockSelect => detect_repair_dock(x, y),
        Screen::Factory => detect_factory(x, y),
        Screen::FactoryDevelop => detect_factory_develop(x, y),
        Screen::QuestList => detect_quest_list(x, y),
        Screen::ItemListHeld => detect_item_list_held(x, y),
        Screen::ItemListPurchased => detect_item_list_purchased(x, y),
        Screen::ItemListExpansion => detect_item_list_expansion(x, y),
        Screen::ItemShopRegular => detect_item_shop_regular(x, y),
        Screen::ItemShopSpecial => detect_item_shop_special(x, y),
        Screen::FurnitureChange => detect_furniture_change(x, y),
        Screen::FurnitureShopCategory => detect_furniture_shop_category(x, y),
        Screen::FurnitureShopList => detect_furniture_shop_list(x, y),
        Screen::GetScreen => detect_get_screen(x, y),
        _ => UiEvent::UnknownClick { x, y },
    }
}

// ── Common regions ────────────────────────────────────────────────────

fn has_standard_side_menu(screen: Screen) -> bool {
    screen.is_sortie_select()
        || screen.is_air_base_supply()
        || matches!(
            screen,
            Screen::Homeport
                | Screen::PracticeOpponentSelect
                | Screen::ExpeditionSelect
                | Screen::ExpeditionFleetSelect
                | Screen::SortieFleetSelect
                | Screen::FleetComposition
                | Screen::FleetPresetDeployment
                | Screen::ShipSelection
                | Screen::ShipChangeConfirm
                | Screen::Remodel
                | Screen::RemodelEquipmentDeployment
                | Screen::RemodelEquipmentRecord
                | Screen::RemodelEquipmentSelect
                | Screen::RemodelEquipmentFilter
                | Screen::RemodelEquipmentConfirm
                | Screen::RemodelModernization
                | Screen::RemodelModernizationMaterialSelect
                | Screen::Resupply
                | Screen::RepairDockSelect
                | Screen::RepairShipSelect
                | Screen::Factory
                | Screen::FactoryDevelop
                | Screen::Unknown
        )
}

fn has_homeport_button(screen: Screen) -> bool {
    !matches!(
        screen,
        Screen::GameStart
            | Screen::Homeport
            | Screen::Unknown
            | Screen::AirBaseSupply
            | Screen::AirBaseSupply1
            | Screen::AirBaseSupply2
            | Screen::AirBaseSupply3
            | Screen::SortieInProgress
            | Screen::FormationSelection
            | Screen::NightBattlePrompt
            | Screen::AdvanceRetreat
            | Screen::BattleResult
            | Screen::FurnitureChange
            | Screen::GetScreen
            | Screen::ExpeditionReturn
            | Screen::ExpeditionResult
    )
}

fn check_side_menu(x: i32, y: i32) -> Option<UiEvent> {
    if x > 75 {
        return None;
    }
    // Calibrated from full 1200x720 samples captured on 2026-07-26.
    let target = if HitRegion::new(0, 180, 75, 274).contains(x, y) {
        "編成"
    } else if HitRegion::new(0, 275, 75, 359).contains(x, y) {
        "補給"
    } else if HitRegion::new(0, 360, 75, 444).contains(x, y) {
        "改装"
    } else if HitRegion::new(0, 445, 75, 529).contains(x, y) {
        "入渠"
    } else if HitRegion::new(0, 530, 75, 625).contains(x, y) {
        "工廠"
    } else {
        return None;
    };
    Some(UiEvent::SideMenuClick {
        target: target.to_string(),
    })
}

fn check_top_menu(x: i32, y: i32) -> Option<UiEvent> {
    if !(45..=100).contains(&y) {
        return None;
    }
    // Calibrated from the 1200x720 port header.
    let target = if (170..300).contains(&x) {
        "戦績表示"
    } else if (300..420).contains(&x) {
        "友軍艦隊"
    } else if (420..540).contains(&x) {
        "図鑑表示"
    } else if (540..660).contains(&x) {
        "アイテム"
    } else if (660..780).contains(&x) {
        "模様替え"
    } else if (780..900).contains(&x) {
        "任務"
    } else {
        return None;
    };
    Some(UiEvent::TopMenuClick {
        target: target.to_string(),
    })
}

// ── Screen-specific detectors ────────────────────────────────────────

fn detect_game_start(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(640, 540, 1190, 710).contains(x, y) {
        UiEvent::StartGame
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_homeport(x: i32, y: i32) -> UiEvent {
    // Full interactive ornaments, calibrated from a 1206x724 live snapshot
    // and normalized to the canonical 1200x720 canvas.
    let target = if HitRegion::new(225, 128, 365, 285).contains(x, y) {
        "編成"
    } else if HitRegion::new(42, 258, 195, 423).contains(x, y) {
        "補給"
    } else if HitRegion::new(402, 257, 545, 431).contains(x, y) {
        "改装"
    } else if HitRegion::new(91, 472, 267, 635).contains(x, y) {
        "入渠"
    } else if HitRegion::new(333, 470, 491, 638).contains(x, y) {
        "工廠"
    } else if HitRegion::new(170, 287, 418, 505).contains(x, y) {
        "出撃"
    } else {
        return UiEvent::UnknownClick { x, y };
    };
    UiEvent::Navigate {
        target: target.to_string(),
    }
}

fn detect_sortie_select(screen: Screen, x: i32, y: i32) -> UiEvent {
    // Bottom area tabs. These switches are client-side and do not issue an API,
    // so the click is the authoritative signal for the selected area.
    // Calibrated from the user's 2026-07-28 samples.
    if (630..=710).contains(&y) {
        let area = if (180..270).contains(&x) {
            Some("鎮守府海域")
        } else if (270..376).contains(&x) {
            Some("南西諸島海域")
        } else if (376..471).contains(&x) {
            Some("北方海域")
        } else if (471..566).contains(&x) {
            Some("南西海域")
        } else if (566..661).contains(&x) {
            Some("西方海域")
        } else if (661..756).contains(&x) {
            Some("南方海域")
        } else if (756..856).contains(&x) {
            Some("中部海域")
        } else if (1060..=1190).contains(&x) {
            Some("期間限定海域")
        } else {
            None
        };
        if let Some(area) = area {
            return UiEvent::SortieAreaSelect {
                area: area.to_string(),
            };
        }
    }

    // Map cards and Extra Operation controls are client-side and must be
    // tracked from their full visible bounds.
    if HitRegion::new(180, 170, 480, 355).contains(x, y) {
        return UiEvent::SortieMapSelect { slot: 1 };
    }
    if HitRegion::new(480, 170, 780, 355).contains(x, y) {
        return UiEvent::SortieMapSelect { slot: 2 };
    }
    if HitRegion::new(180, 355, 480, 540).contains(x, y) {
        return UiEvent::SortieMapSelect { slot: 3 };
    }
    if HitRegion::new(480, 355, 780, 540).contains(x, y) {
        return UiEvent::SortieMapSelect { slot: 4 };
    }
    if HitRegion::new(780, 275, 875, 470).contains(x, y) {
        return UiEvent::SortieExtraOperation { open: true };
    }
    if HitRegion::new(930, 620, 1180, 710).contains(x, y) {
        return UiEvent::SortieMapDecide;
    }

    // Event-map 「基地航空隊」 button at the lower left. This must be checked
    // after the area tabs because the old broad region overlapped area 7.
    if screen == Screen::SortieSelectEvent && HitRegion::new(200, 560, 500, 625).contains(x, y) {
        UiEvent::OpenAirBaseSupply
    // Normal areas with land bases show a compact organization button above
    // the map cards.
    } else if HitRegion::new(650, 140, 800, 200).contains(x, y) {
        UiEvent::OpenAirBaseSupply
    } else if HitRegion::new(790, 145, 920, 205).contains(x, y) {
        UiEvent::SelectMode {
            mode: "出撃".to_string(),
        }
    } else if HitRegion::new(920, 145, 1050, 205).contains(x, y) {
        UiEvent::SelectMode {
            mode: "演習".to_string(),
        }
    } else if HitRegion::new(1050, 145, 1180, 205).contains(x, y) {
        UiEvent::SelectMode {
            mode: "遠征".to_string(),
        }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_sortie_fleet_select(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(365, 400, 490, 570).contains(x, y) {
        return UiEvent::SortieFleetBack;
    }
    if (145..=205).contains(&y) {
        let fleet = if (505..555).contains(&x) {
            1
        } else if (555..610).contains(&x) {
            2
        } else if (610..660).contains(&x) {
            3
        } else if (660..=715).contains(&x) {
            4
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::FleetSelect { fleet };
    }
    if HitRegion::new(800, 640, 1105, 710).contains(x, y) {
        return UiEvent::SortieStart;
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_air_base_supply(x: i32, y: i32) -> UiEvent {
    // Tabs at the top of the right-side air-base panel.
    // Calibrated from 2026-07-28 samples: base 2=(1041,192), base 3=(1154,185).
    if !(155..=215).contains(&y) {
        return UiEvent::UnknownClick { x, y };
    }
    let base = if (870..980).contains(&x) {
        1
    } else if (980..1080).contains(&x) {
        2
    } else if (1080..=1190).contains(&x) {
        3
    } else {
        return UiEvent::UnknownClick { x, y };
    };
    UiEvent::AirBaseSelect { base }
}

fn detect_sortie_menu(x: i32, y: i32) -> UiEvent {
    // Three large panels on the 出撃選択 screen.
    if HitRegion::new(175, 170, 510, 550).contains(x, y) {
        UiEvent::SelectMode {
            mode: "出撃".to_string(),
        }
    } else if HitRegion::new(515, 170, 840, 550).contains(x, y) {
        UiEvent::SelectMode {
            mode: "演習".to_string(),
        }
    } else if HitRegion::new(850, 170, 1180, 550).contains(x, y) {
        UiEvent::SelectMode {
            mode: "遠征".to_string(),
        }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_expedition_select(x: i32, y: i32) -> UiEvent {
    // Right-panel buttons checked FIRST so they aren't shadowed by the
    // bottom area-tab branch (which spans y≥690 across narrow x).
    // 決定 (right-bottom) advances to ExpeditionFleetSelect via screen tracker.
    if (900..=1160).contains(&x) {
        if (200..=230).contains(&y) {
            return UiEvent::ExpeditionAction {
                action: "開始".to_string(),
            };
        }
        if (650..=720).contains(&y) {
            return UiEvent::ExpeditionAction {
                action: "決定".to_string(),
            };
        }
    }

    // Full visible area tabs from the native snapshot.
    if (625..=720).contains(&y) && x < 700 {
        let area = if (180..247).contains(&x) {
            "鎮守府海域"
        } else if (247..305).contains(&x) {
            "南西諸島海域"
        } else if (305..363).contains(&x) {
            "北方海域"
        } else if (363..423).contains(&x) {
            "南西海域"
        } else if (423..482).contains(&x) {
            "西方海域"
        } else if (482..541).contains(&x) {
            "南方海域"
        } else if (541..=602).contains(&x) {
            "中部海域"
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::ExpeditionTab {
            area: area.to_string(),
        };
    }

    if HitRegion::new(420, 610, 500, 660).contains(x, y) {
        return UiEvent::ExpeditionScrollDown;
    }

    // Only the visible mission-name segment is interactive in the reference UI.
    if (170..=390).contains(&x) && (248..=610).contains(&y) {
        let row = ((y - 248) / 45) as u32 + 1;
        return UiEvent::ExpeditionSelect { row: row.min(8) };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_expedition_fleet_select(x: i32, y: i32) -> UiEvent {
    // 第1艦隊 is visible but disabled for expeditions.
    if (145..=205).contains(&y) {
        if (555..610).contains(&x) {
            return UiEvent::FleetSelect { fleet: 2 };
        } else if (610..660).contains(&x) {
            return UiEvent::FleetSelect { fleet: 3 };
        } else if (660..=715).contains(&x) {
            return UiEvent::FleetSelect { fleet: 4 };
        }
    }
    if HitRegion::new(800, 640, 1050, 705).contains(x, y) {
        return UiEvent::ExpeditionAction {
            action: "遠征開始".to_string(),
        };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_fleet_composition(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(545, 145, 700, 205).contains(x, y) {
        return UiEvent::FleetPresetAction {
            action: "全解除".to_string(),
            row: 0,
        };
    }
    if HitRegion::new(55, 560, 160, 615).contains(x, y) {
        return UiEvent::FleetPresetOpen;
    }
    if (145..=205).contains(&y) {
        if (174..219).contains(&x) {
            return UiEvent::FleetSelect { fleet: 1 };
        } else if (219..263).contains(&x) {
            return UiEvent::FleetSelect { fleet: 2 };
        } else if (263..307).contains(&x) {
            return UiEvent::FleetSelect { fleet: 3 };
        } else if (307..=351).contains(&x) {
            return UiEvent::FleetSelect { fleet: 4 };
        }
    }

    let row = [(285, 350), (445, 515), (615, 690)]
        .iter()
        .position(|(min, max)| (*min..=*max).contains(&y));
    if let Some(row) = row {
        let (slot, detail, change) = if x <= 675 {
            (row as u32 * 2 + 1, 420..=550, 550..=675)
        } else {
            (row as u32 * 2 + 2, 935..=1065, 1065..=1190)
        };
        if change.contains(&x) {
            return UiEvent::FleetChangeStart { slot };
        }
        if detail.contains(&x) {
            return UiEvent::ShipDetail { slot };
        }
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_fleet_preset_deployment(x: i32, y: i32) -> UiEvent {
    let list_rows = [(245, 320), (320, 395), (395, 470), (470, 545), (545, 625)];
    let apply_rows = [(280, 320), (355, 395), (430, 470), (505, 545), (580, 625)];
    for (index, (min_y, max_y)) in apply_rows.iter().enumerate() {
        if HitRegion::new(415, *min_y, 475, *max_y).contains(x, y) {
            return UiEvent::FleetPresetAction {
                action: "展開".to_string(),
                row: index as u32 + 1,
            };
        }
    }
    for (index, (min_y, max_y)) in list_rows.iter().enumerate() {
        if HitRegion::new(165, *min_y, 415, *max_y).contains(x, y) {
            return UiEvent::FleetPresetAction {
                action: "選択".to_string(),
                row: index as u32 + 1,
            };
        }
    }
    if HitRegion::new(415, 635, 485, 715).contains(x, y) {
        UiEvent::FleetPresetNavigate {
            action: "次".to_string(),
        }
    } else if HitRegion::new(170, 635, 255, 695).contains(x, y) {
        UiEvent::FleetPresetNavigate {
            action: "戻る".to_string(),
        }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_ship_selection(x: i32, y: i32) -> UiEvent {
    if (130..=190).contains(&y) && (1120..=1200).contains(&x) {
        return UiEvent::ShipFilterChange {
            filter: ShipFilter::Operation,
        };
    }
    if (145..=190).contains(&y) && (560..1120).contains(&x) {
        let filter = match x {
            560..=599 => ShipFilter::All,
            600..=664 => ShipFilter::Battleship,
            665..=729 => ShipFilter::Carrier,
            730..=794 => ShipFilter::HeavyCruiser,
            795..=859 => ShipFilter::LightCruiser,
            860..=924 => ShipFilter::Destroyer,
            925..=989 => ShipFilter::CoastDefense,
            990..=1054 => ShipFilter::Submarine,
            1055..=1119 => ShipFilter::Auxiliary,
            _ => ShipFilter::Auxiliary,
        };
        return UiEvent::ShipFilterChange { filter };
    }
    if (190..=225).contains(&y) && (1120..=1200).contains(&x) {
        return UiEvent::ShipSort;
    }
    if (530..=1200).contains(&x) && (220..=650).contains(&y) {
        let row = ((y - 220) / 43) as u32 + 1;
        return UiEvent::ShipSelect { row: row.min(10) };
    }
    if (650..=720).contains(&y) && (620..=1120).contains(&x) {
        let action = match x {
            620..=679 => ShipPageAction::First,
            680..=739 => ShipPageAction::Previous,
            740..=794 => ShipPageAction::Number(0),
            795..=849 => ShipPageAction::Number(1),
            850..=904 => ShipPageAction::Number(2),
            905..=959 => ShipPageAction::Number(3),
            960..=1014 => ShipPageAction::Number(4),
            1015..=1069 => ShipPageAction::Next,
            _ => ShipPageAction::Last,
        };
        return UiEvent::ShipListPage { action };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_ship_change_confirm(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(955, 636, 1160, 710).contains(x, y) {
        return UiEvent::FleetChangeConfirm;
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_remodel(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(945, 105, 1060, 165).contains(x, y) {
        return UiEvent::RemodelPresetOpen {
            mode: "展開".to_string(),
        };
    }
    if HitRegion::new(1060, 105, 1200, 165).contains(x, y) {
        return UiEvent::RemodelPresetOpen {
            mode: "記録".to_string(),
        };
    }
    if HitRegion::new(835, 625, 1020, 710).contains(x, y) {
        return UiEvent::RemodelModernizationAction {
            action: "開く".to_string(),
        };
    }
    if (145..=220).contains(&y) {
        if (185..240).contains(&x) {
            return UiEvent::FleetSelect { fleet: 1 };
        } else if (240..295).contains(&x) {
            return UiEvent::FleetSelect { fleet: 2 };
        } else if (295..350).contains(&x) {
            return UiEvent::FleetSelect { fleet: 3 };
        } else if (350..405).contains(&x) {
            return UiEvent::FleetSelect { fleet: 4 };
        } else if (405..=465).contains(&x) {
            return UiEvent::FleetSelect { fleet: 5 };
        }
    }
    if (200..=455).contains(&x) && (218..=720).contains(&y) {
        let row = ((y - 218) / 80) as u32 + 1;
        return UiEvent::RemodelShipSelect { row: row.min(7) };
    }
    if (500..=835).contains(&x) && (235..=493).contains(&y) {
        let slot = ((y - 235) / 52) as u32 + 1;
        return UiEvent::RemodelEquipmentSlot { slot: slot.min(5) };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_remodel_preset(x: i32, y: i32, mode: &str) -> UiEvent {
    let list_x = [(125, 430), (450, 755), (775, 1080)];
    let action_x = [(125, 300), (450, 625), (775, 950)];
    for (index, (min_x, max_x)) in action_x.iter().enumerate() {
        if HitRegion::new(*min_x, 510, *max_x, 570).contains(x, y) {
            return UiEvent::RemodelPresetAction {
                mode: mode.to_string(),
                action: mode.to_string(),
                column: index as u32 + 1,
            };
        }
    }
    for (index, (min_x, max_x)) in list_x.iter().enumerate() {
        if HitRegion::new(*min_x, 145, *max_x, 510).contains(x, y) {
            return UiEvent::RemodelPresetAction {
                mode: mode.to_string(),
                action: "選択".to_string(),
                column: index as u32 + 1,
            };
        }
    }
    if HitRegion::new(1010, 45, 1110, 140).contains(x, y) {
        UiEvent::RemodelPresetDone
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_remodel_equipment_select(x: i32, y: i32) -> UiEvent {
    // Original TaskChoiceSlotItem BackArea: clicking the dark left detail
    // panel closes the picker. Do not retain the previous slot context.
    if (150..=495).contains(&x) && (145..=710).contains(&y) {
        return UiEvent::Navigate {
            target: "改装".to_string(),
        };
    }
    if ((1070..=1200).contains(&x) || (590..=910).contains(&x)) && (145..=190).contains(&y) {
        return UiEvent::RemodelEquipmentFilterOpen;
    }
    if (540..=1190).contains(&x) && (190..=640).contains(&y) {
        let row = ((y - 190) / 45) as u32 + 1;
        return UiEvent::RemodelEquipmentSelect { row: row.min(10) };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_remodel_equipment_filter(x: i32, y: i32) -> UiEvent {
    if (150..=495).contains(&x) && (145..=710).contains(&y) {
        return UiEvent::Navigate {
            target: "改装".to_string(),
        };
    }
    if (775..=855).contains(&x) && (180..=670).contains(&y) {
        UiEvent::RemodelEquipmentCategorySelect
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_remodel_equipment_confirm(x: i32, y: i32) -> UiEvent {
    if (150..=495).contains(&x) && (145..=710).contains(&y) {
        return UiEvent::Navigate {
            target: "改装".to_string(),
        };
    }
    if (980..=1175).contains(&x) && (625..=710).contains(&y) {
        UiEvent::RemodelEquipmentChangeConfirm
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_remodel_modernization(x: i32, y: i32) -> UiEvent {
    let material_rows = [(155, 250), (250, 340), (340, 430), (430, 520), (520, 610)];
    for (index, (min_y, max_y)) in material_rows.iter().enumerate() {
        if HitRegion::new(715, *min_y, 1190, *max_y).contains(x, y) {
            return UiEvent::RemodelModernizationMaterialOpen {
                slot: index as u32 + 1,
            };
        }
    }
    let action = if HitRegion::new(710, 630, 860, 710).contains(x, y) {
        Some("キャンセル")
    } else if HitRegion::new(860, 625, 1025, 710).contains(x, y) {
        Some("実行左")
    } else if HitRegion::new(1025, 625, 1195, 710).contains(x, y) {
        Some("実行右")
    } else {
        None
    };
    action.map_or(UiEvent::UnknownClick { x, y }, |action| {
        UiEvent::RemodelModernizationAction {
            action: action.to_string(),
        }
    })
}

fn detect_remodel_modernization_material(x: i32, y: i32) -> UiEvent {
    if (650..=1200).contains(&x) && (190..=640).contains(&y) {
        let row = ((y - 190) / 45) as u32 + 1;
        UiEvent::RemodelModernizationMaterialSelect { row: row.min(10) }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_resupply(x: i32, y: i32) -> UiEvent {
    if HitRegion::new(150, 145, 197, 212).contains(x, y) {
        return UiEvent::SupplySelectAll;
    }
    if (145..=212).contains(&y) {
        let fleet = if (198..250).contains(&x) {
            1
        } else if (250..296).contains(&x) {
            2
        } else if (296..342).contains(&x) {
            3
        } else if (342..=387).contains(&x) {
            4
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::SupplyFleetSelect { fleet };
    }

    if HitRegion::new(930, 635, 1200, 705).contains(x, y) {
        return UiEvent::SupplyExecute;
    }
    if HitRegion::new(925, 584, 1060, 636).contains(x, y) {
        return UiEvent::SupplyAuxiliaryAction {
            action: "艦載機補充".to_string(),
        };
    }
    if HitRegion::new(1061, 584, 1200, 636).contains(x, y) {
        return UiEvent::SupplyAuxiliaryAction {
            action: "艦隊全補給".to_string(),
        };
    }
    let rows = [
        (216, 288),
        (289, 365),
        (366, 442),
        (443, 519),
        (520, 596),
        (597, 675),
    ];
    if (200..=912).contains(&x) {
        if let Some(index) = rows
            .iter()
            .position(|(min, max)| (*min..=*max).contains(&y))
        {
            return UiEvent::SupplyShipToggle {
                row: index as u32 + 1,
            };
        }
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_repair_dock(x: i32, y: i32) -> UiEvent {
    // 4 docks (y≈130..690, ~140px each)
    if (100..=1100).contains(&x) && (130..=690).contains(&y) {
        let dock = ((y - 130) / 140) as u32 + 1;
        return UiEvent::RepairDockSelect { dock: dock.min(4) };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_factory(x: i32, y: i32) -> UiEvent {
    // Left menu
    if (100..=350).contains(&x) {
        let mode = if (130..=200).contains(&y) {
            "建造"
        } else if (210..=280).contains(&y) {
            "解体"
        } else if (290..=360).contains(&y) {
            "開発"
        } else if (370..=440).contains(&y) {
            "廃棄"
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::FactorySelect {
            mode: mode.to_string(),
        };
    }

    // Right panel - dock instant build buttons (x≈900-1100)
    if x >= 900 {
        let dock = if (130..=250).contains(&y) {
            1
        } else if (260..=380).contains(&y) {
            2
        } else if (390..=510).contains(&y) {
            3
        } else if (520..=640).contains(&y) {
            4
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::FactoryInstantBuild { dock };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_factory_develop(x: i32, y: i32) -> UiEvent {
    // "開発開始" button (bottom right)
    if x >= 1020 && y >= 620 {
        return UiEvent::DevelopStart;
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_quest_list(x: i32, y: i32) -> UiEvent {
    // Left filter buttons calibrated from user clicks (2026-05-05):
    //   全 y≈247, 遂行中 y≈282, Daily y≈330, Weekly y≈374,
    //   Monthly y≈412, 単 y≈455, 他 y≈497, Others y≈540 (estimated).
    // ~40-45px spacing per row.
    if (60..=160).contains(&x) {
        let filter = if (225..270).contains(&y) {
            "全"
        } else if (270..310).contains(&y) {
            "遂行中"
        } else if (310..355).contains(&y) {
            "Daily"
        } else if (355..395).contains(&y) {
            "Weekly"
        } else if (395..435).contains(&y) {
            "Monthly"
        } else if (435..475).contains(&y) {
            "単"
        } else if (475..520).contains(&y) {
            "他"
        } else if (520..565).contains(&y) {
            "Others"
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::QuestFilter {
            filter: filter.to_string(),
        };
    }

    // Top category filter row (y≈145-175) calibrated from user clicks 2026-05-05:
    //   出撃 ≈743, 演習 ≈807, 遠征 ≈947-955, 編成 ≈1022, その他 ≈1129-1130
    if (140..=180).contains(&y) {
        let category = if (700..780).contains(&x) {
            "出撃"
        } else if (780..880).contains(&x) {
            "演習"
        } else if (880..1000).contains(&x) {
            "遠征"
        } else if (1000..1080).contains(&x) {
            "編成"
        } else if (1080..1170).contains(&x) {
            "その他"
        } else {
            ""
        };
        if !category.is_empty() {
            return UiEvent::QuestCategoryFilter {
                category: category.to_string(),
            };
        }
    }

    if (200..=1100).contains(&x) && (180..=680).contains(&y) {
        let row = ((y - 180) / 83) as u32 + 1;
        return UiEvent::QuestSelect { row: row.min(6) };
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_item_side_menu(x: i32, y: i32) -> Option<UiEvent> {
    if !(0..=170).contains(&x) {
        return None;
    }
    if (190..=245).contains(&y) {
        Some(UiEvent::ItemMenuSelect {
            target: "アイテム一覧".to_string(),
        })
    } else if (250..=305).contains(&y) {
        Some(UiEvent::ItemMenuSelect {
            target: "アイテム屋".to_string(),
        })
    } else if (310..=370).contains(&y) {
        Some(UiEvent::ItemMenuSelect {
            target: "家具屋".to_string(),
        })
    } else if (640..=720).contains(&y) {
        Some(UiEvent::ItemReturnHomeport)
    } else {
        None
    }
}

fn detect_item_list_held(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    if (700..=900).contains(&x) && (190..=245).contains(&y) {
        return UiEvent::ItemExpansionOpen;
    }
    if (370..=550).contains(&x) && (140..=240).contains(&y) {
        return UiEvent::ItemInventoryTab {
            tab: "購入済みアイテム".to_string(),
        };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_item_list_purchased(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    if (180..=360).contains(&x) && (140..=240).contains(&y) {
        return UiEvent::ItemInventoryTab {
            tab: "保有アイテム".to_string(),
        };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_item_list_expansion(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    if (180..=360).contains(&x) && (140..=245).contains(&y) {
        return UiEvent::ItemInventoryTab {
            tab: "保有アイテム".to_string(),
        };
    }
    if (370..=550).contains(&x) && (140..=240).contains(&y) {
        return UiEvent::ItemInventoryTab {
            tab: "購入済みアイテム".to_string(),
        };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_item_shop_regular(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    // Bottom-right "特選コーナー" link. The character overlaps part of the
    // label, so use the empirically clickable right-side area.
    if (1000..=1200).contains(&x) && (640..=720).contains(&y) {
        UiEvent::ItemShopCornerSwitch {
            corner: "特選コーナー".to_string(),
        }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_item_shop_special(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    // Bottom-left "レギュラーコーナー" link.
    if (180..=500).contains(&x) && (640..=720).contains(&y) {
        UiEvent::ItemShopCornerSwitch {
            corner: "レギュラーコーナー".to_string(),
        }
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_furniture_change(x: i32, y: i32) -> UiEvent {
    // Category tabs on the left side of the full-screen room preview.
    if (0..=245).contains(&x) {
        let category = if (35..=95).contains(&y) {
            Some("壁紙")
        } else if (100..=155).contains(&y) {
            Some("床")
        } else if (160..=220).contains(&y) {
            Some("椅子+机")
        } else if (225..=285).contains(&y) {
            Some("窓枠+カーテン")
        } else if (290..=345).contains(&y) {
            Some("装飾")
        } else if (350..=410).contains(&y) {
            Some("家具+棚")
        } else {
            None
        };
        if let Some(category) = category {
            return UiEvent::FurnitureChangeCategory {
                category: category.to_string(),
            };
        }

        // Chibi furniture-shop button below the category tabs.
        if (470..=600).contains(&y) {
            return UiEvent::FurnitureChangeOpenShop;
        }

        // Large back button at the bottom-left.
        if (640..=720).contains(&y) {
            return UiEvent::FurnitureChangeReturnHomeport;
        }
    }

    UiEvent::UnknownClick { x, y }
}

fn detect_furniture_shop_category(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    if (200..=490).contains(&x) {
        let category = if (235..=300).contains(&y) {
            "壁紙"
        } else if (305..=370).contains(&y) {
            "床"
        } else if (375..=440).contains(&y) {
            "椅子+机"
        } else if (445..=510).contains(&y) {
            "窓枠+カーテン"
        } else if (515..=575).contains(&y) {
            "装飾"
        } else if (580..=650).contains(&y) {
            "家具+棚"
        } else {
            return UiEvent::UnknownClick { x, y };
        };
        return UiEvent::FurnitureCategorySelect {
            category: category.to_string(),
        };
    }
    UiEvent::UnknownClick { x, y }
}

fn detect_furniture_shop_list(x: i32, y: i32) -> UiEvent {
    if let Some(event) = detect_item_side_menu(x, y) {
        return event;
    }
    if (180..=500).contains(&x) && (640..=720).contains(&y) {
        UiEvent::FurnitureListBack
    } else {
        UiEvent::UnknownClick { x, y }
    }
}

fn detect_get_screen(x: i32, y: i32) -> UiEvent {
    // "帰" button (bottom right)
    if x >= 1100 && y >= 650 {
        return UiEvent::GetScreenDismiss;
    }
    UiEvent::UnknownClick { x, y }
}

#[cfg(test)]
mod tests;
