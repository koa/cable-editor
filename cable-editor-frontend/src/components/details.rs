//! The properties of a Schacht or a duct as everyone may read them, the same on its page and in
//! the map's panel; the page passes what it loaded, the map what its model holds.

use crate::{
    components::{
        links::{OwnerLink, SchachtTypLink},
        plan_link::PlanButton,
    },
    graphql::authenticated::{Genauigkeit, current_user::Role},
    pages::router::{MapSelection, PlanView},
};
use patternfly_yew::prelude::{
    DescriptionGroup, DescriptionList, DescriptionListMode, WithBreakpoints,
};
use yew::{AttrValue, Html, Properties, function_component, html};

/// A Schacht type named in its properties
#[derive(Clone, PartialEq)]
pub struct TypName {
    pub id: i32,
    pub name: AttrValue,
}

#[derive(Properties, PartialEq)]
pub struct SchachtPropertiesProps {
    pub typ: Option<TypName>,
    pub owner: AttrValue,
    /// In LV95, „keine“ without
    pub position: AttrValue,
    pub lagebestimmung: Genauigkeit,
    /// In the map's narrow panel: compact, terms beside their values
    #[prop_or_default]
    pub compact: bool,
    /// More groups after these, e.g. „Geändert“
    #[prop_or_default]
    pub children: Html,
}

/// Type, owner, position and Lagebestimmung of a Schacht.
#[function_component]
pub fn SchachtProperties(props: &SchachtPropertiesProps) -> Html {
    html! {
        <PropertyList compact={props.compact}>
            <DescriptionGroup term="Typ">
                {match &props.typ {
                    Some(typ) => html!(<SchachtTypLink id={typ.id} text={typ.name.clone()}/>),
                    None => html!("kein Typ"),
                }}
            </DescriptionGroup>
            <DescriptionGroup term="Eigentümer"><OwnerLink text={props.owner.clone()}/></DescriptionGroup>
            <DescriptionGroup term="Position (LV95)">{props.position.clone()}</DescriptionGroup>
            <DescriptionGroup term="Lagebestimmung">{props.lagebestimmung.title()}</DescriptionGroup>
            {props.children.clone()}
        </PropertyList>
    }
}

#[derive(Properties, PartialEq)]
pub struct DuctPropertiesProps {
    /// Its two Schächte, linked or (on the map) selecting them
    pub schaechte: Html,
    pub description: Option<AttrValue>,
    pub owner: AttrValue,
    pub leitungskataster: bool,
    pub lagebestimmung: Genauigkeit,
    pub width_mm: Option<i32>,
    #[prop_or_default]
    pub compact: bool,
    /// More groups after these, e.g. „Länge“, „Kabel“, „Geändert“
    #[prop_or_default]
    pub children: Html,
}

/// Schächte, description, owner, delivery to the Leitungskataster, Lagebestimmung and width of a
/// duct.
#[function_component]
pub fn DuctProperties(props: &DuctPropertiesProps) -> Html {
    html! {
        <PropertyList compact={props.compact}>
            <DescriptionGroup term="Schächte">{props.schaechte.clone()}</DescriptionGroup>
            if let Some(description) = &props.description {
                <DescriptionGroup term="Beschreibung">{description.clone()}</DescriptionGroup>
            }
            <DescriptionGroup term="Eigentümer"><OwnerLink text={props.owner.clone()}/></DescriptionGroup>
            <DescriptionGroup term="Leitungskataster">
                {if props.leitungskataster { "wird geliefert" } else { "wird nicht geliefert" }}
            </DescriptionGroup>
            <DescriptionGroup term="Lagebestimmung">{props.lagebestimmung.title()}</DescriptionGroup>
            if let Some(width) = props.width_mm {
                <DescriptionGroup term="Breite">{format!("{width} mm")}</DescriptionGroup>
            }
            {props.children.clone()}
        </PropertyList>
    }
}

#[derive(Properties, PartialEq)]
struct PropertyListProps {
    compact: bool,
    children: Html,
}

#[function_component]
fn PropertyList(props: &PropertyListProps) -> Html {
    if props.compact {
        html! {
            <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                {props.children.clone()}
            </DescriptionList>
        }
    } else {
        html!(<DescriptionList>{props.children.clone()}</DescriptionList>)
    }
}

#[derive(Properties, PartialEq)]
pub struct OnMapButtonProps {
    /// The stored Schacht or duct
    pub selection: MapSelection,
    pub role: Role,
}

/// Opens an object's page's object on the map, where it is edited: „Auf der Karte bearbeiten“
/// for planners, „Auf der Karte zeigen“ for readers.
#[function_component]
pub fn OnMapButton(props: &OnMapButtonProps) -> Html {
    let label = if props.role >= Role::Planner {
        "Auf der Karte bearbeiten"
    } else {
        "Auf der Karte zeigen"
    };
    html! {
        <div class="pf-v6-u-my-md">
            <PlanButton to={PlanView::map_selecting(props.selection)} {label}/>
        </div>
    }
}
