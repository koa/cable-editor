//! The map: the one place to see and edit Schächte, ducts and cables (docs/karten-editor.md).
//! A click selects an object and shows it in the panel beside the map (on phones a sheet over
//! its lower part); planners edit it there and on the map with the tools above it. Every change
//! is collected in `model::Model` until „Speichern“ saves all at once (`saveMapChanges`).

mod draw;
mod model;
mod panel;

use crate::{
    components::unsaved::Unsaved,
    error::{BrowserPart, FrontendError},
    geo::{
        geo_file::{GeoFile, read_geo_file},
        map::{MapHolder, fit_points_above, pan_inside_above},
    },
    graphql::authenticated::{
        Genauigkeit, GeoPoint, IdOrNew,
        current_user::Role,
        duct_properties::{DuctLineCheck, check_duct_line},
        map_editor::{
            CoordinateInput, CreatedObject, LineInput, MapEditorData, fetch_map_editor_data,
            save_map_changes,
        },
        schacht_properties::{ConvertedPoint, GeoPointInput, PositionInput, convert_point},
    },
    pages::router::{MapSelection, MapState, PlanView},
    util::{
        get_credentials, get_role, is_wide_screen, navigate, replace_view, toast_error,
        toast_success,
    },
};
use cable_editor_common::{ObjectKind, UserError};
use gloo_events::EventListener;
use leaflet::MouseEvent;
use model::{Cable, Duct, Kind, Model, Schacht};
use std::rc::Rc;
use uuid::Uuid;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlInputElement, Position, PositionError, PositionOptions};
use yew::{Component, Context, Html, NodeRef, Properties, platform::spawn_local};

/// What a click on the map does.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    Select,
    /// A click sets a new Schacht
    PlaceSchacht,
    /// A new duct from the Schacht `from` (once tapped) along the points tapped since
    DrawDuct {
        from: Option<IdOrNew>,
        points: Vec<GeoPoint>,
    },
}

/// The object shown in the panel; new objects too, unlike the path's `MapSelection`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selected {
    Nothing,
    Schacht(IdOrNew),
    Duct(IdOrNew),
    Cable(IdOrNew),
}

impl From<MapSelection> for Selected {
    fn from(selection: MapSelection) -> Self {
        match selection {
            MapSelection::Schacht { id } => Selected::Schacht(IdOrNew::Id(id)),
            MapSelection::Duct { id } => Selected::Duct(IdOrNew::Id(id)),
            MapSelection::Cable { id } => Selected::Cable(IdOrNew::Id(id)),
            _ => Selected::Nothing,
        }
    }
}

/// What is dragged on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragTarget {
    Schacht(IdOrNew),
    /// A point of the selected duct's course
    Vertex(usize),
    /// The middle of a segment of the selected duct: dropped, it becomes a point there
    Midpoint(usize),
}

/// A field of the panel's form.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Name(String),
    Typ(Option<i32>),
    Owner(Option<i32>),
    Lagebestimmung(Option<Genauigkeit>),
    SchachtA(Option<IdOrNew>),
    SchachtZ(Option<IdOrNew>),
    Description(String),
    Leitungskataster(bool),
    Width(String),
    Bundles(String),
    Fibers(String),
}

/// A position typed for the selected Schacht.
#[derive(Debug, Default)]
struct PositionText {
    text: String,
    state: PositionState,
}

