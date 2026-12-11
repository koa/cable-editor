use crate::components::menu::list_cabinet::ListCabinet;
use crate::components::menu::list_cabinet_type::ListCabinetType;
use crate::components::menu::list_duct::ListDuct;
use crate::components::menu::list_panel::ListPanel;
use crate::components::menu::list_plan::ListPlan;
use crate::components::menu::{BreadcrumbItem, MenuDropdown, MenuEntry, MenuEntryGroup};
use crate::{
    components::{
        netbox::NetboxHint,
        port_usage_issues::BrokenPortUsageHint,
        recovery::RetryScope,
        user::{RequireRole, UserMenu},
    },
    geo::map::{Background, MapPart, MapView},
    graphql::authenticated::{IdOrNew, current_user::Role, list_plans::BASELINE_PLAN_ID},
    pages::{
        cabinet::{edit::EditCabinetPanels, list::ListOfCabinets, overview::CabinetOverview},
        cabinet_type::{list::ListOfCabinetTypes, properties::CabinetTypeProperties},
        duct::{list::ListOfDucts, show::ShowDuct},
        list_of_cables::ListOfCables,
        lkmap::Leitungskataster,
        map::Map,
        netbox::NetboxPage,
        owner::list::ListOfOwners,
        panel::{
            attach_fiber::AttachFiber, loop_editor::LoopPortEditor, port_editor::PortEditor,
            show::ShowPanel,
        },
        planning::{edit::EditPlan, list::ListOfPlannings},
        port_usage_issues::PortUsageIssuesPage,
        work_order::WorkOrder,
    },
};
use patternfly_yew::prelude::{PageSection, PageSectionType};
use std::borrow::Cow;
use uuid::Uuid;
use yew::virtual_dom::VNode;
use yew::{Callback, Html, Properties, function_component, html, use_effect_with};
use yew_nested_router::prelude::{Target, TargetParamSet, use_router};

#[derive(Clone, Debug, PartialEq, Properties)]
pub struct SwitchProps<T>
where
    T: Target,
{
    /// The function rendering based on the active target.
    pub render: Callback<T, Html>,

    /// The default, in case no route is active (not found).
    #[prop_or_default]
    pub default: Html,
}

/// A component two switch rendering between the different targets.
#[function_component(Switch)]
pub fn switch<T>(props: &SwitchProps<T>) -> Html
where
    T: Target + 'static,
{
    // A missing router is a programming error, like a missing Yew context
    #[allow(clippy::expect_used)]
    let router = use_router::<T>().expect("Must be a child of a Router or Nested component");

    match router.active_target {
        Some(target) => props.render.emit(target),
        None => props.default.clone(),
    }
}

/// Rendered for URLs that match no route: replaces them with the list of plans.
#[function_component(RedirectToPlans)]
pub fn redirect_to_plans() -> Html {
    let router = use_router::<AppRoute>();
    use_effect_with((), move |_| {
        if let Some(router) = router {
            router.replace(AppRoute::ListOfPlans);
        }
    });
    Html::default()
}

#[derive(Debug, Clone, PartialEq, Eq, Target, Default)]
pub enum AppRoute {
    #[default]
    ListOfPlans,
    Plan {
        plan_id: i32,
        #[target(nested)]
        view: PlanView,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Target)]
pub enum DuctView {
    Show {
        /// The part of its map shown
        #[target(params)]
        map: MapPart,
    },
}

/// What the map shows selected, kept in the path so a link can select it
/// (`/plan/0/map/schacht/12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Target, Default)]
pub enum MapSelection {
    #[default]
    #[target(index)]
    Nothing,
    Schacht {
        id: i32,
    },
    Duct {
        id: i32,
    },
    Cable {
        id: i32,
    },
    /// Starts setting a new Schacht (from the list's „Neuer Schacht“)
    NewSchacht,
    /// Starts drawing a new duct
    NewDuct,
    /// Starts pulling in a new cable
    NewCable,
}

