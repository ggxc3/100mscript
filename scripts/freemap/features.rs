//! Translate Freemap cartographic tags at build time. Keep land, lines,
//! trail markings, landmarks and heights separate so they can be styled
//! independently under the measurement layer.
use super::{
    format::{
        Kind::{self, *},
        SIZE, TileId,
    },
    geometry::{clipped, encode, projected, simplify},
    mapsforge::{Rect, Tags},
    relief::Terrain,
};
use measurements::projection::{Point, forward};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Tiles {
    pub vectors: BTreeMap<TileId, Vec<u8>>,
    pub overview: super::overview::Overview,
}

fn zoom(kind: Kind) -> std::ops::RangeInclusive<usize> {
    match kind {
        City | Town | Border | Main | Motorway | Lake | River | Wood | Urban | Rail => 0..=2,
        Park | Meadow | Field | Industry | Village | Suburb | Road | Local | County | Peak
        | Protected => 1..=2,
        Building | Service | Footway | Tower | Spring | Halt | Landmark | Transit | Viewpoint
        | Church | Tree | Address | Parking | Power | Locality => 3..=3,
        Contour10 | Contour50 => 4..=4,
        _ => 2..=2,
    }
}

fn point(t: &Tags<'_>) -> Option<Kind> {
    match t.get("place") {
        "city" => return Some(City),
        "town" => return Some(Town),
        "village" => return Some(Village),
        "suburb" => return Some(Suburb),
        "hamlet" => return Some(District),
        "locality" | "island" => return Some(Locality),
        _ => {}
    }
    match t.get("natural") {
        "peak" => return Some(Peak),
        "saddle" => return Some(Saddle),
        "spring" | "hot_spring" => return Some(Spring),
        "tree" => return Some(Tree),
        "cave_entrance" => return Some(Landmark),
        _ => {}
    }
    if matches!(t.get("highway"), "bus_stop" | "motorway_junction")
        || matches!(t.get("railway"), "station" | "halt" | "tram_stop")
    {
        return Some(Transit);
    }
    if matches!(t.get("man_made"), "tower" | "mast") {
        return Some(Tower);
    }
    if t.get("tourism") == "viewpoint" {
        return Some(Viewpoint);
    }
    if t.get("amenity") == "place_of_worship" {
        return Some(Church);
    }
    if t.get("tourism") == "information" && !t.name.is_empty() {
        return Some(Halt);
    }
    if !t.name.is_empty()
        && t.all().iter().any(|(k, _)| {
            matches!(
                *k,
                "amenity" | "shop" | "historic" | "tourism" | "aeroway" | "leisure"
            )
        })
    {
        return Some(Landmark);
    }
    if !t.house.is_empty() {
        return Some(Address);
    }
    None
}

fn land(t: &Tags<'_>) -> Option<Kind> {
    if !t.get("building").is_empty() {
        return Some(Building);
    }
    if t.get("amenity") == "parking" {
        return Some(Parking);
    }
    if t.get("amenity") == "grave_yard" {
        return Some(Cemetery);
    }
    match t.get("natural") {
        "wood" | "scrub" => return Some(Wood),
        "water" => return Some(Lake),
        "wetland" => return Some(Wetland),
        "bare_rock" | "scree" | "beach" | "glacier" => return Some(Rock),
        "heath" | "fell" => return Some(Meadow),
        _ => {}
    }
    match t.get("leisure") {
        "park" | "garden" | "common" => return Some(Park),
        "pitch" | "playground" | "sports_centre" | "stadium" | "golf_course" => return Some(Sport),
        _ => {}
    }
    match t.get("landuse") {
        "forest" => Some(Wood),
        "farmland" | "farmyard" => Some(Field),
        "grass" | "meadow" | "village_green" | "recreation_ground" | "greenfield" => Some(Meadow),
        "vineyard" | "orchard" | "allotments" => Some(Orchard),
        "quarry" => Some(Rock),
        "cemetery" => Some(Cemetery),
        "reservoir" | "basin" => Some(Lake),
        "residential" => Some(Urban),
        "industrial" | "retail" | "commercial" | "construction" | "railway" | "military"
        | "brownfield" | "landfill" => Some(Industry),
        _ if t.get("waterway") == "riverbank" => Some(Lake),
        _ => None,
    }
}

