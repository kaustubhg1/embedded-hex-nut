wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use std::f64::consts::{FRAC_PI_3, TAU};

use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde::Deserialize;
use serde_json::{json, Value};

const GEOMETRY_TOLERANCE: f64 = 0.001;
const ROOF_OVERLAP: f64 = 0.04;
const WALL_SAMPLE_OFFSET: f64 = 0.2;
type Point = [f64; 3];
type PluginResult<T> = Result<T, PluginError>;

#[derive(Deserialize)]
struct Selection {
    #[serde(rename = "type")]
    kind: String,
    body: String,
    index: usize,
    point: Option<Point>,
}

#[derive(Deserialize)]
struct Edge {
    index: usize,
    start: Point,
    end: Point,
    mid: Point,
}

#[derive(Deserialize)]
struct Face {
    cylinder: Option<Cylinder>,
    area: f64,
}

#[derive(Deserialize)]
struct Cylinder {
    origin: Point,
    axis: Point,
    radius: f64,
}

struct Bore {
    entry: Point,
    inward: Point,
    width: f64,
    radius: f64,
}

struct Layout {
    across_flats: f64,
    depth: f64,
    top: f64,
    bottom_min: f64,
    chamfer: f64,
    inner_chamfer_angle: f64,
}

struct Pocket {
    body: String,
    bore: Bore,
    x: Point,
    y: Point,
    roof_run: f64,
    roof_overlap: f64,
    chamber_top: f64,
    chamber_bottom: f64,
}

struct EmbeddedHexNut;

impl Guest for EmbeddedHexNut {
    fn execute(entry: String, params: String) -> PluginResult<String> {
        if entry != "add-pockets" {
            return Err(invalid("entry", "Unknown command"));
        }
        let params: Value =
            serde_json::from_str(&params).map_err(|err| invalid("params", err.to_string()))?;
        Ok(add_pockets(&params)?.to_string())
    }
}