#[derive(Debug, Clone, PartialEq, Eq, Target)]
pub enum CabinetView {
    Overview,
    /// Its panels, those with these ids opened in the tree
    Edit {
        #[target(query = "offen")]
        open: Box<[i32]>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Target)]
pub enum PanelView {
    Edit,
    Loop,
    Attach,
    Show,
}

/// How many ports a panel has and how many of them are loops, for the views offered for it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PortKinds {
    pub ports: i32,
    pub loops: i32,
}

impl PanelView {
    /// Whether the view can do anything for a panel with these ports: fibers are attached to
    /// splices and connectors, loops connected on loop ports, both only in a plan
    pub fn offered(&self, plan_id: i32, kinds: PortKinds) -> bool {
        match self {
            PanelView::Show | PanelView::Edit => true,
            PanelView::Attach => plan_id != BASELINE_PLAN_ID && kinds.ports > kinds.loops,
            PanelView::Loop => plan_id != BASELINE_PLAN_ID && kinds.loops > 0,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            PanelView::Show => "Übersicht",
            PanelView::Edit => "Ports bearbeiten",
            PanelView::Attach => "Fasern auflegen",
            PanelView::Loop => "Loops verbinden",
        }
    }

    pub fn content(&self, plan_id: i32, panel_id: i32) -> Html {
        match self {
            PanelView::Edit => {
                html!(<PortEditor {panel_id}/>)
            }
            PanelView::Loop => {
                html!(<LoopPortEditor  {plan_id} {panel_id}/>)
            }
            PanelView::Attach => {
                html!(<AttachFiber {plan_id} {panel_id}/>)
            }
            PanelView::Show => {
                html!(<ShowPanel {plan_id} {panel_id}/>)
            }
        }
    }
}

/// What the map shows besides its selection, kept in the query so a link shows the same: the
/// part of the map, its background and the cables searched by name. Missing, the map shows
/// everything (or the selection), the background chosen last and no search.
#[derive(Debug, Clone, PartialEq, Eq, Default, TargetParamSet)]
pub struct MapState {
    #[target(query = "ansicht")]
    pub view: Option<MapView>,
    #[target(query = "hintergrund")]
    pub background: Option<Background>,
    #[target(query = "suche")]
    pub search: Option<Box<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Target)]
pub enum PlanView {
    Edit,
    /// What is to be done in the field to implement the plan, all of it or of one Schacht
    WorkOrder {
        #[target(query = "schacht")]
        schacht: Option<i32>,
    },
    ListOfCabinets,
    Cabinet {
        id: i32,
        #[target(nested)]
        view: CabinetView,
    },
    ListOfCables,
    /// Schächte, ducts and cables on the map, edited there (`pages/map/`); the selected one in
    /// the panel beside it
    Map {
        #[target(params)]
        state: MapState,
        #[target(nested, default)]
        selection: MapSelection,
    },
    ListOfDucts,
    Duct {
        id: i32,
        #[target(nested)]
        view: DuctView,
    },
    ListOfOwners,
    ListOfCabinetTypes,
    /// `id` tells new types apart (see `IdOrNew`), kept in the path so it stays the same
    NewCabinetType {
        id: Uuid,
    },
    CabinetType {
        id: i32,
    },
    /// The delivery to the Leitungskataster (admins), with the part of its map shown
    Leitungskataster {
        #[target(params)]
        map: MapPart,
    },
    /// The automatic sync to Netbox (admins)
    Netbox,
    /// The port usages not fitting their cables (admins, docs/datenpruefung.md)
    Datenpruefung,
    Panel {
        id: i32,
        #[target(nested)]
        view: PanelView,
    },
}

