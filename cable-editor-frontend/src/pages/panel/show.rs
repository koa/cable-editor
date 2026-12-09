use crate::components::load::Load;
use crate::components::page_layout::{PageLayout, object_title};
use crate::components::print_page::PrintPageButton;
use crate::components::table::ListTable;
use crate::graphql::authenticated::current_user::Role;
use crate::graphql::authenticated::list_plans::BASELINE_PLAN_ID;
use crate::graphql::authenticated::{local_time, port_label};
use crate::util::get_role;
use crate::util::request;
use crate::{
    components::{
        fiber::FiberNumber,
        jump_links::{JumpLinks, JumpLinksExpandable, JumpLinksItem},
        label_printer::PanelLabelButton,
        links::{CableLink, PanelLink, SchachtLink},
        plan_link::PlanButton,
    },
    error::FrontendError,
    graphql::authenticated::{
        PortType,
        connections::{
            FiberOwnEnd, NOT_ENDING, PlannedPort, PortUsageFragment, Schacht, SignalEnd,
        },
        panel_overview::{PlannedChildPanelOverview, PlannedPanelOverview},
    },
    icons::IconLink,
    pages::router::{PanelView, PlanView},
};
use cable_editor_common::ObjectKind;
use patternfly_yew::prelude::{
    Card, CardBody, CardTitle, Cell, CellContext, Color, ColumnWidth, Divider, Icon, Label, Level,
    TableColumn, TableEntryRenderer, TableHeader, Title, WithBreakpointExt,
};
use std::rc::Rc;
use yew::{
    Callback, Component, Context, Html, Properties, classes, html, html_nested, virtual_dom::VChild,
};

#[derive(Properties, PartialEq, Clone)]
pub struct ShowPanelProps {
    pub plan_id: i32,
    pub panel_id: i32,
}

pub enum Msg {
    FetchData,
    DataFetched(PlannedPanelOverview),
    Error(FrontendError),
}

pub struct ShowPanel {
    plan_id: i32,
    panel_id: i32,
    data: Load<PlannedPanelOverview>,
    /// When the shown data was loaded, printed in the footer
    loaded_at: Option<js_sys::Date>,
}

impl Component for ShowPanel {
    type Message = Msg;
    type Properties = ShowPanelProps;

    fn create(ctx: &Context<Self>) -> Self {
        Self {
            plan_id: ctx.props().plan_id,
            panel_id: ctx.props().panel_id,
            data: Load::Pending,
            loaded_at: None,
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::FetchData => {
                self.data = Load::Pending;
                let plan_id = self.plan_id;
                let panel_id = self.panel_id;
                request(
                    ctx.link(),
                    move |credentials| async move {
                        PlannedPanelOverview::fetch(credentials.as_ref(), plan_id, panel_id).await
                    },
                    move |result| match result {
                        Ok(Some((_plan, panel))) => Msg::DataFetched(panel),
                        Ok(None) => {
                            Msg::Error(FrontendError::not_found(ObjectKind::Panel, panel_id))
                        }
                        Err(error) => Msg::Error(error),
                    },
                );
                true
            }
            Msg::DataFetched(data) => {
                self.data = Load::Loaded(data);
                self.loaded_at = Some(js_sys::Date::new_0());
                true
            }
            Msg::Error(err) => {
                self.data = Load::Failed(err);
                true
            }
        }
    }

    fn changed(&mut self, ctx: &Context<Self>, _old_props: &Self::Properties) -> bool {
        if self.plan_id != ctx.props().plan_id || self.panel_id != ctx.props().panel_id {
            self.plan_id = ctx.props().plan_id;
            self.panel_id = ctx.props().panel_id;
            ctx.link().send_message(Msg::FetchData);
            true
        } else {
            false
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            ctx.link().send_message(Msg::FetchData);
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        html! {
            <PageLayout title={object_title("Verbindungsübersicht", self.data.loaded().and_then(|data| data.panel.name.as_deref()))}>{self.view_content(ctx)}</PageLayout>
        }
    }
}

impl ShowPanel {
    fn view_content(&self, ctx: &Context<Self>) -> Html {
        self.data
            .view(|root_planned| self.view_panel(ctx, root_planned))
    }

