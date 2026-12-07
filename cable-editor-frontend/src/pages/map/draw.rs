//! What the map draws: the Schächte and ducts as they are in the model (changed ones in the
//! warning colour), the selection, the handles to edit it, a duct being drawn and a cable's
//! path being edited. Everything is drawn anew after every render; while something is dragged
//! only the lines following it are (`draw_preview`).

use super::{DragTarget, Map, Msg, Selected, Tool, model::Kind};
use crate::{
    geo::map::{
        Drag, badge, duct_hit_line_at, duct_line, handle, ring, schacht_marker_with, selection_ring,
    },
    graphql::authenticated::{GeoPoint, IdOrNew},
};
use std::collections::HashSet;
use wasm_bindgen::JsCast;
use yew::Context;

/// Size of a handle on a duct's course, in pixels
const VERTEX_SIZE: f64 = 14.0;
const MIDPOINT_SIZE: f64 = 12.0;

impl Map {
    pub(super) fn redraw(&mut self, ctx: &Context<Self>) {
        self.clear_preview();
        let Some(model) = &self.model else {
            return;
        };
        let link = ctx.link();
        let editable = self.can_edit(ctx);
        let changes = model.changes();
        let changed: HashSet<(Kind, IdOrNew)> = changes.iter().map(|c| (c.kind, c.key)).collect();
        // Schächte placed elsewhere: their ducts' lines change too
        let moved: HashSet<IdOrNew> = model
            .schaechte()
            .filter(|s| {
                model
                    .saved_schacht(s.key)
                    .is_none_or(|saved| saved.location != s.location)
            })
            .map(|s| s.key)
            .collect();
        let cable = match self.selected {
            Selected::Cable(key) => model.cable(key),
            _ => None,
        };
        let on_path: HashSet<IdOrNew> = cable.iter().flat_map(|c| c.path.iter().copied()).collect();
        let mut layers: Vec<leaflet::Layer> = Vec::new();

        // Ducts first, so the Schächte lie above them
        for duct in model.ducts() {
            let Some(line) = model.line(duct) else {
                continue;
            };
            let key = duct.key;
            if on_path.contains(&key) || self.selected == Selected::Duct(key) {
                layers.push(duct_line(&line, "map-view__duct-selection").unchecked_into());
            }
            let mut class = String::from("map-view__duct");
            if changed.contains(&(Kind::Duct, key))
                || moved.contains(&duct.a)
                || moved.contains(&duct.z)
            {
                class.push_str(" map-view__duct--changed");
            }
            if cable.is_some() && !on_path.contains(&key) {
                class.push_str(" map-view__duct--faded");
            }
            layers.push(duct_line(&line, &class).unchecked_into());
            let scope = link.clone();
            layers.push(
                duct_hit_line_at(&line, move |at| {
                    scope.send_message(Msg::DuctClicked(key, at))
                })
                .unchecked_into(),
            );
        }

        // A cable's path being edited: the ducts it can take (+) and its ends (−)
        if let Some(cable) = cable
            && self.cable_edit
            && editable
        {
            let sequence = model.sequence(cable);
            let ends: Vec<IdOrNew> = [sequence.first(), sequence.last()]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            let path_ends: Vec<IdOrNew> = [cable.path.first(), cable.path.last()]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            for duct in model.ducts() {
                let Some(line) = model.line(duct) else {
                    continue;
                };
                let key = duct.key;
                let middle = middle(&line);
                let scope = link.clone();
                let on_click: Box<dyn Fn()> =
                    Box::new(move || scope.send_message(Msg::DuctClicked(key, middle)));
                if cable.path.contains(&key) {
                    if path_ends.contains(&key) {
                        layers.push(badge(
                            middle,
                            "map-page__badge map-page__badge--remove",
                            "−",
                            Some(on_click),
                        ));
                    }
                } else if cable.path.is_empty() || ends.contains(&duct.a) || ends.contains(&duct.z)
                {
                    layers.push(
                        duct_line(&line, "map-view__duct map-view__duct--candidate")
                            .unchecked_into(),
                    );
                    layers.push(badge(
                        middle,
                        "map-page__badge map-page__badge--add",
                        "+",
                        Some(on_click),
                    ));
                }
            }
        }

        // A duct being drawn
        if let Tool::DrawDuct {
            from: Some(from),
            points,
        } = &self.tool
            && let Some(start) = model.schacht(*from).and_then(|s| s.location)
        {
            let mut line = vec![start];
            line.extend(points);
            layers
                .push(duct_line(&line, "map-view__duct map-view__duct--drawing").unchecked_into());
            for point in points {
                layers.push(handle(*point, "map-page__point", 10.0, None, None));
            }
        }

        // The Schächte
        let movable =
            editable && matches!(self.tool, Tool::Select) && !self.cable_edit && !self.saving;
        for schacht in model.schaechte() {
            let Some(location) = schacht.location else {
                continue;
            };
            let key = schacht.key;
            if changed.contains(&(Kind::Schacht, key)) {
                layers.push(ring(location, "map-view__schacht-changed", 2.0).unchecked_into());
            }
            if self.selected == Selected::Schacht(key) {
                layers.push(selection_ring(location).unchecked_into());
            }
            let icon = schacht.typ.and_then(|typ| self.type_icon(typ));
            let drag = (movable && self.selected == Selected::Schacht(key)).then(|| {
                let moving = link.clone();
                let dropped = link.clone();
                Drag {
                    moving: Box::new(move |at| {
                        moving.send_message(Msg::Dragging(DragTarget::Schacht(key), at))
                    }),
                    dropped: Box::new(move |at| {
                        dropped.send_message(Msg::Dropped(DragTarget::Schacht(key), at))
                    }),
                }
            });
            let scope = link.clone();
            let name = if schacht.name.trim().is_empty() {
                "Neuer Schacht"
            } else {
                schacht.name.trim()
            };
            layers.push(schacht_marker_with(
                name,
                location,
                icon.as_deref(),
                move || scope.send_message(Msg::SchachtClicked(key)),
                drag,
            ));
        }

        // A cable's start and end
        if let Some(cable) = cable {
            let sequence = model.sequence(cable);
            for (key, label) in [(sequence.first(), "A"), (sequence.last(), "Z")] {
                if let Some(location) = key.and_then(|k| model.schacht(*k)).and_then(|s| s.location)
                {
                    layers.push(badge(
                        location,
                        "map-page__badge map-page__badge--end",
                        label,
                        None,
                    ));
                }
            }
        }

        // The selected duct's course: its points to drag, between them points to pull out
        if let Selected::Duct(key) = self.selected
            && movable
            && let Some(duct) = model.duct(key).filter(|d| !d.deleted)
            && let Some(line) = model.line(duct)
        {
            for (segment, pair) in line.windows(2).enumerate() {
                let middle = GeoPoint {
                    lat: (pair[0].lat + pair[1].lat) / 2.0,
                    lng: (pair[0].lng + pair[1].lng) / 2.0,
                };
                layers.push(handle(
                    middle,
                    "map-page__midpoint",
                    MIDPOINT_SIZE,
                    None,
                    Some(drag(link, DragTarget::Midpoint(segment))),
                ));
            }
            for (index, point) in duct.inner.iter().enumerate() {
                let class = if self.vertex == Some(index) {
                    "map-page__vertex map-page__vertex--chosen"
                } else {
                    "map-page__vertex"
                };
                let scope = link.clone();
                layers.push(handle(
                    *point,
                    class,
                    VERTEX_SIZE,
                    Some(Box::new(move || {
                        scope.send_message(Msg::VertexClicked(index))
                    })),
                    Some(drag(link, DragTarget::Vertex(index))),
                ));
            }
        }
        self.map.replace_layers(layers);
    }

