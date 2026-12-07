use crate::components::load::Load;
use crate::{
    components::{
        links::{CableLink, OwnerLink, SchachtLink},
        page_layout::{PageLayout, object_title},
        plan_link::PlanLink,
    },
    error::FrontendError,
    geo::map::{MapHolder, MapPart, duct_line, schacht_marker},
    graphql::authenticated::{
        cable_summary,
        current_user::Role,
        duct_details::{DuctDetails, fetch_duct_details},
        schacht_types::type_icon,
    },
    pages::router::{CabinetView, DuctView, MapSelection, PlanView},
    util::{get_credentials, get_role, navigate, replace_view},
};
use cable_editor_common::ObjectKind;
use patternfly_yew::prelude::{DescriptionGroup, DescriptionList};
use wasm_bindgen::JsCast;
use yew::{Component, Context, Html, Properties, html, platform::spawn_local};

/// A duct: its Schächte, length and cables, and a map with its line.
pub struct ShowDuct {
    /// Missing while loading; `None` inside: the duct doesn't exist
    duct: Load<DuctDetails>,
    /// Its layers: what's drawn for the duct, replaced when another duct is shown
    map: MapHolder,
}

#[allow(
    clippy::large_enum_variant,
    reason = "a message is queued and handled by a task of its own, its size doesn't matter"
)]
pub enum Msg {
    Data(DuctDetails),
    Error(FrontendError),
    OpenSchacht(i32),
    /// The map moved or its background was chosen
    MapChanged,
}

#[derive(Clone, PartialEq, Properties)]
pub struct ShowDuctProps {
    pub plan_id: i32,
    pub duct_id: i32,
    /// The part of the map of a link
    pub map: MapPart,
}

impl Component for ShowDuct {
    type Message = Msg;
    type Properties = ShowDuctProps;

    fn create(ctx: &Context<Self>) -> Self {
        Self::fetch(ctx);
        Self {
            duct: Load::Pending,
            map: MapHolder::default(),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Data(duct) => {
                self.duct = Load::Loaded(duct);
                self.show_duct(ctx);
                true
            }
            Msg::Error(error) => {
                self.duct = Load::Failed(error);
                true
            }
            Msg::OpenSchacht(id) => {
                navigate(
                    ctx.link(),
                    ctx.props().plan_id,
                    PlanView::Cabinet {
                        id,
                        view: CabinetView::Overview,
                    },
                );
                false
            }
            Msg::MapChanged => {
                // Kept in the route, so a link shows the same
                let map = self.map.part();
                if map != ctx.props().map {
                    let view = PlanView::Duct {
                        id: ctx.props().duct_id,
                        view: DuctView::Show { map },
                    };
                    replace_view(ctx.link(), ctx.props().plan_id, view);
                }
                false
            }
        }
    }

