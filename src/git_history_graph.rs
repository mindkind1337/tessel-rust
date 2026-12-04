//! Port of Tessel shared/gitHistoryGraph.js / Orca (MIT, Lovecast 2026).
//! Shared topology and SVG geometry, with the Compatibility painter below.
use eframe::egui;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, Serialize)]
pub enum Color {
    #[serde(rename = "git-graph-ref")]
    Current,
    #[serde(rename = "git-graph-remote-ref")]
    Remote,
    #[serde(rename = "git-graph-base-ref")]
    Base,
    #[serde(rename = "git-graph-lane-1")]
    Lane1,
    #[serde(rename = "git-graph-lane-2")]
    Lane2,
    #[serde(rename = "git-graph-lane-3")]
    Lane3,
    #[serde(rename = "git-graph-lane-4")]
    Lane4,
    #[serde(rename = "git-graph-lane-5")]
    Lane5,
}
impl Color {
    pub fn rgb(self) -> u32 {
        match self {
            Self::Current => 0x3794ff,
            Self::Remote | Self::Lane5 => 0xb66dff,
            Self::Base => 0xea5c00,
            Self::Lane1 => 0xffb000,
            Self::Lane2 => 0xdc267f,
            Self::Lane3 => 0x994f00,
            Self::Lane4 => 0x40b0a6,
        }
    }
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
pub struct Lane {
    pub id: String,
    pub color: Color,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
pub struct Row {
    pub input: Vec<Lane>,
    pub output: Vec<Lane>,
    pub head: bool,
    pub geometry: Geometry,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
pub struct Geometry {
    pub width: f32,
    pub height: f32,
    pub cx: f32,
    pub cy: f32,
    pub color: Color,
    pub merge: bool,
    pub paths: Vec<Path>,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
pub struct Path {
    pub color: Color,
    pub ops: Vec<Op>,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Op {
    Move {
        x: f32,
        y: f32,
    },
    Line {
        x: f32,
        y: f32,
    },
    Arc {
        radius: f32,
        x: f32,
        y: f32,
        clockwise: bool,
    },
}
fn m(x: f32, y: f32) -> Op {
    Op::Move { x, y }
}
fn l(x: f32, y: f32) -> Op {
    Op::Line { x, y }
}
fn a(radius: f32, x: f32, y: f32) -> Op {
    Op::Arc {
        radius,
        x,
        y,
        clockwise: true,
    }
}

/// Transport-independent commit input; reference identity is resolved by the caller.
pub struct Commit {
    pub id: String,
    pub parent_ids: Vec<String>,
    pub color: Option<Color>,
    pub head: bool,
}

pub fn build(items: &[Commit]) -> Vec<Row> {
    let label = |item: &Commit| item.color;
    let by_id: std::collections::HashMap<_, _> = items.iter().map(|c| (c.id.as_str(), c)).collect();
    let palette = [
        Color::Lane1,
        Color::Lane2,
        Color::Lane3,
        Color::Lane4,
        Color::Lane5,
    ];
    let mut next = 0;
    let mut rows: Vec<Row> = Vec::new();
    for item in items {
        let input = rows.last().map(|r| r.output.clone()).unwrap_or_default();
        let mut output = Vec::new();
        let mut first = false;
        if let Some(parent) = item.parent_ids.first() {
            for node in &input {
                if node.id == item.id {
                    if !first {
                        output.push(Lane {
                            id: parent.clone(),
                            color: label(item).unwrap_or(node.color),
                        });
                        first = true;
                    }
                } else {
                    output.push(node.clone());
                }
            }
        }
        for (i, parent) in item.parent_ids.iter().enumerate().skip(usize::from(first)) {
            let color = if i == 0 {
                label(item)
            } else {
                by_id.get(parent.as_str()).and_then(|c| label(c))
            }
            .unwrap_or_else(|| {
                let c = palette[next];
                next = (next + 1) % palette.len();
                c
            });
            output.push(Lane {
                id: parent.clone(),
                color,
            });
        }
        let geometry = geometry(item, &input, &output);
        rows.push(Row {
            input,
            output,
            head: item.head,
            geometry,
        });
    }
    rows
}
fn geometry(item: &Commit, input: &[Lane], output: &[Lane]) -> Geometry {
    let input_index = input.iter().position(|n| n.id == item.id);
    let circle = input_index.unwrap_or(input.len());
    let color = output
        .get(circle)
        .or_else(|| input.get(circle))
        .map_or(Color::Current, |n| n.color);
    let x = |i: usize| 11.0 * (i + 1) as f32;
    let mut paths = Vec::new();
    let mut add = |color, ops| paths.push(Path { color, ops });
    let mut out = 0;
    for (i, node) in input.iter().enumerate() {
        if node.id == item.id {
            if i != circle {
                add(
                    node.color,
                    vec![
                        m(x(i), 0.0),
                        a(11.0, 11.0 * i as f32, 12.0),
                        l(x(circle), 12.0),
                    ],
                );
            } else {
                out += 1;
            }
            continue;
        }
        if output.get(out).is_some_and(|n| n.id == node.id) {
            if i == out {
                add(node.color, vec![m(x(i), 0.0), l(x(i), 24.0)]);
            } else {
                add(
                    node.color,
                    vec![
                        m(x(i), 0.0),
                        l(x(i), 6.0),
                        a(5.0, x(i) - 5.0, 12.0),
                        l(x(out) + 5.0, 12.0),
                        Op::Arc {
                            radius: 5.0,
                            x: x(out),
                            y: 17.0,
                            clockwise: false,
                        },
                        l(x(out), 24.0),
                    ],
                );
            }
            out += 1;
        }
    }
    for parent in item.parent_ids.iter().skip(1) {
        if let Some(p) = output.iter().rposition(|n| &n.id == parent) {
            add(
                output[p].color,
                vec![
                    m(11.0 * p as f32, 12.0),
                    a(11.0, x(p), 24.0),
                    m(11.0 * p as f32, 12.0),
                    l(x(circle), 12.0),
                ],
            );
        }
    }
    if let Some(i) = input_index {
        add(input[i].color, vec![m(x(circle), 0.0), l(x(circle), 12.0)]);
    }
    if !item.parent_ids.is_empty() {
        add(color, vec![m(x(circle), 12.0), l(x(circle), 24.0)]);
    }
    Geometry {
        width: 11.0 * (input.len().max(output.len()).max(1) + 1) as f32,
        height: 24.0,
        cx: x(circle),
        cy: 12.0,
        color,
        merge: item.parent_ids.len() > 1,
        paths,
    }
}

impl Path {
    /// SVG small clockwise circular arcs, flattened with at most 0.02 px error.
    pub fn polylines(&self) -> Vec<Vec<[f32; 2]>> {
        let mut paths: Vec<Vec<[f32; 2]>> = Vec::new();
        let mut current = [0.0, 0.0];
        for op in &self.ops {
            match *op {
                Op::Move { x, y } => {
                    current = [x, y];
                    paths.push(vec![current]);
                }
                Op::Line { x, y } => {
                    current = [x, y];
                    if let Some(path) = paths.last_mut() {
                        path.push(current);
                    }
                }
                Op::Arc {
                    radius,
                    x,
                    y,
                    clockwise,
                } => {
                    let dx = x - current[0];
                    let dy = y - current[1];
                    let d = dx.hypot(dy);
                    if d > f32::EPSILON {
                        let r = radius.max(d / 2.0);
                        let h = (r * r - d * d / 4.0).max(0.0).sqrt()
                            * if clockwise { 1.0 } else { -1.0 };
                        let center = [
                            (current[0] + x) / 2.0 - dy * h / d,
                            (current[1] + y) / 2.0 + dx * h / d,
                        ];
                        let start = (current[1] - center[1]).atan2(current[0] - center[0]);
                        let end = (y - center[1]).atan2(x - center[0]);
                        let angle = if clockwise {
                            (end - start).rem_euclid(std::f32::consts::TAU)
                        } else {
                            -(start - end).rem_euclid(std::f32::consts::TAU)
                        };
                        let steps = (angle.abs() / 0.1).ceil().max(1.0) as usize;
                        if let Some(path) = paths.last_mut() {
                            for step in 1..steps {
                                let t = start + angle * step as f32 / steps as f32;
                                path.push([center[0] + r * t.cos(), center[1] + r * t.sin()]);
                            }
                            path.push([x, y]);
                        }
                    }
                    current = [x, y];
                }
            }
        }
        paths
    }
}

pub fn draw(ui: &mut egui::Ui, row: &Row) {
    let g = &row.geometry;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(g.width, 24.0), egui::Sense::hover());
    let point = |xy: [f32; 2]| rect.min + egui::vec2(xy[0], xy[1]);
    let rgb = |n: u32| egui::Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
    for path in &g.paths {
        for points in path.polylines() {
            ui.painter().add(egui::Shape::line(
                points.into_iter().map(point).collect(),
                egui::Stroke::new(1.0_f32, rgb(path.color.rgb())),
            ));
        }
    }
    let center = point([g.cx, g.cy]);
    let color = rgb(g.color.rgb());
    let bg = ui.visuals().panel_fill;
    if row.head {
        ui.painter().circle_filled(center, 7.25, bg);
        ui.painter().circle_filled(center, 5.75, color);
        ui.painter().circle_filled(center, 1.5, bg);
    } else if g.merge {
        ui.painter().circle_filled(center, 4.5, color);
        ui.painter().circle_filled(center, 2.0, bg);
    } else {
        ui.painter().circle_filled(center, 3.5, color);
    }
}
