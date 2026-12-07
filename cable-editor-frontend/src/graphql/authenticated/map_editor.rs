//! What the map (`pages/map/`) shows and edits: every Schacht, duct and cable with all the
//! panel shows of them, the types and owners to choose from, and saving the collected changes
//! at once (`saveMapChanges`, docs/karten-editor.md).
use crate::{
    error::FrontendError,
    graphql::{
        authenticated::{
            DateTime, Genauigkeit, GeoPoint, Lv95Point, schema,
            schacht_properties::SchachtInput,
        },
        mutate, query,
    },
};
use yew_oauth2::context::OAuth2Context;

pub use super::duct_properties::{CoordinateInput, CoordinateSystem, LineInput};

#[derive(cynic::QueryFragment, Debug, PartialEq)]
#[cynic(graphql_type = "Query")]
pub struct MapEditorData {
    #[cynic(rename = "listSchacht")]
    pub schaechte: Vec<EditorSchacht>,
    #[cynic(rename = "listDuct")]
    pub ducts: Vec<EditorDuct>,
    #[cynic(rename = "listCable")]
    pub cables: Vec<EditorCable>,
    #[cynic(rename = "listSchachtTyp")]
    pub types: Vec<EditorSchachtTyp>,
    #[cynic(rename = "listOwner")]
    pub owners: Vec<EditorOwner>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Schacht")]
pub struct EditorSchacht {
    pub id: i32,
    pub name: String,
    pub typ: Option<EditorSchachtTypId>,
    pub owner: EditorOwnerId,
    /// WGS84, missing without position
    pub location: Option<GeoPoint>,
    /// LV95, as stored
    pub position: Option<Lv95Point>,
    pub lagebestimmung: Genauigkeit,
    pub changed_at: DateTime,
}

#[derive(cynic::QueryFragment, Debug, Clone, Copy, PartialEq)]
#[cynic(graphql_type = "SchachtTyp")]
pub struct EditorSchachtTypId {
    pub id: i32,
}

#[derive(cynic::QueryFragment, Debug, Clone, Copy, PartialEq)]
#[cynic(graphql_type = "Owner")]
pub struct EditorOwnerId {
    pub id: i32,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "SchachtTyp")]
pub struct EditorSchachtTyp {
    pub id: i32,
    pub name: Option<String>,
    pub icon: String,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Owner")]
pub struct EditorOwner {
    pub id: i32,
    pub name: String,
    /// Owner of new Schächte and ducts
    pub is_default: bool,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Duct")]
pub struct EditorDuct {
    pub id: i32,
    pub description: Option<String>,
    /// From Schacht A to Schacht Z, missing without geometry
    pub line: Option<Vec<GeoPoint>>,
    pub schacht_a: EditorSchachtId,
    pub schacht_z: EditorSchachtId,
    pub owner: EditorOwnerId,
    /// Delivered to the Leitungskataster
    pub leitungskataster: bool,
    pub lagebestimmung: Genauigkeit,
    pub width_mm: Option<i32>,
    pub changed_at: DateTime,
}

#[derive(cynic::QueryFragment, Debug, Clone, Copy, PartialEq)]
#[cynic(graphql_type = "Schacht")]
pub struct EditorSchachtId {
    pub id: i32,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Cable")]
pub struct EditorCable {
    pub id: i32,
    pub name: String,
    pub bundle_count: i32,
    pub fiber_count: i32,
    pub path: Option<EditorCablePath>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "CablePath")]
pub struct EditorCablePath {
    pub near_schacht: EditorSchachtId,
    pub segments: Vec<EditorCableSegment>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "CablePathSegment")]
pub struct EditorCableSegment {
    pub duct: EditorDuctId,
}

#[derive(cynic::QueryFragment, Debug, Clone, Copy, PartialEq)]
#[cynic(graphql_type = "Duct")]
pub struct EditorDuctId {
    pub id: i32,
}

pub async fn fetch_map_editor_data(
    credentials: Option<&OAuth2Context>,
) -> Result<MapEditorData, FrontendError> {
    query::<MapEditorData, _>((), credentials).await
}

/// A stored object (`id`) or a new one, by the temporary id the map gave it (`new`).
#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub enum MapRef {
    Id(i32),
    New(String),
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct MapChangesInput {
    pub schaechte: Vec<MapSchachtChange>,
    pub ducts: Vec<MapDuctChange>,
    pub cables: Vec<MapCableChange>,
    pub delete_cables: Vec<i32>,
    pub delete_ducts: Vec<i32>,
    pub delete_schaechte: Vec<i32>,
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct MapSchachtChange {
    pub object: MapRef,
    pub schacht: SchachtInput,
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct MapDuctChange {
    pub object: MapRef,
    pub schacht_a: MapRef,
    pub schacht_z: MapRef,
    pub description: Option<String>,
    pub owner_id: i32,
    pub leitungskataster: bool,
    pub lagebestimmung: Genauigkeit,
    pub width_mm: Option<i32>,
    /// The whole course from Schacht A to Z; missing: unchanged (a new duct: straight)
    pub line: Option<LineInput>,
    pub confirmed: bool,
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct MapCableChange {
    pub object: MapRef,
    pub name: String,
    pub fibers: MapCableStructure,
    pub path: Vec<MapRef>,
}

#[derive(cynic::InputObject, Debug, Clone, Copy, PartialEq)]
#[cynic(graphql_type = "CableStructureInput")]
pub struct MapCableStructure {
    pub bundle_count: i32,
    pub fiber_count: i32,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
pub struct CreatedObject {
    pub new: String,
    pub id: i32,
}

#[derive(cynic::QueryVariables)]
struct SaveMapChangesVariables {
    changes: MapChangesInput,
}

#[derive(cynic::QueryFragment, Debug)]
#[cynic(graphql_type = "Mutation", variables = "SaveMapChangesVariables")]
struct SaveMapChangesMutation {
    #[arguments(changes: $changes)]
    save_map_changes: Vec<CreatedObject>,
}

/// Saves the collected changes at once; returns the ids the new objects got.
pub async fn save_map_changes(
    credentials: Option<&OAuth2Context>,
    changes: MapChangesInput,
) -> Result<Vec<CreatedObject>, FrontendError> {
    Ok(
        mutate::<SaveMapChangesMutation, _>(SaveMapChangesVariables { changes }, credentials)
            .await?
            .save_map_changes,
    )
}
