//! Bulk coordinates are transferred as packed Float64 arrays, never a giant
//! JSON string. Fetch the human-readable detail of a selected result on demand.
use crate::bridge;
use anyhow::{Context, Result};
use measurements::*;
use serde_json::{Value, json};
#[path = "../desktop/map/outcome.rs"]
mod outcome;
use outcome::Outcome;

fn angle(h: Option<Heading>) -> f64 {
    h.map_or(f64::NAN, |v| (-f64::from(v.north)).atan2(f64::from(v.east)))
}
pub fn layer(layer: &MapLayer, c: &Config) -> Result<Value> {
    let filters = c.filter_paths.as_ref().is_some_and(|v| !v.is_empty());
    let mut buffer = Vec::with_capacity(layer.points.len().min(8192) * 15);
    let square = c.task() == Mode::Area || (c.task() != Mode::Points && c.zone_mode != "segments");
    for chunk in layer.points.chunks(8192) {
        buffer.clear();
        for p in chunk {
            buffer.extend([
                p.east,
                p.north,
                angle(p.heading),
                Outcome::of(p.reading, filters, false) as u8 as f64,
                Outcome::of(p.reading, filters, true) as u8 as f64,
                p.cell.0 as f64,
                p.cell.1 as f64,
            ]);
            if square {
                for (e, n) in p.outline(c.zone_size_m) {
                    buffer.extend([e, n])
                }
            } else {
                buffer.extend([0.; 8]);
            }
        }
        bridge::points(&buffer);
    }
    Ok(json!({"square":square}))
}
pub fn detail(q: &Value, l: &MapLayer, s: &Summary) -> Result<Value> {
    let p = l
        .points
        .get(q["point"].as_u64().context("Vyberte bod.")? as usize)
        .context("Bod sa nenašiel.")?;
    Ok(
        json!({"cell":p.cell,"coordinates":p.coordinates(),"reading":p.reading,"detail":p.detail,
              "channels":l.channels.get(&p.cell),"intervals":s.segment_times.get(&p.cell.0)}),
    )
}
pub fn observations(q: &Value) -> Result<Value> {
    let input = MapInput {
        path: q["path"].as_str().context("Chýba meranie.")?.to_owned(),
        encoding: serde_json::from_value(q["encoding"].clone()).unwrap_or_default(),
        names: serde_json::from_value(q["names"].clone()).unwrap_or_default(),
        technology: serde_json::from_value(q["tech"].clone())?,
    };
    let data = read_observations(&input, &Default::default())?;
    for chunk in data.points.chunks(8192) {
        let mut buffer = Vec::with_capacity(chunk.len() * 12);
        for p in chunk {
            buffer.extend([
                p.east,
                p.north,
                angle(p.heading),
                p.time.map_or(f64::NAN, |v| v as f64),
                p.network
                    .map_or(f64::NAN, |(a, b)| a as f64 * 1000. + b as f64),
                p.row as f64,
                p.latitude,
                p.longitude,
                p.power.map_or(f64::NAN, f64::from),
                p.sinr.map_or(f64::NAN, f64::from),
                p.pci.map_or(f64::NAN, f64::from),
                p.frequency.unwrap_or(f64::NAN),
            ]);
        }
        bridge::points(&buffer);
    }
    Ok(
        json!({"tech":data.technology,"power":data.power_column,"frequency":data.frequency_column,
              "size":data.points.len(),"skipped":data.skipped_gps}),
    )
}
pub fn grid(q: &Value, cached: &mut Option<(String, String, ReferenceGrid)>) -> Result<Value> {
    let path = q["path"].as_str().context("Chýba mriežka.")?;
    let code = q["code"].as_str().unwrap_or_default();
    if cached
        .as_ref()
        .is_none_or(|(a, b, _)| a != path || b != code)
    {
        let grid = ReferenceGrid::read(path, code, &Default::default())?;
        *cached = Some((path.into(), code.into(), grid));
    }
    let (_, _, grid) = cached.as_ref().context("Chýba mriežka.")?;
    if let Some(point) = q.get("point") {
        return Ok(
            if let Some(p) = grid.at(serde_json::from_value(point.clone())?) {
                json!({"id":p.id,"code":grid.municipality(p),"center":p.center,"residents":p.residents,"outline":p.outline()})
            } else {
                Value::Null
            },
        );
    }
    if let Some(area) = q.get("area") {
        let [a, b] = serde_json::from_value(area.clone())?;
        let mut cells = Vec::new();
        grid.visit(a, b, |c| {
            cells.extend([c.id as f64, c.residents as f64]);
            for (x, y) in c.outline() {
                cells.extend([x, y])
            }
        });
        bridge::points(&cells)
    }
    Ok(json!({"corners":grid.corners(),"count":grid.count()}))
}