#[derive(Debug, Default)]
enum PositionState {
    #[default]
    Idle,
    /// What is wrong with the typed values
    Invalid(&'static str),
    Proposal {
        reason: &'static str,
        position: PositionInput,
    },
    Converting,
    /// The backend couldn't convert it
    Failed(FrontendError),
}

/// A course read from a file for the selected duct, checked by the backend.
#[derive(Debug)]
struct FileImport {
    name: Box<str>,
    content: GeoFile,
    line: usize,
    check: Option<Result<DuctLineCheck, FrontendError>>,
}

pub struct Map {
    map: MapHolder,
    /// Lines following what is dragged, replaced while dragging
    preview: Vec<leaflet::Layer>,
    data: Option<Rc<MapEditorData>>,
    model: Option<Model>,
    /// Why the data couldn't be loaded or the map not created
    error: Option<FrontendError>,
    tool: Tool,
    selected: Selected,
    /// A Schacht without position waiting for a click on the map
    placing: Option<IdOrNew>,
    /// The selected cable's path is being edited
    cable_edit: bool,
    /// The point of the selected duct's course chosen to remove
    vertex: Option<usize>,
    changes_open: bool,
    saving: bool,
    locating: bool,
    position: PositionText,
    /// Cables searched by name, nothing selected; kept in the route
    search: String,
    file: Option<FileImport>,
    file_input: NodeRef,
    /// Count the conversions of positions and the checks of a file's line, whose answers may
    /// arrive late: only the last one of each counts
    conversion: u32,
    file_check: u32,
    /// The view was fitted to the data once, or set by the route
    fitted: bool,
    /// Panel beside the map (else a sheet below it)
    wide: bool,
    /// The sheet shows all of the panel, not just its head
    sheet_open: bool,
    /// Show the selection after the next render, which may have opened the sheet
    reveal: bool,
    /// Something is being dragged on the map
    dragging: bool,
    /// When an object on the map was clicked last (ms): a click on a Schacht's name reaches the
    /// map as well, which then mustn't count
    object_clicked: f64,
    unsaved: Unsaved,
    _resize: EventListener,
}

pub enum Msg {
    Data(MapEditorData),
    Error(FrontendError),
    Resized,
    /// The map moved or its background was chosen
    MapChanged,
    ToggleSheet,
    Search(String),
    Select(Selected),
    MapClicked(GeoPoint),
    SchachtClicked(IdOrNew),
    DuctClicked(IdOrNew, GeoPoint),
    Dragging(DragTarget, GeoPoint),
    Dropped(DragTarget, GeoPoint),
    VertexClicked(usize),
    RemoveVertex,
    SetTool(Tool),
    NewCable,
    CancelTool,
    UndoPoint,
    LastPointAsSchacht,
    EditCablePath(bool),
    Edit(Edit),
    Revert(Kind, IdOrNew),
    Discard,
    Save,
    Saved(Result<Vec<CreatedObject>, FrontendError>),
    ToggleChanges,
    Delete,
    Undelete,
    PlaceOnMap,
    Locate,
    Located(IdOrNew, GeoPoint),
    LocateFailed(FrontendError),
    PositionText(String),
    ApplyPosition(Option<PositionInput>),
    Converted(u32, IdOrNew, Result<ConvertedPoint, FrontendError>),
    StraightLine,
    ChooseFile,
    FileChosen,
    FileRead(Box<str>, Result<GeoFile, FrontendError>),
    FileLine(usize),
    FileChecked(u32, Result<DuctLineCheck, FrontendError>),
    ApplyFile,
    DiscardFile,
}

impl Msg {
    /// Whether it changes the model (or starts to), which waits while saving.
    fn changes_model(&self) -> bool {
        matches!(
            self,
            Msg::MapClicked(_)
                | Msg::SchachtClicked(_)
                | Msg::DuctClicked(..)
                | Msg::Dragging(..)
                | Msg::Dropped(..)
                | Msg::RemoveVertex
                | Msg::SetTool(_)
                | Msg::NewCable
                | Msg::UndoPoint
                | Msg::LastPointAsSchacht
                | Msg::EditCablePath(_)
                | Msg::Edit(_)
                | Msg::Revert(..)
                | Msg::Discard
                | Msg::Delete
                | Msg::Undelete
                | Msg::PlaceOnMap
                | Msg::Located(..)
                | Msg::ApplyPosition(_)
                | Msg::StraightLine
                | Msg::ApplyFile
        )
    }
}

#[derive(Clone, PartialEq, Properties)]
pub struct MapProps {
    pub plan_id: i32,
    pub selection: MapSelection,
    /// The part of the map, background and search of a link
    pub state: MapState,
}

impl Component for Map {
    type Message = Msg;
    type Properties = MapProps;