    fn view_panel(&self, ctx: &Context<Self>, root_planned: &PlannedPanelOverview) -> Html {
        // Links to the editors of a planned change, not in the current state
        let can_plan = self.plan_id != BASELINE_PLAN_ID && get_role(ctx.link()) >= Role::Planner;

        let schacht = &root_planned.panel.schacht;
        let root_panel = &root_planned.panel;
        // In the order of the tree, as the backend lists them level by level
        let mut child_panels_with_ports = Vec::new();
        in_tree_order(
            &root_planned.all_children_recursive,
            root_panel.id,
            &mut child_panels_with_ports,
        );
        child_panels_with_ports.retain(|c| !c.ports.is_empty());
        let has_root_ports = !root_planned.ports.is_empty();
        let below_root = jump_links(&root_planned.all_children_recursive, root_panel.id);
        let jump_links = if has_root_ports {
            vec![html_nested! {
                <JumpLinksItem
                    href="#panel-root"
                    label={jump_link_label(root_panel.name.as_deref().unwrap_or("Panel"), root_planned.ports.len())}
                >
                    {for below_root}
                </JumpLinksItem>
            }]
        } else {
            below_root
        };
        // Calculate summary metrics
        let total_panels = (if has_root_ports { 1 } else { 0 }) + child_panels_with_ports.len();
        let mut total_ports = if has_root_ports {
            root_planned.ports.len()
        } else {
            0
        };
        let mut used_ports = if has_root_ports {
            count_used_ports(&root_planned.ports)
        } else {
            0
        };
        let mut modified_ports = if has_root_ports {
            count_modified_ports(&root_planned.ports)
        } else {
            0
        };

        for child in &child_panels_with_ports {
            total_ports += child.ports.len();
            used_ports += count_used_ports(&child.ports);
            modified_ports += count_modified_ports(&child.ports);
        }

        html! {
            <div class="panel-overview-container">
                // --- Print Only Header ---
                <div class="print-only panel-overview__print-header">
                    <h1>{"Kabel- & Faser-Dokumentation: Verbindungsübersicht"}</h1>
                    <div>
                        {format!("Schacht: {} | Panel: {}", schacht.name, root_panel.name.as_deref().unwrap_or("-"))}
                    </div>
                </div>

                // --- Screen Navigation & Toolbar ---
                <div class="no-print overview-action-buttons pf-v6-u-mb-md">
                    <PrintPageButton />
                    <PanelLabelButton
                        id={root_panel.id}
                        name={root_panel.name.clone()}
                        parents={root_panel.parent_chain.iter().filter_map(|p| p.name.clone()).collect::<Vec<_>>()}
                    />
                </div>

                // --- Header Summary Card ---
                <Card class="pf-v6-u-mb-lg panel-summary-card">
                    <CardTitle>
                        <div class="overview-header-title">
                            <div>
                                {"Standort: Schacht "}
                                <SchachtLink id={schacht.id} text={schacht.name.clone()}/>
                            </div>
                            <div class="overview-header-badges">
                                if modified_ports > 0 {
                                    <Label color={Color::Orange} icon={Icon::InProgress} label={format!("{modified_ports} Ports geändert")}/>
                                }
                            </div>
                        </div>
                    </CardTitle>
                    <Divider />
                    <CardBody>
                        <div class="overview-stats-grid">
                            <div class="stat-box">
                                <div class="stat-value">{total_panels}</div>
                                <div class="stat-label">
                                    {if total_panels == 1 {
                                        "1 Panel".to_string()
                                    } else {
                                        format!("{total_panels} Panels")
                                    }}
                                </div>
                            </div>
                            <div class="stat-box">
                                <div class="stat-value">{total_ports}</div>
                                <div class="stat-label">{"Ports gesamt"}</div>
                            </div>
                            <div class="stat-box">
                                <div class="stat-value">{used_ports}</div>
                                <div class="stat-label">{format!("Belegt ({:.0}%)", if total_ports > 0 { (used_ports as f64 / total_ports as f64) * 100.0 } else { 0.0 })}</div>
                            </div>
                            <div class="stat-box">
                                <div class="stat-value">{total_ports.saturating_sub(used_ports)}</div>
                                <div class="stat-label">{"Freie Ports"}</div>
                            </div>
                        </div>
                    </CardBody>
                </Card>

                if total_panels > 1 {
                    <div class="no-print pf-v6-u-mb-lg">
                        <Card>
                            <CardBody>
                                // Collapsed on phones, where it would push the ports below the fold
                                <JumpLinks
                                    aria_label="Schnellnavigation"
                                    label="Schnellnavigation"
                                    vertical=true
                                    expandable={[JumpLinksExpandable::Expandable.all(), JumpLinksExpandable::NonExpandable.md()]}
                                >
                                    {for jump_links}
                                </JumpLinks>
                            </CardBody>
                        </Card>
                    </div>
                }

                // --- Root Panel Connections (only if it has ports) ---
                if has_root_ports {
                    <div id="panel-root" class="panel-overview-section pf-v6-u-mb-xl">
                        <div class="panel-section-header">
                            <div class="panel-section-title-wrapper">
                                <Title level={Level::H2} size={patternfly_yew::prelude::Size::Large}>
                                    {Icon::FolderOpen}
                                    <span class="pf-v6-u-ml-sm">
                                        {root_panel.name.as_deref().unwrap_or("Panel")}
                                    </span>
                                </Title>
                            </div>
                            <div class="panel-section-actions">
                                <Label color={Color::Grey} label={format!("{} Ports", root_planned.ports.len())}/>
                            </div>
                        </div>

                        { self.render_ports_table(&root_planned.ports, schacht) }
                    </div>
                }

                // --- Recursive Child Panels Connections (only panels with ports) ---
                { for child_panels_with_ports.iter().map(|child| {
                    let anchor_id = format!("panel-child-{}", child.panel.id);
                    let level = child.panel.parent_chain.len().max(1);
                    let child_id = child.panel.id;
                    let has_direct_ports = child
                        .ports
                        .iter()
                        .any(|p| p.port_type == PortType::Splice || p.port_type == PortType::Connector);
                    let has_direct_loops = child
                        .ports
                        .iter()
                        .any(|p| p.port_type == PortType::Loop);

                    html! {
                        <div id={anchor_id} class={classes!("panel-overview-section", "child-panel-section", format!("hierarchy-level-{}", level), "pf-v6-u-mb-xl")}>
                            <div class="panel-section-header">
                                <div class="panel-section-title-wrapper">
                                    <Title level={Level::H2} size={patternfly_yew::prelude::Size::Large}>
                                        {Icon::AngleDoubleRight}
                                        <span class="pf-v6-u-ml-sm">
                                            <PanelLink id={child_id} text={child.panel.to_string()}/>
                                        </span>
                                    </Title>
                                </div>
                                <div class="panel-section-actions">
                                    <Label color={Color::Teal} label={format!("{} Ports", child.ports.len())}/>
                                    <PanelLabelButton
                                        id={child_id}
                                        name={child.panel.name.clone()}
                                        parents={child.panel.parent_chain.iter().filter_map(|p| p.name.clone()).collect::<Vec<_>>()}
                                    />
                                    if can_plan {
                                        if has_direct_ports {
                                            <PlanButton
                                                to={PlanView::Panel { id: child_id, view: PanelView::Attach }}
                                                label="Fasern auflegen" icon={html!(<IconLink/>)} class="no-print"
                                            />
                                        }
                                        if has_direct_loops {
                                            <PlanButton
                                                to={PlanView::Panel { id: child_id, view: PanelView::Loop }}
                                                label="Loops verbinden" icon={html!({Icon::Redo})} class="no-print"
                                            />
                                        }
                                    }
                                </div>
                            </div>

                            { self.render_ports_table(&child.ports, schacht) }
                        </div>
                    }
                })}

                if total_ports == 0 {
                    <Card class="empty-panel-card pf-v6-u-mb-xl">
                        <CardBody>
                            <div class="pf-v6-u-text-align-center pf-v6-u-text-color-subtle pf-v6-u-p-lg">
                                {Icon::ExclamationTriangle}
                                <span class="pf-v6-u-ml-sm">{"Keine Ports auf diesen Panels vorhanden."}</span>
                            </div>
                        </CardBody>
                    </Card>
                }

                // --- Print Footer ---
                <div class="print-only panel-overview__print-footer">
                    {format!(
                        "Datenstand {} | Kabel-Editor Dokumentation",
                        self.loaded_at.as_ref().map(local_time).unwrap_or_default()
                    )}
                </div>
            </div>
        }
    }