    fn changed(&mut self, ctx: &Context<Self>, old_props: &Self::Properties) -> bool {
        if ctx.props().map != old_props.map {
            self.map.show_part(&ctx.props().map);
        }
        if ctx.props().duct_id != old_props.duct_id {
            self.duct = Load::Pending;
            Self::fetch(ctx);
            true
        } else {
            false
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let loaded = self.duct.loaded();
        let title = object_title("Trasse", loaded.map(DuctDetails::title));
        let content = self.duct.view(|duct| {
            let edit = PlanView::map_selecting(MapSelection::Duct { id: duct.id });
            html! {
                <>
                    {view_details(duct)}
                    // Readers may open the page too, but only to look at what is shown here
                    if get_role(ctx.link()) >= Role::Planner {
                        <div class="pf-v6-u-mt-md">
                            <PlanLink to={edit} class="pf-v6-c-button pf-m-secondary">
                                {"Auf der Karte bearbeiten"}
                            </PlanLink>
                        </div>
                    }
                </>
            }
        });
        // The map's div is always there, so Leaflet keeps its element (see pages/map.rs)
        html! {
            <PageLayout {title}>
                <div class="map-layout">
                    <div>{content}</div>
                    <div class="map-layout__map" ref={self.map.container()}/>
                </div>
            </PageLayout>
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if !first_render {
            return;
        }
        let created = self.map.create().and_then(|()| {
            self.map.show_part(&ctx.props().map);
            self.map
                .on_change(ctx.link().callback(|()| Msg::MapChanged))
        });
        match created {
            Ok(()) => self.show_duct(ctx),
            Err(error) => ctx.link().send_message(Msg::Error(error)),
        }
    }
}

impl ShowDuct {
    fn fetch(ctx: &Context<Self>) {
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        let duct_id = ctx.props().duct_id;
        spawn_local(async move {
            scope.send_message(
                match fetch_duct_details(credentials.as_ref(), duct_id).await {
                    Ok(Some(duct)) => Msg::Data(duct),
                    Ok(None) => Msg::Error(FrontendError::not_found(ObjectKind::Duct, duct_id)),
                    Err(error) => Msg::Error(error),
                },
            );
        });
    }

    /// Draws the duct and its Schächte, once both the map and the duct are there.
    fn show_duct(&mut self, ctx: &Context<Self>) {
        let (Some(_), Load::Loaded(duct)) = (self.map.map(), &self.duct) else {
            return;
        };
        let mut layers: Vec<leaflet::Layer> = Vec::new();
        if let Some(line) = &duct.line {
            let line = duct_line(line, "map-view__duct map-view__duct--selected");
            layers.push(line.unchecked_into());
        }
        for end in [&duct.schacht_a, &duct.schacht_z] {
            let Some(location) = end.location else {
                continue;
            };
            let id = end.id;
            let scope = ctx.link().clone();
            let marker = schacht_marker(&end.name, location, type_icon(&end.typ), move || {
                scope.send_message(Msg::OpenSchacht(id))
            });
            layers.push(marker.unchecked_into());
        }
        let ends = [&duct.schacht_a, &duct.schacht_z]
            .into_iter()
            .filter_map(|end| end.location.as_ref());
        self.map.fit(duct.line.iter().flatten().chain(ends));
        self.map.replace_layers(layers);
    }
}

fn view_details(duct: &DuctDetails) -> Html {
    let length = match duct.length {
        Some(length) => format!("{length:.1} m"),
        None => "unbekannt (kein Verlauf erfasst)".to_string(),
    };
    let cables = if duct.cables.is_empty() {
        html!("keine")
    } else {
        html! {
            <ul class="duct-page__cables">
                {for duct.cables.iter().map(|cable| html! {
                    <li>
                        <CableLink id={cable.id} text={cable.name.clone()}/>
                        {format!(" ({})", cable_summary(
                            cable.bundle_count,
                            cable.fiber_count,
                            cable.path.as_ref().map(|path| {
                                (path.near_schacht.name.as_str(), path.far_schacht.name.as_str())
                            }),
                        ))}
                    </li>
                })}
            </ul>
        }
    };
    html! {
        <DescriptionList>
            if let Some(description) = &duct.description {
                <DescriptionGroup term="Beschreibung">{description.clone()}</DescriptionGroup>
            }
            <DescriptionGroup term="Schächte">
                <SchachtLink id={duct.schacht_a.id} text={duct.schacht_a.name.clone()}/>
                {" – "}
                <SchachtLink id={duct.schacht_z.id} text={duct.schacht_z.name.clone()}/>
            </DescriptionGroup>
            <DescriptionGroup term="Länge">{length}</DescriptionGroup>
            <DescriptionGroup term="Kabel">{cables}</DescriptionGroup>
            <DescriptionGroup term="Eigentümer"><OwnerLink text={duct.owner.name.clone()}/></DescriptionGroup>
            <DescriptionGroup term="Leitungskataster">
                {if duct.leitungskataster { "wird geliefert" } else { "wird nicht geliefert" }}
            </DescriptionGroup>
            <DescriptionGroup term="Lagebestimmung">{duct.lagebestimmung.title()}</DescriptionGroup>
            if let Some(width) = duct.width_mm {
                <DescriptionGroup term="Breite">{format!("{width} mm")}</DescriptionGroup>
            }
            <DescriptionGroup term="Geändert">{duct.changed_at.local()}</DescriptionGroup>
        </DescriptionList>
    }
}
