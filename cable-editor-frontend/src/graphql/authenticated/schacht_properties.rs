//! A Schacht's position as typed or picked (`PositionInput`, LV95 or WGS84), converted by the
//! backend (`convertPoint`), and the fields of a Schacht the map saves (`SchachtInput`).
use crate::{
    error::FrontendError,
    graphql::{
        authenticated::{Genauigkeit, GeoPoint, Lv95Point, schema},
        query,
    },
};
use yew_oauth2::context::OAuth2Context;

#[derive(cynic::InputObject, Debug, Clone, Copy, PartialEq)]
pub struct Lv95Input {
    pub e: f64,
    pub n: f64,
}

#[derive(cynic::InputObject, Debug, Clone, Copy, PartialEq)]
pub struct GeoPointInput {
    pub lat: f64,
    pub lng: f64,
}

#[derive(cynic::InputObject, Debug, Clone, Copy, PartialEq)]
pub enum PositionInput {
    Lv95(Lv95Input),
    Wgs84(GeoPointInput),
}

#[derive(cynic::InputObject, Debug, Clone, PartialEq)]
pub struct SchachtInput {
    pub name: String,
    pub type_id: Option<i32>,
    pub position: Option<PositionInput>,
    pub owner_id: i32,
    pub lagebestimmung: Genauigkeit,
}

/// A position in both systems.
#[derive(cynic::QueryFragment, Debug, Clone, Copy, PartialEq)]
pub struct ConvertedPoint {
    pub lv95: Lv95Point,
    pub wgs84: GeoPoint,
}

#[derive(cynic::QueryVariables)]
struct ConvertPointVariables {
    position: PositionInput,
}

#[derive(cynic::QueryFragment, Debug)]
#[cynic(graphql_type = "Query", variables = "ConvertPointVariables")]
struct ConvertPointQuery {
    #[arguments(position: $position)]
    convert_point: ConvertedPoint,
}

/// The position in LV95 and WGS84 (PostGIS converts); refused outside of Switzerland.
pub async fn convert_point(
    credentials: Option<&OAuth2Context>,
    position: PositionInput,
) -> Result<ConvertedPoint, FrontendError> {
    Ok(
        query::<ConvertPointQuery, _>(ConvertPointVariables { position }, credentials)
            .await?
            .convert_point,
    )
}
