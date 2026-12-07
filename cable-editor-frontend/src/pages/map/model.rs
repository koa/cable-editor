//! The map's own copy of the Schächte, ducts and cables. Every change made on the map changes
//! only this copy; `changes` compares it with the stored state and `to_input` turns the
//! differences into one `saveMapChanges` (docs/karten-editor.md). New objects have a temporary
//! id (`IdOrNew::Temporary`) until saved.

use std::collections::HashMap;

use crate::graphql::authenticated::{
    Genauigkeit, GeoPoint, IdOrNew, Lv95Point, cable_summary,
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
    pub text: Box<str>,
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
            .map(Self::schacht_title)
            .unwrap_or_default()
    }

    /// Its name, or what a new one without name is called.
    pub fn schacht_title(schacht: &Schacht) -> String {
        if schacht.name.trim().is_empty() {
            "Neuer Schacht".to_string()
        } else {
            schacht.name.trim().to_string()
        }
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

    /// Fibers and the Schächte the cable runs between, behind its name in lists.
    pub fn cable_summary(&self, cable: &Cable) -> String {
        let sequence = self.sequence(cable);
        let ends = match (sequence.first(), sequence.last()) {
            (Some(a), Some(z)) if a != z => Some((self.schacht_name(*a), self.schacht_name(*z))),
            _ => None,
        };
        cable_summary(
            cable.bundles,
            cable.fibers,
            ends.as_ref().map(|(a, z)| (a.as_str(), z.as_str())),
        )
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
    pub fn sequence(&self, cable: &Cable) -> Box<[IdOrNew]> {
        let Some(from) = cable.from else {
            return Box::default();
        };
        let mut sequence = vec![from];
        for key in &cable.path {
            let Some(duct) = self.duct(*key) else {
                break;
            };
            let last = sequence[sequence.len() - 1];
            sequence.push(if duct.a == last { duct.z } else { duct.a });
        }
        sequence.into()
    }

    /// The cables whose path starts or ends at the Schacht.
    pub fn cables_ending_at(&self, schacht: IdOrNew) -> Box<[&Cable]> {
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
    pub fn changes(&self) -> Box<[Change]> {
        let saved_schaechte: HashMap<IdOrNew, &Schacht> =
            self.saved.schaechte.iter().map(|s| (s.key, s)).collect();
        let saved_ducts: HashMap<IdOrNew, &Duct> =
            self.saved.ducts.iter().map(|d| (d.key, d)).collect();
        let saved_cables: HashMap<IdOrNew, &Cable> =
            self.saved.cables.iter().map(|c| (c.key, c)).collect();
        let mut changes = Vec::new();
        for s in &self.current.schaechte {
            let text = match saved_schaechte.get(&s.key) {
                None if s.deleted => continue,
                None => format!("Neuer Schacht „{}“", s.name.trim()),
                Some(b) if s.deleted => format!("Schacht „{}“ löschen", b.name),
                Some(b) if !s.differs(b) => continue,
                Some(b) => {
                    let mut what = Vec::new();
                    if s.location != b.location {
                        what.push(
                            if b.location.is_some() {
                                "verschoben"
                            } else {
                                "Position gesetzt"
                            }
                            .to_string(),
                        );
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
                text: text.into(),
                problem,
            });
        }
        for d in &self.current.ducts {
            let text = match saved_ducts.get(&d.key) {
                None if d.deleted => continue,
                None => format!("Neue Trasse {}", self.duct_title(d)),
                Some(b) if d.deleted => format!("Trasse {} löschen", self.duct_title(b)),
                Some(b) if *b == d => continue,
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
                text: text.into(),
                problem: None,
            });
        }
        for c in &self.current.cables {
            let text = match saved_cables.get(&c.key) {
                None if c.deleted => continue,
                None => format!("Neues Kabel „{}“", Self::cable_title(c)),
                Some(b) if c.deleted => format!("Kabel „{}“ löschen", b.name),
                Some(b) if *b == c => continue,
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
                text: text.into(),
                problem,
            });
        }
        changes.into()
    }

    /// The same as `changes` not being empty (a converted LV95 position alone isn't one).
    pub fn has_changes(&self) -> bool {
        !self.changes().is_empty()
    }

    /// Takes back the change of one object. A new Schacht takes its new ducts along, a new duct
    /// leaves the paths of the cables running through it, and paths no longer running on from
    /// Schacht to Schacht are cut where they break (`repair_paths`); tells whether something
    /// else was taken back.
    pub fn revert(&mut self, kind: Kind, key: IdOrNew) -> bool {
        let also = self.revert_one(kind, key);
        self.repair_paths() || also
    }

    fn revert_one(&mut self, kind: Kind, key: IdOrNew) -> bool {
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
                        self.revert_one(Kind::Duct, duct);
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
                        if cable.path.contains(&key) {
                            cable.path.retain(|d| *d != key);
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

    /// Lets every cable's path run on from Schacht to Schacht again, e.g. after the ends of a
    /// duct in it were taken back: from where it starts along its ducts as long as each goes on
    /// where the one before ended, the rest goes. Tells whether a path changed.
    fn repair_paths(&mut self) -> bool {
        let ends: HashMap<IdOrNew, (IdOrNew, IdOrNew)> = self
            .current
            .ducts
            .iter()
            .map(|d| (d.key, (d.a, d.z)))
            .collect();
        let mut changed = false;
        for cable in &mut self.current.cables {
            let (from, path) = connected(&ends, cable.from, &cable.path);
            if (from, &path) != (cable.from, &cable.path) {
                cable.from = from;
                cable.path = path;
                changed = true;
            }
        }
        changed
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
                        (Some(p), Some(_)) => {
                            Some(PositionInput::Lv95(Lv95Input { e: p.e, n: p.n }))
                        }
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
                    // The line starts and ends exactly at the Schächte (drawn, or the line of a
                    // file the panel showed checked), so the 10 m check has nothing to ask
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
                self.current
                    .cables
                    .iter()
                    .filter(|c| c.deleted)
                    .map(|c| c.key)
                    .collect(),
            ),
            delete_ducts: deleted(
                self.current
                    .ducts
                    .iter()
                    .filter(|d| d.deleted)
                    .map(|d| d.key)
                    .collect(),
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

/// The part of a path running on from Schacht to Schacht, with the Schacht it starts at: where
/// it started if its first duct still ends there, else the end of the first duct the second
/// doesn't touch.
fn connected(
    ends: &HashMap<IdOrNew, (IdOrNew, IdOrNew)>,
    from: Option<IdOrNew>,
    path: &[IdOrNew],
) -> (Option<IdOrNew>, Vec<IdOrNew>) {
    let Some(&(first_a, first_z)) = path.first().and_then(|d| ends.get(d)) else {
        return (None, Vec::new());
    };
    let start = match from {
        Some(from) if from == first_a || from == first_z => from,
        _ => match path.get(1).and_then(|d| ends.get(d)) {
            Some(&(a, z)) if a == first_a || z == first_a => first_z,
            _ => first_a,
        },
    };
    let mut at = start;
    let mut kept = Vec::new();
    for duct in path {
        let Some(&(a, z)) = ends.get(duct) else {
            break;
        };
        if a == at {
            at = z;
        } else if z == at {
            at = a;
        } else {
            break;
        }
        kept.push(*duct);
    }
    ((!kept.is_empty()).then_some(start), kept)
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

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    const fn id(id: i32) -> IdOrNew {
        IdOrNew::Id(id)
    }

    fn at(lat: f64, lng: f64) -> GeoPoint {
        GeoPoint { lat, lng }
    }

    fn schacht(key: IdOrNew, location: GeoPoint) -> Schacht {
        Schacht {
            key,
            name: format!("S{key}"),
            typ: None,
            owner: 1,
            location: Some(location),
            lv95: Some(Lv95Point {
                e: 2_700_000.0,
                n: 1_250_000.0,
            }),
            lagebestimmung: Genauigkeit::Ungenau,
            deleted: false,
        }
    }

    fn duct(key: IdOrNew, a: IdOrNew, z: IdOrNew) -> Duct {
        Duct {
            key,
            a,
            z,
            description: String::new(),
            owner: 1,
            leitungskataster: false,
            lagebestimmung: Genauigkeit::Ungenau,
            width_mm: None,
            inner: Vec::new(),
            deleted: false,
        }
    }

    /// Schächte 1 – 2 – 3 – 4 in a row, ducts 11 (1–2), 12 (2–3), 13 (3–4), and the cable 21
    /// along 12 and 13 from Schacht 2.
    fn model() -> Model {
        let state = State {
            schaechte: (1..=4)
                .map(|i| schacht(id(i), at(47.0, 8.0 + f64::from(i) * 0.001)))
                .collect(),
            ducts: vec![
                duct(id(11), id(1), id(2)),
                duct(id(12), id(2), id(3)),
                duct(id(13), id(3), id(4)),
            ],
            cables: vec![Cable {
                key: id(21),
                name: "K".to_string(),
                bundles: 1,
                fibers: 12,
                from: Some(id(2)),
                path: vec![id(12), id(13)],
                deleted: false,
            }],
        };
        Model {
            current: state.clone(),
            saved: state,
        }
    }

    fn path(model: &Model) -> (Option<IdOrNew>, Vec<IdOrNew>) {
        let cable = model.cable(id(21)).expect("the cable");
        (cable.from, cable.path.clone())
    }

    #[test]
    fn a_cable_is_summed_up_with_its_ends() {
        let mut model = model();
        let summary = |model: &Model| model.cable_summary(model.cable(id(21)).expect("the cable"));
        assert_eq!(summary(&model), format!("1x12, S{} - S{}", id(2), id(4)));
        if let Some(cable) = model.cable_mut(id(21)) {
            cable.from = None;
            cable.path.clear();
        }
        assert_eq!(summary(&model), "1x12");
    }

    #[test]
    fn a_duct_at_the_start_turns_the_path() {
        let mut model = model();
        model.toggle_cable_duct(id(21), id(11), at(47.0, 8.001));
        assert_eq!(path(&model), (Some(id(1)), vec![id(11), id(12), id(13)]));
        assert_eq!(
            model.sequence(model.cable(id(21)).expect("the cable")),
            Box::from([id(1), id(2), id(3), id(4)])
        );
    }

    #[test]
    fn only_the_ends_of_a_path_come_off() {
        let mut model = model();
        model.toggle_cable_duct(id(21), id(12), at(47.0, 8.0));
        assert_eq!(path(&model), (Some(id(3)), vec![id(13)]));
        model.toggle_cable_duct(id(21), id(13), at(47.0, 8.0));
        assert_eq!(path(&model), (None, vec![]));
        // An empty path starts with any duct
        model.toggle_cable_duct(id(21), id(11), at(47.0, 8.0));
        assert_eq!(path(&model), (Some(id(1)), vec![id(11)]));
    }

    #[test]
    fn taking_back_a_new_duct_at_the_start_keeps_the_rest_of_the_path() {
        let mut model = model();
        let new = IdOrNew::Temporary(Uuid::new_v4());
        model.add_duct(duct(new, id(1), id(2)));
        model.toggle_cable_duct(id(21), new, at(47.0, 8.001));
        assert_eq!(path(&model), (Some(id(1)), vec![new, id(12), id(13)]));
        assert!(model.revert(Kind::Duct, new));
        assert_eq!(path(&model), (Some(id(2)), vec![id(12), id(13)]));
        assert!(!model.has_changes());
    }

    #[test]
    fn taking_back_a_new_duct_in_the_middle_cuts_the_path_there() {
        let mut model = model();
        let new = IdOrNew::Temporary(Uuid::new_v4());
        model.add_duct(duct(new, id(4), id(1)));
        if let Some(cable) = model.cable_mut(id(21)) {
            cable.path = vec![id(12), id(13), new, id(11)];
        }
        model.revert(Kind::Duct, new);
        assert_eq!(path(&model), (Some(id(2)), vec![id(12), id(13)]));
    }

    #[test]
    fn taking_back_the_ends_of_a_duct_cuts_paths_no_longer_connected() {
        let mut model = model();
        // Duct 11 is moved to end at Schacht 4, and the cable goes on through it
        if let Some(duct) = model.duct_mut(id(11)) {
            duct.a = id(4);
        }
        model.toggle_cable_duct(id(21), id(11), at(47.0, 8.004));
        assert_eq!(path(&model), (Some(id(2)), vec![id(12), id(13), id(11)]));
        assert!(model.revert(Kind::Duct, id(11)));
        assert_eq!(path(&model), (Some(id(2)), vec![id(12), id(13)]));
    }

    #[test]
    fn saves_an_unmoved_position_as_stored_and_a_moved_one_as_drawn() {
        let mut model = model();
        if let Some(s) = model.schacht_mut(id(1)) {
            s.name = "neu".to_string();
        }
        if let Some(s) = model.schacht_mut(id(2)) {
            s.location = Some(at(47.1, 8.1));
            s.lv95 = None;
        }
        let input = model.to_input();
        let position = |key: i32| {
            input
                .schaechte
                .iter()
                .find(|c| c.object == MapRef::Id(key))
                .and_then(|c| c.schacht.position)
        };
        assert!(matches!(position(1), Some(PositionInput::Lv95(_))));
        assert!(matches!(position(2), Some(PositionInput::Wgs84(p)) if p.lat == 47.1));
        assert_eq!(input.schaechte.len(), 2);
        assert!(input.ducts.is_empty() && input.cables.is_empty());
    }

    #[test]
    fn saves_a_changed_course_as_the_whole_line_and_deletions_by_id() {
        let mut model = model();
        if let Some(d) = model.duct_mut(id(11)) {
            d.inner = vec![at(47.01, 8.0015)];
        }
        if let Some(c) = model.cable_mut(id(21)) {
            c.deleted = true;
        }
        let input = model.to_input();
        let line = input.ducts[0].line.as_ref().expect("the course");
        assert_eq!(line.points.len(), 3);
        assert_eq!(input.delete_cables, vec![21]);
        assert!(model.changes().iter().all(|c| c.problem.is_none()));
    }

    #[test]
    fn a_new_cable_without_name_or_path_is_a_problem() {
        let mut model = model();
        let new = IdOrNew::Temporary(Uuid::new_v4());
        model.add_cable(Cable {
            key: new,
            name: String::new(),
            bundles: 1,
            fibers: 12,
            from: None,
            path: Vec::new(),
            deleted: false,
        });
        let problems: Vec<_> = model
            .changes()
            .into_iter()
            .filter_map(|c| c.problem)
            .collect();
        assert_eq!(problems, vec!["ohne Namen"]);
    }
}