fn add_pockets(params: &Value) -> PluginResult<Value> {
    let selections: Vec<Selection> = serde_json::from_value(params["holes"].clone())
        .map_err(|_| invalid("holes", "Select circular hole rims in the model"))?;
    if !(1..=12).contains(&selections.len()) {
        return Err(invalid("holes", "Select between one and twelve hole rims"));
    }
    let layout = Layout {
        across_flats: length(params, "across_flats", 5.5, 0.5)?
            + length(params, "fit_clearance", 0.4, 0.0)?,
        depth: length(params, "nut_thickness", 2.3, 0.2)?
            + length(params, "axial_clearance", 0.2, 0.0)?,
        top: length(params, "top_clearance", 2.0, 0.2)?,
        bottom_min: length(params, "bottom_clearance", 2.0, 0.2)?,
        chamfer: length(params, "rim_chamfer", 0.25, 0.0)?,
        inner_chamfer_angle: inner_chamfer_angle(params)?,
    };
    if layout.chamfer > 0.0 && layout.chamfer + 0.1 >= layout.top.min(layout.bottom_min) {
        return Err(invalid(
            "rim_chamfer",
            "Leave at least 0.1 mm between the chamfer and the pocket walls",
        ));
    }

    let mut pockets: Vec<Pocket> = Vec::new();
    for selection in selections {
        let bore = resolve_bore(&selection)?;
        let exit = at_depth(&bore, bore.width);
        let duplicate = pockets.iter().find(|pocket| {
            pocket.body == selection.body
                && (distance(pocket.bore.entry, bore.entry) < GEOMETRY_TOLERANCE
                    || distance(pocket.bore.entry, exit) < GEOMETRY_TOLERANCE)
        });
        if let Some(existing) = duplicate {
            if distance(existing.bore.entry, exit) < GEOMETRY_TOLERANCE {
                return Err(invalid("holes", "Pick only one side of each hole"));
            }
            continue;
        }

        let pocket = arrange(selection.body, bore, &layout)?;
        for other in &pockets {
            // A conservative spacing guard for parallel pockets with intersecting depth ranges.
            if other.body != pocket.body
                || dot(other.bore.inward, pocket.bore.inward).abs() < 0.99999
            {
                continue;
            }
            let axis = other.bore.inward;
            let offset = subtract(pocket.bore.entry, other.bore.entry);
            let axial = dot(offset, axis);
            let direction = dot(pocket.bore.inward, axis);
            let start = axial + direction * layout.top;
            let end = axial + direction * pocket.chamber_bottom;
            let shared_depth = start.min(end) < other.chamber_bottom && start.max(end) > layout.top;
            let separation = magnitude(subtract(offset, scale(axis, axial)));
            if shared_depth
                && separation < 2.0 * (hex_radius(layout.across_flats) + WALL_SAMPLE_OFFSET)
            {
                return Err(invalid(
                    "holes",
                    "Selected pockets need more spacing between their centres",
                ));
            }
        }
        check_wall(&pocket, &layout)?;
        pockets.push(pocket);
    }

    let mut results = Vec::new();
    for pocket in &pockets {
        if craft::plugin::control::cancelled() {
            return Err(PluginError::Cancelled);
        }
        // Recheck after each preceding edit, including pockets on intersecting axes.
        check_wall(pocket, &layout)?;
        let before = volume(&pocket.body)?;
        build_pocket(pocket, &layout)?;
        let removed = before - volume(&pocket.body)?;
        if removed <= GEOMETRY_TOLERANCE {
            return Err(invalid(
                "holes",
                format!("No material was removed from {}", pocket.body),
            ));
        }
        results.push(json!({
            "body": pocket.body,
            "selected_rim": pocket.bore.entry,
            "hole_diameter_mm": 2.0 * pocket.bore.radius,
            "roof_start_depth_from_selected_rim_mm": pocket.chamber_top - pocket.roof_overlap,
            "wall_from_opposite_rim_mm": pocket.bore.width - pocket.chamber_bottom,
            "removed_mm3": removed
        }));
    }

    Ok(json!({
        "pockets": results.len(),
        "inner_chamfer_angle_deg": layout.inner_chamfer_angle,
        "pocket_across_flats_mm": layout.across_flats,
        "pocket_depth_mm": layout.depth,
        "holes": results
    }))
}

fn resolve_bore(selection: &Selection) -> PluginResult<Bore> {
    let unsupported = || {
        invalid(
            "holes",
            format!(
                "Edge {} on {} must be a full circular rim of a straight, unchamfered through-hole",
                selection.index, selection.body
            ),
        )
    };
    if selection.kind != "edge" {
        return Err(unsupported());
    }
    let mut reference = json!({"type": "edge", "body": selection.body, "index": selection.index});
    if let Some(point) = selection.point {
        reference["point"] = json!(point);
    }
    let measurement = run("inspect.measure", json!({"items": [reference]}))?;
    if measurement["items"][0]["round"] != "circle" {
        return Err(unsupported());
    }
    let edges: Vec<Edge> = geometry("model.edges", &selection.body, "edges")?;
    let faces: Vec<Face> = geometry("model.faces", &selection.body, "faces")?;
    let selected = edges
        .iter()
        .find(|edge| edge.index == selection.index)
        .ok_or_else(unsupported)?;

    for face in &faces {
        let Some(cylinder) = &face.cylinder else {
            continue;
        };
        let axis = unit(cylinder.axis);
        let Some(entry) = rim_center(selected, cylinder, axis) else {
            continue;
        };
        for opposite in edges.iter().filter(|edge| edge.index != selected.index) {
            let Some(exit) = rim_center(opposite, cylinder, axis) else {
                continue;
            };
            let width = distance(entry, exit);
            if width < GEOMETRY_TOLERANCE
                || (face.area - TAU * cylinder.radius * width).abs() > 0.01
            {
                continue;
            }
            let bore = Bore {
                entry,
                inward: unit(subtract(exit, entry)),
                width,
                radius: cylinder.radius,
            };
            // Edge display lengths depend on part size. Verify the opposite rim on the
            // analytic curve after the cheaper coaxial and cylindrical area checks.
            let opposite_measure = run(
                "inspect.measure",
                json!({
                    "items": [{"type": "edge", "body": selection.body, "index": opposite.index}]
                }),
            )?;
            if opposite_measure["items"][0]["round"] == "circle"
                && mouth_is_open(&selection.body, &bore)?
            {
                return Ok(bore);
            }
        }
    }

    Err(unsupported())
}