    fn render_ports_table(&self, ports: &[PlannedPort], schacht: &Schacht) -> Html {
        let mut sorted_ports = ports.to_vec();
        sorted_ports.sort_by_key(|p| p.order_number);
        let rows: Vec<PortRow> = sorted_ports
            .iter()
            .filter_map(|port| self.port_row(port, schacht))
            .collect();
        let header = html_nested! {
            <TableHeader<Columns>>
                <TableColumn<Columns> label="Port / Faser" index={Columns::Port} width={ColumnWidth::Percent(20)}/>
                <TableColumn<Columns> label="Front-Belegung" index={Columns::Front} width={ColumnWidth::Percent(35)}/>
                <TableColumn<Columns> label="Status" index={Columns::Flow} width={ColumnWidth::Percent(10)} center=true/>
                <TableColumn<Columns> label="Back-Belegung" index={Columns::Back} width={ColumnWidth::Percent(35)}/>
            </TableHeader<Columns>>
        };
        let row_class = Callback::from(|row: PortRow| {
            classes!("port-row", row.modified.then_some("modified-row"))
        });

        html! {
            <ListTable<Columns, PortRow>
                {header}
                rows={Rc::new(rows)}
                empty={if ports.is_empty() { "Keine Ports auf diesem Panel." } else { "Keine Loops belegt." }}
                printable=true
                {row_class}
                class="panel-connections-table"
            />
        }
    }

