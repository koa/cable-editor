//! The changes the map collects (docs/karten-editor.md), saved at once: in one request, so in
//! one transaction, all of them or none. New objects come with the temporary id the map gave
//! them, which later changes in the same request may refer to (a new duct to a new Schacht, a
//! cable through a new duct). Each change runs the checks of its own mutation; a refusal names
//! the object it concerns (`UserError::MapChangeRefused`), so the map can select it.

use super::{
    cable::{self, CableStructureInput},
    duct::{self, DuctInput, EndsCheck},
    schacht::{self, SchachtInput},
};
use crate::{
    db::entity::lkmap::Genauigkeit,
    graphql::{
        authenticated,
        authorization::{Role, RoleGuard},
        context::UserInfo,
        duct_line::LineInput,
        error::{ApiError, ApiResult},
    },
};
use async_graphql::{Context, InputObject, Object, OneofObject, SimpleObject};
use cable_editor_common::{ObjectKind, UserError, error::MapObject};
use std::collections::HashMap;

#[derive(Default)]
pub struct MapMutation;

#[Object]
impl MapMutation {
    /// Saves what the map collected, in this order: Schächte, ducts, cables, the deletions of
    /// cables, then whether cables still run through a duct whose Schächte changed (they may
    /// have left it in the same request), then the deletions of ducts and Schächte. Returns the
    /// ids the new objects got. Deleting needs an admin.
    #[graphql(guard = "RoleGuard(Role::Planner)")]
    async fn save_map_changes(
        &self,
        ctx: &Context<'_>,
        changes: MapChangesInput,
    ) -> ApiResult<Vec<CreatedObject>> {
        let deletes = !changes.delete_cables.is_empty()
            || !changes.delete_ducts.is_empty()
            || !changes.delete_schaechte.is_empty();
        if deletes && ctx.data::<UserInfo>()?.role() < Role::Admin {
            return Err(UserError::NotAllowed.into());
        }
        let mut connection = authenticated::get_connection(ctx).await?;
        let connection = &mut *connection;
        let mut created = Created::default();
        // Stored ducts whose Schächte changed: no cable may run through them in the end
        let mut ends_changed = Vec::new();

        for change in changes.schaechte {
            let object = map_object(ObjectKind::Schacht, &change.object);
            let result = match &change.object {
                MapRef::Id(id) => schacht::update(connection, *id, change.schacht).await,
                MapRef::New(_) => schacht::create(connection, change.schacht).await,
            };
            let schacht = result.map_err(|error| refused(error, object))?;
            created.add(&change.object, schacht.id);
        }

        for change in changes.ducts {
            let object = map_object(ObjectKind::Duct, &change.object);
            let result = async {
                let input = DuctInput {
                    schacht_a: created.resolve(&change.schacht_a)?,
                    schacht_z: created.resolve(&change.schacht_z)?,
                    description: change.description,
                    owner_id: change.owner_id,
                    leitungskataster: change.leitungskataster,
                    lagebestimmung: change.lagebestimmung,
                    width_mm: change.width_mm,
                };
                match &change.object {
                    MapRef::Id(id) => {
                        let (duct, changed) =
                            duct::update(connection, *id, input, EndsCheck::Later).await?;
                        if changed {
                            ends_changed.push(duct.id);
                        }
                        if let Some(line) = &change.line {
                            duct::set_line(connection, duct.id, Some(line), change.confirmed)
                                .await?;
                        }
                        Ok(duct)
                    }
                    MapRef::New(_) => {
                        duct::create(connection, input, change.line.as_ref(), change.confirmed)
                            .await
                    }
                }
            }
            .await;
            let duct = result.map_err(|error| refused(error, object))?;
            created.add(&change.object, duct.id);
        }

        for change in changes.cables {
            let object = map_object(ObjectKind::Cable, &change.object);
            let result = async {
                let path = change
                    .path
                    .iter()
                    .map(|duct| created.resolve(duct))
                    .collect::<ApiResult<Vec<i32>>>()?;
                match &change.object {
                    MapRef::Id(id) => cable::update(
                        connection,
                        *id,
                        Some(change.name),
                        Some(change.fibers),
                        Some(path),
                    )
                    .await?
                    .map(|cable| cable.id)
                    .ok_or_else(|| {
                        UserError::NotFound {
                            kind: ObjectKind::Cable,
                            id: (*id).into(),
                        }
                        .into()
                    }),
                    MapRef::New(_) => {
                        Ok(cable::create(connection, change.name, change.fibers, path)
                            .await?
                            .id)
                    }
                }
            }
            .await;
            let id = result.map_err(|error| refused(error, object))?;
            created.add(&change.object, id);
        }

        for id in changes.delete_cables {
            cable::delete(connection, id)
                .await
                .map_err(|error| refused(error, stored(ObjectKind::Cable, id)))?;
        }
        for id in ends_changed {
            duct::check_ends_free(connection, id)
                .await
                .map_err(|error| refused(error, stored(ObjectKind::Duct, id)))?;
        }
        for id in changes.delete_ducts {
            duct::delete(connection, id)
                .await
                .map_err(|error| refused(error, stored(ObjectKind::Duct, id)))?;
        }
        for id in changes.delete_schaechte {
            schacht::delete(connection, id)
                .await
                .map_err(|error| refused(error, stored(ObjectKind::Schacht, id)))?;
        }
        Ok(created.list)
    }
}

