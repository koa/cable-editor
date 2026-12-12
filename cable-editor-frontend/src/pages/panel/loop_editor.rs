use crate::components::changed::ChangedMark;
use crate::components::load::Load;
use crate::components::page_layout::{PageLayout, object_title};
use crate::components::save_actions::{SaveActions, Saving};
use crate::components::unsaved::Unsaved;
use crate::graphql::authenticated::{CableId, CableSize};
use crate::pages::{panel::not_offered, router::PanelView};
use crate::util::request;
use crate::{
    components::{fiber::FiberNumber, table::ListTable},
    error::FrontendError,
    graphql::authenticated::{
        PortSide, PortType,
        connections::{
            CableEnd, Fiber, FiberKeyInput, PlannedPanel, PlannedPort, PortUsageFragment,
            PortUsageInput, UpdatePortUsage,
        },
    },
    icons::{IconFiberConnected, IconFiberCut, IconLink, IconUnlink},
    util::{toast_error, toast_success},
};
use cable_editor_common::ObjectKind;

use crate::components::select::Select;
use crate::graphql::authenticated::connections::{FiberOwnEnd, PortUsageUpdateAction, SignalEnd};
use itertools::Itertools;
use patternfly_yew::prelude::{
    Alert, AlertType, Button, ButtonVariant, Cell, CellContext, ColumnWidth, FormGroup, Grid,
    GridItem, Icon, Switch, TableColumn, TableEntryRenderer, TableHeader,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
};
use yew::{Callback, Component, Context, Html, Properties, html, html_nested};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Columns {
    Fiber,
    Status,
    Actions,
    TerminationA,
    TerminationB,
}

/// Option of the cable selects, keyed by the cable id
fn cable_option(cable: &CableEnd) -> (i32, String) {
    (
        cable.cable.id,
        format!(
            "{} ({}×{}) nach {}",
            cable.cable.name,
            cable.cable.bundle_count,
            cable.cable.fiber_count,
            cable.destination()
        ),
    )
}

#[derive(Clone, PartialEq, Debug, Copy)]
pub enum FiberStatus {
    Free,
    Looped,
    UsedElsewhere,
}
#[derive(Clone, PartialEq, Debug)]
struct FiberData {
    status: FiberStatus,
    modified_in_plan: bool,
    reset: bool,
    end_port_a: FarEnd,
    end_port_b: FarEnd,
}

/// Where a looped fiber ends beyond the other end of its cable
#[derive(Clone, PartialEq, Debug)]
enum FarEnd {
    /// The cable doesn't end in this Schacht, its other end isn't known
    Unknown,
    /// Not on a port at the cable's other end
    NotAttached,
    Signal(SignalEnd),
}

impl FarEnd {
    fn of(fiber: Option<&FiberOwnEnd>) -> Self {
        match fiber.and_then(|f| f.other_end.as_ref()) {
            None => Self::Unknown,
            Some(end) => end
                .used_port
                .as_ref()
                .and_then(|p| p.panel_side_end.clone())
                .map_or(Self::NotAttached, Self::Signal),
        }
    }
}

/// A row of the matrix: one fiber
#[derive(Clone, PartialEq)]
struct FiberLoopEntry {
    pub bundle: i32,
    pub fiber: i32,
    pub data: FiberData,
    pub on_toggle: Callback<(i32, i32, bool)>,
    pub reset: Callback<(i32, i32)>,
}