    fn create(ctx: &Context<Self>) -> Self {
        Self::fetch(ctx);
        let scope = ctx.link().clone();
        let resize = EventListener::new(&gloo_utils::window(), "resize", move |_| {
            scope.send_message(Msg::Resized)
        });
        let selection = ctx.props().selection;
        let mut map = Self {
            map: MapHolder::default(),
            preview: Vec::new(),
            data: None,
            model: None,
            error: None,
            tool: Tool::Select,
            selected: selection.into(),
            placing: None,
            cable_edit: false,
            vertex: None,
            changes_open: false,
            saving: false,
            locating: false,
            position: PositionText::default(),
            search: ctx
                .props()
                .state
                .search
                .as_deref()
                .unwrap_or_default()
                .to_string(),
            file: None,
            file_input: NodeRef::default(),
            conversion: 0,
            file_check: 0,
            fitted: false,
            wide: is_wide_screen(),
            sheet_open: Selected::from(selection) != Selected::Nothing,
            reveal: false,
            dragging: false,
            object_clicked: 0.0,
            unsaved: Unsaved::new(ctx.link()),
            _resize: resize,
        };
        map.start_from_path(ctx, selection);
        map
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        // What is saved is what was there when „Speichern“ was pressed; the new data replaces
        // the model afterwards, so changes meanwhile would be lost
        if self.saving && msg.changes_model() {
            // A marker dropped meanwhile goes back where it was
            return matches!(msg, Msg::Dropped(..));
        }
        match msg {
            Msg::Data(data) => {
                let first = self.model.is_none();
                let model = Model::from_data(&data);
                self.data = Some(Rc::new(data));
                self.model = Some(model);
                self.saving = false;
                // A new object's selection goes if it isn't there any more; a stored one that
                // isn't found stays, so the panel says so
                if !self.selection_exists()
                    && matches!(
                        self.selected,
                        Selected::Schacht(IdOrNew::Temporary(_))
                            | Selected::Duct(IdOrNew::Temporary(_))
                            | Selected::Cable(IdOrNew::Temporary(_))
                    )
                {
                    self.selected = Selected::Nothing;
                }
                if first {
                    self.start_from_path(ctx, ctx.props().selection);
                }
                self.fit(ctx);
            }
            Msg::Error(error) => self.error = Some(error),
            Msg::Resized => {
                let wide = is_wide_screen();
                let changed = wide != self.wide;
                self.wide = wide;
                return changed;
            }
            Msg::ToggleSheet => self.sheet_open = !self.sheet_open,
            Msg::Search(text) => {
                self.search = text;
                self.sync_state(ctx);
            }
            Msg::MapChanged => {
                self.sync_state(ctx);
                return false;
            }
            // From the panel's lists: the object may be outside the map
            Msg::Select(selected) => {
                self.select(ctx, selected);
                self.reveal = true;
            }
            Msg::MapClicked(point) => self.map_clicked(ctx, point),
            Msg::SchachtClicked(key) => self.schacht_clicked(ctx, key),
            Msg::DuctClicked(key, point) => {
                self.object_clicked = js_sys::Date::now();
                if self.cable_edit
                    && let Selected::Cable(cable) = self.selected
                    && let Some(model) = &mut self.model
                {
                    model.toggle_cable_duct(cable, key, point);
                } else if matches!(self.tool, Tool::Select) {
                    self.select(ctx, Selected::Duct(key));
                } else {
                    return false;
                }
            }
            Msg::Dragging(target, point) => {
                self.dragging = true;
                self.draw_preview(target, point);
                return false;
            }
            Msg::Dropped(target, point) => {
                self.dragging = false;
                self.dropped(ctx, target, point);
            }
            Msg::VertexClicked(index) => {
                self.vertex = (self.vertex != Some(index)).then_some(index);
            }
            Msg::RemoveVertex => {
                if let (Some(index), Selected::Duct(key)) = (self.vertex.take(), self.selected)
                    && let Some(duct) = self.model.as_mut().and_then(|m| m.duct_mut(key))
                    && index < duct.inner.len()
                {
                    duct.inner.remove(index);
                }
            }
            Msg::SetTool(tool) => {
                self.cancel_modes();
                if tool != Tool::Select {
                    self.selected = Selected::Nothing;
                    self.sheet_open = true;
                }
                self.tool = tool;
            }
            Msg::NewCable => self.new_cable(),
            Msg::CancelTool => self.cancel_modes(),
            Msg::UndoPoint => {
                if let Tool::DrawDuct { points, .. } = &mut self.tool {
                    points.pop();
                }
            }
            Msg::LastPointAsSchacht => self.last_point_as_schacht(ctx),
            Msg::EditCablePath(on) => {
                self.cable_edit = on;
                if !on {
                    self.drop_empty_new_cable();
                }
            }
            Msg::Edit(edit) => self.edit(edit),
            Msg::Revert(kind, key) => {
                if let Some(model) = &mut self.model {
                    // What else went with it, e.g. the path of a cable through a new duct
                    if model.revert(kind, key) {
                        toast_success(ctx.link(), "Abhängige Änderungen zurückgenommen");
                    }
                }
                if !self.selection_exists() {
                    self.selected = Selected::Nothing;
                }
            }
            // Nothing stored changes, so no toast: the bar of the changes goes
            Msg::Discard => {
                if let Some(model) = &mut self.model {
                    model.discard();
                }
                self.cancel_modes();
                if !self.selection_exists() {
                    self.selected = Selected::Nothing;
                }
            }
            Msg::Save => self.save(ctx),
            Msg::Saved(result) => return self.saved(ctx, result),
            Msg::ToggleChanges => self.changes_open = !self.changes_open,
            Msg::Delete => self.set_deleted(true),
            Msg::Undelete => self.set_deleted(false),
            Msg::PlaceOnMap => {
                if let Selected::Schacht(key) = self.selected {
                    self.tool = Tool::Select;
                    self.placing = Some(key);
                    self.sheet_open = false;
                }
            }
            Msg::Locate => {
                let Selected::Schacht(key) = self.selected else {
                    return false;
                };
                self.locating = true;
                if let Err(error) = locate(ctx, key) {
                    self.locating = false;
                    toast_error(ctx.link(), "Standort konnte nicht geladen werden", error);
                }
            }
            // The Schacht asked for, though another may be selected by now
            Msg::Located(key, point) => {
                self.locating = false;
                self.move_schacht(ctx, key, point);
                self.reveal = self.selected == Selected::Schacht(key);
            }
            Msg::LocateFailed(error) => {
                self.locating = false;
                toast_error(ctx.link(), "Standort konnte nicht geladen werden", error);
            }
            Msg::PositionText(text) => {
                self.position = PositionText {
                    text,
                    state: PositionState::Idle,
                }
            }
            Msg::ApplyPosition(position) => self.apply_position(ctx, position),
            Msg::Converted(request, key, result) => {
                if request != self.conversion {
                    return false;
                }
                match result {
                    Ok(point) => {
                        if matches!(self.position.state, PositionState::Converting) {
                            self.position = PositionText::default();
                            if let Some(schacht) =
                                self.model.as_mut().and_then(|m| m.schacht_mut(key))
                            {
                                schacht.location = Some(point.wgs84);
                            }
                            self.reveal = true;
                        }
                        if let Some(schacht) = self.model.as_mut().and_then(|m| m.schacht_mut(key))
                            && schacht.location == Some(point.wgs84)
                        {
                            schacht.lv95 = Some(point.lv95);
                        }
                    }
                    Err(error) => {
                        if matches!(self.position.state, PositionState::Converting) {
                            self.position.state = PositionState::Failed(error);
                        }
                    }
                }
            }
            Msg::StraightLine => {
                if let Selected::Duct(key) = self.selected
                    && let Some(duct) = self.model.as_mut().and_then(|m| m.duct_mut(key))
                {
                    duct.inner.clear();
                    self.vertex = None;
                }
            }
            Msg::ChooseFile => {
                if let Some(input) = self.file_input.cast::<HtmlInputElement>() {
                    input.click();
                }
                return false;
            }
            Msg::FileChosen => {
                self.read_file(ctx);
                return false;
            }
            Msg::FileRead(name, result) => match result {
                Ok(content) if content.lines.is_empty() => toast_error(
                    ctx.link(),
                    format!("{name} konnte nicht gelesen werden"),
                    FrontendError::InvalidFile("Die Datei enthält keine Linie".into()),
                ),
                Ok(content) => {
                    self.file = Some(FileImport {
                        name,
                        content,
                        line: 0,
                        check: None,
                    });
                    self.check_file(ctx);
                }
                Err(error) => toast_error(
                    ctx.link(),
                    format!("{name} konnte nicht gelesen werden"),
                    &error,
                ),
            },
            Msg::FileLine(line) => {
                if let Some(file) = &mut self.file {
                    file.line = line;
                    file.check = None;
                }
                self.check_file(ctx);
            }
            Msg::FileChecked(request, result) => {
                if request != self.file_check {
                    return false;
                }
                if let Some(file) = &mut self.file {
                    file.check = Some(result);
                }
            }
            Msg::ApplyFile => {
                if let (
                    Selected::Duct(key),
                    Some(FileImport {
                        check: Some(Ok(check)),
                        ..
                    }),
                ) = (self.selected, self.file.take())
                    && let Some(duct) = self.model.as_mut().and_then(|m| m.duct_mut(key))
                {
                    duct.inner = match check.line.as_slice() {
                        [_, inner @ .., _] => inner.to_vec(),
                        _ => Vec::new(),
                    };
                    self.vertex = None;
                }
            }
            Msg::DiscardFile => self.file = None,
        }
        true
    }