impl PlanView {
    pub fn append_breadcrumbs(&self, plan_id: i32, items: &mut Vec<VNode>) {
        // The area the current page lies in: its entry leads to the area's start page
        let (title, area): (Cow<'static, str>, PlanView) = match self {
            PlanView::Edit => ("Planung bearbeiten".into(), PlanView::Edit),
            PlanView::WorkOrder { .. } => ("Arbeitsauftrag".into(), PlanView::work_order()),
            PlanView::Cabinet { .. } | PlanView::ListOfCabinets | PlanView::Panel { .. } => {
                ("Schacht".into(), PlanView::ListOfCabinets)
            }
            PlanView::ListOfCables => ("Kabel".into(), PlanView::ListOfCables),
            PlanView::Duct { .. } | PlanView::ListOfDucts => {
                ("Trasse".into(), PlanView::ListOfDucts)
            }
            PlanView::Map { .. } => ("Karte".into(), PlanView::map()),
            PlanView::ListOfOwners => ("Eigentümer".into(), PlanView::ListOfOwners),
            PlanView::ListOfCabinetTypes
            | PlanView::NewCabinetType { .. }
            | PlanView::CabinetType { .. } => ("Schachttyp".into(), PlanView::ListOfCabinetTypes),
            PlanView::Leitungskataster { .. } => {
                ("Leitungskataster".into(), PlanView::leitungskataster())
            }
            PlanView::Netbox => ("Netbox".into(), PlanView::Netbox),
            PlanView::Datenpruefung => ("Datenprüfung".into(), PlanView::Datenpruefung),
        };

        // The areas of the plan in groups, each leading to its start page; the baseline plans no
        // changes, so it has no work order
        let planung: &[(&str, PlanView)] = if plan_id == BASELINE_PLAN_ID {
            &[
                ("Planung bearbeiten", PlanView::Edit),
                ("Karte", PlanView::map()),
            ]
        } else {
            &[
                ("Planung bearbeiten", PlanView::Edit),
                ("Arbeitsauftrag", PlanView::work_order()),
                ("Karte", PlanView::map()),
            ]
        };
        let areas: [(&'static str, &[(&str, PlanView)]); 4] = [
            ("Planung", planung),
            (
                "Objekte",
                &[
                    ("Schacht", PlanView::ListOfCabinets),
                    ("Kabel", PlanView::ListOfCables),
                    ("Trasse", PlanView::ListOfDucts),
                ],
            ),
            (
                "Stammdaten",
                &[
                    ("Eigentümer", PlanView::ListOfOwners),
                    ("Schachttyp", PlanView::ListOfCabinetTypes),
                    ("Datenprüfung", PlanView::Datenpruefung),
                ],
            ),
            (
                "Lieferung",
                &[
                    ("Leitungskataster", PlanView::leitungskataster()),
                    ("Netbox", PlanView::Netbox),
                ],
            ),
        ];
        let groups = areas
            .into_iter()
            .map(|(title, views)| MenuEntryGroup {
                title,
                entries: views
                    .iter()
                    .map(|(text, view)| MenuEntry {
                        selected: *view == area,
                        text: (*text).into(),
                        target: AppRoute::Plan {
                            plan_id,
                            view: view.clone(),
                        },
                    })
                    .collect(),
            })
            .collect::<Box<[_]>>();
        items.push(html!(<BreadcrumbItem><MenuDropdown {title} {groups}/></BreadcrumbItem>));

        match self {
            PlanView::Cabinet { id, view } => {
                items.push(
                    html!(<ListCabinet plan_id={plan_id} cabinet_id={*id} view={Some(view.clone())}/>),
                );
            }
            PlanView::Panel { id, view } => {
                items.push(html!(<ListPanel {plan_id} panel_id={*id} view={*view}/>));
            }
            PlanView::NewCabinetType { .. } => {
                items.push(html!(<BreadcrumbItem>{"Neuer Schachttyp"}</BreadcrumbItem>))
            }
            PlanView::CabinetType { id } => {
                items.push(html!(<ListCabinetType {plan_id} typ_id={*id}/>))
            }
            PlanView::Duct { id, view } => {
                items.push(html!(<ListDuct {plan_id} duct_id={*id} view={view.clone()}/>))
            }
            _ => {}
        }
    }
}

impl AppRoute {
    /// Renders the page in PatternFly's page layout: the breadcrumb in a `PageSection` inside
    /// `<main>`, followed by the page, which adds its title and content sections with
    /// `PageLayout`. There is no masthead or sidebar, and unlike PatternFly's `Page` the document
    /// scrolls instead of the main container (`.app-page` in `style.scss`). `RetryScope` lets
    /// an error build it all anew, as the installed app has no reload (`components/recovery.rs`).
    pub fn content(self) -> Html {
        let breadcrumb = self.breadcrumb();
        let role = self.required_role();
        // The hints ask again on every navigation, not when only a page's state changes
        let route = self.without_state();
        let content = match self {
            AppRoute::ListOfPlans => html!(<ListOfPlannings/>),
            AppRoute::Plan { plan_id, view } => view.content(plan_id),
        };
        // After a failed request its error offers to build breadcrumb and page anew
        html! {
            <RetryScope>
                <div class="pf-v6-c-page pf-m-no-sidebar app-page">
                    <div class="pf-v6-c-page__main-container">
                        <main class="pf-v6-c-page__main" id="main-content" tabindex="-1">
                            <PageSection r#type={PageSectionType::Breadcrumbs}>
                                <div class="breadcrumb-bar">{breadcrumb}<BrokenPortUsageHint route={route.clone()}/><NetboxHint {route}/><UserMenu/></div>
                            </PageSection>
                            <RequireRole {role}>{content}</RequireRole>
                        </main>
                    </div>
                </div>
            </RetryScope>
        }
    }
    /// The page without the state kept in its query (`PlanView::without_state`).
    pub fn without_state(&self) -> Self {
        match self {
            AppRoute::ListOfPlans => AppRoute::ListOfPlans,
            AppRoute::Plan { plan_id, view } => AppRoute::Plan {
                plan_id: *plan_id,
                view: view.without_state(),
            },
        }
    }

