use crate::graphql::authenticated::{GeoPoint, schacht_types::SchachtTypIcon, schema};

/// A Schacht on a map: its name, its position and its type's icon.
#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Schacht")]
pub struct MapSchacht {
    pub id: i32,
    pub name: String,
    /// Missing without geometry
    pub location: Option<GeoPoint>,
    /// Its icon on the map
    pub typ: Option<SchachtTypIcon>,
}