    /// The row of a port, none for an unused loop
    fn port_row(&self, port: &PlannedPort, schacht: &Schacht) -> Option<PortRow> {
        let port_label = port_label(port.label.as_deref(), port.order_number).into_owned();

        let (type_text, type_color) = port_type_label(port.port_type);
        let loop_fiber = if port.port_type == PortType::Loop {
            // An unused loop has no row
            Some(
                port.front_usage
                    .as_ref()
                    .and_then(|u| u.fiber.as_ref())
                    .or_else(|| port.back_usage.as_ref().and_then(|u| u.fiber.as_ref()))?,
            )
        } else {
            None
        };

        let is_modified = port
            .front_usage
            .as_ref()
            .is_some_and(|u| u.modified_in_plan)
            || port.back_usage.as_ref().is_some_and(|u| u.modified_in_plan);

        let flow_icon = match port.port_type {
            PortType::Loop => {
                let title = if let Some(fiber_info) = loop_fiber {
                    format!(
                        "Schleife / Loop: Bündel {}, Faser {}",
                        fiber_info.bundle, fiber_info.fiber
                    )
                } else {
                    "Schleife / Loop".to_string()
                };
                html! {
                    <span class="flow-badge loop-flow" {title}>
                        {Icon::Redo}
                    </span>
                }
            }
            _ => {
                let has_front = port.front_usage.as_ref().and_then(|u| u.fiber).is_some();
                let has_back = port.back_usage.as_ref().and_then(|u| u.fiber).is_some();
                if has_front && has_back {
                    html! {
                        <span class="flow-badge connected-flow" title="Beidseitig durchverbunden">
                            {Icon::ArrowRight}
                        </span>
                    }
                } else if has_front || has_back {
                    html! {
                        <span class="flow-badge partial-flow" title="Einseitig belegt">
                            {Icon::AngleRight}
                        </span>
                    }
                } else {
                    html! {
                        <span class="flow-badge empty-flow" title="Unbelegt">
                            {"—"}
                        </span>
                    }
                }
            }
        };

        let port_identity = if let Some(fiber_info) = loop_fiber {
            html! {
                <div class="port-identity">
                    <div class="port-name-wrapper">
                        <FiberNumber bundle={fiber_info.bundle} fiber={fiber_info.fiber}/>
                        if is_modified {
                            <span class="modified-dot" title="In dieser Planung geändert" />
                        }
                    </div>
                    <div class="pf-v6-u-mt-xs pf-v6-u-display-flex pf-v6-u-align-items-center">
                        <Label color={type_color} label={type_text}/>
                        <span class="pf-v6-u-font-size-xs pf-v6-u-text-color-subtle pf-v6-u-ml-xs">
                            {format!("(#{})", port.order_number)}
                        </span>
                    </div>
                </div>
            }
        } else {
            html! {
                <div class="port-identity">
                    <div class="port-name-wrapper">
                        <span class="port-number-badge">{format!("#{}", port.order_number)}</span>
                        <strong class="port-label-text">{port_label}</strong>
                        if is_modified {
                            <span class="modified-dot" title="In dieser Planung geändert" />
                        }
                    </div>
                    <div class="pf-v6-u-mt-xs">
                        <Label color={type_color} label={type_text}/>
                    </div>
                </div>
            }
        };

        Some(PortRow {
            identity: port_identity,
            front: self.render_connection_cell(port.front_usage.as_ref(), schacht, "Front"),
            flow: flow_icon,
            back: self.render_connection_cell(port.back_usage.as_ref(), schacht, "Back"),
            modified: is_modified,
        })
    }