fn road(t: &Tags<'_>) -> Option<Kind> {
    match t.get("highway").trim_end_matches("_link") {
        "motorway" | "trunk" => Some(Motorway),
        "primary" => Some(Main),
        "secondary" => Some(Road),
        "tertiary" => Some(Local),
        "residential" | "living_street" | "unclassified" | "road" => Some(Street),
        "service" | "construction" | "raceway" => Some(Service),
        "pedestrian" | "footway" | "steps" | "path" | "via_ferrata" | "bridleway" => Some(Footway),
        "cycleway" => Some(Cycleway),
        "track" => Some(Track),
        _ => None,
    }
}

fn line(t: &Tags<'_>) -> Option<Kind> {
    if let Some(kind) = road(t) {
        return Some(kind);
    }
    match t.get("railway") {
        "rail" | "light_rail" | "narrow_gauge" | "tram" | "preserved" | "funicular" => {
            return Some(Rail);
        }
        _ => {}
    }
    if !t.get("aerialway").is_empty() {
        return Some(SkiLift);
    }
    match t.get("waterway") {
        "river" | "canal" => return Some(River),
        "stream" | "ditch" | "drain" => return Some(Stream),
        _ => {}
    }
    if !t.get("power").is_empty() {
        return Some(Power);
    }
    if matches!(t.get("boundary"), "national_park" | "protected_area") {
        return Some(Protected);
    }
    if matches!(t.get("aeroway"), "runway" | "taxiway") {
        return Some(Street);
    }
    match t.get("admin_level") {
        "2" => Some(Border),
        "4" | "6" => Some(County),
        "8" | "9" | "10" => Some(Municipality),
        _ => None,
    }
}

fn label(tiles: &mut Tiles, kind: Kind, t: &Tags<'_>, at: Point) {
    let title = if matches!(kind, Peak | Saddle)
        && let Some(h) = t.elevation.filter(|h| *h > 0)
    {
        format!(
            "{} · {h} m",
            if !t.name.is_empty() {
                t.name
            } else if kind == Saddle {
                "Sedlo"
            } else {
                "Vrchol"
            }
        )
    } else if kind == Address {
        t.house.to_owned()
    } else {
        t.name.to_owned()
    };
    if title.is_empty()
        && !matches!(
            kind,
            Tree | Tower | Church | Viewpoint | Spring | Transit | Peak | Saddle
        )
    {
        return;
    }
    for z in zoom(kind) {
        let key = (
            z,
            (at.0 / SIZE[z]).floor() as i32,
            (at.1 / SIZE[z]).floor() as i32,
        );
        encode(
            kind,
            &title,
            key,
            &[at],
            false,
            tiles.vectors.entry(key).or_default(),
        );
    }
}

