use crate::components::load::Load;
use crate::components::save_actions::{SaveActions, Saving};
use crate::util::request;
use crate::{
    components::page_layout::{PageLayout, object_title},
    components::table::{TreeModel, TreeState, TreeTable, TreeTableColumn, TreeTableContext},
    components::{
        icon_button::IconButton,
        menu::popup::{MenuGroup, MenuLinkItem, PopupMenu},
        unsaved::Unsaved,
    },
    error::FrontendError,
    graphql::authenticated::{
        IdOrNew,
        cabinet_details::{PanelTreeEntry, SchachtPanelTree},
    },
    pages::router::{AppRoute, CabinetView, PanelView, PlanView, PortKinds},
    util::{get_credentials, replace_view, toast_error, toast_success},
};

use crate::components::select::Select;
use crate::graphql::authenticated::edit_cabinet::{
    FlatPanelInput, OverviewNetboxDevice, update_panels_in_cabinet,
};
use patternfly_yew::prelude::{
    Button, ButtonVariant, Cell, ColumnWidth, Icon, MenuToggleVariant, TableColumn, TableHeader,
    TableMode, TextInput,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use yew::{
    Callback, Component, Context, Html, Properties, html, html::IntoPropValue, html_nested,
    platform::spawn_local,
};

/// Editing the panels of a Schacht, separate from its overview (`overview.rs`).
pub struct EditCabinetPanels {
    saving: bool,
    /// Why the Netbox devices couldn't be loaded, shown above the panels
    netbox_error: Option<FrontendError>,
    state: TreeState<IdOrNew>,
    model: TreeModel<IdOrNew, PanelEntry>,
    loaded_panels: Load<SchachtPanelTree>,
    netbox_devices: Rc<[OverviewNetboxDevice]>,
    unsaved: Unsaved,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct PanelEntry {
    pub id: IdOrNew,
    pub name: Option<Box<str>>,
    pub kinds: PortKinds,
    pub netbox_device_id: Option<i32>,
}

pub enum Msg {
    FetchPanels,
    PanelsFetched(SchachtPanelTree),
    CreatePanel,
    Error(FrontendError),
    NetboxError(FrontendError),
    Saved,
    SaveFailed(FrontendError),
    PanelEvent(PanelEditAction),
    Save,
    NetboxDevicesFetched(Rc<[OverviewNetboxDevice]>),
    /// A panel was opened or closed in the tree
    Toggled,
}
#[derive(PartialEq, Properties)]
pub struct EditCabinetPanelsProps {
    pub plan_id: i32,
    pub cabinet_id: i32,
    /// The stored panels opened in the tree, kept in the route
    pub open: Box<[i32]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
enum Columns {
    Name,
    SelectNetbox(Rc<[OverviewNetboxDevice]>),
    Actions { modified: bool, plan_id: i32 },
}
#[derive(Clone, PartialEq, Hash, Eq)]
pub enum PanelEditAction {
    Remove(IdOrNew),
    ExchangeSiblings {
        parent: Option<IdOrNew>,
        siblings: [IdOrNew; 2],
    },
    NewParent {
        entry: IdOrNew,
        new_parent: IdOrNew,
    },
    MoveUp(IdOrNew),
    SetName {
        id: IdOrNew,
        text: Box<str>,
    },
    SetNetboxId {
        id: IdOrNew,
        netbox_id: Option<i32>,
    },
}

impl TreeTableColumn<IdOrNew, PanelEntry, PanelEditAction> for Columns {
    fn render_cell(&self, context: TreeTableContext<IdOrNew, PanelEntry, PanelEditAction>) -> Cell {
        match self {
            Columns::Name => {
                let text = context.row.name.as_deref().unwrap_or_default().to_string();
                let id = *context.key;
                let callback = context.callback.clone();

                let onchange = Callback::from(move |val: String| {
                    callback.emit(PanelEditAction::SetName {
                        id,
                        text: val.into_boxed_str(),
                    });
                });

                // TextInput rendern
                Cell::new(html!(
                    <div class="pf-v6-c-table__tree-view-text panel-editor__name">
                        <TextInput value={text} onchange={onchange} />
                    </div>
                ))
            }
            Columns::Actions { modified, plan_id } => {
                let mut buttons = Vec::new();
                if context.parent.is_some() {
                    let key = *context.key;
                    let callback = context.callback.clone();
                    let onclick =
                        Callback::from(move |_| callback.emit(PanelEditAction::MoveUp(key)));

                    buttons.push(html!(<IconButton icon={Icon::AngleDoubleLeft} name="Eine Ebene nach oben" {onclick}/>))
                }
                if let Some(other_sibling) = context.previous_sibling {
                    let parent = context.parent.copied();
                    let siblings = [*context.key, *other_sibling];
                    let callback = context.callback.clone();
                    let onclick = Callback::from(move |_| {
                        callback.emit(PanelEditAction::ExchangeSiblings { parent, siblings })
                    });

                    buttons.push(html!(<IconButton icon={Icon::LongArrowAltUp} name="Mit dem vorherigen Panel tauschen" {onclick}/>))
                }
                if let Some(previous_sibling) = context.previous_sibling {
                    let entry = *context.key;
                    let new_parent = *previous_sibling;
                    let callback = context.callback.clone();
                    let onclick = Callback::from(move |_| {
                        callback.emit(PanelEditAction::NewParent { entry, new_parent })
                    });
                    buttons.push(html!(<IconButton icon={Icon::AngleDoubleRight} name="Unter das vorherige Panel einordnen" {onclick}/>))
                }
                if context.children.is_empty() {
                    let key = *context.key;
                    let callback = context.callback.clone();
                    let onclick =
                        Callback::from(move |_| callback.emit(PanelEditAction::Remove(key)));

                    buttons.push(html!(<IconButton icon={Icon::Trash} name="Entfernen" {onclick} variant={ButtonVariant::DangerSecondary} />))
                }
                // Its views that can do anything for its ports, in a menu: they leave the editor,
                // so only once it is saved
                if !*modified && let IdOrNew::Id(id) = &context.key {
                    let id = *id;
                    let plan_id = *plan_id;
                    let items = [
                        PanelView::Show,
                        PanelView::Edit,
                        PanelView::Attach,
                        PanelView::Loop,
                    ]
                    .into_iter()
                    .filter(|view| view.offered(plan_id, context.row.kinds))
                    .map(|view| {
                        let to = AppRoute::Plan {
                            plan_id,
                            view: PlanView::Panel { id, view },
                        };
                        html_nested!(<MenuLinkItem {to}>{view.title()}</MenuLinkItem>)
                    });
                    buttons.push(html! {
                        <PopupMenu
                            variant={MenuToggleVariant::Plain}
                            icon={Icon::EllipsisV}
                            aria_label="Ansichten des Panels"
                            align_end=true
                        >
                            <MenuGroup>{for items}</MenuGroup>
                        </PopupMenu>
                    });
                }

                Cell::new(html!(<div class="panel-actions">{for buttons}</div>))
            }
            Columns::SelectNetbox(devices) => {
                let id = *context.key;
                let onchange = context
                    .callback
                    .reform(move |netbox_id| PanelEditAction::SetNetboxId { id, netbox_id });
                Cell::new(html! {
                    <Select<i32>
                        value={context.row.netbox_device_id}
                        {onchange}
                        placeholder=" - "
                        options={devices.iter().map(|device| (device.id, device.to_string())).collect::<Box<[_]>>()}
                    />
                })
            }
        }
    }
}
impl Component for EditCabinetPanels {
    type Message = Msg;
    type Properties = EditCabinetPanelsProps;

    fn create(ctx: &Context<Self>) -> Self {
        Self {
            unsaved: Unsaved::new(ctx.link()),
            saving: false,
            netbox_error: None,
            state: opened(&ctx.props().open),
            model: TreeModel::default(),
            loaded_panels: Load::Pending,
            netbox_devices: Rc::default(),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::FetchPanels => {
                if let Some(credentials) = get_credentials(ctx.link()) {
                    self.loaded_panels = Load::Pending;
                    self.netbox_error = None;
                    let cabinet_id = ctx.props().cabinet_id;
                    let scope = ctx.link().clone();
                    spawn_local(async move {
                        scope.send_message(
                            SchachtPanelTree::fetch(Some(&credentials), cabinet_id)
                                .await
                                .map_or_else(Msg::Error, Msg::PanelsFetched),
                        );
                        scope.send_message(
                            OverviewNetboxDevice::list_devices(Some(credentials))
                                .await
                                .map(Rc::from)
                                .map_or_else(Msg::NetboxError, Msg::NetboxDevicesFetched),
                        );
                    });
                }
                true
            }
            Msg::PanelsFetched(tree) => {
                let panel_entries = &tree.panels;
                let mut entries = HashMap::new();
                let mut child_rels = HashMap::new();
                let mut roots = Vec::with_capacity(panel_entries.len());
                for PanelTreeEntry {
                    id,
                    name,
                    children,
                    kinds,
                    netbox_device_id,
                } in panel_entries.iter().cloned()
                {
                    roots.push(id.into());
                    entries.insert(
                        id.into(),
                        PanelEntry {
                            id: id.into(),
                            name,
                            kinds,
                            netbox_device_id,
                        },
                    );
                    append_children(&mut entries, &mut child_rels, id.into(), children);
                }
                self.loaded_panels = Load::Loaded(tree);
                self.model = TreeModel::new(roots.into_boxed_slice(), entries, child_rels);
                true
            }
            Msg::CreatePanel => {
                let new_id = IdOrNew::default();
                let roots = self
                    .model
                    .roots()
                    .iter()
                    .copied()
                    .chain(Some(new_id))
                    .collect();
                let entries = self
                    .model
                    .entries()
                    .iter()
                    .map(|(k, v)| (*k, v.clone()))
                    .chain(Some((
                        new_id,
                        PanelEntry {
                            id: new_id,
                            name: None,
                            kinds: PortKinds::default(),
                            netbox_device_id: None,
                        },
                    )))
                    .collect();
                self.model = TreeModel::new(
                    roots,
                    entries,
                    self.model
                        .children()
                        .iter()
                        .map(|(k, v)| (*k, v.clone()))
                        .collect(),
                );
                true
            }
            Msg::Error(error) => {
                self.loaded_panels = Load::Failed(error);
                true
            }
            Msg::NetboxError(error) => {
                self.netbox_error = Some(error);
                true
            }
            Msg::Saved => {
                self.saving = false;
                toast_success(ctx.link(), "Panels gespeichert");
                ctx.link().send_message(Msg::FetchPanels);
                true
            }
            Msg::SaveFailed(error) => {
                self.saving = false;
                toast_error(ctx.link(), "Panels konnten nicht gespeichert werden", error);
                true
            }
            Msg::Toggled => {
                self.keep_open(ctx);
                false
            }
            Msg::PanelEvent(PanelEditAction::Remove(id)) => {
                self.model = self.model.remove(&id);
                true
            }
            Msg::PanelEvent(PanelEditAction::ExchangeSiblings { parent, siblings }) => {
                self.model = self.model.exchange_siblings(parent, siblings);
                true
            }
            Msg::PanelEvent(PanelEditAction::NewParent { entry, new_parent }) => {
                self.model = self.model.new_parent(entry, Some(new_parent));
                self.state.open(new_parent);
                true
            }
            Msg::PanelEvent(PanelEditAction::MoveUp(entry)) => {
                if let Some((current_parent, _)) = self
                    .model
                    .children()
                    .iter()
                    .find(|(_, children)| children.contains(&entry))
                {
                    let new_parent = self
                        .model
                        .children()
                        .iter()
                        .find(|(_, children)| children.contains(current_parent))
                        .map(|(key, _)| *key);
                    if let Some(parent) = new_parent {
                        self.state.open(parent);
                    }

                    self.model = self.model.new_parent(entry, new_parent);
                    true
                } else {
                    false
                }
            }
            Msg::PanelEvent(PanelEditAction::SetName { id, text }) => {
                let mut entries = self.model.entries().clone();
                if let Some(entry) = entries.get_mut(&id) {
                    entry.name = Some(text);
                }
                let roots = Box::from(self.model.roots());
                let children = self.model.children().clone();
                self.model = TreeModel::new(roots, entries, children);
                true
            }
            Msg::PanelEvent(PanelEditAction::SetNetboxId { id, netbox_id }) => {
                let mut entries = self.model.entries().clone();
                if let Some(entry) = entries.get_mut(&id) {
                    entry.netbox_device_id = netbox_id;
                }
                let roots = Box::from(self.model.roots());
                let children = self.model.children().clone();
                self.model = TreeModel::new(roots, entries, children);
                true
            }
            Msg::Save => {
                self.saving = true;

                // The panels as loaded and as edited, flattened
                let mut original_nodes = HashMap::new();
                if let Load::Loaded(loaded) = &self.loaded_panels {
                    flatten_loaded(&loaded.panels, None, &mut original_nodes);
                }

                let mut current_nodes = Vec::new();
                flatten_current(&self.model, self.model.roots(), None, &mut current_nodes);

                let mut to_create = Vec::new();
                let mut to_update = Vec::new();
                let mut to_delete = Vec::new();
                let mut current_ids = HashSet::new();

                // New and changed panels
                for node in current_nodes {
                    current_ids.insert(node.id);

                    match node.id {
                        IdOrNew::Temporary(_) => {
                            to_create.push(node);
                        }
                        IdOrNew::Id(_) => {
                            if let Some(orig) = original_nodes.get(&node.id)
                                && &node != orig
                            {
                                to_update.push(node);
                            }
                        }
                    }
                }

                // Deleted panels
                for orig_id in original_nodes.keys() {
                    if !current_ids.contains(orig_id)
                        && let IdOrNew::Id(deleted_id) = orig_id
                    {
                        to_delete.push(*deleted_id);
                    }
                }

                let mut changes = Vec::with_capacity(to_create.len() + to_update.len());

                for node in to_create.into_iter().chain(to_update) {
                    changes.push(FlatPanelInput {
                        id: node.id.into(),
                        name: node.name.map(str::into_string),
                        parent_id: node.parent_id.map(Into::into),
                        order: node.order,
                        netbox_device_id: node.netbox_id,
                    });
                }

                let cabinet_id = ctx.props().cabinet_id;
                request(
                    ctx.link(),
                    move |credentials| async move {
                        update_panels_in_cabinet(to_delete, changes, cabinet_id, credentials).await
                    },
                    |result| result.map_or_else(Msg::SaveFailed, |_| Msg::Saved),
                );
                true
            }
            Msg::NetboxDevicesFetched(devices) => {
                self.netbox_devices = devices;
                true
            }
        }
    }

    fn changed(&mut self, ctx: &Context<Self>, old_props: &Self::Properties) -> bool {
        let props = ctx.props();
        if props.open != old_props.open {
            // A link or the browser's back; new panels opened stay open
            for key in self.state.opened() {
                if matches!(key, IdOrNew::Id(_)) {
                    self.state.close(key);
                }
            }
            for id in &props.open {
                self.state.open(IdOrNew::Id(*id));
            }
        }
        if props.cabinet_id != old_props.cabinet_id {
            self.loaded_panels = Load::Pending;
            //self.model = TreeModel::default();
            ctx.link().send_message(Msg::FetchPanels);
        }
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let name = self.loaded_panels.loaded().map(|tree| &tree.name);
        html! {
            <PageLayout title={object_title("Panels bearbeiten", name)}>
                {self.view_content(ctx)}
            </PageLayout>
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        self.unsaved
            .set(!self.saving && self.loaded_panels.loaded().is_some() && self.has_changes());
        // Moving a panel opens its new parent
        self.keep_open(ctx);
        if first_render {
            ctx.link().send_message(Msg::FetchPanels);
        }
    }
}

impl EditCabinetPanels {
    fn view_content(&self, ctx: &Context<Self>) -> Html {
        self.loaded_panels.view(|_| {
            let modified = self.has_changes();
            let plan_id = ctx.props().plan_id;
            let netbox_devices = self.netbox_devices.clone();
            let header = html_nested! {
                <TableHeader<Columns>>
                    <TableColumn<Columns> label="Name" index={Columns::Name} width={ColumnWidth::Percent(35)} />
                    <TableColumn<Columns> label="Netbox" index={Columns::SelectNetbox(netbox_devices)} width={ColumnWidth::Percent(30)} />
                    // Labelled, as the phone layout of tree tables hides cells without a label
                    <TableColumn<Columns> label="Aktionen" index={Columns::Actions{modified,plan_id}} width={ColumnWidth::Percent(35)} />
                </TableHeader<Columns>>
            };
            let model = self.model.clone();
            let error = self
                .netbox_error
                .as_ref()
                .map(IntoPropValue::<Html>::into_prop_value);
            let create_panel_callback = ctx.link().callback(|_| Msg::CreatePanel);
            let save_callback = ctx.link().callback(|()| Msg::Save);
            let row_event = ctx.link().callback(Msg::PanelEvent);

            html! {
                <>
                {error}
                <Saving saving={self.saving}>
                    <TreeTable<IdOrNew, PanelEntry,PanelEditAction, Columns>
                        state={self.state.clone()}
                        on_toggle={ctx.link().callback(|_| Msg::Toggled)}
                        mode={TableMode::Default}
                        {row_event}
                        {header}
                        {model}
                    />
                </Saving>
                <SaveActions
                    can_save={modified}
                    saving={self.saving}
                    on_save={save_callback}
                >
                    <Button
                        label="Panel hinzufügen"
                        variant={ButtonVariant::Secondary}
                        disabled={self.saving}
                        onclick={create_panel_callback}
                    />
                </SaveActions>
                </>
            }
        })
    }

    /// Keeps the stored panels opened in the route, so a link shows the same (new panels have
    /// no id yet).
    fn keep_open(&self, ctx: &Context<Self>) {
        let mut open: Vec<i32> = self
            .state
            .opened()
            .into_iter()
            .filter_map(|key| match key {
                IdOrNew::Id(id) => Some(id),
                IdOrNew::Temporary(_) => None,
            })
            .collect();
        open.sort_unstable();
        let props = ctx.props();
        if *open != *props.open {
            let view = PlanView::Cabinet {
                id: props.cabinet_id,
                view: CabinetView::Edit { open: open.into() },
            };
            replace_view(ctx.link(), props.plan_id, view);
        }
    }
}

/// The tree with these stored panels opened.
fn opened(open: &[i32]) -> TreeState<IdOrNew> {
    let state = TreeState::default();
    for id in open {
        state.open(IdOrNew::Id(*id));
    }
    state
}

fn append_children(
    entries: &mut HashMap<IdOrNew, PanelEntry>,
    child_rels: &mut HashMap<IdOrNew, Box<[IdOrNew]>>,
    parent: IdOrNew,
    children: Box<[PanelTreeEntry]>,
) {
    let mut child_ids = Vec::with_capacity(children.len());
    for PanelTreeEntry {
        id,
        name,
        children,
        kinds,
        netbox_device_id,
    } in children
    {
        child_ids.push(id.into());
        entries.insert(
            id.into(),
            PanelEntry {
                id: id.into(),
                name,
                kinds,
                netbox_device_id,
            },
        );
        append_children(entries, child_rels, id.into(), children);
    }
    child_rels.insert(parent, child_ids.into_boxed_slice());
}

impl EditCabinetPanels {
    fn has_changes(&self) -> bool {
        let mut original_nodes = HashMap::new();
        if let Load::Loaded(loaded) = &self.loaded_panels {
            flatten_loaded(&loaded.panels, None, &mut original_nodes);
        }

        let mut current_nodes = Vec::new();
        flatten_current(&self.model, self.model.roots(), None, &mut current_nodes);

        // Panels added or removed
        if original_nodes.len() != current_nodes.len() {
            return true;
        }

        // Panels moved or renamed
        for node in current_nodes {
            match node.id {
                IdOrNew::Temporary(_) => return true,
                IdOrNew::Id(_) => {
                    if let Some(orig) = original_nodes.get(&node.id) {
                        if &node != orig {
                            return true;
                        }
                    } else {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq)]
struct FlatPanelNode {
    id: IdOrNew,
    name: Option<Box<str>>,
    parent_id: Option<IdOrNew>,
    order: i32,
    netbox_id: Option<i32>,
}

/// The loaded panels as a flat map
fn flatten_loaded(
    panels: &[PanelTreeEntry],
    parent_id: Option<IdOrNew>,
    result: &mut HashMap<IdOrNew, FlatPanelNode>,
) {
    for (i, panel) in panels.iter().enumerate() {
        let current_id = IdOrNew::Id(panel.id);
        result.insert(
            current_id,
            FlatPanelNode {
                id: current_id,
                name: panel.name.clone(),
                parent_id,
                order: (i + 1) as i32,
                netbox_id: panel.netbox_device_id,
            },
        );
        flatten_loaded(&panel.children, Some(current_id), result);
    }
}

fn flatten_current(
    model: &TreeModel<IdOrNew, PanelEntry>,
    entries: &[IdOrNew],
    parent_id: Option<IdOrNew>,
    result: &mut Vec<FlatPanelNode>,
) {
    for (i, id) in entries.iter().enumerate() {
        if let Some(entry) = model.entries().get(id) {
            result.push(FlatPanelNode {
                id: *id,
                name: entry.name.clone(),
                parent_id,
                order: (i + 1) as i32,
                netbox_id: entry.netbox_device_id,
            });

            if let Some(children) = model.children().get(id) {
                flatten_current(model, children, Some(*id), result);
            }
        }
    }
}
