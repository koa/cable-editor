//! The map's own copy of the Schächte, ducts and cables. Every change made on the map changes
//! only this copy; `changes` compares it with the stored state and `to_input` turns the
//! differences into one `saveMapChanges` (docs/karten-editor.md). New objects have a temporary
//! id (`IdOrNew::Temporary`) until saved.

use crate::graphql::authenticated::{
    Genauigkeit, GeoPoint, IdOrNew, Lv95Point,
    list_ducts::duct_title,
    map_editor::{
        CoordinateInput, CoordinateSystem, LineInput, MapCableChange, MapCableStructure,
        MapChangesInput, MapDuctChange, MapEditorData, MapRef, MapSchachtChange,
    },
    schacht_properties::{GeoPointInput, Lv95Input, PositionInput, SchachtInput},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Schacht {
    pub key: IdOrNew,
    pub name: String,
    pub typ: Option<i32>,
    pub owner: i32,
    /// WGS84, for the map; missing without position
    pub location: Option<GeoPoint>,
    /// The same position in LV95 where known (stored, typed or converted), not compared
    pub lv95: Option<Lv95Point>,
    pub lagebestimmung: Genauigkeit,
    pub deleted: bool,
}

impl Schacht {
    /// Whether it differs from `other` in what is stored (the derived `lv95` aside).
    fn differs(&self, other: &Schacht) -> bool {
        (
            &self.name,
            self.typ,
            self.owner,
            self.location,
            self.lagebestimmung,
            self.deleted,
        ) != (
            &other.name,
            other.typ,
            other.owner,
            other.location,
            other.lagebestimmung,
            other.deleted,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Duct {
    pub key: IdOrNew,
    pub a: IdOrNew,
    pub z: IdOrNew,
    pub description: String,
    pub owner: i32,
    pub leitungskataster: bool,
    pub lagebestimmung: Genauigkeit,
    pub width_mm: Option<i32>,
    /// The course between the Schächte (the line ends at them)
    pub inner: Vec<GeoPoint>,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cable {
    pub key: IdOrNew,
    pub name: String,
    pub bundles: i32,
    pub fibers: i32,
    /// The Schacht its path starts at, missing without path
    pub from: Option<IdOrNew>,
    /// Its ducts in order from `from`
    pub path: Vec<IdOrNew>,
    pub deleted: bool,
}

/// What a change concerns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Schacht,
    Duct,
    Cable,
}

/// One object differing from the stored state.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: Kind,
    pub key: IdOrNew,
    pub text: String,
    /// Why it can't be saved yet
    pub problem: Option<&'static str>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    schaechte: Vec<Schacht>,
    ducts: Vec<Duct>,
    cables: Vec<Cable>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    current: State,
    saved: State,
}

impl Model {
    pub fn from_data(data: &MapEditorData) -> Self {
        let schaechte = data
            .schaechte
            .iter()
            .map(|s| Schacht {
                key: IdOrNew::Id(s.id),
                name: s.name.clone(),
                typ: s.typ.map(|t| t.id),
                owner: s.owner.id,
                location: s.location,
                lv95: s.position,
                lagebestimmung: s.lagebestimmung,
                deleted: false,
            })
            .collect();
        let ducts = data
            .ducts
            .iter()
            .map(|d| Duct {
                key: IdOrNew::Id(d.id),
                a: IdOrNew::Id(d.schacht_a.id),
                z: IdOrNew::Id(d.schacht_z.id),
                description: d.description.clone().unwrap_or_default(),
                owner: d.owner.id,
                leitungskataster: d.leitungskataster,
                lagebestimmung: d.lagebestimmung,
                width_mm: d.width_mm,
                // The line runs from Schacht A to Z, the points between are its course
                inner: match d.line.as_deref() {
                    Some([_, inner @ .., _]) => inner.to_vec(),
                    _ => Vec::new(),
                },
                deleted: false,
            })
            .collect();
        let cables = data
            .cables
            .iter()
            .map(|c| Cable {
                key: IdOrNew::Id(c.id),
                name: c.name.clone(),
                bundles: c.bundle_count,
                fibers: c.fiber_count,
                from: c.path.as_ref().map(|p| IdOrNew::Id(p.near_schacht.id)),
                path: c
                    .path
                    .iter()
                    .flat_map(|p| &p.segments)
                    .map(|s| IdOrNew::Id(s.duct.id))
                    .collect(),
                deleted: false,
            })
            .collect();
        let state = State {
            schaechte,
            ducts,
            cables,
        };
        Self {
            current: state.clone(),
            saved: state,
        }
    }

    pub fn schaechte(&self) -> impl Iterator<Item = &Schacht> {
        self.current.schaechte.iter().filter(|s| !s.deleted)
    }

    pub fn ducts(&self) -> impl Iterator<Item = &Duct> {
        self.current.ducts.iter().filter(|d| !d.deleted)
    }

    pub fn cables(&self) -> impl Iterator<Item = &Cable> {
        self.current.cables.iter().filter(|c| !c.deleted)
    }

    /// Also a deleted one, which the panel shows until it is saved.
    pub fn schacht(&self, key: IdOrNew) -> Option<&Schacht> {
        self.current.schaechte.iter().find(|s| s.key == key)
    }

    pub fn schacht_mut(&mut self, key: IdOrNew) -> Option<&mut Schacht> {
        self.current.schaechte.iter_mut().find(|s| s.key == key)
    }

    pub fn duct(&self, key: IdOrNew) -> Option<&Duct> {
        self.current.ducts.iter().find(|d| d.key == key)
    }

    pub fn duct_mut(&mut self, key: IdOrNew) -> Option<&mut Duct> {
        self.current.ducts.iter_mut().find(|d| d.key == key)
    }

    pub fn cable(&self, key: IdOrNew) -> Option<&Cable> {
        self.current.cables.iter().find(|c| c.key == key)
    }

    pub fn cable_mut(&mut self, key: IdOrNew) -> Option<&mut Cable> {
        self.current.cables.iter_mut().find(|c| c.key == key)
    }

    pub fn is_new(&self, kind: Kind, key: IdOrNew) -> bool {
        match kind {
            Kind::Schacht => !self.saved.schaechte.iter().any(|s| s.key == key),
            Kind::Duct => !self.saved.ducts.iter().any(|d| d.key == key),
            Kind::Cable => !self.saved.cables.iter().any(|c| c.key == key),
        }
    }

    pub fn saved_schacht(&self, key: IdOrNew) -> Option<&Schacht> {
        self.saved.schaechte.iter().find(|s| s.key == key)
    }

    pub fn add_schacht(&mut self, schacht: Schacht) {
        self.current.schaechte.push(schacht);
    }

    pub fn add_duct(&mut self, duct: Duct) {
        self.current.ducts.push(duct);
    }

    pub fn add_cable(&mut self, cable: Cable) {
        self.current.cables.push(cable);
    }

    /// The duct's whole line, from Schacht A to Z; missing if one of them has no position.
    pub fn line(&self, duct: &Duct) -> Option<Vec<GeoPoint>> {
        let a = self.schacht(duct.a)?.location?;
        let z = self.schacht(duct.z)?.location?;
        let mut line = Vec::with_capacity(duct.inner.len() + 2);
        line.push(a);
        line.extend(&duct.inner);
        line.push(z);
        Some(line)
    }

    /// Metres along the line (on the sphere, close enough for a few hundred metres).
    pub fn length(&self, duct: &Duct) -> Option<f64> {
        let line = self.line(duct)?;
        Some(line.windows(2).map(|w| distance(w[0], w[1])).sum())
    }

    pub fn schacht_name(&self, key: IdOrNew) -> String {
        self.schacht(key)
            .map(|s| s.name.clone())
            .unwrap_or_default()
    }

    pub fn duct_title(&self, duct: &Duct) -> String {
        let description = duct.description.trim();
        duct_title(
            (!description.is_empty()).then_some(description),
            &self.schacht_name(duct.a),
            &self.schacht_name(duct.z),
        )
    }

    pub fn cable_title(cable: &Cable) -> String {
        if cable.name.trim().is_empty() {
            "Neues Kabel".to_string()
        } else {
            cable.name.trim().to_string()
        }
    }

    /// The ducts ending at the Schacht.
    pub fn ducts_at(&self, schacht: IdOrNew) -> impl Iterator<Item = &Duct> {
        self.ducts()
            .filter(move |d| d.a == schacht || d.z == schacht)
    }

    /// The cables running through the duct.
    pub fn cables_in(&self, duct: IdOrNew) -> impl Iterator<Item = &Cable> {
        self.cables().filter(move |c| c.path.contains(&duct))
    }

    /// The Schächte along the cable's path, from its start.
    pub fn sequence(&self, cable: &Cable) -> Vec<IdOrNew> {
        let Some(from) = cable.from else {
            return Vec::new();
        };
        let mut sequence = vec![from];
        for key in &cable.path {
            let Some(duct) = self.duct(*key) else {
                break;
            };
            let last = sequence[sequence.len() - 1];
            sequence.push(if duct.a == last { duct.z } else { duct.a });
        }
        sequence
    }

    /// The cables whose path starts or ends at the Schacht.
    pub fn cables_ending_at(&self, schacht: IdOrNew) -> Vec<&Cable> {
        self.cables()
            .filter(|c| {
                let sequence = self.sequence(c);
                sequence.first() == Some(&schacht) || sequence.last() == Some(&schacht)
            })
            .collect()
    }

    /// Adds the duct at the end of the cable's path it connects to (the nearer to `near` if
    /// both), or takes the first or last duct off; other ducts change nothing.
    pub fn toggle_cable_duct(&mut self, cable: IdOrNew, duct: IdOrNew, near: GeoPoint) {
        let Some(c) = self.cable(cable) else {
            return;
        };
        let Some(d) = self.duct(duct).cloned() else {
            return;
        };
        let sequence = self.sequence(c);
        let path = c.path.clone();
        let (Some(&first), Some(&last)) = (sequence.first(), sequence.last()) else {
            // Without path any duct starts it
            if let Some(c) = self.cable_mut(cable) {
                c.path = vec![duct];
                c.from = Some(d.a);
            }
            return;
        };
        let distance_to = |key: IdOrNew| {
            self.schacht(key)
                .and_then(|s| s.location)
                .map_or(f64::MAX, |l| distance(l, near))
        };
        let at_last = d.a == last || d.z == last;
        let at_first = d.a == first || d.z == first;
        let nearer_last = distance_to(last) <= distance_to(first);
        let Some(c) = self.cable_mut(cable) else {
            return;
        };
        if path.contains(&duct) {
            if path.last() == Some(&duct) {
                c.path.pop();
            } else if path.first() == Some(&duct) {
                c.path.remove(0);
                c.from = sequence.get(1).copied();
            }
            if c.path.is_empty() {
                c.from = None;
            }
        } else if at_last && (!at_first || nearer_last) {
            c.path.push(duct);
        } else if at_first {
            c.path.insert(0, duct);
            c.from = Some(if d.a == first { d.z } else { d.a });
        }
    }

    /// The objects differing from the stored state.
    pub fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        for s in &self.current.schaechte {
            let text = match self.saved.schaechte.iter().find(|b| b.key == s.key) {
                None if s.deleted => continue,
                None => format!("Neuer Schacht „{}“", s.name.trim()),
                Some(b) if s.deleted => format!("Schacht „{}“ löschen", b.name),
                Some(b) if !s.differs(b) => continue,
                Some(b) => {
                    let mut what = Vec::new();
                    if s.location != b.location {
                        what.push(if b.location.is_some() { "verschoben" } else { "Position gesetzt" }.to_string());
                    }
                    let fields: Vec<&str> = [
                        (s.name != b.name, "Name"),
                        (s.typ != b.typ, "Typ"),
                        (s.owner != b.owner, "Eigentümer"),
                        (s.lagebestimmung != b.lagebestimmung, "Lagebestimmung"),
                    ]
                    .into_iter()
                    .filter_map(|(changed, label)| changed.then_some(label))
                    .collect();
                    if !fields.is_empty() {
                        what.push(format!("{} geändert", fields.join(", ")));
                    }
                    format!("Schacht „{}“: {}", s.name.trim(), what.join("; "))
                }
            };
            let problem = (!s.deleted && s.name.trim().is_empty()).then_some("ohne Namen");
            changes.push(Change {
                kind: Kind::Schacht,
                key: s.key,
                text,
                problem,
            });
        }
        for d in &self.current.ducts {
            let text = match self.saved.ducts.iter().find(|b| b.key == d.key) {
                None if d.deleted => continue,
                None => format!("Neue Trasse {}", self.duct_title(d)),
                Some(b) if d.deleted => format!("Trasse {} löschen", self.duct_title(b)),
                Some(b) if b == d => continue,
                Some(b) => {
                    let mut what = Vec::new();
                    if d.inner != b.inner {
                        what.push("Verlauf geändert".to_string());
                    }
                    let fields: Vec<&str> = [
                        (d.a != b.a, "Schacht A"),
                        (d.z != b.z, "Schacht Z"),
                        (d.description != b.description, "Beschreibung"),
                        (d.owner != b.owner, "Eigentümer"),
                        (d.leitungskataster != b.leitungskataster, "Leitungskataster"),
                        (d.lagebestimmung != b.lagebestimmung, "Lagebestimmung"),
                        (d.width_mm != b.width_mm, "Breite"),
                    ]
                    .into_iter()
                    .filter_map(|(changed, label)| changed.then_some(label))
                    .collect();
                    if !fields.is_empty() {
                        what.push(format!("{} geändert", fields.join(", ")));
                    }
                    format!("Trasse {}: {}", self.duct_title(d), what.join("; "))
                }
            };
            changes.push(Change {
                kind: Kind::Duct,
                key: d.key,
                text,
                problem: None,
            });
        }
        for c in &self.current.cables {
            let text = match self.saved.cables.iter().find(|b| b.key == c.key) {
                None if c.deleted => continue,
                None => format!("Neues Kabel „{}“", Self::cable_title(c)),
                Some(b) if c.deleted => format!("Kabel „{}“ löschen", b.name),
                Some(b) if b == c => continue,
                Some(b) => {
                    let mut what = Vec::new();
                    if (c.from, &c.path) != (b.from, &b.path) {
                        what.push("Weg geändert".to_string());
                    }
                    let fields: Vec<&str> = [
                        (c.name != b.name, "Name"),
                        (c.bundles != b.bundles, "Bündel"),
                        (c.fibers != b.fibers, "Fasern"),
                    ]
                    .into_iter()
                    .filter_map(|(changed, label)| changed.then_some(label))
                    .collect();
                    if !fields.is_empty() {
                        what.push(format!("{} geändert", fields.join(", ")));
                    }
                    format!("Kabel „{}“: {}", Self::cable_title(c), what.join("; "))
                }
            };
            let problem = if c.deleted {
                None
            } else if c.name.trim().is_empty() {
                Some("ohne Namen")
            } else if c.path.is_empty() {
                Some("ohne Weg")
            } else if c.bundles < 1 || c.fibers < 1 {
                Some("ohne Fasern")
            } else {
                None
            };
            changes.push(Change {
                kind: Kind::Cable,
                key: c.key,
                text,
                problem,
            });
        }
        changes
    }

    pub fn has_changes(&self) -> bool {
        self.current != self.saved
    }

    /// Takes back the change of one object. A new Schacht takes its new ducts along, a new duct
    /// shortens the paths of the cables running through it to the part before it; tells whether
    /// something else was taken back.
    pub fn revert(&mut self, kind: Kind, key: IdOrNew) -> bool {
        let mut also = false;
        match kind {
            Kind::Schacht => match self.saved.schaechte.iter().find(|s| s.key == key).cloned() {
                Some(saved) => {
                    if let Some(s) = self.schacht_mut(key) {
                        *s = saved;
                    }
                }
                None => {
                    let ducts: Vec<IdOrNew> = self
                        .current
                        .ducts
                        .iter()
                        .filter(|d| d.a == key || d.z == key)
                        .map(|d| d.key)
                        .collect();
                    for duct in ducts {
                        self.revert(Kind::Duct, duct);
                        also = true;
                    }
                    self.current.schaechte.retain(|s| s.key != key);
                }
            },
            Kind::Duct => match self.saved.ducts.iter().find(|d| d.key == key).cloned() {
                Some(saved) => {
                    if let Some(d) = self.duct_mut(key) {
                        *d = saved;
                    }
                }
                None => {
                    for cable in &mut self.current.cables {
                        if let Some(index) = cable.path.iter().position(|d| *d == key) {
                            cable.path.truncate(index);
                            if cable.path.is_empty() {
                                cable.from = None;
                            }
                            also = true;
                        }
                    }
                    self.current.ducts.retain(|d| d.key != key);
                }
            },
            Kind::Cable => match self.saved.cables.iter().find(|c| c.key == key).cloned() {
                Some(saved) => {
                    if let Some(c) = self.cable_mut(key) {
                        *c = saved;
                    }
                }
                None => self.current.cables.retain(|c| c.key != key),
            },
        }
        also
    }

    pub fn discard(&mut self) {
        self.current = self.saved.clone();
    }

    /// The changes as one `saveMapChanges`.
    pub fn to_input(&self) -> MapChangesInput {
        let schaechte = self
            .current
            .schaechte
            .iter()
            .filter(|s| !s.deleted)
            .filter(|s| {
                self.saved_schacht(s.key)
                    .is_none_or(|saved| s.differs(saved))
            })
            .map(|s| MapSchachtChange {
                object: map_ref(s.key),
                schacht: SchachtInput {
                    name: s.name.trim().to_string(),
                    type_id: s.typ,
                    // LV95 as stored or typed where known, so an unmoved position stays exact
                    position: match (s.lv95, s.location) {
                        (Some(p), Some(_)) => Some(PositionInput::Lv95(Lv95Input { e: p.e, n: p.n })),
                        (None, Some(l)) => Some(PositionInput::Wgs84(GeoPointInput {
                            lat: l.lat,
                            lng: l.lng,
                        })),
                        (_, None) => None,
                    },
                    owner_id: s.owner,
                    lagebestimmung: s.lagebestimmung,
                },
            })
            .collect();
        let ducts = self
            .current
            .ducts
            .iter()
            .filter(|d| !d.deleted)
            .filter_map(|d| {
                let saved = self.saved.ducts.iter().find(|b| b.key == d.key);
                if saved == Some(d) {
                    return None;
                }
                let course_changed = match saved {
                    Some(saved) => saved.inner != d.inner,
                    None => !d.inner.is_empty(),
                };
                let line = course_changed
                    .then(|| self.line(d))
                    .flatten()
                    .map(|line| LineInput {
                        system: CoordinateSystem::Wgs84,
                        points: line
                            .iter()
                            .map(|p| CoordinateInput { x: p.lng, y: p.lat })
                            .collect(),
                    });
                let description = d.description.trim();
                Some(MapDuctChange {
                    object: map_ref(d.key),
                    schacht_a: map_ref(d.a),
                    schacht_z: map_ref(d.z),
                    description: (!description.is_empty()).then(|| description.to_string()),
                    owner_id: d.owner,
                    leitungskataster: d.leitungskataster,
                    lagebestimmung: d.lagebestimmung,
                    width_mm: d.width_mm,
                    line,
                    // The line ends at the Schächte, as drawn or as a file's line checked
                    confirmed: true,
                })
            })
            .collect();
        let cables = self
            .current
            .cables
            .iter()
            .filter(|c| !c.deleted)
            .filter(|c| self.saved.cables.iter().find(|b| b.key == c.key) != Some(c))
            .map(|c| MapCableChange {
                object: map_ref(c.key),
                name: c.name.trim().to_string(),
                fibers: MapCableStructure {
                    bundle_count: c.bundles,
                    fiber_count: c.fibers,
                },
                path: c.path.iter().copied().map(map_ref).collect(),
            })
            .collect();
        let deleted = |keys: Vec<IdOrNew>| -> Vec<i32> {
            keys.into_iter()
                .filter_map(|key| match key {
                    IdOrNew::Id(id) => Some(id),
                    IdOrNew::Temporary(_) => None,
                })
                .collect()
        };
        MapChangesInput {
            schaechte,
            ducts,
            cables,
            delete_cables: deleted(
                self.current.cables.iter().filter(|c| c.deleted).map(|c| c.key).collect(),
            ),
            delete_ducts: deleted(
                self.current.ducts.iter().filter(|d| d.deleted).map(|d| d.key).collect(),
            ),
            delete_schaechte: deleted(
                self.current
                    .schaechte
                    .iter()
                    .filter(|s| s.deleted)
                    .map(|s| s.key)
                    .collect(),
            ),
        }
    }
}

pub fn map_ref(key: IdOrNew) -> MapRef {
    match key {
        IdOrNew::Id(id) => MapRef::Id(id),
        IdOrNew::Temporary(uuid) => MapRef::New(uuid.to_string()),
    }
}

/// Metres between two points (haversine).
pub fn distance(a: GeoPoint, b: GeoPoint) -> f64 {
    const EARTH_RADIUS: f64 = 6_371_000.0;
    let (lat1, lat2) = (a.lat.to_radians(), b.lat.to_radians());
    let dlat = lat2 - lat1;
    let dlng = (b.lng - a.lng).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlng / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS * h.sqrt().asin()
}