fn rim_center(edge: &Edge, cylinder: &Cylinder, axis: Point) -> Option<Point> {
    if distance(edge.start, edge.end) > GEOMETRY_TOLERANCE {
        return None;
    }
    let height = dot(subtract(edge.start, cylinder.origin), axis);
    let center = add(cylinder.origin, scale(axis, height));
    let radial = subtract(edge.mid, center);
    if dot(radial, axis).abs() > GEOMETRY_TOLERANCE
        || (distance(edge.start, center) - cylinder.radius).abs() > GEOMETRY_TOLERANCE
        || (magnitude(radial) - cylinder.radius).abs() > GEOMETRY_TOLERANCE
    {
        return None;
    }
    Some(center)
}

fn mouth_is_open(body: &str, bore: &Bore) -> PluginResult<bool> {
    let (x, y) = plane_axes(bore.inward);
    let mut points = Vec::new();
    for angle in [0.0, TAU / 4.0, TAU / 2.0, 3.0 * TAU / 4.0] {
        let radial = add(scale(x, angle.cos()), scale(y, angle.sin()));
        let offset = scale(radial, bore.radius + 0.06);
        for (outside, inside) in [(-0.06, 0.06), (bore.width + 0.06, bore.width - 0.06)] {
            points.push(add(at_depth(bore, outside), offset));
            points.push(add(at_depth(bore, inside), offset));
        }
    }
    let classes = classify(body, &points)?;
    Ok(classes
        .chunks_exact(2)
        .all(|pair| pair[0] == "outside" && pair[1] == "inside"))
}

fn arrange(body: String, bore: Bore, layout: &Layout) -> PluginResult<Pocket> {
    let apothem = layout.across_flats * 0.5;
    if apothem <= bore.radius + 0.1 {
        return Err(invalid(
            "across_flats",
            format!("Pocket flats need to clear the bore in {body}"),
        ));
    }
    // The input angle is measured from the chamber floor. End the taper once
    // the remaining hex fits within the original circular bore.
    let rise_per_mm = layout.inner_chamfer_angle.to_radians().tan();
    let radial_offset = apothem - bore.radius * (FRAC_PI_3 / 2.0).cos() + 0.02;
    let roof_run = radial_offset * rise_per_mm;
    let roof_overlap = ROOF_OVERLAP * rise_per_mm;
    let chamber_top = layout.top + roof_run;
    let chamber_bottom = chamber_top + layout.depth;
    let required = chamber_bottom + layout.bottom_min;
    if required > bore.width + GEOMETRY_TOLERANCE {
        return Err(invalid(
            "bottom_clearance",
            format!(
                "{body} has {:.2} mm along this hole. These settings need {:.2} mm.",
                bore.width, required
            ),
        ));
    }
    let (x, y) = plane_axes(scale(bore.inward, -1.0));
    Ok(Pocket {
        body,
        bore,
        x,
        y,
        roof_run,
        roof_overlap,
        chamber_top,
        chamber_bottom,
    })
}