    fn changed(&mut self, ctx: &Context<Self>, old_props: &Self::Properties) -> bool {
        let mut render = ctx.props().plan_id != old_props.plan_id;
        let selection = ctx.props().selection;
        if selection != old_props.selection {
            let selected = Selected::from(selection);
            // From a link or the browser's back: shown if it is outside the map. Selected on
            // the map it is already in view, and the map stays where it is
            if selected != self.selected {
                self.select_local(selected);
                self.reveal = true;
            }
            self.start_from_path(ctx, selection);
            render = true;
        }
        // The state comes back from the map itself (`sync_state`), or from a link or the
        // browser's back; only what differs from the map is applied
        let state = &ctx.props().state;
        if *state != old_props.state {
            self.apply_state(state);
            let search = state.search.as_deref().unwrap_or_default();
            if search != self.search {
                self.search = search.to_string();
                render = true;
            }
        }
        render
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        self.view_page(ctx)
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        self.unsaved
            .set(self.model.as_ref().is_some_and(Model::has_changes));
        if first_render {
            if let Err(error) = self.map.create_filling() {
                ctx.link().send_message(Msg::Error(error));
                return;
            }
            self.apply_state(&ctx.props().state);
            let changed = ctx.link().callback(|()| Msg::MapChanged);
            if let Err(error) = self.map.on_change(changed) {
                ctx.link().send_message(Msg::Error(error));
            }
            if let Some(map) = self.map.map() {
                // A click on a Schacht, a duct or a handle doesn't reach the map
                let scope = ctx.link().clone();
                map.on_mouse_click(Box::new(move |event: MouseEvent| {
                    let at = event.lat_lng();
                    scope.send_message(Msg::MapClicked(GeoPoint {
                        lat: at.lat(),
                        lng: at.lng(),
                    }))
                }));
            }
            self.fit(ctx);
        } else if let Some(map) = self.map.map() {
            // The sheet or the panel may have changed the map's size
            map.invalidate_size(false);
        }
        // Drawing anew would replace the marker being dragged, which would then never be dropped
        if !self.dragging {
            self.redraw(ctx);
        }
        if std::mem::take(&mut self.reveal) {
            self.reveal_selection();
        }
    }
}

impl Map {
    fn fetch(ctx: &Context<Self>) {
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            scope.send_message(match fetch_map_editor_data(credentials.as_ref()).await {
                Ok(data) => Msg::Data(data),
                Err(error) => Msg::Error(error),
            });
        });
    }

    fn can_edit(&self, ctx: &Context<Self>) -> bool {
        get_role(ctx.link()) >= Role::Planner
    }

    fn can_delete(&self, ctx: &Context<Self>) -> bool {
        get_role(ctx.link()) >= Role::Admin
    }

    /// A link to a new object starts the tool for it (planners).
    fn start_from_path(&mut self, ctx: &Context<Self>, selection: MapSelection) {
        if !self.can_edit(ctx) {
            return;
        }
        match selection {
            MapSelection::NewSchacht => self.tool = Tool::PlaceSchacht,
            MapSelection::NewDuct => {
                self.tool = Tool::DrawDuct {
                    from: None,
                    points: Vec::new(),
                }
            }
            // Without data yet, `Msg::Data` starts it
            MapSelection::NewCable => self.new_cable(),
            _ => {}
        }
        if !matches!(self.tool, Tool::Select) {
            self.sheet_open = true;
        }
    }

    fn selection_exists(&self) -> bool {
        let Some(model) = &self.model else {
            return true;
        };
        match self.selected {
            Selected::Nothing => true,
            Selected::Schacht(key) => model.schacht(key).is_some(),
            Selected::Duct(key) => model.duct(key).is_some(),
            Selected::Cable(key) => model.cable(key).is_some(),
        }
    }

    /// Ends drawing, placing and editing a path.
    fn cancel_modes(&mut self) {
        if self.cable_edit {
            self.cable_edit = false;
            self.drop_empty_new_cable();
        }
        self.tool = Tool::Select;
        self.placing = None;
        self.vertex = None;
    }

    /// Selects without touching the path (new objects aren't in it).
    fn select_local(&mut self, selected: Selected) {
        self.cancel_modes();
        self.selected = selected;
        self.position = PositionText::default();
        self.file = None;
        self.sheet_open = selected != Selected::Nothing;
    }

    /// Selects and keeps a stored object in the path, so the browser's back goes back to it and
    /// a link can select it.
    fn select(&mut self, ctx: &Context<Self>, selected: Selected) {
        if selected == self.selected {
            return;
        }
        self.select_local(selected);
        self.sync_path(ctx);
    }

    /// Puts the selection into the path, if it is stored or nothing.
    fn sync_path(&self, ctx: &Context<Self>) {
        // A new object isn't in the path (it has no id yet), which keeps what it held
        let selection = match self.selected {
            Selected::Schacht(IdOrNew::Id(id)) => MapSelection::Schacht { id },
            Selected::Duct(IdOrNew::Id(id)) => MapSelection::Duct { id },
            Selected::Cable(IdOrNew::Id(id)) => MapSelection::Cable { id },
            Selected::Nothing => MapSelection::Nothing,
            _ => return,
        };
        if selection != ctx.props().selection {
            let view = PlanView::Map {
                state: self.state(),
                selection,
            };
            navigate(ctx.link(), ctx.props().plan_id, view);
        }
    }

    /// What the map shows besides the selection, as the route keeps it.
    fn state(&self) -> MapState {
        MapState {
            view: self.map.view(),
            background: self.map.background(),
            search: Some(self.search.as_str())
                .filter(|search| !search.trim().is_empty())
                .map(Box::from),
        }
    }

    /// Keeps the part of the map, its background and the search in the route, so a link shows
    /// the same.
    fn sync_state(&self, ctx: &Context<Self>) {
        let state = self.state();
        if state != ctx.props().state {
            let view = PlanView::Map {
                state,
                selection: ctx.props().selection,
            };
            replace_view(ctx.link(), ctx.props().plan_id, view);
        }
    }

    /// Shows the part of the map and the background of the route; a part shown this way isn't
    /// fitted to the data any more.
    fn apply_state(&mut self, state: &MapState) {
        if self.map.map().is_none() {
            return;
        }
        if let Some(background) = state.background {
            self.map.set_background(background);
        }
        if let Some(view) = state.view {
            self.map.set_view(view);
            self.fitted = true;
        }
    }

    fn map_clicked(&mut self, ctx: &Context<Self>, point: GeoPoint) {
        if js_sys::Date::now() - self.object_clicked < OBJECT_CLICK_MS {
            return;
        }
        let editable = self.can_edit(ctx);
        if let Some(key) = self.placing.take()
            && editable
        {
            self.move_schacht(ctx, key, point);
            self.sheet_open = true;
            return;
        }
        match &mut self.tool {
            Tool::PlaceSchacht if editable => {
                let key = IdOrNew::Temporary(Uuid::new_v4());
                let owner = self.default_owner();
                if let Some(model) = &mut self.model {
                    model.add_schacht(Schacht {
                        key,
                        name: String::new(),
                        typ: None,
                        owner,
                        location: Some(point),
                        lv95: None,
                        lagebestimmung: Genauigkeit::Ungenau,
                        deleted: false,
                    });
                }
                self.convert_location(ctx, key, point);
                self.tool = Tool::Select;
                self.select(ctx, Selected::Schacht(key));
            }
            Tool::DrawDuct {
                from: Some(_),
                points,
            } if editable => points.push(point),
            // A click beside a chosen point of a course only drops that choice
            Tool::Select if !self.cable_edit && self.vertex.is_some() => self.vertex = None,
            Tool::Select if !self.cable_edit => self.select(ctx, Selected::Nothing),
            _ => {}
        }
    }

    fn schacht_clicked(&mut self, ctx: &Context<Self>, key: IdOrNew) {
        self.object_clicked = js_sys::Date::now();
        match &mut self.tool {
            Tool::DrawDuct { from, points } => match *from {
                None => *from = Some(key),
                Some(start) if start != key => {
                    let points = std::mem::take(points);
                    self.finish_duct(ctx, start, key, points);
                }
                Some(_) => {}
            },
            Tool::PlaceSchacht => {}
            Tool::Select if self.cable_edit || self.placing.is_some() => {}
            Tool::Select => self.select(ctx, Selected::Schacht(key)),
        }
    }

    fn default_owner(&self) -> i32 {
        self.data
            .as_ref()
            .and_then(|data| {
                data.owners
                    .iter()
                    .find(|o| o.is_default)
                    .or(data.owners.first())
            })
            .map_or(0, |owner| owner.id)
    }

    fn finish_duct(&mut self, ctx: &Context<Self>, a: IdOrNew, z: IdOrNew, inner: Vec<GeoPoint>) {
        let key = IdOrNew::Temporary(Uuid::new_v4());
        let owner = self.default_owner();
        if let Some(model) = &mut self.model {
            model.add_duct(Duct {
                key,
                a,
                z,
                description: String::new(),
                owner,
                leitungskataster: false,
                lagebestimmung: Genauigkeit::Ungenau,
                width_mm: None,
                inner,
                deleted: false,
            });
        }
        self.tool = Tool::Select;
        self.select(ctx, Selected::Duct(key));
    }

    /// The last point drawn becomes a new Schacht, where the duct ends.
    fn last_point_as_schacht(&mut self, ctx: &Context<Self>) {
        let Tool::DrawDuct {
            from: Some(start),
            points,
        } = &mut self.tool
        else {
            return;
        };
        let Some(end) = points.pop() else {
            return;
        };
        let (start, inner) = (*start, std::mem::take(points));
        let key = IdOrNew::Temporary(Uuid::new_v4());
        let owner = self.default_owner();
        if let Some(model) = &mut self.model {
            model.add_schacht(Schacht {
                key,
                name: String::new(),
                typ: None,
                owner,
                location: Some(end),
                lv95: None,
                lagebestimmung: Genauigkeit::Ungenau,
                deleted: false,
            });
        }
        self.convert_location(ctx, key, end);
        self.finish_duct(ctx, start, key, inner);
    }

    fn new_cable(&mut self) {
        let key = IdOrNew::Temporary(Uuid::new_v4());
        if let Some(model) = &mut self.model {
            model.add_cable(Cable {
                key,
                name: String::new(),
                bundles: 1,
                fibers: 12,
                from: None,
                path: Vec::new(),
                deleted: false,
            });
        } else {
            return;
        }
        self.select_local(Selected::Cable(key));
        self.cable_edit = true;
    }

    /// A new cable left without name and path was only started: it goes.
    fn drop_empty_new_cable(&mut self) {
        if let Selected::Cable(key) = self.selected
            && let Some(model) = &mut self.model
            && model.is_new(Kind::Cable, key)
            && model
                .cable(key)
                .is_some_and(|c| c.path.is_empty() && c.name.trim().is_empty())
        {
            model.revert(Kind::Cable, key);
            self.selected = Selected::Nothing;
        }
    }

    fn dropped(&mut self, ctx: &Context<Self>, target: DragTarget, point: GeoPoint) {
        match target {
            DragTarget::Schacht(key) => self.move_schacht(ctx, key, point),
            DragTarget::Vertex(index) => {
                if let Selected::Duct(key) = self.selected
                    && let Some(duct) = self.model.as_mut().and_then(|m| m.duct_mut(key))
                    && index < duct.inner.len()
                {
                    duct.inner[index] = point;
                }
            }
            DragTarget::Midpoint(segment) => {
                if let Selected::Duct(key) = self.selected
                    && let Some(duct) = self.model.as_mut().and_then(|m| m.duct_mut(key))
                    && segment <= duct.inner.len()
                {
                    duct.inner.insert(segment, point);
                }
            }
        }
        self.vertex = None;
    }

    /// Moves a Schacht; its LV95 position comes from the backend afterwards.
    fn move_schacht(&mut self, ctx: &Context<Self>, key: IdOrNew, point: GeoPoint) {
        if let Some(schacht) = self.model.as_mut().and_then(|m| m.schacht_mut(key)) {
            schacht.location = Some(point);
            schacht.lv95 = None;
        }
        self.convert_location(ctx, key, point);
    }

    fn convert_location(&mut self, ctx: &Context<Self>, key: IdOrNew, point: GeoPoint) {
        let input = PositionInput::Wgs84(GeoPointInput {
            lat: point.lat,
            lng: point.lng,
        });
        self.convert(ctx, key, input);
    }

    fn convert(&mut self, ctx: &Context<Self>, key: IdOrNew, input: PositionInput) {
        self.conversion += 1;
        let request = self.conversion;
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            let result = convert_point(credentials.as_ref(), input).await;
            scope.send_message(Msg::Converted(request, key, result));
        });
    }

    /// A typed position: a proposal or an invalid one waits, a valid one is converted.
    fn apply_position(&mut self, ctx: &Context<Self>, position: Option<PositionInput>) {
        let Selected::Schacht(key) = self.selected else {
            return;
        };
        let position = match position {
            Some(position) => Ok(position),
            None => panel::parse_position(&self.position.text),
        };
        match position {
            Ok(position) => {
                self.position.state = PositionState::Converting;
                self.convert(ctx, key, position);
            }
            Err(state) => self.position.state = state,
        }
    }

    fn edit(&mut self, edit: Edit) {
        let Some(model) = &mut self.model else {
            return;
        };
        match self.selected {
            Selected::Schacht(key) => {
                let Some(schacht) = model.schacht_mut(key) else {
                    return;
                };
                match edit {
                    Edit::Name(name) => schacht.name = name,
                    Edit::Typ(typ) => schacht.typ = typ,
                    Edit::Owner(Some(owner)) => schacht.owner = owner,
                    Edit::Lagebestimmung(Some(lage)) => schacht.lagebestimmung = lage,
                    _ => {}
                }
            }
            Selected::Duct(key) => {
                let Some(duct) = model.duct_mut(key) else {
                    return;
                };
                match edit {
                    Edit::SchachtA(Some(a)) if a != duct.z => duct.a = a,
                    Edit::SchachtZ(Some(z)) if z != duct.a => duct.z = z,
                    Edit::Description(description) => duct.description = description,
                    Edit::Owner(Some(owner)) => duct.owner = owner,
                    Edit::Leitungskataster(on) => duct.leitungskataster = on,
                    Edit::Lagebestimmung(Some(lage)) => duct.lagebestimmung = lage,
                    // Empty: no width; something not a number (the browser gives "") keeps it
                    Edit::Width(width) => match width.trim() {
                        "" => duct.width_mm = None,
                        width => {
                            if let Ok(width) = width.parse() {
                                duct.width_mm = Some(width);
                            }
                        }
                    },
                    _ => {}
                }
            }
            Selected::Cable(key) => {
                let Some(cable) = model.cable_mut(key) else {
                    return;
                };
                match edit {
                    Edit::Name(name) => cable.name = name,
                    Edit::Bundles(bundles) => cable.bundles = bundles.trim().parse().unwrap_or(0),
                    Edit::Fibers(fibers) => cable.fibers = fibers.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
            Selected::Nothing => {}
        }
    }

    /// Marks the selected object to delete when saving (a new one goes right away).
    fn set_deleted(&mut self, deleted: bool) {
        let Some(model) = &mut self.model else {
            return;
        };
        let (kind, key) = match self.selected {
            Selected::Schacht(key) => (Kind::Schacht, key),
            Selected::Duct(key) => (Kind::Duct, key),
            Selected::Cable(key) => (Kind::Cable, key),
            Selected::Nothing => return,
        };
        if deleted && model.is_new(kind, key) {
            model.revert(kind, key);
            self.selected = Selected::Nothing;
            return;
        }
        match kind {
            Kind::Schacht => {
                if let Some(s) = model.schacht_mut(key) {
                    s.deleted = deleted;
                }
            }
            Kind::Duct => {
                if let Some(d) = model.duct_mut(key) {
                    d.deleted = deleted;
                }
            }
            Kind::Cable => {
                if let Some(c) = model.cable_mut(key) {
                    c.deleted = deleted;
                }
            }
        }
        self.cable_edit = false;
    }

    fn save(&mut self, ctx: &Context<Self>) {
        self.cancel_modes();
        let Some(model) = &self.model else {
            return;
        };
        if self.saving || model.changes().iter().any(|c| c.problem.is_some()) {
            return;
        }
        let input = model.to_input();
        self.saving = true;
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            let result = save_map_changes(credentials.as_ref(), input).await;
            scope.send_message(Msg::Saved(result));
        });
    }

    fn saved(
        &mut self,
        ctx: &Context<Self>,
        result: Result<Vec<CreatedObject>, FrontendError>,
    ) -> bool {
        match result {
            Ok(created) => {
                let count = self.model.as_ref().map_or(0, |m| m.changes().len());
                toast_success(ctx.link(), format!("{} gespeichert", changes_text(count)));
                // A new object selected keeps being selected under its id
                let stored = |key: IdOrNew| match key {
                    IdOrNew::Temporary(uuid) => created
                        .iter()
                        .find(|c| c.new == uuid.to_string())
                        .map_or(key, |c| IdOrNew::Id(c.id)),
                    key => key,
                };
                let deleted = self.model.as_ref().is_some_and(|m| match self.selected {
                    Selected::Schacht(key) => m.schacht(key).is_some_and(|s| s.deleted),
                    Selected::Duct(key) => m.duct(key).is_some_and(|d| d.deleted),
                    Selected::Cable(key) => m.cable(key).is_some_and(|c| c.deleted),
                    Selected::Nothing => false,
                });
                let selected = match self.selected {
                    _ if deleted => Selected::Nothing,
                    Selected::Schacht(key) => Selected::Schacht(stored(key)),
                    Selected::Duct(key) => Selected::Duct(stored(key)),
                    Selected::Cable(key) => Selected::Cable(stored(key)),
                    Selected::Nothing => Selected::Nothing,
                };
                // Deleted objects aren't there any more after the new data, nor in the path
                self.select_local(selected);
                self.sync_path(ctx);
                Self::fetch(ctx);
            }
            Err(error) => {
                self.saving = false;
                if let FrontendError::User(UserError::MapChangeRefused { object, .. }) = &error {
                    let key = match (object.id, object.new.as_deref()) {
                        (Some(id), _) => Some(IdOrNew::Id(id)),
                        (None, Some(new)) => Uuid::parse_str(new).ok().map(IdOrNew::Temporary),
                        (None, None) => None,
                    };
                    if let Some(key) = key {
                        let selected = match object.kind {
                            ObjectKind::Schacht => Selected::Schacht(key),
                            ObjectKind::Duct => Selected::Duct(key),
                            ObjectKind::Cable => Selected::Cable(key),
                            _ => self.selected,
                        };
                        self.select(ctx, selected);
                        self.reveal = true;
                    }
                }
                toast_error(
                    ctx.link(),
                    "Änderungen konnten nicht gespeichert werden",
                    &error,
                );
            }
        }
        true
    }

    fn read_file(&self, ctx: &Context<Self>) {
        let Some(input) = self.file_input.cast::<HtmlInputElement>() else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        // Choosing the same file again fires a change again
        input.set_value("");
        let scope = ctx.link().clone();
        spawn_local(async move {
            let name = file.name();
            let result = match JsFuture::from(file.text()).await {
                Ok(text) => read_geo_file(&name, &text.as_string().unwrap_or_default())
                    .map_err(|reason| FrontendError::InvalidFile(reason.into())),
                Err(error) => Err(FrontendError::Browser(error)),
            };
            scope.send_message(Msg::FileRead(name.into(), result));
        });
    }

    /// Lets the backend fit the file's line to the duct's stored Schächte.
    fn check_file(&mut self, ctx: &Context<Self>) {
        let (Selected::Duct(key), Some(file), Some(model)) =
            (self.selected, &self.file, &self.model)
        else {
            return;
        };
        let Some(duct) = model.duct(key) else {
            return;
        };
        let (IdOrNew::Id(a), IdOrNew::Id(z)) = (duct.a, duct.z) else {
            return;
        };
        let Some(line) = file.content.lines.get(file.line) else {
            return;
        };
        let input = LineInput {
            system: file.content.system,
            points: line
                .points
                .iter()
                .map(|p| CoordinateInput { x: p.x, y: p.y })
                .collect(),
        };
        self.file_check += 1;
        let request = self.file_check;
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            let result = check_duct_line(credentials.as_ref(), a, z, input).await;
            scope.send_message(Msg::FileChecked(request, result));
        });
    }

    /// How much of the map the sheet covers, in pixels: half of it once open.
    fn covered(&self) -> f64 {
        if self.wide {
            return 0.0;
        }
        let height = self
            .map
            .container()
            .cast::<web_sys::HtmlElement>()
            .map_or(0.0, |container| f64::from(container.client_height()));
        if self.sheet_open { height * 0.5 } else { 120.0 }
    }

    /// Shows everything once, or the selection of a link.
    fn fit(&mut self, ctx: &Context<Self>) {
        if self.fitted {
            return;
        }
        let (Some(map), Some(model)) = (self.map.map(), &self.model) else {
            return;
        };
        self.fitted = true;
        let selected: Vec<GeoPoint> = match Selected::from(ctx.props().selection) {
            Selected::Schacht(key) => model
                .schacht(key)
                .and_then(|s| s.location)
                .into_iter()
                .collect(),
            Selected::Duct(key) => model
                .duct(key)
                .and_then(|d| model.line(d))
                .unwrap_or_default(),
            Selected::Cable(key) => model
                .cable(key)
                .map(|c| {
                    c.path
                        .iter()
                        .filter_map(|d| model.duct(*d).and_then(|d| model.line(d)))
                        .flatten()
                        .collect()
                })
                .unwrap_or_default(),
            Selected::Nothing => Vec::new(),
        };
        if selected.is_empty() {
            let points: Vec<GeoPoint> = model
                .schaechte()
                .filter_map(|s| s.location)
                .chain(model.ducts().flat_map(|d| d.inner.clone()))
                .collect();
            fit_points_above(map, &points, self.covered());
        } else {
            fit_points_above(map, &selected, self.covered());
        }
    }

    /// Moves the map so the selection isn't hidden by the sheet or outside the map.
    fn reveal_selection(&self) {
        let (Some(map), Some(model)) = (self.map.map(), &self.model) else {
            return;
        };
        let point = match self.selected {
            Selected::Nothing => None,
            Selected::Schacht(key) => model.schacht(key).and_then(|s| s.location),
            Selected::Duct(key) => model
                .duct(key)
                .and_then(|d| model.line(d))
                .and_then(|line| line.get(line.len() / 2).copied()),
            Selected::Cable(key) => model
                .cable(key)
                .and_then(|c| c.path.first().copied())
                .and_then(|d| model.duct(d))
                .and_then(|d| model.line(d))
                .and_then(|line| line.first().copied()),
        };
        if let Some(point) = point {
            pan_inside_above(map, point, self.covered());
        }
    }
}

