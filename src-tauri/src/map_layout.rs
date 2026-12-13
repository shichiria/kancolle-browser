//! Sortie map layout built from the cached game resources.
//!
//! The game client draws a map from `{map}_info.json` (spots and their route
//! sprites) and one sprite sheet (`{map}_image.json` + `{map}_image.png`).
//! This module turns those files into a draw list so every view crops the one
//! sheet itself; the rule for each sprite follows the client's `MapView.addSpot`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// A rectangle inside the sprite sheet, in sheet pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub(crate) struct SheetRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// How a sprite rotates: the client turns lines about their top-left corner
/// and `route` sprites about their centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Pivot {
    Corner,
    Center,
}

/// One sprite placed on the 1200x720 map. `x`/`y` is its unrotated top-left.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct MapSprite {
    pub spot_no: i64,
    pub frame: SheetRect,
    pub x: f64,
    pub y: f64,
    /// Rotation in degrees.
    pub r: f64,
    pub pivot: Pivot,
    /// Lines appear when the fleet reaches the spot; the rest is always drawn.
    pub is_line: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct MapSpot {
    pub no: i64,
    pub x: f64,
    pub y: f64,
    /// Where the line to this spot starts; `None` for a starting spot.
    pub line_start: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct MapLayout {
    /// False while the game has not cached every file of the map yet. The
    /// spots are still listed once the info file alone is available.
    pub ready: bool,
    /// The whole sprite sheet as a data URI (filled in by the command).
    pub sheet: String,
    pub sheet_w: u32,
    pub sheet_h: u32,
    /// Full-size background layers, bottom first.
    pub layers: Vec<SheetRect>,
    pub sprites: Vec<MapSprite>,
    pub spots: Vec<MapSpot>,
    /// Frames the info file names but the sheet does not provide.
    pub missing: Vec<String>,
}

#[derive(Deserialize)]
struct InfoFile {
    #[serde(default)]
    bg: Vec<Value>,
    /// Parsed one by one so a single odd entry does not blank the map.
    #[serde(default)]
    spots: Vec<Value>,
}

#[derive(Deserialize)]
struct InfoSpot {
    no: i64,
    x: f64,
    y: f64,
    line: Option<InfoSprite>,
    route: Option<InfoSprite>,
}

#[derive(Deserialize)]
struct InfoSprite {
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    img: Option<String>,
    #[serde(default)]
    r: f64,
}

#[derive(Deserialize)]
struct AtlasFile {
    frames: HashMap<String, AtlasEntry>,
}

#[derive(Deserialize)]
struct AtlasEntry {
    frame: AtlasRect,
    #[serde(default)]
    rotated: bool,
}

#[derive(Deserialize)]
struct AtlasRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// `"1-5"` -> `("001", "05")`, the directory and file prefix of the map.
pub(crate) fn resource_key(map_display: &str) -> Option<(String, String)> {
    let (area, map) = map_display.split_once('-')?;
    let area: u32 = area.parse().ok()?;
    let map: u32 = map.parse().ok()?;
    if area == 0 || map == 0 || area > 999 || map > 99 {
        return None;
    }
    Some((format!("{area:03}"), format!("{map:02}")))
}

/// A PNG is usable only when it ends with the IEND chunk: the proxy writes
/// cache files in place, so a read can race a write and see a truncated file.
pub(crate) fn png_is_complete(bytes: &[u8]) -> bool {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    const IEND: [u8; 12] = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82];
    bytes.len() >= 33 + IEND.len() && bytes.starts_with(&SIGNATURE) && bytes.ends_with(&IEND)
}

/// Width and height from the IHDR chunk of a complete PNG.
pub(crate) fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !png_is_complete(bytes) || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

