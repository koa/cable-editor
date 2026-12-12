use crate::components::details::{OnMapButton, SchachtProperties, TypName};
use crate::components::load::Load;
use crate::util::request;
use crate::{
    components::{
        label_printer::{LabelText, PanelLabelButton, PrintLabelButton, check_printer_supported},
        links::{CableLink, PanelLink, SchachtLink},
        page_layout::{PageLayout, object_title},
        plan_link::PlanButton,
        table::ListTable,
    },
    error::FrontendError,
    geo::coordinates::format_lv95,
    graphql::authenticated::schacht_cables::{SchachtCableEnd, SchachtCables, SchachtPanelEntry},
    pages::router::{CabinetView, MapSelection, PlanView},
    util::get_role,
};
use patternfly_yew::prelude::{
    Cell, CellContext, DescriptionGroup, Level, TableColumn, TableEntryRenderer, TableHeader, Title,
};
use std::rc::Rc;
use yew::{Component, Context, Html, Properties, html, html::IntoPropValue, html_nested};

#[derive(Properties, PartialEq)]
pub struct CabinetOverviewProps {
    pub plan_id: i32,
    pub cabinet_id: i32,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Columns {
    Cable,
    Destination,
    Label,
    Print,
}

impl TableEntryRenderer<Columns> for SchachtCableEnd {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Cable => {
                Cell::new(html!(<CableLink id={self.cable.id} text={self.cable.name.clone()}/>))
            }
            Columns::Destination => Cell::new(html!(if let Some(path) = &self.path {
                <SchachtLink id={path.far_schacht.id} text={path.far_schacht.name.clone()}/>
            })),
            Columns::Label => Cell::new(self.label_text().into_prop_value()),
            Columns::Print => Cell::new(
                html!(<PrintLabelButton texts={LabelText::single(self.label_text())} compact=true/>),
            ),
        }
    }
}

/// Panel of the Schacht linking to its connection overview, with its label.
fn view_panel(panel: &SchachtPanelEntry) -> Html {
    let name = panel
        .name
        .clone()
        .unwrap_or_else(|| format!("Panel {}", panel.id));
    // Indented by its depth below the root panels
    let class = format!(
        "pf-v6-c-data-list__cell schacht-panels__name schacht-panels__name--depth-{}",
        panel.parents.len().min(4)
    );
    html! {
        <li class="pf-v6-c-data-list__item" key={panel.id}>
            <div class="pf-v6-c-data-list__item-row">
                <div class="pf-v6-c-data-list__item-content">
                    <div {class}>
                        <PanelLink id={panel.id} text={name}/>
                        if panel.port_count > 0 {
                            <span class="pf-v6-u-ml-sm pf-v6-u-text-color-subtle">
                                {format!("{} Ports", panel.port_count)}
                            </span>
                        }
                    </div>
                </div>
                <div class="pf-v6-c-data-list__item-action">
                    <PanelLabelButton
                        id={panel.id}
                        name={panel.name.clone()}
                        parents={panel.parents.clone()}
                        compact=true
                    />
                </div>
            </div>
        </li>
    }
}

/// Schacht overview: panels and cables ending here, its properties.
pub struct CabinetOverview {
    /// `None` while loading
    schacht: Load<SchachtCables>,
    /// The cables of `schacht`, sorted by name
    cables: Rc<Vec<SchachtCableEnd>>,
    printing: bool,
}

pub enum Msg {
    Fetch,
    Loaded(Result<SchachtCables, FrontendError>),
    PrinterSupported(bool),
}

impl Component for CabinetOverview {
    type Message = Msg;
    type Properties = CabinetOverviewProps;