/// A click on the map this soon after one on an object (ms) is the same click
const OBJECT_CLICK_MS: f64 = 100.0;

/// „1 Änderung“, „3 Änderungen“.
fn changes_text(count: usize) -> String {
    if count == 1 {
        "1 Änderung".to_string()
    } else {
        format!("{count} Änderungen")
    }
}

/// Asks the device for its location; the answer comes as `Msg::Located` or `Msg::LocateFailed`.
fn locate(ctx: &Context<Map>, key: IdOrNew) -> Result<(), FrontendError> {
    let geolocation = gloo_utils::window()
        .navigator()
        .geolocation()
        .map_err(|_| FrontendError::BrowserMissing(BrowserPart::Geolocation))?;
    let scope = ctx.link().clone();
    let on_success = Closure::once_into_js(move |position: JsValue| {
        let position: Position = position.unchecked_into();
        let coords = position.coords();
        scope.send_message(Msg::Located(
            key,
            GeoPoint {
                lat: coords.latitude(),
                lng: coords.longitude(),
            },
        ));
    });
    let scope = ctx.link().clone();
    let on_error = Closure::once_into_js(move |error: JsValue| {
        let error: PositionError = error.unchecked_into();
        scope.send_message(Msg::LocateFailed(FrontendError::Geolocation {
            code: error.code(),
            message: error.message().into(),
        }));
    });
    let options = PositionOptions::new();
    options.set_enable_high_accuracy(true);
    options.set_timeout(20_000);
    geolocation
        .get_current_position_with_error_callback_and_options(
            on_success.unchecked_ref(),
            Some(on_error.unchecked_ref()),
            &options,
        )
        .map_err(FrontendError::Browser)
}