impl TableEntryRenderer<Columns> for FiberLoopEntry {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Fiber => {
                Cell::new(html!(<FiberNumber bundle={self.bundle} fiber={self.fiber}/>))
            }
            Columns::Status => {
                let (icon, text) = match &self.data.status {
                    FiberStatus::Free => (html!(<IconFiberCut/>), "Frei "),
                    FiberStatus::Looped => (html!(<IconFiberConnected/>), "Verbunden "),
                    FiberStatus::UsedElsewhere => (Icon::Ban.as_html(), "Anderweitig belegt "),
                };
                let marker =
                    (self.data.modified_in_plan && !self.data.reset).then(|| html!(<ChangedMark/>));
                let node = html! {
                    <>
                        {icon} <span class="pf-v6-u-ml-sm">{text}</span> {marker}
                    </>
                };
                Cell::new(node)
            }
            Columns::Actions => {
                let bundle = self.bundle;
                let fiber = self.fiber;
                let reset_button = if self.data.modified_in_plan && !self.data.reset {
                    let cb = self.reset.clone();
                    let onclick = Callback::from(move |_| cb.emit((bundle, fiber)));
                    Some(html! {
                            <Button variant={ButtonVariant::DangerSecondary} {onclick} icon={Icon::Redo}>
                                {"Planung zurücksetzen"}
                            </Button>
                    })
                } else {
                    None
                };

                match self.data.status {
                    FiberStatus::Free => {
                        let on_loop = {
                            let cb = self.on_toggle.clone();
                            Callback::from(move |_| cb.emit((bundle, fiber, true)))
                        };
                        Cell::new(html!(
                            <>
                            <Button variant={ButtonVariant::Secondary} onclick={on_loop}>
                                <IconLink/> <span class="pf-v6-u-ml-sm">{"Verbinden"}</span>
                            </Button>
                            {reset_button}
                            </>
                        ))
                    }
                    FiberStatus::Looped => {
                        let on_unloop = {
                            let cb = self.on_toggle.clone();
                            Callback::from(move |_| cb.emit((bundle, fiber, false)))
                        };
                        Cell::new(html!(
                            <>
                            <Button variant={ButtonVariant::DangerSecondary} onclick={on_unloop}>
                                <IconUnlink/> <span class="pf-v6-u-ml-sm">{"Auftrennen"}</span>
                            </Button>
                            {reset_button}
                            </>
                        ))
                    }
                    // A fiber used elsewhere can't be looped: no action, the status says why
                    FiberStatus::UsedElsewhere => Cell::new(html!(<>{reset_button}</>)),
                }
            }
            Columns::TerminationA | Columns::TerminationB => {
                let end_port = if let Columns::TerminationA = context.column {
                    &self.data.end_port_a
                } else {
                    &self.data.end_port_b
                };
                Cell::new(match end_port {
                    FarEnd::Unknown => html!("–"),
                    FarEnd::NotAttached => {
                        html!(<span class="pf-v6-u-text-color-subtle">{"nicht aufgelegt"}</span>)
                    }
                    FarEnd::Signal(end) => html!(end.to_string()),
                })
            }
        }
    }
}

#[derive(Properties, PartialEq, Clone)]
pub struct LoopPortEditorProps {
    pub plan_id: i32,
    pub panel_id: i32,
}

pub struct LoopPortEditor {
    current_situation: Load<PlannedPanel>,
    cable_a: Option<CableEnd>,
    cable_b: Option<CableEnd>,

    // The fibers' states, by (bundle, fiber)
    fiber_states: BTreeMap<(i32, i32), FiberData>,

    saving: bool,
    missing_port_count: usize,
    /// Also the fibers used elsewhere, which can't be looped
    show_used: bool,
    unsaved: Unsaved,
}

pub enum Msg {
    FetchData,
    DataFetched(Option<PlannedPanel>),
    SelectCableA(i32),
    SelectCableB(i32),
    ToggleFiber(i32, i32, bool),
    Save,
    Saved,
    Error(FrontendError),
    /// Saving failed: the input stays, the error is a toast
    SaveFailed(FrontendError),
    PrepareLoopStates,
    ResetFiber(i32, i32),
    ShowUsed(bool),
}

impl Component for LoopPortEditor {
    type Message = Msg;
    type Properties = LoopPortEditorProps;