fn write(tiles: &mut Tiles, kind: Kind, name: &str, points: &[Point], area: bool) {
    let bbox = Rect::around(points);
    let span = bbox.span();
    for z in zoom(kind) {
        let size = SIZE[z];
        let tolerance = match z {
            0 if area => 45.,
            0 => 100.,
            1 => 14.,
            2 => match kind {
                Wood | Field | Meadow | Orchard => 3.5,
                Contour100 => 5.,
                Stream | Track | Municipality | Protected => 2.3,
                _ => 0.85,
            },
            3 if kind == Building => 0.14,
            3 => 0.6,
            _ => 5.0,
        };
        if (z == 0 && span < if area { 400. } else { 120. })
            || (z == 1 && area && span < 115.)
            || (z == 4 && span < 25.)
        {
            continue;
        }
        let path = simplify(points, tolerance);
        if path.len() < if area { 4 } else { 2 } {
            continue;
        }
        let title = if z > 1 || name.len() < 7 { name } else { "" };
        let ix = |v: f64| (v / size).floor() as i32;
        for x in ix(bbox.west)..=ix(bbox.east) {
            for y in ix(bbox.south)..=ix(bbox.north) {
                let key = (z, x, y);
                let west = f64::from(x) * size;
                let south = f64::from(y) * size;
                clipped(
                    Rect {
                        west,
                        east: west + size,
                        south,
                        north: south + size,
                    },
                    &path,
                    area,
                    |part| {
                        if z == 0 && area {
                            tiles.overview.add(kind, x, y, part);
                        } else {
                            encode(
                                kind,
                                title,
                                key,
                                part,
                                area,
                                tiles.vectors.entry(key).or_default(),
                            );
                        }
                    },
                );
            }
        }
    }
}

pub fn collect(
    tiles: &mut Tiles,
    heights: &mut Terrain,
    bounds: Rect,
    t: &Tags<'_>,
    pts: &[Point],
    hole: bool,
) {
    if pts.len() == 1 {
        if let Some(kind) = point(t) {
            label(tiles, kind, t, forward(pts[0]));
        }
        return;
    }
    if !t.get("contour_ext").is_empty()
        && let Some(h) = t.elevation
    {
        let kind = if h % 100 == 0 {
            Contour100
        } else if h % 50 == 0 {
            Contour50
        } else {
            Contour10
        };
        clipped(bounds, pts, false, |path| {
            let metric = projected(path, false, false);
            heights.contour(&metric, h);
            write(tiles, kind, &h.to_string(), &metric, false);
        });
        return;
    }
    let area = if pts.len() >= 4 && pts.first() == pts.last() {
        land(t)
    } else {
        None
    };
    let route = line(t);
    if area.is_none() && route.is_none() {
        return;
    }
    let kind = area.or(route).unwrap();
    let name = if matches!(kind, Motorway | Main | Road | Local | Rail) && !t.reference.is_empty() {
        t.reference
    } else {
        t.name
    };
    clipped(bounds, pts, area.is_some(), |path| {
        let metric = projected(path, hole, area.is_some());
        if area.is_some() {
            write(tiles, kind, "", &metric, true);
            if !hole {
                let center = Rect::around(&metric).center();
                if let Some(category) = point(t) {
                    label(tiles, category, t, center);
                } else if !name.is_empty() && kind != Building {
                    label(tiles, Locality, t, center);
                }
            }
        } else {
            write(tiles, kind, name, &metric, false);
            if matches!(
                kind,
                Local
                    | Street
                    | Road
                    | Main
                    | Motorway
                    | Rail
                    | Track
                    | Footway
                    | Service
                    | Cycleway
            ) {
                if t.get("tunnel") == "yes" {
                    write(tiles, Tunnel, "", &metric, false);
                }
                if t.get("bridge") == "yes" {
                    write(tiles, Bridge, "", &metric, false);
                }
                for &(tag, _) in t.all() {
                    let style = match tag {
                        "fmrelhikingredosmc" | "fmrelhikinglocalredosmc" => HikeRed,
                        "fmrelhikingblueosmc" | "fmrelhikinglocalblueosmc" => HikeBlue,
                        "fmrelhikinggreenosmc" | "fmrelhikinglocalgreenosmc" | "fmreleducation" => {
                            HikeGreen
                        }
                        "fmrelhikingyellowosmc" | "fmrelhikinglocalyellowosmc" => HikeYellow,
                        k if (k.starts_with("fmrelbicycle") || k.starts_with("fmrelmtb"))
                            && !k.ends_with("ref") =>
                        {
                            Bike
                        }
                        _ => continue,
                    };
                    write(tiles, style, "", &metric, false);
                }
            }
        }
    });
}