    /// The lines following what is dragged.
    pub(super) fn draw_preview(&mut self, target: DragTarget, point: GeoPoint) {
        self.clear_preview();
        let (Some(map), Some(model)) = (self.map.map(), &self.model) else {
            return;
        };
        let mut lines: Vec<Vec<GeoPoint>> = Vec::new();
        match target {
            DragTarget::Schacht(key) => {
                for duct in model.ducts_at(key) {
                    if let Some(mut line) = model.line(duct) {
                        if duct.a == key {
                            line[0] = point;
                        }
                        if duct.z == key
                            && let Some(last) = line.last_mut()
                        {
                            *last = point;
                        }
                        lines.push(line);
                    }
                }
            }
            DragTarget::Vertex(index) | DragTarget::Midpoint(index) => {
                if let Selected::Duct(key) = self.selected
                    && let Some(mut line) = model.duct(key).and_then(|d| model.line(d))
                {
                    match target {
                        // The line holds Schacht A first, so the course's point is one further
                        DragTarget::Vertex(_) if index + 1 < line.len() => line[index + 1] = point,
                        DragTarget::Midpoint(_) if index < line.len() => {
                            line.insert(index + 1, point)
                        }
                        _ => {}
                    }
                    lines.push(line);
                }
            }
        }
        for line in lines {
            let layer: leaflet::Layer =
                duct_line(&line, "map-view__duct map-view__duct--moving").unchecked_into();
            layer.add_to(map);
            self.preview.push(layer);
        }
    }

    fn clear_preview(&mut self) {
        for layer in self.preview.drain(..) {
            layer.remove();
        }
    }

    fn type_icon(&self, typ: i32) -> Option<String> {
        self.data
            .as_ref()?
            .types
            .iter()
            .find(|t| t.id == typ)
            .map(|t| t.icon.clone())
    }
}

fn drag(link: &yew::html::Scope<Map>, target: DragTarget) -> Drag {
    let moving = link.clone();
    let dropped = link.clone();
    Drag {
        moving: Box::new(move |at| moving.send_message(Msg::Dragging(target, at))),
        dropped: Box::new(move |at| dropped.send_message(Msg::Dropped(target, at))),
    }
}

/// A point halfway along the line's longest segment, where a badge doesn't hide a Schacht.
fn middle(line: &[GeoPoint]) -> GeoPoint {
    line.windows(2)
        .max_by(|a, b| {
            let length = |w: &[GeoPoint]| (w[1].lat - w[0].lat).hypot(w[1].lng - w[0].lng);
            length(a).total_cmp(&length(b))
        })
        .map_or(line[0], |w| GeoPoint {
            lat: (w[0].lat + w[1].lat) / 2.0,
            lng: (w[0].lng + w[1].lng) / 2.0,
        })
}