    fn create(ctx: &Context<Self>) -> Self {
        Self {
            current_situation: Load::Pending,
            cable_a: None,
            cable_b: None,
            fiber_states: BTreeMap::new(),
            saving: false,
            missing_port_count: 0,
            show_used: false,
            unsaved: Unsaved::new(ctx.link()),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::FetchData => {
                self.current_situation = Load::Pending;
                let plan_id = ctx.props().plan_id;
                let panel_id = ctx.props().panel_id;
                let scope = ctx.link().clone();

                request(
                    &scope,
                    move |credentials| async move {
                        PlannedPanel::fetch_situation(credentials.as_ref(), plan_id, panel_id).await
                    },
                    |result| result.map_or_else(Msg::Error, Msg::DataFetched),
                );
                true
            }
            Msg::SelectCableA(cable_id) => {
                if let Some(data) = self.current_situation.loaded() {
                    let found_cable = data
                        .panel
                        .schacht
                        .all_cables()
                        .find(|c| c.cable.id == cable_id)
                        .cloned();
                    if let Some(found) = &found_cable
                        && let Some(other_cable) = data
                            .panel
                            .schacht
                            .all_cables()
                            .filter(|c| {
                                c.cable.id != cable_id
                                    && c.cable.bundle_count == found.cable.bundle_count
                                    && c.cable.fiber_count == found.cable.fiber_count
                            })
                            .exactly_one()
                            .ok()
                            .cloned()
                    {
                        self.cable_b = Some(other_cable);
                        ctx.link().send_message(Msg::PrepareLoopStates);
                    }
                    self.cable_a = found_cable;
                }

                true
            }
            Msg::SelectCableB(cable_id) => {
                if let Some(data) = self.current_situation.loaded() {
                    self.cable_b = data
                        .panel
                        .schacht
                        .all_cables()
                        .find(|c| c.cable.id == cable_id)
                        .cloned();
                    ctx.link().send_message(Msg::PrepareLoopStates);
                }
                true
            }
            Msg::ResetFiber(bundle, fiber) => {
                if let (Some(data), Some(global_data)) = (
                    self.fiber_states.get_mut(&(bundle, fiber)),
                    self.current_situation.loaded(),
                ) {
                    let mut state = FiberStatus::Free;
                    for port in &global_data.ports {
                        for port_fiber in port
                            .current_front_usage
                            .iter()
                            .chain(&port.current_back_usage)
                            .filter_map(|p| p.fiber.as_ref())
                        {
                            if port_fiber.bundle == bundle && port_fiber.fiber == fiber {
                                state = FiberStatus::Looped;
                            }
                        }
                    }
                    data.status = state;
                    data.reset = true;
                }
                true
            }
            Msg::ToggleFiber(bundle, fiber, should_loop) => {
                if let Some(state) = self.fiber_states.get_mut(&(bundle, fiber)) {
                    state.status = if should_loop {
                        FiberStatus::Looped
                    } else {
                        FiberStatus::Free
                    };
                    state.modified_in_plan = true;
                    state.reset = false;
                }
                true
            }
            Msg::Save => {
                self.saving = true;
                let scope = ctx.link().clone();
                let _plan_id = ctx.props().plan_id;

                if let (
                    Some(PlannedPanel { ports, .. }),
                    Some(CableEnd {
                        cable: CableSize { id: cable_a_id, .. },
                        ..
                    }),
                    Some(CableEnd {
                        cable: CableSize { id: cable_b_id, .. },
                        ..
                    }),
                ) = (
                    self.current_situation.loaded(),
                    &self.cable_a,
                    &self.cable_b,
                ) {
                    let mut to_loop: Box<[(i32, i32)]> = self
                        .fiber_states
                        .iter()
                        .filter_map(|(&(b, f), status)| {
                            if matches!(status.status, FiberStatus::Looped) {
                                Some((b, f))
                            } else {
                                None
                            }
                        })
                        .collect();
                    to_loop.sort();
                    let mut updates = Vec::with_capacity(to_loop.len() * 2);
                    let mut available_ports = ports.iter();
                    let mut missing_port_count = 0;
                    for (bundle, fiber) in to_loop {
                        if let Some(port) = available_ports.next() {
                            if port.front_usage.as_ref().and_then(|u| u.fiber.as_ref())
                                != Some(&Fiber {
                                    bundle,
                                    fiber,
                                    cable: CableId { id: *cable_a_id },
                                })
                            {
                                updates.push(PortUsageInput {
                                    port_id: port.id,
                                    side: PortSide::FRONT,
                                    fiber: PortUsageUpdateAction::Attach(FiberKeyInput {
                                        cable_id: *cable_a_id,
                                        bundle,
                                        fiber,
                                    }),
                                })
                            }
                            if port.back_usage.as_ref().and_then(|u| u.fiber.as_ref())
                                != Some(&Fiber {
                                    bundle,
                                    fiber,
                                    cable: CableId { id: *cable_b_id },
                                })
                            {
                                updates.push(PortUsageInput {
                                    port_id: port.id,
                                    side: PortSide::BACK,
                                    fiber: PortUsageUpdateAction::Attach(FiberKeyInput {
                                        cable_id: *cable_b_id,
                                        bundle,
                                        fiber,
                                    }),
                                })
                            }
                        } else {
                            missing_port_count += 1;
                        }
                    }
                    self.missing_port_count = missing_port_count;
                    for remaining_port in available_ports {
                        if remaining_port.front_usage.is_some() {
                            updates.push(PortUsageInput {
                                port_id: remaining_port.id,
                                side: PortSide::FRONT,
                                fiber: PortUsageUpdateAction::Remove(true),
                            });
                        }
                        if remaining_port.back_usage.is_some() {
                            updates.push(PortUsageInput {
                                port_id: remaining_port.id,
                                side: PortSide::BACK,
                                fiber: PortUsageUpdateAction::Remove(true),
                            });
                        }
                    }

                    if updates.is_empty() {
                        scope.send_message(Msg::Saved);
                    } else {
                        let update = UpdatePortUsage {
                            plan_id: ctx.props().plan_id,
                            usages: updates,
                        };
                        request(
                            &scope,
                            move |credentials| async move { update.store(credentials.as_ref()).await },
                            |result| result.map_or_else(Msg::SaveFailed, |_| Msg::Saved),
                        );
                    }
                }
                true
            }
            Msg::Saved => {
                self.saving = false;
                toast_success(ctx.link(), "Verbindungen gespeichert");
                ctx.link().send_message(Msg::FetchData);
                true
            }
            Msg::SaveFailed(error) => {
                self.saving = false;
                toast_error(
                    ctx.link(),
                    "Verbindungen konnten nicht gespeichert werden",
                    error,
                );
                true
            }
            Msg::Error(error) => {
                self.current_situation = Load::Failed(error);
                true
            }

            Msg::ShowUsed(show) => {
                self.show_used = show;
                true
            }
            Msg::PrepareLoopStates => {
                self.fiber_states = self.calculate_current_states(ctx.props().panel_id);
                true
            }
            Msg::DataFetched(Some(data)) => {
                // Cable A is attached to the fronts of the loop ports, cable B to their backs
                let loop_ports = || data.ports.iter().filter(|p| p.port_type == PortType::Loop);
                let attached = |usage: fn(&PlannedPort) -> &Option<PortUsageFragment>| {
                    loop_ports()
                        .find_map(|p| usage(p).as_ref().and_then(|u| u.fiber).map(|f| f.cable.id))
                        .and_then(|id| data.panel.schacht.all_cables().find(|c| c.cable.id == id))
                        .cloned()
                };
                self.cable_a = attached(|p| &p.front_usage);
                self.cable_b = attached(|p| &p.back_usage);
                if self.cable_b.is_some() {
                    ctx.link().send_message(Msg::PrepareLoopStates);
                }

                self.current_situation = Load::Loaded(data);
                true
            }
            Msg::DataFetched(None) => {
                self.current_situation = Load::Failed(FrontendError::not_found(
                    ObjectKind::Panel,
                    ctx.props().panel_id,
                ));
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        html! {
            <PageLayout title={object_title("Loops verbinden", self.current_situation.loaded().and_then(|situation| situation.panel.name.as_deref()))}>{self.view_content(ctx)}</PageLayout>
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            ctx.link().send_message(Msg::FetchData);
        }
    }
}

impl LoopPortEditor {
    fn view_content(&self, ctx: &Context<Self>) -> Html {
        if self.current_situation.loaded().is_none() {
            self.unsaved.set(false);
        }
        let props = ctx.props();
        self.current_situation.view(|situation| {
            if PanelView::Loop.offered(props.plan_id, situation.kinds()) {
                self.view_form(ctx)
            } else {
                self.unsaved.set(false);
                not_offered(
                    PanelView::Loop,
                    props.plan_id,
                    props.panel_id,
                    situation.kinds(),
                )
            }
        })
    }

    fn view_form(&self, ctx: &Context<Self>) -> Html {
        let unmodified = self.calculate_current_states(ctx.props().panel_id) == self.fiber_states;
        self.unsaved.set(!unmodified && !self.saving);

        html! {
            <>

                if let (Some(cable_a), Some(cable_b)) = (&self.cable_a, &self.cable_b) {
                    { render_active_pair(cable_a, cable_b) }

                    // The fibers, once both cables are chosen
                    <Saving saving={self.saving}>
                        <div class="pf-v6-u-mt-lg">
                            { self.render_fiber_table(ctx) }
                        </div>
                    </Saving>
                    <SaveActions
                        can_save={!unmodified}
                        saving={self.saving}
                        on_save={ctx.link().callback(|()| Msg::Save)}
                    />
                } else {
                    { self.render_cable_selection(ctx) }
                }
            </>
        }
    }

    fn render_cable_selection(&self, ctx: &Context<Self>) -> Html {
        let select_cable_a = {
            let entries = self
                .current_situation
                .loaded()
                .map(|s| s.panel.schacht.all_cables().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            let onchange = ctx
                .link()
                .batch_callback(|id: Option<i32>| id.map(Msg::SelectCableA));

            html! {
                <FormGroup label="Zulauf-Kabel (A)">
                    <Select<i32>
                        value={self.cable_a.as_ref().map(|c| c.cable.id)}
                        {onchange}
                        placeholder="- Kabel A wählen -"
                        options={entries.iter().map(cable_option).collect::<Box<[_]>>()}
                    />
                </FormGroup>
            }
        };
        let select_cable_b = if let Some(cable_a) = &self.cable_a {
            let entries: Vec<_> = self
                .current_situation
                .loaded()
                .map(|s| {
                    s.panel
                        .schacht
                        .all_cables()
                        .filter(|c| {
                            c.cable.id != cable_a.cable.id
                                && c.cable.bundle_count == cable_a.cable.bundle_count
                                && c.cable.fiber_count == cable_a.cable.fiber_count
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            let onchange = ctx
                .link()
                .batch_callback(|id: Option<i32>| id.map(Msg::SelectCableB));

            html! {
                <FormGroup label="Ablauf-Kabel (B)">
                    <Select<i32>
                        value={self.cable_b.as_ref().map(|c| c.cable.id)}
                        {onchange}
                        placeholder="- Zugehöriges Kabel B wählen -"
                        options={entries.iter().map(cable_option).collect::<Box<[_]>>()}
                    />
                </FormGroup>
            }
        } else {
            Html::default()
        };

        html! {
            <Grid gutter=true>
                <GridItem cols={[6]}>
                    {select_cable_a}
                </GridItem>
                <GridItem cols={[6]}>
                    {select_cable_b}
                </GridItem>
            </Grid>
        }
    }
    fn render_fiber_table(&self, ctx: &Context<Self>) -> Html {
        let mut rows = Vec::new();
        let scope = ctx.link().clone();

        // Fibers used elsewhere can't be looped: hidden unless asked for, unless changed in the plan
        let used = self
            .fiber_states
            .values()
            .filter(|data| matches!(data.status, FiberStatus::UsedElsewhere))
            .count();
        for ((bundle, fiber), data) in self.fiber_states.iter() {
            if !self.show_used
                && matches!(data.status, FiberStatus::UsedElsewhere)
                && !data.modified_in_plan
            {
                continue;
            }
            rows.push(FiberLoopEntry {
                bundle: *bundle,
                fiber: *fiber,
                data: data.clone(),
                on_toggle: scope
                    .callback(|(b, f, should_loop)| Msg::ToggleFiber(b, f, should_loop)),
                reset: scope.callback(|(b, f)| Msg::ResetFiber(b, f)),
            })
        }

        let header = html_nested! {
            <TableHeader<Columns>>
                <TableColumn<Columns> label="Ende Kabel A" index={Columns::TerminationA} width={ColumnWidth::Percent(30)} />
                <TableColumn<Columns> label="Faser" index={Columns::Fiber} />
                <TableColumn<Columns> label="Status" index={Columns::Status} />
                <TableColumn<Columns> label="Aktion" index={Columns::Actions} />
                <TableColumn<Columns> label="Ende Kabel B" index={Columns::TerminationB} width={ColumnWidth::Percent(30)} />
            </TableHeader<Columns>>
        };

        html! {
            <>
                if used > 0 {
                    <Switch
                        label={format!("Anderweitig belegte Fasern zeigen ({used})")}
                        checked={self.show_used}
                        onchange={scope.callback(Msg::ShowUsed)}
                    />
                }
                <ListTable<Columns, FiberLoopEntry>
                    {header}
                    rows={Rc::new(rows)}
                    empty="Alle Fasern sind anderweitig belegt."
                />
            </>
        }
    }

    fn calculate_current_states(&self, panel_id: i32) -> BTreeMap<(i32, i32), FiberData> {
        let mut states = BTreeMap::new();
        if let (Some(cable_a), Some(cable_b), Some(_)) = (
            &self.cable_a,
            &self.cable_b,
            self.current_situation.loaded(),
        ) {
            let fibers_a = cable_a
                .fibers
                .iter()
                .map(|f| ((f.bundle, f.fiber), f))
                .collect::<HashMap<_, _>>();
            let fibers_b = cable_b
                .fibers
                .iter()
                .map(|f| ((f.bundle, f.fiber), f))
                .collect::<HashMap<_, _>>();
            let all_fibers = fibers_a
                .keys()
                .chain(fibers_b.keys())
                .copied()
                .collect::<HashSet<_>>();
            for fiber_key in all_fibers {
                let fiber_a = fibers_a.get(&fiber_key).copied();
                let fiber_b = fibers_b.get(&fiber_key).copied();
                let modified_in_plan = fiber_a
                    .and_then(|f| f.used_port.as_ref())
                    .map(|p| p.modified_in_plan)
                    .unwrap_or_default()
                    || fiber_b
                        .and_then(|f| f.used_port.as_ref())
                        .map(|p| p.modified_in_plan)
                        .unwrap_or_default();
                let end_port_a = FarEnd::of(fiber_a);
                let end_port_b = FarEnd::of(fiber_b);

                states.insert(
                    fiber_key,
                    FiberData {
                        status: match (fiber_a, fiber_b) {
                            (Some(fa), Some(fb))
                                if fa
                                    .used_port
                                    .as_ref()
                                    .map(|p| p.port.panel.id == panel_id)
                                    .unwrap_or(false)
                                    && fb
                                        .used_port
                                        .as_ref()
                                        .map(|p| p.port.panel.id == panel_id)
                                        .unwrap_or(false) =>
                            {
                                FiberStatus::Looped
                            }
                            (
                                Some(FiberOwnEnd {
                                    used_port: None, ..
                                }),
                                Some(FiberOwnEnd {
                                    used_port: None, ..
                                }),
                            ) => FiberStatus::Free,
                            _ => FiberStatus::UsedElsewhere,
                        },
                        modified_in_plan,
                        reset: false,
                        end_port_a,
                        end_port_b,
                    },
                );
            }
        }
        states
    }
}

/// "<cable> nach <far Schacht>", just the cable if it doesn't end here
fn end_text(cable: &CableEnd) -> String {
    match &cable.path {
        Some(path) => format!("{} nach {}", cable.cable.name, path.far_schacht.name),
        None => cable.cable.name.clone(),
    }
}

/// The selected pair of cables whose fibers are looped.
fn render_active_pair(a: &CableEnd, b: &CableEnd) -> Html {
    let connection_description = format!(
        "{} ↔ {}, {}×{}",
        end_text(a),
        end_text(b),
        a.cable.bundle_count,
        a.cable.fiber_count
    );
    let stray = [a, b]
        .into_iter()
        .filter(|cable| cable.path.is_none())
        .map(|cable| cable.cable.name.as_str())
        .collect::<Vec<_>>();
    html! {
        <>
            <Alert title="Verbindung" r#type={AlertType::Info} inline=true>
                <p>{connection_description}</p>
            </Alert>
            if !stray.is_empty() {
                <Alert title="Kabel endet nicht in diesem Schacht" r#type={AlertType::Warning} inline=true>
                    <p>{format!("{} endet nicht in diesem Schacht, seine Fasern passen nicht zu diesen Ports (Datenprüfung). Mit „Auftrennen“ lassen sich seine Loops lösen.", stray.join(" und "))}</p>
                </Alert>
            }
        </>
    }
}