    fn render_connection_cell(
        &self,
        usage_opt: Option<&PortUsageFragment>,
        schacht: &Schacht,
        _side_name: &str,
    ) -> Html {
        let Some(usage) = usage_opt else {
            return html! {
                <div class="slot-empty">
                    <span class="empty-dash">{"—"}</span>
                    <span class="empty-text">{"Frei"}</span>
                </div>
            };
        };

        let Some(fiber_info) = &usage.fiber else {
            return html! {
                <div class="slot-empty">
                    <span class="empty-dash">{"—"}</span>
                    <span class="empty-text">{"Frei"}</span>
                </div>
            };
        };

        let cable_end = schacht
            .all_cables()
            .find(|c| c.cable.id == fiber_info.cable.id);

        let cable_name = cable_end
            .map(|c| c.cable.name.clone())
            .unwrap_or_else(|| format!("Kabel {}", fiber_info.cable.id));

        let far_schacht = cable_end.and_then(|c| c.path.as_ref().map(|path| &path.far_schacht));

        // Find specific fiber end to get other end termination details
        let fiber_own_end = cable_end.and_then(|c| {
            c.fibers
                .iter()
                .find(|f| f.bundle == fiber_info.bundle && f.fiber == fiber_info.fiber)
        });

        let destination = cable_end_port(fiber_own_end);
        // Usages not fitting their cable (docs/datenpruefung.md)
        let problem = if far_schacht.is_none() {
            Some(NOT_ENDING)
        } else if fiber_own_end.is_none() {
            Some("⚠ das Kabel hat diese Faser nicht")
        } else {
            None
        };

        html! {
            <div class="slot-assigned">
                <div class="slot-cable-row">
                    <span class="cable-name">
                        <CableLink id={fiber_info.cable.id} text={cable_name}/>
                    </span>
                    if let Some(far_schacht) = far_schacht {
                        <span class="cable-far-schacht pf-v6-u-font-size-xs pf-v6-u-text-color-subtle">
                            {" ➔ "}
                            <SchachtLink id={far_schacht.id} text={far_schacht.name.clone()}/>
                        </span>
                    }
                    if usage.modified_in_plan {
                        <span class="modified-badge no-print" title="In dieser Planung geändert">
                            {Icon::InProgress}
                        </span>
                    }
                </div>
                <div class="slot-fiber-row pf-v6-u-my-xs">
                    <FiberNumber bundle={fiber_info.bundle} fiber={fiber_info.fiber}/>
                </div>
                if let Some(problem) = problem {
                    <div class="pf-v6-u-font-size-xs pf-v6-u-text-color-status-warning">{problem}</div>
                }
                if let Some(dest) = destination {
                    {view_destination(dest)}
                }
            </div>
        }
    }
}

fn count_used_ports(ports: &[PlannedPort]) -> usize {
    ports
        .iter()
        .filter(|p| {
            p.front_usage.as_ref().and_then(|u| u.fiber).is_some()
                || p.back_usage.as_ref().and_then(|u| u.fiber).is_some()
        })
        .count()
}

fn count_modified_ports(ports: &[PlannedPort]) -> usize {
    ports
        .iter()
        .filter(|p| {
            p.front_usage.as_ref().is_some_and(|u| u.modified_in_plan)
                || p.back_usage.as_ref().is_some_and(|u| u.modified_in_plan)
        })
        .count()
}

/// The panels below `parent` in the order of the tree, depth first
fn in_tree_order<'a>(
    all: &'a [PlannedChildPanelOverview],
    parent: i32,
    out: &mut Vec<&'a PlannedChildPanelOverview>,
) {
    for child in all.iter().filter(|c| c.panel.parent_id == Some(parent)) {
        out.push(child);
        in_tree_order(all, child.panel.id, out);
    }
}