/// The spots alone, for a map whose sprite sheet is not cached yet.
pub(crate) fn spots_only(info_json: &str) -> Result<MapLayout, String> {
    let layout = build_layout("", "", info_json, r#"{"frames":{}}"#)?;
    Ok(MapLayout {
        ready: false,
        spots: layout.spots,
        ..MapLayout::default()
    })
}

/// Build the draw list. `sheet`, `sheet_w` and `sheet_h` are left empty.
pub(crate) fn build_layout(
    area: &str,
    map: &str,
    info_json: &str,
    atlas_json: &str,
) -> Result<MapLayout, String> {
    let info: InfoFile =
        serde_json::from_str(info_json).map_err(|e| format!("map info is not valid: {e}"))?;
    let atlas: AtlasFile =
        serde_json::from_str(atlas_json).map_err(|e| format!("map atlas is not valid: {e}"))?;
    let info_spots: Vec<InfoSpot> = info
        .spots
        .iter()
        .filter_map(|spot| serde_json::from_value(spot.clone()).ok())
        .collect();
    let prefix = format!("map{area}{map}_");
    let mut missing = Vec::new();
    let mut frame_of = |name: &str| -> Option<SheetRect> {
        let key = format!("{prefix}{name}");
        match atlas.frames.get(&key) {
            // A rotated frame cannot be cropped as an upright rectangle.
            Some(entry) if !entry.rotated && entry.frame.w > 0.0 && entry.frame.h > 0.0 => {
                Some(SheetRect {
                    x: entry.frame.x,
                    y: entry.frame.y,
                    w: entry.frame.w,
                    h: entry.frame.h,
                })
            }
            _ => {
                missing.push(key);
                None
            }
        }
    };

    let layers = info
        .bg
        .iter()
        .filter_map(|entry| match entry {
            Value::String(name) => Some(name.as_str()),
            Value::Object(object) => object.get("img").and_then(Value::as_str),
            _ => None,
        })
        .filter_map(&mut frame_of)
        .collect();

    let mut sprites = Vec::new();
    for spot in &info_spots {
        if let Some(route) = &spot.route {
            if let Some(frame) = route.img.as_deref().and_then(&mut frame_of) {
                sprites.push(MapSprite {
                    spot_no: spot.no,
                    frame,
                    x: spot.x + route.x,
                    y: spot.y + route.y,
                    r: route.r,
                    pivot: Pivot::Center,
                    is_line: false,
                });
            }
        }
        if let Some(line) = &spot.line {
            // The client falls back to the spot number, not to the position
            // of the spot among those that have a line.
            let name = match line.img.as_deref() {
                Some(img) if !img.is_empty() => img.to_string(),
                _ => format!("route_{}", spot.no),
            };
            if let Some(frame) = frame_of(&name) {
                sprites.push(MapSprite {
                    spot_no: spot.no,
                    frame,
                    x: spot.x + line.x,
                    y: spot.y + line.y,
                    r: line.r,
                    pivot: Pivot::Corner,
                    is_line: true,
                });
            }
        }
    }

    let spots = info_spots
        .iter()
        .map(|spot| MapSpot {
            no: spot.no,
            x: spot.x,
            y: spot.y,
            line_start: spot
                .line
                .as_ref()
                .map(|line| [spot.x + line.x, spot.y + line.y]),
        })
        .collect();

    Ok(MapLayout {
        ready: true,
        sheet: String::new(),
        sheet_w: 0,
        sheet_h: 0,
        layers,
        sprites,
        spots,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas(names: &[(&str, [f64; 4])]) -> String {
        let frames: serde_json::Map<String, Value> = names
            .iter()
            .map(|(name, [x, y, w, h])| {
                (
                    format!("map00105_{name}"),
                    serde_json::json!({"frame": {"x": x, "y": y, "w": w, "h": h}, "rotated": false}),
                )
            })
            .collect();
        serde_json::json!({ "frames": frames }).to_string()
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> SheetRect {
        SheetRect { x, y, w, h }
    }

    #[test]
    fn resource_key_pads_area_and_map() {
        assert_eq!(resource_key("1-5"), Some(("001".into(), "05".into())));
        assert_eq!(resource_key("61-3"), Some(("061".into(), "03".into())));
    }

    #[test]
    fn resource_key_rejects_anything_that_is_not_a_map() {
        for bad in [
            "", "1", "1-", "-5", "0-1", "1-0", "a-b", "1-5-2", "../1-5", "1000-1", "1-100",
        ] {
            assert_eq!(resource_key(bad), None, "{bad}");
        }
    }

    #[test]
    fn lines_use_the_named_image_or_the_spot_number() {
        // Shaped like 1-5: spot 2 names its image, the others fall back.
        let info = r#"{"bg":["map1-5","map1-5_point"],"spots":[
            {"no":0,"x":457,"y":435},
            {"no":1,"x":525,"y":216,"line":{"x":-59,"y":13}},
            {"no":2,"x":628,"y":450,"line":{"x":8,"y":-116,"img":"arrow1"}},
            {"no":3,"x":694,"y":318,"line":{"x":20,"y":-1}}]}"#;
        let atlas = atlas(&[
            ("map1-5", [0.0, 0.0, 1200.0, 720.0]),
            ("map1-5_point", [1205.0, 0.0, 1200.0, 720.0]),
            ("route_1", [0.0, 1007.0, 49.0, 165.0]),
            ("arrow1", [106.0, 1007.0, 51.0, 95.0]),
            ("route_3", [214.0, 725.0, 92.0, 19.0]),
        ]);
        let layout = build_layout("001", "05", info, &atlas).unwrap();

        assert!(layout.ready);
        assert_eq!(
            layout.layers,
            vec![
                rect(0.0, 0.0, 1200.0, 720.0),
                rect(1205.0, 0.0, 1200.0, 720.0)
            ]
        );
        let placed: Vec<_> = layout
            .sprites
            .iter()
            .map(|s| (s.spot_no, s.frame, s.x, s.y, s.is_line, s.pivot))
            .collect();
        assert_eq!(
            placed,
            vec![
                (
                    1,
                    rect(0.0, 1007.0, 49.0, 165.0),
                    466.0,
                    229.0,
                    true,
                    Pivot::Corner
                ),
                (
                    2,
                    rect(106.0, 1007.0, 51.0, 95.0),
                    636.0,
                    334.0,
                    true,
                    Pivot::Corner
                ),
                (
                    3,
                    rect(214.0, 725.0, 92.0, 19.0),
                    714.0,
                    317.0,
                    true,
                    Pivot::Corner
                ),
            ]
        );
        assert!(layout.missing.is_empty());
        assert_eq!(layout.spots.len(), 4);
        assert_eq!(layout.spots[0].line_start, None);
        assert_eq!(layout.spots[1].line_start, Some([466.0, 229.0]));
    }

    #[test]
    fn fallback_follows_the_spot_number_when_numbers_have_gaps() {
        // Spot 7 is the second spot with a line. Its sprite is route_7.
        let info = r#"{"bg":[],"spots":[
            {"no":1,"x":100,"y":100,"line":{"x":1,"y":2}},
            {"no":7,"x":300,"y":200,"line":{"x":-10,"y":5}}]}"#;
        let atlas = atlas(&[
            ("route_1", [0.0, 0.0, 10.0, 10.0]),
            ("route_2", [20.0, 0.0, 11.0, 11.0]),
            ("route_7", [40.0, 0.0, 12.0, 12.0]),
        ]);
        let layout = build_layout("001", "05", info, &atlas).unwrap();
        let frames: Vec<_> = layout
            .sprites
            .iter()
            .map(|s| (s.spot_no, s.frame))
            .collect();
        assert_eq!(
            frames,
            vec![
                (1, rect(0.0, 0.0, 10.0, 10.0)),
                (7, rect(40.0, 0.0, 12.0, 12.0))
            ]
        );
    }

    #[test]
    fn rotation_and_route_sprites_are_carried_over() {
        let info = r#"{"bg":[{"img":"map1-5","name":"x"}],"spots":[
            {"no":4,"x":500,"y":300,
             "route":{"x":-20,"y":-30,"img":"arrow2","r":90},
             "line":{"x":5,"y":6,"r":45}}]}"#;
        let atlas = atlas(&[
            ("map1-5", [0.0, 0.0, 1200.0, 720.0]),
            ("arrow2", [0.0, 880.0, 68.0, 122.0]),
            ("route_4", [0.0, 725.0, 209.0, 54.0]),
        ]);
        let layout = build_layout("001", "05", info, &atlas).unwrap();
        assert_eq!(layout.layers, vec![rect(0.0, 0.0, 1200.0, 720.0)]);
        assert_eq!(layout.sprites.len(), 2);
        let route = &layout.sprites[0];
        assert_eq!((route.x, route.y, route.r), (480.0, 270.0, 90.0));
        assert_eq!((route.pivot, route.is_line), (Pivot::Center, false));
        let line = &layout.sprites[1];
        assert_eq!((line.x, line.y, line.r), (505.0, 306.0, 45.0));
        assert_eq!((line.pivot, line.is_line), (Pivot::Corner, true));
    }

    #[test]
    fn frames_absent_from_the_sheet_are_reported_and_skipped() {
        let info = r#"{"bg":["map1-5","gone"],"spots":[
            {"no":1,"x":10,"y":10,"line":{"x":0,"y":0}},
            {"no":2,"x":20,"y":20,"line":{"x":0,"y":0,"img":""}}]}"#;
        let mut atlas: Value = serde_json::from_str(&atlas(&[
            ("map1-5", [0.0, 0.0, 1200.0, 720.0]),
            ("route_2", [0.0, 0.0, 5.0, 5.0]),
        ]))
        .unwrap();
        atlas["frames"]["map00105_route_2"]["rotated"] = Value::Bool(true);
        let layout = build_layout("001", "05", info, &atlas.to_string()).unwrap();
        assert_eq!(layout.layers.len(), 1);
        assert!(layout.sprites.is_empty());
        assert_eq!(
            layout.missing,
            vec!["map00105_gone", "map00105_route_1", "map00105_route_2"]
        );
        // The spots are still usable for drawing the visited cells.
        assert_eq!(layout.spots.len(), 2);
    }

    #[test]
    fn spots_only_is_not_ready_and_carries_no_sprites() {
        let info = r#"{"bg":["map1-5"],"spots":[
            {"no":0,"x":457,"y":435},
            {"no":1,"x":525,"y":216,"line":{"x":-59,"y":13}}]}"#;
        let layout = spots_only(info).unwrap();
        assert!(!layout.ready);
        assert!(layout.layers.is_empty() && layout.sprites.is_empty());
        assert!(layout.missing.is_empty());
        assert_eq!(layout.spots.len(), 2);
        assert_eq!(layout.spots[1].line_start, Some([466.0, 229.0]));
        assert!(spots_only("{").is_err());
    }

    #[test]
    fn a_spot_that_cannot_be_read_is_skipped_without_losing_the_others() {
        let info = r#"{"bg":[],"spots":[
            {"no":1,"x":10,"y":20},
            {"no":"two","x":30,"y":40},
            {"no":3,"y":40},
            {"no":4,"x":50,"y":60,"line":{"x":1,"y":1,"img":7}},
            {"no":5,"x":70,"y":80,"line":{"x":-5,"y":5}}]}"#;
        let layout = build_layout(
            "001",
            "05",
            info,
            &atlas(&[("route_5", [0.0, 0.0, 9.0, 9.0])]),
        )
        .unwrap();
        let numbers: Vec<_> = layout.spots.iter().map(|s| s.no).collect();
        assert_eq!(numbers, vec![1, 5]);
        assert_eq!(layout.sprites.len(), 1);
        assert_eq!(layout.sprites[0].spot_no, 5);
    }

    #[test]
    fn broken_files_are_errors() {
        let good_atlas = atlas(&[]);
        assert!(build_layout("001", "05", "{", &good_atlas).is_err());
        assert!(build_layout("001", "05", r#"{"spots":{"no":1}}"#, &good_atlas).is_err());
        assert!(build_layout("001", "05", r#"{"bg":[],"spots":[]}"#, "[]").is_err());
    }

    /// Private data: the 1-5 files the game cached on this machine.
    /// Set `KC_MAP_LAYOUT_DUMP` to a path to also write the layout as JSON.
    #[test]
    #[ignore]
    fn cached_1_5_resolves_every_line() {
        let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap())
            .join("com.eo.kancolle-browser/local/cache/kcs2/resources/map/001");
        let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
        let info = String::from_utf8(read("05_info.json")).unwrap();
        let atlas = String::from_utf8(read("05_image.json")).unwrap();
        let sheet = read("05_image.png");

        let layout = build_layout("001", "05", &info, &atlas).unwrap();
        assert_eq!(layout.missing, Vec::<String>::new());
        assert_eq!(layout.layers.len(), 2);
        // Every spot but the start has exactly one line.
        let with_line = layout
            .spots
            .iter()
            .filter(|s| s.line_start.is_some())
            .count();
        assert_eq!(with_line, layout.spots.len() - 1);
        assert_eq!(
            layout.sprites.iter().filter(|s| s.is_line).count(),
            with_line
        );
        let (sheet_w, sheet_h) = png_size(&sheet).unwrap();
        for frame in layout
            .layers
            .iter()
            .chain(layout.sprites.iter().map(|s| &s.frame))
        {
            assert!(frame.x + frame.w <= sheet_w as f64 && frame.y + frame.h <= sheet_h as f64);
        }

        if let Ok(path) = std::env::var("KC_MAP_LAYOUT_DUMP") {
            use base64::Engine;
            let full = MapLayout {
                sheet: format!(
                    "data:image/png;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(&sheet)
                ),
                sheet_w,
                sheet_h,
                ..layout
            };
            std::fs::write(path, serde_json::to_string(&full).unwrap()).unwrap();
        }
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bytes.extend_from_slice(&[0, 0, 0, 13]);
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
        bytes
    }

    #[test]
    fn png_size_reads_the_header_of_a_complete_file() {
        assert_eq!(png_size(&png(2405, 1280)), Some((2405, 1280)));
        assert_eq!(png_size(&png(0, 1280)), None);
    }

    #[test]
    fn a_png_cut_short_by_a_concurrent_write_is_not_complete() {
        let whole = png(2405, 1280);
        assert!(png_is_complete(&whole));
        for cut in [0, 8, 24, whole.len() - 12, whole.len() - 1] {
            assert!(!png_is_complete(&whole[..cut]), "cut at {cut}");
            assert_eq!(png_size(&whole[..cut]), None, "cut at {cut}");
        }
        let mut not_png = whole.clone();
        not_png[1] = b'X';
        assert!(!png_is_complete(&not_png));
    }
}