    /// Role needed for the page: the editors of a Schacht's panels and of a panel need
    /// `Planner`, all other pages can be read by everyone and hide the changes they offer.
    /// Menus leave out the pages the user may not open.
    pub fn required_role(&self) -> Role {
        match self {
            AppRoute::ListOfPlans => Role::Reader,
            AppRoute::Plan { view, .. } => view.required_role(),
        }
    }
    fn breadcrumb(&self) -> Html {
        let mut items = Vec::new();
        items.push(match self {
            AppRoute::ListOfPlans => {
                html!(<ListPlan/>)
            }
            AppRoute::Plan { plan_id, view } => {
                html!(<ListPlan {plan_id} view={view.clone()}/>)
            }
        });
        if let AppRoute::Plan { plan_id, view } = self {
            view.append_breadcrumbs(*plan_id, &mut items);
        }
        // The menu components render their items themselves (`menu::BreadcrumbItem`)
        html! {
            <nav class="pf-v6-c-breadcrumb" aria-label="breadcrumb">
                <ol class="pf-v6-c-breadcrumb__list" role="list">{for items}</ol>
            </nav>
        }
    }
}

impl PlanView {
    /// The map without a selection.
    pub const fn map() -> Self {
        PlanView::map_selecting(MapSelection::Nothing)
    }

    /// The map selecting an object or starting a tool, showing it as it would by itself.
    pub const fn map_selecting(selection: MapSelection) -> Self {
        PlanView::Map {
            state: MapState {
                view: None,
                background: None,
                search: None,
            },
            selection,
        }
    }

    /// The delivery to the Leitungskataster, its map fitted to the network.
    pub const fn leitungskataster() -> Self {
        PlanView::Leitungskataster { map: MapPart::NONE }
    }

    /// The whole work order.
    pub const fn work_order() -> Self {
        PlanView::WorkOrder { schacht: None }
    }

    /// The page without the state kept in its query, e.g. to tell another page from the same
    /// page showing something else.
    pub fn without_state(&self) -> Self {
        match self {
            PlanView::Map { selection, .. } => PlanView::map_selecting(*selection),
            PlanView::WorkOrder { .. } => PlanView::work_order(),
            PlanView::Leitungskataster { .. } => PlanView::leitungskataster(),
            PlanView::Duct { id, view } => PlanView::Duct {
                id: *id,
                view: view.without_state(),
            },
            PlanView::Cabinet { id, view } => PlanView::Cabinet {
                id: *id,
                view: view.without_state(),
            },
            view => view.clone(),
        }
    }

