use super::*;
#[test]
#[ignore = "requires local akashi-list HTML table oracle"]
fn offline_akashi_absolute_table_oracle() {
    #[derive(Deserialize)]
    struct Case {
        equipment: i32,
        ship: i32,
        items: Vec<(i32, i32)>,
        expected: HashMap<String, i32>,
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
    let pack: Pack =
        serde_json::from_slice(&std::fs::read(dir.join("equipment-bonus-templates.json")).unwrap())
            .unwrap();
    let cases: Vec<Case> = serde_json::from_slice(
        &std::fs::read(dir.join("equipment-bonus-akashi-oracle.json")).unwrap(),
    )
    .unwrap();
    assert!(cases.len() >= 5000);
    for case in &cases {
        assert!(pack
            .bonus_sources
            .as_ref()
            .unwrap()
            .akashi_covered
            .contains(&case.equipment));
        // The oracle covers the published table for this item, independent of
        // bonuses on the support radar itself and fallback tables for other IDs.
        let mut evaluator = Evaluator::new(&pack, case.ship);
        evaluator
            .rules
            .retain(|r| r.ids == [case.equipment] && r.types.is_empty());
        let mut found = evaluator.total(&case.items).unwrap();
        found.retain(|_, v| *v != 0);
        let expected = case
            .expected
            .iter()
            .filter(|(_, v)| **v != 0)
            .map(|(k, v)| (k.clone(), *v))
            .collect::<HashMap<_, _>>();
        assert_eq!(
            found, expected,
            "akashi {} ship {} items {:?}",
            case.equipment, case.ship, case.items
        );
    }
    eprintln!("PASS {} absolute akashi-list table cases", cases.len());
}
#[test]
#[ignore = "requires locally generated reference oracle"]
fn offline_bonus_reference_oracle() {
    #[derive(Deserialize)]
    struct Case {
        ship: i32,
        items: Vec<(i32, i32)>,
        expected: HashMap<String, i32>,
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
    let mut pack: Pack =
        serde_json::from_slice(&std::fs::read(dir.join("equipment-bonus-templates.json")).unwrap())
            .unwrap();
    pack.rules = serde_json::from_slice(
        &std::fs::read(dir.join("equipment-bonus-legacy-rules.json")).unwrap(),
    )
    .unwrap();
    let cases: Vec<Case> =
        serde_json::from_slice(&std::fs::read(dir.join("equipment-bonus-oracle.json")).unwrap())
            .unwrap();
    assert!(cases.len() > 5000);
    for (index, case) in cases.iter().enumerate() {
        assert_eq!(
            total_bonus(&pack, case.ship, &case.items).unwrap(),
            case.expected,
            "oracle case {index}: ship {} items {:?}",
            case.ship,
            case.items
        );
    }
    eprintln!("PASS {} reference implementation cases", cases.len());
}
fn fixture_game(pack: &Pack) -> GameStateInner {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
    let fixture: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("data.json")).unwrap()).unwrap();
    let mut game = GameStateInner::default();
    for value in fixture["snapshot"]["port"]["api_ship"].as_array().unwrap() {
        let id = value["api_id"].as_i64().unwrap() as i32;
        let master = value["api_ship_id"].as_i64().unwrap() as i32;
        game.profile.ships.insert(
            id,
            crate::api::models::ShipInfo {
                ship_id: master,
                name: pack
                    .ships
                    .iter()
                    .find(|s| s.id == master)
                    .unwrap()
                    .name
                    .clone(),
                stype: 2,
                sort_id: 1,
                lv: value["api_lv"].as_i64().unwrap() as i32,
                hp: 10,
                maxhp: 10,
                cond: 49,
                ndock_time: 0,
                fuel: 0,
                bull: 0,
                firepower: 0,
                torpedo: 0,
                aa: 0,
                armor: 0,
                asw: 0,
                evasion: 0,
                los: 0,
                luck: 0,
                locked: true,
                slot: value["api_slot"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap() as i32)
                    .collect(),
                slot_ex: value["api_slot_ex"].as_i64().unwrap_or(-1) as i32,
                slot_num: value["api_slotnum"].as_i64().unwrap() as i32,
                soku: 10,
                sally_area: 0,
            },
        );
    }
    for value in fixture["snapshot"]["require"]["api_slot_item"]
        .as_array()
        .unwrap()
    {
        let id = value["api_id"].as_i64().unwrap() as i32;
        game.profile.slotitems.insert(
            id,
            crate::api::models::PlayerSlotItem {
                item_id: id,
                slotitem_id: value["api_slotitem_id"].as_i64().unwrap() as i32,
                level: value["api_level"].as_i64().unwrap_or(0) as i32,
                alv: None,
                locked: true,
            },
        );
    }
    for e in &pack.equipment {
        game.master.slotitems.insert(
            e.id,
            crate::api::models::MasterSlotItemInfo {
                name: e.name.clone(),
                item_type: e.kind,
                icon_type: e.icon,
                firepower: 0,
                torpedo: 0,
                bombing: 0,
                aa: e.aa,
                asw: 0,
                los: e.los,
            },
        );
    }
    crate::equipment_selector::observe_api(
        &mut game,
        &Default::default(),
        "api_get_member/require_info",
        &serde_json::json!({"api_result":1,"api_data":fixture["snapshot"]["require"]}),
    );
    game
}