/// The jump links to the panels with ports below `parent`, nested like the panels; a panel
/// without ports has no section, its children take its place
fn jump_links(all: &[PlannedChildPanelOverview], parent: i32) -> Vec<VChild<JumpLinksItem>> {
    let mut items = Vec::new();
    for child in all.iter().filter(|c| c.panel.parent_id == Some(parent)) {
        let below = jump_links(all, child.panel.id);
        if child.ports.is_empty() {
            items.extend(below);
        } else {
            let name = child.panel.name.as_deref().unwrap_or("Kassette");
            items.push(html_nested! {
                <JumpLinksItem
                    href={format!("#panel-child-{}", child.panel.id)}
                    label={jump_link_label(name, child.ports.len())}
                >
                    {for below}
                </JumpLinksItem>
            });
        }
    }
    items
}

fn jump_link_label(name: &str, ports: usize) -> Html {
    html! {
        <>
            {name.to_string()}
            <span class="pf-v6-u-ml-sm pf-v6-u-text-color-subtle">{format!("({ports} Ports)")}</span>
        </>
    }
}

/// Where the fiber ends: the last port the signal reaches or, running on from it, the cable end
/// whose fiber is on no port
fn view_destination(end: &SignalEnd) -> Html {
    let last_port = end.last_port();
    let port_link = html!(<PanelLink id={last_port.panel.id} text={last_port.to_string()}/>);
    html! {
        <div class="slot-destination-row pf-v6-u-font-size-xs">
            <span class="destination-icon">{Icon::ArrowRight}</span>
            {" "}
            <span class="destination-text">
                if let Some(open) = &end.open_fiber {
                    if let Some(schacht) = &end.open_schacht {
                        <SchachtLink id={schacht.id} text={schacht.name.clone()}/>{", "}
                    }
                    <CableLink id={open.cable.id} text={open.cable.name.clone()}/>
                    {format!(" {}-{} nicht aufgelegt", open.bundle, open.fiber)}
                    <div class="pf-v6-u-text-color-subtle">{"über "}{port_link}</div>
                } else {
                    {port_link}
                }
            </span>
        </div>
    }
}

/// Where the fiber ends on its other end, if used there.
fn cable_end_port(option: Option<&FiberOwnEnd>) -> Option<&SignalEnd> {
    option
        .and_then(|f| f.other_end.as_ref())
        .and_then(|e| e.used_port.as_ref())
        .and_then(|p| p.panel_side_end.as_ref())
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Columns {
    Port,
    Front,
    Flow,
    Back,
}

/// A port with its cells
#[derive(Clone)]
struct PortRow {
    identity: Html,
    front: Html,
    flow: Html,
    back: Html,
    /// Changed in the plan shown
    modified: bool,
}

impl TableEntryRenderer<Columns> for PortRow {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Port => Cell::new(self.identity.clone()),
            Columns::Front => Cell::new(self.front.clone()),
            Columns::Flow => Cell::new(self.flow.clone()),
            Columns::Back => Cell::new(self.back.clone()),
        }
    }
}

/// The name of a port type and the colour of its label
fn port_type_label(port_type: PortType) -> (&'static str, Color) {
    match port_type {
        PortType::Splice => ("Spleiss", Color::Green),
        PortType::Connector => ("Stecker", Color::Teal),
        PortType::Loop => ("Loop", Color::Purple),
    }
}

#[cfg(test)]
mod tests {
    use super::in_tree_order;
    use crate::graphql::authenticated::panel_overview::{
        ChildPanelDetail, PlannedChildPanelOverview,
    };

    fn panel(id: i32, parent_id: i32) -> PlannedChildPanelOverview {
        PlannedChildPanelOverview {
            panel: ChildPanelDetail {
                id,
                name: None,
                parent_id: Some(parent_id),
                parent_order: None,
                parent_chain: Vec::new(),
            },
            ports: Vec::new(),
        }
    }

    #[test]
    fn sections_follow_the_tree() {
        // As the backend lists them, level by level: 2 and 3 below the root 1, 4 below 2
        let all = [panel(2, 1), panel(3, 1), panel(4, 2)];
        let mut ordered = Vec::new();
        in_tree_order(&all, 1, &mut ordered);
        let ids: Vec<i32> = ordered.iter().map(|c| c.panel.id).collect();
        assert_eq!(ids, [2, 4, 3]);
    }
}