    fn create(ctx: &Context<Self>) -> Self {
        ctx.link().send_message(Msg::Fetch);
        check_printer_supported(ctx.link(), Msg::PrinterSupported);
        Self {
            schacht: Load::Pending,
            cables: Rc::default(),
            printing: false,
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Fetch => {
                let cabinet_id = ctx.props().cabinet_id;
                request(
                    ctx.link(),
                    move |credentials| async move {
                        SchachtCables::fetch(credentials.as_ref(), cabinet_id).await
                    },
                    Msg::Loaded,
                );
                false
            }
            Msg::Loaded(schacht) => {
                let mut cables = schacht
                    .as_ref()
                    .map(|s| s.cables.clone())
                    .unwrap_or_default();
                cables.sort_by(|a, b| a.cable.name.cmp(&b.cable.name));
                self.cables = Rc::new(cables);
                self.schacht = Load::from(schacht);
                true
            }
            Msg::PrinterSupported(printing) => {
                self.printing = printing;
                true
            }
        }
    }

    fn changed(&mut self, ctx: &Context<Self>, old_props: &Self::Properties) -> bool {
        if ctx.props().cabinet_id != old_props.cabinet_id {
            self.schacht = Load::Pending;
            ctx.link().send_message(Msg::Fetch);
        }
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        // The view's name in the breadcrumb, like every page's title
        let title = object_title(
            CabinetView::Overview.title(),
            self.schacht.loaded().map(|schacht| &schacht.name),
        );
        // On the map its properties, here its panels: both open the Schacht's editors
        let role = get_role(ctx.link());
        let edit_panels = PlanView::Cabinet {
            id: ctx.props().cabinet_id,
            view: CabinetView::edit(),
        };
        let actions = self
            .schacht
            .loaded()
            .map(|schacht| {
                let on_map =
                    html!(<OnMapButton selection={MapSelection::Schacht { id: schacht.id }} {role}/>);
                let panels = (role >= edit_panels.required_role())
                    .then(|| html!(<PlanButton to={edit_panels} label="Panels bearbeiten"/>));
                [Some(on_map), panels].into_iter().flatten().collect::<Vec<_>>()
            })
            .unwrap_or_default();
        html! {
            <PageLayout {title} {actions}>{self.schacht.view(|schacht| self.view_schacht(schacht))}</PageLayout>
        }
    }
}

impl CabinetOverview {
    fn view_schacht(&self, schacht: &SchachtCables) -> Html {
        let header = html_nested! {
            <TableHeader<Columns>>
                <TableColumn<Columns> label="Kabel" index={Columns::Cable}/>
                <TableColumn<Columns> label="Ziel" index={Columns::Destination}/>
                <TableColumn<Columns> label="Etikett" index={Columns::Label}/>
                { for self.printing.then(|| html_nested!(<TableColumn<Columns> index={Columns::Print}/>)) }
            </TableHeader<Columns>>
        };
        let panels = schacht.panels();
        let position = match schacht.position {
            Some(point) => format!("{} / {}", format_lv95(point.e), format_lv95(point.n)),
            None => "keine".to_string(),
        };
        html! {
            <>
                <Title level={Level::H2}>{"Eigenschaften"}</Title>
                // Edited on the map, also in the field (docs/karten-editor.md)
                <SchachtProperties
                    typ={schacht.typ.as_ref().map(|typ| TypName { id: typ.id, name: typ.name.clone().unwrap_or_default().into() })}
                    owner={schacht.owner.name.clone()}
                    {position}
                    lagebestimmung={schacht.lagebestimmung}
                >
                    <DescriptionGroup term="Geändert">{schacht.changed_at.local()}</DescriptionGroup>
                </SchachtProperties>
                <div class="cabinet-overview__lists pf-v6-u-mt-lg">
                    <div>
                        <Title level={Level::H2}>{"Panels"}</Title>
                        if panels.is_empty() {
                            <p class="pf-v6-u-text-color-subtle">{"Keine Panels im Schacht."}</p>
                        } else {
                            <ul class="pf-v6-c-data-list pf-m-compact schacht-panels" role="list" aria-label="Panels">
                                {for panels.iter().map(view_panel)}
                            </ul>
                        }
                    </div>
                    <div>
                        <Title level={Level::H2}>{"Kabel"}</Title>
                        <ListTable<Columns, SchachtCableEnd>
                            {header}
                            rows={self.cables.clone()}
                            empty="Keine Kabel enden in diesem Schacht."
                        />
                    </div>
                </div>
            </>
        }
    }
}