#[test]
#[ignore = "requires private original-client list oracle"]
fn offline_equipment_list_oracle() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
    let bytes = std::fs::read(dir.join("equipment-bonus-templates.json")).unwrap();
    let pack: Pack = serde_json::from_slice(&bytes).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let game = fixture_game(&pack);
    let cases = data["selector_oracle"].as_array().unwrap();
    assert!(cases.len() > 1000);
    for (index, case) in cases.iter().enumerate() {
        let selection = serde_json::from_value(case["selection"].clone()).unwrap();
        let actual = crate::equipment_selector::list(
            &game,
            &pack.selector,
            case["ship"].as_i64().unwrap() as i32,
            case["slot"].as_u64().unwrap() as usize,
            &selection,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&actual).unwrap(),
            case["ids"],
            "case {index}: ship {} slot {} selection {:?}",
            case["ship"],
            case["slot"],
            selection
        );
    }
    eprintln!(
        "PASS {} exact owned-instance lists from original client",
        cases.len()
    );
}

#[test]
#[ignore = "requires private offline equipment-picker captures and local references"]
fn offline_equipment_picker_frames() {
    use base64::Engine;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
    let pack: Pack =
        serde_json::from_slice(&std::fs::read(dir.join("equipment-bonus-templates.json")).unwrap())
            .unwrap();
    let game = fixture_game(&pack);
    let mut count = 0;
    let mut recognized_rows = 0;
    let mut star_count = 0;
    let mut controls = std::collections::HashSet::new();
    let mut empty_count = 0;
    let mut blocked_count = 0;
    let mut replay = vec![];
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy();
        if !name.starts_with("ui-") || !name.ends_with(".json") {
            continue;
        }
        let data: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let Some(frame) = data.get("equipmentFrame").filter(|f| !f.is_null()) else {
            continue;
        };
        let truth = &frame["truth"];
        if truth["selection"].is_null() || !truth["blocked"].is_boolean() {
            continue;
        } // schema-1 captures predate control-state truth
        let img = image::load_from_memory(
            &base64::engine::general_purpose::STANDARD
                .decode(frame["png"].as_str().unwrap().split_once(',').unwrap().1)
                .unwrap(),
        )
        .unwrap()
        .to_rgba8();
        if img.dimensions() != (1200, 720) {
            assert!(recognize(&img, &pack, &game, 0).is_none());
            continue;
        }
        let slot = truth["slot"].as_i64().unwrap();
        if slot < 0 {
            continue;
        }
        let start = Instant::now();
        let found = recognize(&img, &pack, &game, slot as usize);
        let recognition_time = start.elapsed();
        if truth["blocked"] == true {
            assert!(found.is_none(), "filter menu must hide stars: {name}");
            blocked_count += 1;
            continue;
        }
        controls.insert((
            truth["selection"]["mode"].as_i64().unwrap(),
            truth["selection"]["filter"].as_i64().unwrap(),
            truth["selection"]["detail"].as_i64().unwrap(),
        ));
        if truth["rows"].as_array().unwrap().is_empty() {
            assert!(
                found.is_none_or(|v| v.rows.is_empty() && v.stars.is_empty()),
                "empty list {name}"
            );
            empty_count += 1;
            continue;
        }
        if found.is_none() {
            for group in ["selection", "mode"] {
                let mut scores = pack
                    .templates
                    .iter()
                    .filter(|t| t.group == group)
                    .map(|t| {
                        let total: u64 = t
                            .samples
                            .iter()
                            .map(|s| {
                                let p = img.get_pixel(s[0] as u32, s[1] as u32);
                                (0..3)
                                    .map(|c| u64::from(u16::from(p[c]).abs_diff(s[2 + c])))
                                    .sum::<u64>()
                            })
                            .sum();
                        (t.value, total as f64 / (t.samples.len() * 3) as f64)
                    })
                    .collect::<Vec<_>>();
                scores.sort_by(|a, b| a.1.total_cmp(&b.1));
                eprintln!("{group} best {:?}", &scores[..scores.len().min(4)]);
            }
            for group in [
                "guard",
                "list-guard",
                "ship",
                "ship-level",
                "selection",
                "mode",
            ] {
                eprintln!("{name} {group} {:?}", classify(&img, &pack, group, 0));
            }
            eprintln!(
                "page {:?}",
                crate::ship_selector::read_numbered_page(&img, &pack.pages, 716, 658)
            );
        }
        let found = found
            .unwrap_or_else(|| panic!("No recognition: {name} {}x{}", img.width(), img.height()));
        assert_eq!(found.ship, truth["ship"].as_i64().unwrap() as i32);
        assert_eq!(
            serde_json::to_value(&found.selection).unwrap(),
            truth["selection"]
        );
        assert_eq!(
            found.rows.len(),
            truth["rows"].as_array().unwrap().len(),
            "row count {name}"
        );
        for (row, expected) in truth["rows"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                found.rows[row],
                expected["id"].as_i64().unwrap() as i32,
                "wrong instance at row {row} in {name}"
            );
            recognized_rows += 1;
        }
        for star in &found.stars {
            assert_eq!(
                star.equipment,
                truth["rows"][star.row]["master"].as_i64().unwrap() as i32
            );
            assert_eq!(
                star.instance,
                truth["rows"][star.row]["id"].as_i64().unwrap() as i32
            );
        }
        star_count += found.stars.len();
        replay.push(serde_json::json!({"file":name,"png":frame["png"],"ship":found.ship,"slot":slot,"stars":found.stars}));
        let mut dim = img.clone();
        for p in dim.pixels_mut() {
            for c in &mut p.0[..3] {
                *c /= 2;
            }
        }
        assert!(recognize(&dim, &pack, &game, slot as usize).is_none());
        eprintln!(
            "PASS {name}: ship {} stars {:?}, recognition {:?}, elapsed {:?}",
            found.ship,
            found.stars.iter().map(|s| s.row).collect::<Vec<_>>(),
            recognition_time,
            start.elapsed()
        );
        count += 1;
    }
    assert!(count >= 1, "need equipment picker captures");
    assert!(recognized_rows > 0, "need recognized rows");
    assert!(star_count > 0, "need a positive bonus frame");
    assert!(blocked_count > 0, "need a filter-menu rejection frame");
    assert_eq!(
        controls.len(),
        pack.selector.filters.len() * 2,
        "need captures of all filter/detail controls in both modes"
    );
    std::fs::write(
        dir.join("equipment-bonus-replay.json"),
        serde_json::to_vec(&replay).unwrap(),
    )
    .unwrap();
    eprintln!("PASS {count} nonempty frames, {empty_count} empty frames, {blocked_count} blocked frames, {} controls, {recognized_rows} exact rows, {star_count} bonus marks", controls.len());
}