fn check_wall(pocket: &Pocket, layout: &Layout) -> PluginResult<()> {
    let mut points = Vec::new();
    let radius = hex_radius(layout.across_flats);
    for (depth, boundary) in [
        (layout.top, pocket.bore.radius),
        (
            layout.top + pocket.roof_run / 2.0,
            (radius + pocket.bore.radius) / 2.0,
        ),
        (pocket.chamber_top, radius),
        ((pocket.chamber_top + pocket.chamber_bottom) / 2.0, radius),
        (pocket.chamber_bottom, radius),
    ] {
        for index in 0..12 {
            let angle = index as f64 * TAU / 12.0;
            let radial = add(scale(pocket.x, angle.cos()), scale(pocket.y, angle.sin()));
            let contour = if index % 2 == 0 {
                boundary
            } else {
                (boundary * (FRAC_PI_3 / 2.0).cos()).max(pocket.bore.radius)
            };
            points.push(add(
                at_depth(&pocket.bore, depth),
                scale(radial, contour + WALL_SAMPLE_OFFSET),
            ));
        }
    }

    if layout.chamfer > 0.0 {
        for index in 0..8 {
            let angle = index as f64 * TAU / 8.0;
            let radial = add(scale(pocket.x, angle.cos()), scale(pocket.y, angle.sin()));
            let offset = scale(
                radial,
                pocket.bore.radius + layout.chamfer + WALL_SAMPLE_OFFSET,
            );
            points.push(add(at_depth(&pocket.bore, 0.06), offset));
            points.push(add(
                at_depth(&pocket.bore, pocket.bore.width - 0.06),
                offset,
            ));
        }
    }

    if classify(&pocket.body, &points)?
        .iter()
        .any(|class| class != "inside")
    {
        return Err(invalid(
            "holes",
            format!(
                "The pocket or rim chamfer is too near another opening or the outside of {}",
                pocket.body
            ),
        ));
    }
    Ok(())
}

fn build_pocket(pocket: &Pocket, layout: &Layout) -> PluginResult<()> {
    cut_hex(pocket, layout, pocket.chamber_bottom, layout.depth, false)?;
    cut_hex(
        pocket,
        layout,
        pocket.chamber_top + pocket.roof_overlap,
        pocket.roof_run + pocket.roof_overlap,
        true,
    )?;

    if layout.chamfer > 0.0 {
        let bore = &pocket.bore;
        let overlap = 0.025;
        for (depth, axis) in [
            (-overlap, bore.inward),
            (bore.width + overlap, scale(bore.inward, -1.0)),
        ] {
            run(
                "solid.cone",
                json!({
                    "name": "Embedded hex nut rim chamfer",
                    "base": at_depth(bore, depth),
                    "axis": axis,
                    "diameter": 2.0 * (bore.radius + layout.chamfer + overlap),
                    "top_diameter": 2.0 * (bore.radius - overlap),
                    "height": layout.chamfer + 2.0 * overlap,
                    "operation": "cut",
                    "targets": [pocket.body]
                }),
            )?;
        }
    }

    Ok(())
}