/// A stored object (`id`) or a new one, by the temporary id the map gave it (`new`).
#[derive(OneofObject, Debug, Clone, PartialEq)]
enum MapRef {
    Id(i32),
    New(String),
}

/// Everything the map collected; a list left out is empty.
#[derive(InputObject)]
struct MapChangesInput {
    #[graphql(default)]
    schaechte: Vec<MapSchachtChange>,
    #[graphql(default)]
    ducts: Vec<MapDuctChange>,
    #[graphql(default)]
    cables: Vec<MapCableChange>,
    #[graphql(default)]
    delete_cables: Vec<i32>,
    #[graphql(default)]
    delete_ducts: Vec<i32>,
    #[graphql(default)]
    delete_schaechte: Vec<i32>,
}

/// A new or changed Schacht, all of its fields as `updateSchacht` takes them.
#[derive(InputObject)]
struct MapSchachtChange {
    object: MapRef,
    schacht: SchachtInput,
}

/// A new or changed duct, as `createDuct` / `updateDuct` take it, its Schächte possibly new.
#[derive(InputObject)]
struct MapDuctChange {
    object: MapRef,
    schacht_a: MapRef,
    schacht_z: MapRef,
    description: Option<String>,
    owner_id: i32,
    /// Delivered to the Leitungskataster (crosses property boundaries)
    leitungskataster: bool,
    lagebestimmung: Genauigkeit,
    /// Millimetres, optional
    width_mm: Option<i32>,
    /// The course from Schacht A to Schacht Z as drawn (like `setDuctLine`); missing: a stored
    /// duct keeps its course, a new one is straight
    line: Option<LineInput>,
    /// An end of the course further than 10 m from its Schacht is meant so
    #[graphql(default)]
    confirmed: bool,
}

/// A new or changed cable: name, fibers and its path (all of it, in order), its ducts possibly
/// new.
#[derive(InputObject)]
struct MapCableChange {
    object: MapRef,
    name: String,
    fibers: CableStructureInput,
    path: Vec<MapRef>,
}

/// The id a new object got.
#[derive(SimpleObject)]
struct CreatedObject {
    /// The temporary id the map gave it
    new: String,
    id: i32,
}

/// The ids the new objects got so far.
#[derive(Default)]
struct Created {
    ids: HashMap<String, i32>,
    list: Vec<CreatedObject>,
}

impl Created {
    fn add(&mut self, object: &MapRef, id: i32) {
        if let MapRef::New(new) = object {
            self.ids.insert(new.clone(), id);
            self.list.push(CreatedObject {
                new: new.clone(),
                id,
            });
        }
    }

    /// The id of a stored object, or the one a new object got before; a new one not saved
    /// before can't be referred to.
    fn resolve(&self, object: &MapRef) -> ApiResult<i32> {
        match object {
            MapRef::Id(id) => Ok(*id),
            MapRef::New(new) => self
                .ids
                .get(new)
                .copied()
                .ok_or_else(|| UserError::InvalidRequest.into()),
        }
    }
}

fn map_object(kind: ObjectKind, object: &MapRef) -> MapObject {
    match object {
        MapRef::Id(id) => stored(kind, *id),
        MapRef::New(new) => MapObject {
            kind,
            id: None,
            new: Some(new.as_str().into()),
        },
    }
}

fn stored(kind: ObjectKind, id: i32) -> MapObject {
    MapObject {
        kind,
        id: Some(id),
        new: None,
    }
}

/// A refusal of a change named with its object; other errors pass as they are.
fn refused(error: ApiError, object: MapObject) -> ApiError {
    if let ApiError::Graphql(graphql) = &error
        && let Some(user_error) = user_error_of(graphql)
    {
        return UserError::MapChangeRefused {
            object,
            error: Box::new(user_error),
        }
        .into();
    }
    error
}

/// The refusal an error carries in `extensions.userError`.
fn user_error_of(error: &async_graphql::Error) -> Option<UserError> {
    let value = error.extensions.as_ref()?.get("userError")?;
    serde_json::from_value(serde_json::to_value(value).ok()?).ok()
}