    /// See `AppRoute::required_role`.
    pub fn required_role(&self) -> Role {
        match self {
            PlanView::Cabinet {
                view: CabinetView::Edit { .. },
                ..
            }
            | PlanView::Map {
                selection: MapSelection::NewSchacht | MapSelection::NewDuct | MapSelection::NewCable,
                ..
            }
            | PlanView::Panel {
                view: PanelView::Edit | PanelView::Loop | PanelView::Attach,
                ..
            } => Role::Planner,
            PlanView::NewCabinetType { .. }
            | PlanView::Leitungskataster { .. }
            | PlanView::Netbox
            | PlanView::Datenpruefung => Role::Admin,
            _ => Role::Reader,
        }
    }
    fn content(self, plan_id: i32) -> Html {
        match self {
            PlanView::Edit => html!(<EditPlan {plan_id}/>),
            PlanView::WorkOrder { schacht } => html!(<WorkOrder {plan_id} {schacht}/>),
            PlanView::ListOfCabinets => html! {<ListOfCabinets {plan_id}/>},
            PlanView::Cabinet { id, view } => view.content(plan_id, id),
            PlanView::ListOfCables => html! {<ListOfCables/>},
            PlanView::Panel { id, view } => view.content(plan_id, id),
            PlanView::Map { state, selection } => html!(<Map {plan_id} {selection} {state}/>),
            PlanView::ListOfDucts => html!(<ListOfDucts/>),
            PlanView::ListOfOwners => html!(<ListOfOwners/>),
            PlanView::ListOfCabinetTypes => html!(<ListOfCabinetTypes/>),
            PlanView::NewCabinetType { id } => {
                html!(<CabinetTypeProperties {plan_id} typ={IdOrNew::Temporary(id)}/>)
            }
            PlanView::CabinetType { id } => {
                html!(<CabinetTypeProperties {plan_id} typ={IdOrNew::Id(id)}/>)
            }
            PlanView::Duct { id, view } => view.content(plan_id, id),
            PlanView::Leitungskataster { map } => html!(<Leitungskataster {plan_id} {map}/>),
            PlanView::Netbox => html!(<NetboxPage {plan_id}/>),
            PlanView::Datenpruefung => html!(<PortUsageIssuesPage {plan_id}/>),
        }
    }
}

impl DuctView {
    fn content(self, plan_id: i32, duct_id: i32) -> Html {
        match self {
            DuctView::Show { map } => html!(<ShowDuct {plan_id} {duct_id} {map}/>),
        }
    }

    /// The views in the breadcrumb menu
    pub const ALL: [DuctView; 1] = [DuctView::show()];

    /// The duct, its map fitted to it.
    pub const fn show() -> Self {
        DuctView::Show { map: MapPart::NONE }
    }

    /// The view without the state kept in its query.
    pub fn without_state(&self) -> Self {
        match self {
            DuctView::Show { .. } => DuctView::show(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            DuctView::Show { .. } => "Übersicht",
        }
    }
}

impl CabinetView {
    fn content(self, plan_id: i32, cabinet_id: i32) -> Html {
        match self {
            CabinetView::Overview => html!(<CabinetOverview {plan_id} {cabinet_id}/>),
            CabinetView::Edit { open } => html!(<EditCabinetPanels {plan_id} {cabinet_id} {open}/>),
        }
    }

    /// The views in the breadcrumb menu
    pub fn all() -> [CabinetView; 2] {
        [CabinetView::Overview, CabinetView::edit()]
    }

    /// Its panels, the tree closed.
    pub fn edit() -> Self {
        CabinetView::Edit {
            open: Box::default(),
        }
    }

    /// The view without the state kept in its query.
    pub fn without_state(&self) -> Self {
        match self {
            CabinetView::Overview => CabinetView::Overview,
            CabinetView::Edit { .. } => CabinetView::edit(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            CabinetView::Overview => "Übersicht",
            CabinetView::Edit { .. } => "Panels bearbeiten",
        }
    }
}