fn cut_hex(
    pocket: &Pocket,
    layout: &Layout,
    start: f64,
    distance: f64,
    roof: bool,
) -> PluginResult<()> {
    let label = if roof {
        "Embedded hex nut inner chamfer"
    } else {
        "Embedded hex nut chamber"
    };
    let [x, y, z] = pocket.bore.entry;
    let label = format!("{label} [{x:.3}, {y:.3}, {z:.3}]");
    run(
        "sketch.create",
        json!({
            "name": format!("{label} profile"),
            "plane": { "origin": at_depth(&pocket.bore, start), "x_dir": pocket.x, "y_dir": pocket.y }
        }),
    )?;
    let radius = hex_radius(layout.across_flats);
    let vertices: Vec<_> = (0..6)
        .map(|index| {
            let angle = index as f64 * FRAC_PI_3;
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect();
    let lines = run(
        "sketch.line",
        json!({ "points": vertices, "closed": true, "infer": false }),
    )?;
    run(
        "sketch.constraint.fix",
        json!({ "entities": lines["curves"], "fixed": true }),
    )?;
    run("sketch.finish", json!({}))?;

    let mut cut = json!({ "name": label, "distance": distance, "operation": "cut", "targets": [pocket.body] });
    if roof {
        // SolidCraft specifies extrusion taper from the extrusion axis.
        cut["taper"] = json!(format!("{} deg", layout.inner_chamfer_angle - 90.0));
    }
    run("solid.extrude", cut)?;
    Ok(())
}

fn classify(body: &str, points: &[Point]) -> PluginResult<Vec<String>> {
    let reply = run(
        "inspect.classify_points",
        json!({ "body": body, "points": points }),
    )?;
    let classes = reply["results"]
        .as_array()
        .ok_or_else(|| invalid("holes", "The model did not return point classifications"))?;
    if classes.len() != points.len() {
        return Err(invalid(
            "holes",
            "The model returned incomplete point classifications",
        ));
    }
    Ok(classes
        .iter()
        .map(|value| value["class"].as_str().unwrap_or("").to_owned())
        .collect())
}

fn volume(body: &str) -> PluginResult<f64> {
    let reply = run("inspect.measure", json!({ "bodies": [body] }))?;
    let selected = &reply["bodies"][0];
    if reply["body_count"].as_u64() != Some(1) || selected["closed"].as_bool() != Some(true) {
        return Err(invalid(
            "holes",
            format!("{body} must remain one closed solid"),
        ));
    }
    selected["volume_mm3"]
        .as_f64()
        .ok_or_else(|| invalid("holes", "The model did not return a solid volume"))
}

fn geometry<T: serde::de::DeserializeOwned>(
    command: &str,
    body: &str,
    key: &str,
) -> PluginResult<T> {
    let mut reply = run(command, json!({ "body": body }))?;
    serde_json::from_value(reply[key].take())
        .map_err(|err| invalid("holes", format!("Could not inspect {body}: {err}")))
}

fn run(command: &str, args: Value) -> PluginResult<Value> {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|err| invalid("model", format!("{command}: {err}")))
}

fn length(params: &Value, field: &str, default: f64, minimum: f64) -> PluginResult<f64> {
    let value = match params.get(field) {
        Some(value) => value
            .as_f64()
            .ok_or_else(|| invalid(field, "Enter a numeric millimetre value"))?,
        None => default,
    };
    if !value.is_finite() || value < minimum || value > 1000.0 {
        return Err(invalid(
            field,
            format!("Enter a value from {minimum} to 1000 mm"),
        ));
    }
    Ok(value)
}

fn inner_chamfer_angle(params: &Value) -> PluginResult<f64> {
    let Some(value) = params.get("inner_chamfer_angle") else {
        return Ok(45.0);
    };
    value
        .as_f64()
        .filter(|angle| (15.0..=75.0).contains(angle))
        .ok_or_else(|| {
            invalid(
                "inner_chamfer_angle",
                "Enter an angle from 15 to 75 degrees",
            )
        })
}

fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.into(),
    })
}

fn at_depth(bore: &Bore, depth: f64) -> Point {
    add(bore.entry, scale(bore.inward, depth))
}

fn hex_radius(across_flats: f64) -> f64 {
    across_flats / 3.0_f64.sqrt()
}

fn plane_axes(normal: Point) -> (Point, Point) {
    let reference = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let x = unit(subtract(reference, scale(normal, dot(reference, normal))));
    (x, cross(normal, x))
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a.iter().zip(b).map(|(left, right)| left * right).sum()
}

fn magnitude(point: Point) -> f64 {
    dot(point, point).sqrt()
}

fn distance(a: Point, b: Point) -> f64 {
    magnitude(subtract(a, b))
}

fn unit(point: Point) -> Point {
    scale(point, magnitude(point).recip())
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn subtract(a: Point, b: Point) -> Point {
    add(a, scale(b, -1.0))
}

fn scale(point: Point, factor: f64) -> Point {
    point.map(|component| component * factor)
}

export!(EmbeddedHexNut);
