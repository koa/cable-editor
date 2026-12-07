//! A duct's course: the line of a file in its coordinate system, and how the backend would fit
//! it to the duct's Schächte (`checkDuctLine`), used by the map (`pages/map/`).
use crate::{
    error::FrontendError,
    graphql::{
        authenticated::{GeoPoint, schema},
        query,
    },
};
use yew_oauth2::context::OAuth2Context;

#[derive(cynic::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateSystem {
    Lv95,
    Lv03,
    Wgs84,
}

#[derive(cynic::InputObject, Debug, Clone, Copy, PartialEq)]
pub struct CoordinateInput {
    pub x: f64,
    pub y: f64,
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct LineInput {
    pub system: CoordinateSystem,
    pub points: Vec<CoordinateInput>,
}

/// A course as it would be stored.
#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
pub struct DuctLineCheck {
    /// From Schacht A to Schacht Z
    pub line: Vec<GeoPoint>,
    pub reversed: bool,
    pub removed_ends: i32,
    pub start_distance: f64,
    pub end_distance: f64,
    pub length: f64,
    pub needs_confirmation: bool,
}

#[derive(cynic::QueryVariables)]
struct CheckDuctLineVariables {
    schacht_a: i32,
    schacht_z: i32,
    line: LineInput,
}

#[derive(cynic::QueryFragment, Debug)]
#[cynic(graphql_type = "Query", variables = "CheckDuctLineVariables")]
struct CheckDuctLineQuery {
    #[arguments(schachtA: $schacht_a, schachtZ: $schacht_z, line: $line)]
    check_duct_line: DuctLineCheck,
}

pub async fn check_duct_line(
    credentials: Option<&OAuth2Context>,
    schacht_a: i32,
    schacht_z: i32,
    line: LineInput,
) -> Result<DuctLineCheck, FrontendError> {
    Ok(query::<CheckDuctLineQuery, _>(
        CheckDuctLineVariables {
            schacht_a,
            schacht_z,
            line,
        },
        credentials,
    )
    .await?
    .check_duct_line)
}
