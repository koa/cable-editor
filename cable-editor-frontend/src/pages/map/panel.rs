//! The map's page: the map with its tools and the hint what a click does, beside it the panel
//! with the collected changes and the selected object (for planners a form, for readers its
//! details), on phones in a sheet.

use super::{
    Edit, FileImport, Map, Msg, PositionState, Selected, Tool,
    model::{Cable, Duct, Kind, Model, Schacht},
};
use crate::{
    components::{
        icon_button::IconButton,
        links::{OwnerLink, SchachtTypLink},
        page_layout::PageLayout,
        plan_link::PlanLink,
        select::Select,
    },
    error::FrontendError,
    geo::coordinates::{Check, CoordinateSystem, check, format_lv95, parse_number, split_pair},
    graphql::authenticated::{
        Genauigkeit, IdOrNew, list_plans::BASELINE_PLAN_ID, schacht_properties::PositionInput,
        schacht_types::icon_src,
    },
    icons::{IconDrawDuct, IconPlaceSchacht, IconPullCable, IconSelect},
    pages::router::{CabinetView, DuctView, PlanView},
};
use cable_editor_common::ObjectKind;
use patternfly_yew::prelude::{
    ActionGroup, Alert, AlertType, Button, ButtonVariant, Checkbox, CheckboxState, Color,
    DescriptionGroup, DescriptionList, DescriptionListMode, Drawer, DrawerActions, DrawerContent,
    DrawerContentBody, DrawerHead, DrawerPanelContent, DrawerPosition, ExpandableSection, Form,
    FormGroup, FormHelperText, Icon, InputState, Label, Level, Size, Spinner, TextInput,
    TextInputType, Title, ToggleGroup, ToggleGroupItem, WithBreakpoints,
};
use yew::{Context, Html, classes, html, html::IntoPropValue};

impl Map {
    pub(super) fn view_page(&self, ctx: &Context<Self>) -> Html {
        let status = if let Some(error) = &self.error {
            IntoPropValue::<Html>::into_prop_value(error)
        } else if self.model.is_none() {
            html!(<Spinner/>)
        } else {
            Html::default()
        };
        let position = if self.wide {
            DrawerPosition::Right
        } else {
            DrawerPosition::Bottom
        };
        let sheet = if self.wide {
            None
        } else if self.sheet_open {
            Some("map-page--sheet-open")
        } else {
            Some("map-page--sheet-closed")
        };
        let handle = (!self.wide).then(|| {
            let onclick = ctx.link().callback(|_| Msg::ToggleSheet);
            let label = if self.sheet_open {
                "Blatt zuklappen"
            } else {
                "Blatt aufklappen"
            };
            html! {
                <button type="button" class="map-page__handle" aria-label={label} title={label}
                    aria-expanded={self.sheet_open.to_string()} {onclick}/>
            }
        });
        let panel_content = html! {
            <>
                {handle}
                {self.view_changes(ctx)}
                {self.view_panel(ctx)}
            </>
        };
        // Leaflet owns the map container's children, so it must not get any from Yew, and the
        // container must stay the same element: its siblings are always rendered.
        html! {
            <PageLayout title="Karte">
                {status}
                <div class={classes!("map-page", sheet)}>
                    <Drawer expanded=true inline={self.wide} {position}>
                        <DrawerContent {panel_content}>
                            <DrawerContentBody>
                                <div class="map-page__overlay">{self.view_overlay(ctx)}</div>
                                <div class="map-page__map" ref={self.map.container()}/>
                            </DrawerContentBody>
                        </DrawerContent>
                    </Drawer>
                </div>
                <input
                    type="file"
                    accept=".geojson,.json,.gpx"
                    class="map-page__file"
                    aria-label="Verlauf aus Datei"
                    ref={self.file_input.clone()}
                    onchange={ctx.link().callback(|_| Msg::FileChosen)}
                />
            </PageLayout>
        }
    }

    /// The tools (planners) and the hint what the next click does.
    fn view_overlay(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let tools = self.can_edit(ctx).then(|| {
            let drawing = matches!(self.tool, Tool::DrawDuct { .. });
            let pulling = self.cable_edit
                && matches!(self.selected, Selected::Cable(key) if self.model.as_ref().is_some_and(|m| m.is_new(Kind::Cable, key)));
            html! {
                <ToggleGroup class="map-page__tools">
                    <ToggleGroupItem
                        icon={html!(<IconSelect/>)}
                        text={html!("Auswählen")}
                        selected={self.tool == Tool::Select && !pulling}
                        onchange={link.callback(|()| Msg::SetTool(Tool::Select))}
                    />
                    <ToggleGroupItem
                        icon={html!(<IconPlaceSchacht/>)}
                        text={html!("Schacht setzen")}
                        selected={self.tool == Tool::PlaceSchacht}
                        onchange={link.callback(|()| Msg::SetTool(Tool::PlaceSchacht))}
                    />
                    <ToggleGroupItem
                        icon={html!(<IconDrawDuct/>)}
                        text={html!("Trasse ziehen")}
                        selected={drawing}
                        onchange={link.callback(|()| Msg::SetTool(Tool::DrawDuct { from: None, points: Vec::new() }))}
                    />
                    <ToggleGroupItem
                        icon={html!(<IconPullCable/>)}
                        text={html!("Kabel einziehen")}
                        selected={pulling}
                        onchange={link.callback(|()| Msg::NewCable)}
                    />
                </ToggleGroup>
            }
        });
        html! {
            <>
                {tools}
                {self.view_hint(ctx)}
            </>
        }
    }

    fn view_hint(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let button = |label: &'static str, msg: fn() -> Msg| {
            html! {
                <Button variant={ButtonVariant::Secondary} onclick={link.callback(move |_| msg())}>{label}</Button>
            }
        };
        let model = self.model.as_ref();
        let (text, buttons): (String, Vec<Html>) = if let Some(key) = self.placing {
            let name = model.map(|m| m.schacht_name(key)).unwrap_or_default();
            (
                format!("Tippe auf die Karte, um „{name}“ zu setzen."),
                vec![button("Abbrechen", || Msg::CancelTool)],
            )
        } else if self.cable_edit {
            let empty = matches!(self.selected, Selected::Cable(key) if model.and_then(|m| m.cable(key)).is_some_and(|c| c.path.is_empty()));
            let text = if empty {
                "Tippe auf die Trasse, in der das Kabel beginnt."
            } else {
                "Tippe auf eine Trasse mit +, um den Weg zu verlängern, oder auf ein Ende mit −, um es wegzunehmen."
            };
            (
                text.to_string(),
                vec![button("Fertig", || Msg::EditCablePath(false))],
            )
        } else {
            match &self.tool {
                Tool::PlaceSchacht => (
                    "Tippe auf die Karte, um einen neuen Schacht zu setzen.".to_string(),
                    vec![button("Abbrechen", || Msg::CancelTool)],
                ),
                Tool::DrawDuct { from: None, .. } => (
                    "Tippe auf den Schacht, bei dem die Trasse beginnt.".to_string(),
                    vec![button("Abbrechen", || Msg::CancelTool)],
                ),
                Tool::DrawDuct {
                    from: Some(_),
                    points,
                } => {
                    let mut buttons = Vec::new();
                    if !points.is_empty() {
                        buttons.push(button("Letzten Punkt entfernen", || Msg::UndoPoint));
                        buttons.push(button("Letzten Punkt als neuen Schacht", || {
                            Msg::LastPointAsSchacht
                        }));
                    }
                    buttons.push(button("Abbrechen", || Msg::CancelTool));
                    (
                        "Tippe auf die Karte für Knickpunkte, dann auf den Schacht, bei dem die Trasse endet."
                            .to_string(),
                        buttons,
                    )
                }
                Tool::Select if self.vertex.is_some() => (
                    "Knickpunkt ausgewählt.".to_string(),
                    vec![button("Punkt entfernen", || Msg::RemoveVertex)],
                ),
                Tool::Select => return Html::default(),
            }
        };
        html! {
            <div class="map-page__hint">
                <span class="map-page__hint-text">{text}</span>
                {for buttons}
            </div>
        }
    }

    /// The collected changes: how many, what, taking each back, saving or discarding all.
    fn view_changes(&self, ctx: &Context<Self>) -> Html {
        let Some(model) = &self.model else {
            return Html::default();
        };
        if !self.can_edit(ctx) {
            return Html::default();
        }
        let changes = model.changes();
        if changes.is_empty() {
            return Html::default();
        }
        let link = ctx.link();
        let problems: Vec<String> = changes
            .iter()
            .filter_map(|c| c.problem.map(|p| format!("{} ({p})", c.text)))
            .collect();
        let title = if changes.len() == 1 {
            "1 ungespeicherte Änderung".to_string()
        } else {
            format!("{} ungespeicherte Änderungen", changes.len())
        };
        let list = html! {
            <ul class="map-page__changes">
                {for changes.iter().map(|change| {
                    let (kind, key) = (change.kind, change.key);
                    let show = (!self.is_deleted(model, kind, key)).then(|| {
                        let selected = selected(kind, key);
                        html!(<Button variant={ButtonVariant::InlineLink} onclick={link.callback(move |_| Msg::Select(selected))}>{"Zeigen"}</Button>)
                    });
                    html! {
                        <li>
                            <span>{change.text.clone()}{change.problem.map(|p| html!(<strong>{format!(" – {p}")}</strong>))}</span>
                            {show}
                            <Button variant={ButtonVariant::InlineLink} onclick={link.callback(move |_| Msg::Revert(kind, key))}>{"Rückgängig"}</Button>
                        </li>
                    }
                })}
            </ul>
        };
        let in_plan = ctx.props().plan_id != BASELINE_PLAN_ID;
        html! {
            <div class="map-page__changes-bar">
                <Alert inline=true r#type={AlertType::Warning} {title}>
                    if !problems.is_empty() {
                        <p>{format!("Speichern geht erst, wenn das ergänzt oder verworfen ist: {}.", problems.join(", "))}</p>
                    }
                    if in_plan {
                        <p>{"Schächte, Trassen und Kabel gelten für alle Planungen, nicht nur für diese."}</p>
                    }
                    <ExpandableSection
                        toggle_text_hidden="Änderungen anzeigen"
                        toggle_text_expanded="Änderungen ausblenden"
                        expanded={Some(self.changes_open)}
                        ontoggle={link.callback(|_| Msg::ToggleChanges)}
                    >
                        {list}
                    </ExpandableSection>
                    <ActionGroup>
                        <Button
                            variant={ButtonVariant::Primary}
                            label="Speichern"
                            disabled={!problems.is_empty() || self.saving}
                            onclick={link.callback(|_| Msg::Save)}
                        />
                        <Button variant={ButtonVariant::Link} label="Alle verwerfen" disabled={self.saving}
                            onclick={link.callback(|_| Msg::Discard)}/>
                    </ActionGroup>
                </Alert>
            </div>
        }
    }

    fn is_deleted(&self, model: &Model, kind: Kind, key: IdOrNew) -> bool {
        match kind {
            Kind::Schacht => model.schacht(key).is_none_or(|s| s.deleted),
            Kind::Duct => model.duct(key).is_none_or(|d| d.deleted),
            Kind::Cable => model.cable(key).is_none_or(|c| c.deleted),
        }
    }

    fn view_panel(&self, ctx: &Context<Self>) -> Html {
        let Some(model) = &self.model else {
            return Html::default();
        };
        match &self.tool {
            Tool::DrawDuct { from, points } => {
                let start = from.map(|key| model.schacht_name(key));
                return html! {
                    <>
                        {self.head(ctx, None, "Neue Trasse".to_string(), None)}
                        <DrawerPanelContent>
                            <ol class="map-page__steps">
                                <li>{match start {
                                    Some(name) => format!("Beginnt bei „{name}“"),
                                    None => "Schacht antippen, bei dem sie beginnt".to_string(),
                                }}</li>
                                <li>{format!("Knickpunkte setzen ({})", points.len())}</li>
                                <li>{"Schacht antippen, bei dem sie endet"}</li>
                            </ol>
                            <p class="map-page__note">{"Der gezeichnete Verlauf ist grob; einen genauen liest „Verlauf aus Datei …“ bei der Trasse. Liegt sie im Verlauf einer bestehenden Trasse, gehört das Kabel in jene."}</p>
                        </DrawerPanelContent>
                    </>
                };
            }
            Tool::PlaceSchacht => {
                return html! {
                    <>
                        {self.head(ctx, None, "Neuer Schacht".to_string(), None)}
                        <DrawerPanelContent>
                            <p>{"Tippe auf die Karte. Name, Typ und Eigentümer stellst du danach hier ein."}</p>
                        </DrawerPanelContent>
                    </>
                };
            }
            Tool::Select => {}
        }
        match self.selected {
            Selected::Nothing => self.view_overview(ctx, model),
            Selected::Schacht(key) => match model.schacht(key) {
                Some(schacht) => self.view_schacht(ctx, model, schacht),
                None => self.not_found(ctx, ObjectKind::Schacht, key),
            },
            Selected::Duct(key) => match model.duct(key) {
                Some(duct) => self.view_duct(ctx, model, duct),
                None => self.not_found(ctx, ObjectKind::Duct, key),
            },
            Selected::Cable(key) => match model.cable(key) {
                Some(cable) => self.view_cable(ctx, model, cable),
                None => self.not_found(ctx, ObjectKind::Cable, key),
            },
        }
    }

    /// The panel's head: an icon (the Schacht's type), the title, a label telling what is
    /// changed, a button closing it.
    fn head(
        &self,
        ctx: &Context<Self>,
        icon: Option<&str>,
        title: String,
        state: Option<(Kind, IdOrNew)>,
    ) -> Html {
        let label = state.and_then(|(kind, key)| self.state_label(kind, key));
        let close =
            !matches!(self.selected, Selected::Nothing) || !matches!(self.tool, Tool::Select);
        let onclick = ctx.link().callback(|_| Msg::CancelTool);
        let onclose = ctx.link().callback(|_| Msg::Select(Selected::Nothing));
        html! {
            <DrawerHead>
                <div class="map-page__title">
                    if let Some(icon) = icon {
                        <img class="map-page__icon" src={icon_src(icon)} alt=""/>
                    }
                    <Title level={Level::H2} size={Size::XLarge}>{title}</Title>
                    {label}
                </div>
                if close {
                    <DrawerActions>
                        <IconButton icon={Icon::Times} name="Schliessen"
                            onclick={if matches!(self.tool, Tool::Select) { onclose } else { onclick }}/>
                    </DrawerActions>
                }
            </DrawerHead>
        }
    }

    fn state_label(&self, kind: Kind, key: IdOrNew) -> Option<Html> {
        let model = self.model.as_ref()?;
        let (text, color) = if self.is_deleted(model, kind, key) {
            ("wird gelöscht", Color::Red)
        } else if model.is_new(kind, key) {
            ("neu", Color::Blue)
        } else if model
            .changes()
            .iter()
            .any(|c| c.kind == kind && c.key == key)
        {
            ("geändert", Color::Yellow)
        } else {
            return None;
        };
        Some(html!(<Label label={text} color={color} compact=true/>))
    }

    fn not_found(&self, ctx: &Context<Self>, kind: ObjectKind, key: IdOrNew) -> Html {
        let error = match key {
            IdOrNew::Id(id) => FrontendError::not_found(kind, id),
            IdOrNew::Temporary(_) => FrontendError::not_found(kind, 0),
        };
        html! {
            <>
                {self.head(ctx, None, "Karte".to_string(), None)}
                <DrawerPanelContent>{IntoPropValue::<Html>::into_prop_value(&error)}</DrawerPanelContent>
            </>
        }
    }

    /// Nothing selected: what to do, finding a cable, the Schächte without a position.
    fn view_overview(&self, ctx: &Context<Self>, model: &Model) -> Html {
        let link = ctx.link();
        let without_position: Vec<&Schacht> =
            model.schaechte().filter(|s| s.location.is_none()).collect();
        let search = self.search.trim().to_lowercase();
        let found: Vec<&Cable> = if search.is_empty() {
            Vec::new()
        } else {
            model
                .cables()
                .filter(|c| c.name.to_lowercase().contains(&search))
                .take(8)
                .collect()
        };
        let text = if self.can_edit(ctx) {
            "Tippe auf einen Schacht oder eine Trasse, um sie zu bearbeiten, oder wähle oben ein Werkzeug."
        } else {
            "Tippe auf einen Schacht oder eine Trasse, um sie anzusehen."
        };
        html! {
            <>
                {self.head(ctx, None, "Karte".to_string(), None)}
                <DrawerPanelContent>
                    if model.schaechte().all(|s| s.location.is_none()) {
                        <Alert inline=true title="Kein Schacht hat eine Position" r#type={AlertType::Info}/>
                    } else {
                        <p>{text}</p>
                    }
                    <Form>
                        <FormGroup label="Kabel suchen">
                            <TextInput value={self.search.clone()} placeholder="Name, z. B. K-1002"
                                onchange={link.callback(Msg::Search)}/>
                        </FormGroup>
                    </Form>
                    if !search.is_empty() {
                        if found.is_empty() {
                            <p class="map-page__note">{"Kein Kabel gefunden."}</p>
                        } else {
                            {self.cable_list(ctx, &found)}
                        }
                    }
                    if !without_position.is_empty() {
                        <Title level={Level::H3} size={Size::Large}>{format!("Ohne Position ({})", without_position.len())}</Title>
                        <ul class="map-page__list">
                            {for without_position.iter().map(|schacht| {
                                let key = schacht.key;
                                html! {
                                    <li>
                                        <Button variant={ButtonVariant::InlineLink}
                                            onclick={link.callback(move |_| Msg::Select(Selected::Schacht(key)))}>
                                            {schacht.name.clone()}
                                        </Button>
                                    </li>
                                }
                            })}
                        </ul>
                    }
                </DrawerPanelContent>
            </>
        }
    }

    fn cable_list(&self, ctx: &Context<Self>, cables: &[&Cable]) -> Html {
        let link = ctx.link();
        if cables.is_empty() {
            return html!(<span>{"keine"}</span>);
        }
        html! {
            <ul class="map-page__list">
                {for cables.iter().map(|cable| {
                    let key = cable.key;
                    html! {
                        <li>
                            <Button variant={ButtonVariant::InlineLink}
                                onclick={link.callback(move |_| Msg::Select(Selected::Cable(key)))}>
                                {Model::cable_title(cable)}
                            </Button>
                            {format!(" ({} Fasern)", cable.bundles * cable.fibers)}
                        </li>
                    }
                })}
            </ul>
        }
    }

    fn duct_list(&self, ctx: &Context<Self>, model: &Model, ducts: &[&Duct]) -> Html {
        let link = ctx.link();
        if ducts.is_empty() {
            return html!(<span>{"keine"}</span>);
        }
        html! {
            <ul class="map-page__list">
                {for ducts.iter().map(|duct| {
                    let key = duct.key;
                    html! {
                        <li>
                            <Button variant={ButtonVariant::InlineLink}
                                onclick={link.callback(move |_| Msg::Select(Selected::Duct(key)))}>
                                {model.duct_title(duct)}
                            </Button>
                        </li>
                    }
                })}
            </ul>
        }
    }

    fn schacht_button(&self, ctx: &Context<Self>, model: &Model, key: IdOrNew) -> Html {
        let name = model.schacht_name(key);
        let name = if name.trim().is_empty() {
            "Neuer Schacht".to_string()
        } else {
            name
        };
        html! {
            <Button variant={ButtonVariant::InlineLink}
                onclick={ctx.link().callback(move |_| Msg::Select(Selected::Schacht(key)))}>
                {name}
            </Button>
        }
    }

    fn owner_options(&self) -> Box<[(i32, String)]> {
        self.data
            .iter()
            .flat_map(|data| &data.owners)
            .map(|owner| (owner.id, owner.name.clone()))
            .collect()
    }

    fn owner_name(&self, id: i32) -> String {
        self.data
            .iter()
            .flat_map(|data| &data.owners)
            .find(|owner| owner.id == id)
            .map(|owner| owner.name.clone())
            .unwrap_or_default()
    }

    fn lage_options() -> Box<[(Genauigkeit, String)]> {
        Genauigkeit::ALL
            .iter()
            .map(|g| (*g, g.title().to_string()))
            .collect()
    }

    fn view_schacht(&self, ctx: &Context<Self>, model: &Model, schacht: &Schacht) -> Html {
        let link = ctx.link();
        let key = schacht.key;
        let typ = schacht
            .typ
            .and_then(|id| self.data.as_ref()?.types.iter().find(|t| t.id == id));
        let title = if schacht.name.trim().is_empty() {
            "Neuer Schacht".to_string()
        } else {
            schacht.name.trim().to_string()
        };
        let head = self.head(
            ctx,
            typ.map(|t| t.icon.as_str()),
            title,
            Some((Kind::Schacht, key)),
        );
        let stored = self.data.as_ref().and_then(|data| match key {
            IdOrNew::Id(id) => data.schaechte.iter().find(|s| s.id == id),
            IdOrNew::Temporary(_) => None,
        });
        let position = match (schacht.lv95, schacht.location) {
            (Some(p), _) => format!("{} / {}", format_lv95(p.e), format_lv95(p.n)),
            (None, Some(l)) => format!("WGS84 {:.6}, {:.6}", l.lat, l.lng),
            (None, None) => "keine".to_string(),
        };
        let ducts: Vec<&Duct> = model.ducts_at(key).collect();
        let cables = model.cables_ending_at(key);
        let overview = match key {
            IdOrNew::Id(id) => Some(html! {
                <div class="map-page__actions">
                    <PlanLink to={PlanView::Cabinet { id, view: CabinetView::Overview }}
                        class="pf-v6-c-button pf-m-link pf-m-inline">{"Panels und Kabel"}</PlanLink>
                </div>
            }),
            IdOrNew::Temporary(_) => None,
        };
        let related = html! {
            <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                <DescriptionGroup term="Trassen">{self.duct_list(ctx, model, &ducts)}</DescriptionGroup>
                <DescriptionGroup term="Kabel, die hier enden">{self.cable_list(ctx, &cables)}</DescriptionGroup>
                if let Some(stored) = stored {
                    <DescriptionGroup term="Geändert">{stored.changed_at.local()}</DescriptionGroup>
                }
            </DescriptionList>
        };
        if !self.can_edit(ctx) || schacht.deleted {
            return html! {
                <>
                    {head}
                    <DrawerPanelContent>
                        if schacht.deleted {
                            {self.deleted_note(ctx)}
                        }
                        <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                            <DescriptionGroup term="Typ">
                                {match typ {
                                    Some(typ) => html!(<SchachtTypLink id={typ.id} text={typ.name.clone().unwrap_or_default()}/>),
                                    None => html!("kein Typ"),
                                }}
                            </DescriptionGroup>
                            <DescriptionGroup term="Eigentümer"><OwnerLink text={self.owner_name(schacht.owner)}/></DescriptionGroup>
                            <DescriptionGroup term="Position (LV95)">{position}</DescriptionGroup>
                            <DescriptionGroup term="Lagebestimmung">{schacht.lagebestimmung.title()}</DescriptionGroup>
                        </DescriptionList>
                        {related}
                        {overview}
                    </DrawerPanelContent>
                </>
            };
        }
        let types: Box<[(i32, String)]> = self
            .data
            .iter()
            .flat_map(|data| &data.types)
            .map(|t| (t.id, t.name.clone().unwrap_or_default()))
            .collect();
        let moved = model
            .saved_schacht(key)
            .is_some_and(|saved| saved.location != schacht.location);
        let lage_help = moved.then(|| {
            FormHelperText::from((
                "Verschoben: stimmt die Lagebestimmung noch?",
                InputState::Warning,
            ))
        });
        let name_help = schacht
            .name
            .trim()
            .is_empty()
            .then(|| FormHelperText::from(("Der Name fehlt", InputState::Error)));
        let delete = self.can_delete(ctx).then(|| {
            let reason = (!ducts.is_empty()).then(|| {
                format!(
                    "Hat noch {}; zuerst {} löschen.",
                    if ducts.len() == 1 {
                        "eine Trasse".to_string()
                    } else {
                        format!("{} Trassen", ducts.len())
                    },
                    if ducts.len() == 1 { "sie" } else { "diese" }
                )
            });
            self.delete_button(ctx, reason)
        });
        html! {
            <>
                {head}
                <DrawerPanelContent>
                    <Form>
                        <FormGroup label="Name" required=true helper_text={name_help}>
                            <TextInput value={schacht.name.clone()} onchange={link.callback(|v| Msg::Edit(Edit::Name(v)))}/>
                        </FormGroup>
                        <FormGroup label="Typ">
                            <Select<i32> value={schacht.typ} options={types} placeholder="kein Typ"
                                onchange={link.callback(|v| Msg::Edit(Edit::Typ(v)))}/>
                        </FormGroup>
                        <FormGroup label="Eigentümer">
                            <Select<i32> value={Some(schacht.owner)} options={self.owner_options()}
                                onchange={link.callback(|v| Msg::Edit(Edit::Owner(v)))}/>
                        </FormGroup>
                        {self.view_position(ctx, schacht, position)}
                        <FormGroup label="Lagebestimmung" helper_text={lage_help}>
                            <Select<Genauigkeit> value={Some(schacht.lagebestimmung)} options={Self::lage_options()}
                                onchange={link.callback(|v| Msg::Edit(Edit::Lagebestimmung(v)))}/>
                        </FormGroup>
                    </Form>
                    {related}
                    {overview}
                    {delete}
                </DrawerPanelContent>
            </>
        }
    }

    /// The position: shown, dragged on the map, typed or taken from the device.
    fn view_position(&self, ctx: &Context<Self>, schacht: &Schacht, shown: String) -> Html {
        let link = ctx.link();
        let state = match &self.position.state {
            PositionState::Idle => None,
            PositionState::Converting => {
                Some(html!(<p class="map-page__note">{"Wird umgerechnet …"}</p>))
            }
            PositionState::Invalid(reason) => {
                Some(html!(<p class="map-page__error">{reason.clone()}</p>))
            }
            PositionState::Proposal { reason, position } => {
                let position = *position;
                let values = match position {
                    PositionInput::Lv95(p) => {
                        format!("{} / {}", format_lv95(p.e), format_lv95(p.n))
                    }
                    PositionInput::Wgs84(p) => format!("{:.6}, {:.6}", p.lat, p.lng),
                };
                Some(html! {
                    <p class="map-page__note">
                        {format!("{reason}. ")}
                        <Button variant={ButtonVariant::InlineLink}
                            onclick={link.callback(move |_| Msg::ApplyPosition(Some(position)))}>
                            {format!("{values} übernehmen")}
                        </Button>
                    </p>
                })
            }
        };
        let help = if schacht.location.is_some() {
            "Den ausgewählten Schacht auf der Karte ziehen, oder:"
        } else {
            "Noch keine Position:"
        };
        html! {
            <FormGroup label="Position (LV95)">
                <p>{shown}</p>
                <p class="map-page__note">{help}</p>
                <div class="map-page__buttons">
                    if schacht.location.is_none() {
                        <Button variant={ButtonVariant::Secondary} label="Auf der Karte setzen"
                            onclick={link.callback(|_| Msg::PlaceOnMap)}/>
                    }
                    <Button variant={ButtonVariant::Secondary} icon={Icon::MapMarker}
                        label="Standort des Geräts" disabled={self.locating}
                        onclick={link.callback(|_| Msg::Locate)}/>
                </div>
                <div class="map-page__typed">
                    <TextInput value={self.position.text.clone()} placeholder="E / N (LV95) oder Breite, Länge"
                        onchange={link.callback(Msg::PositionText)}/>
                    <Button variant={ButtonVariant::Secondary} label="Übernehmen"
                        disabled={self.position.text.trim().is_empty()}
                        onclick={link.callback(|_| Msg::ApplyPosition(None))}/>
                </div>
                {state}
            </FormGroup>
        }
    }

    fn deleted_note(&self, ctx: &Context<Self>) -> Html {
        html! {
            <div class="map-page__deleted">
                <p>{"Wird beim Speichern gelöscht."}</p>
                if self.can_edit(ctx) {
                    <Button variant={ButtonVariant::Secondary} label="Nicht löschen"
                        onclick={ctx.link().callback(|_| Msg::Undelete)}/>
                }
            </div>
        }
    }

    /// „Löschen“ marks it to delete when saving; `reason` why it can't be deleted.
    fn delete_button(&self, ctx: &Context<Self>, reason: Option<String>) -> Html {
        html! {
            <div class="map-page__actions">
                <Button variant={ButtonVariant::DangerSecondary} label="Löschen" disabled={reason.is_some()}
                    onclick={ctx.link().callback(|_| Msg::Delete)}/>
                if let Some(reason) = reason {
                    <p class="map-page__note">{reason}</p>
                }
            </div>
        }
    }

    fn view_duct(&self, ctx: &Context<Self>, model: &Model, duct: &Duct) -> Html {
        let link = ctx.link();
        let key = duct.key;
        let head = self.head(
            ctx,
            None,
            format!("Trasse {}", model.duct_title(duct)),
            Some((Kind::Duct, key)),
        );
        let cables: Vec<&Cable> = model.cables_in(key).collect();
        let length = match model.length(duct) {
            Some(length) => format!("{length:.1} m"),
            None => "unbekannt (ein Schacht hat keine Position)".to_string(),
        };
        let stored = self.data.as_ref().and_then(|data| match key {
            IdOrNew::Id(id) => data.ducts.iter().find(|d| d.id == id),
            IdOrNew::Temporary(_) => None,
        });
        let page = match key {
            IdOrNew::Id(id) => Some(html! {
                <div class="map-page__actions">
                    <PlanLink to={PlanView::Duct { id, view: DuctView::Show }}
                        class="pf-v6-c-button pf-m-link pf-m-inline">{"Seite der Trasse"}</PlanLink>
                </div>
            }),
            IdOrNew::Temporary(_) => None,
        };
        let related = html! {
            <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                <DescriptionGroup term="Länge">{length}</DescriptionGroup>
                <DescriptionGroup term="Kabel">{self.cable_list(ctx, &cables)}</DescriptionGroup>
                if let Some(stored) = stored {
                    <DescriptionGroup term="Geändert">{stored.changed_at.local()}</DescriptionGroup>
                }
            </DescriptionList>
        };
        if !self.can_edit(ctx) || duct.deleted {
            return html! {
                <>
                    {head}
                    <DrawerPanelContent>
                        if duct.deleted {
                            {self.deleted_note(ctx)}
                        }
                        <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                            <DescriptionGroup term="Schächte">
                                {self.schacht_button(ctx, model, duct.a)}{" – "}{self.schacht_button(ctx, model, duct.z)}
                            </DescriptionGroup>
                            if !duct.description.trim().is_empty() {
                                <DescriptionGroup term="Beschreibung">{duct.description.clone()}</DescriptionGroup>
                            }
                            <DescriptionGroup term="Eigentümer"><OwnerLink text={self.owner_name(duct.owner)}/></DescriptionGroup>
                            <DescriptionGroup term="Leitungskataster">
                                {if duct.leitungskataster { "wird geliefert" } else { "wird nicht geliefert" }}
                            </DescriptionGroup>
                            <DescriptionGroup term="Lagebestimmung">{duct.lagebestimmung.title()}</DescriptionGroup>
                            if let Some(width) = duct.width_mm {
                                <DescriptionGroup term="Breite">{format!("{width} mm")}</DescriptionGroup>
                            }
                        </DescriptionList>
                        {related}
                        {page}
                    </DrawerPanelContent>
                </>
            };
        }
        let schaechte: Box<[(IdOrNew, String)]> = model
            .schaechte()
            .map(|s| {
                (
                    s.key,
                    if s.name.trim().is_empty() {
                        "Neuer Schacht".to_string()
                    } else {
                        s.name.clone()
                    },
                )
            })
            .collect();
        let fixed = !cables.is_empty();
        let ends_help = fixed.then(|| {
            FormHelperText::from(
                if cables.len() == 1 {
                    "Fest, solange ein Kabel hindurchläuft".to_string()
                } else {
                    format!("Fest, solange {} Kabel hindurchlaufen", cables.len())
                }
                .as_str(),
            )
        });
        let placeholder = format!(
            "{} – {}",
            model.schacht_name(duct.a),
            model.schacht_name(duct.z)
        );
        let checked = if duct.leitungskataster {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let delete = self.can_delete(ctx).then(|| {
            let reason =
                fixed.then(|| "Kabel laufen hindurch; zuerst ihren Weg ändern.".to_string());
            self.delete_button(ctx, reason)
        });
        html! {
            <>
                {head}
                <DrawerPanelContent>
                    <Form>
                        <FormGroup label="Schacht A">
                            if fixed {
                                <TextInput value={model.schacht_name(duct.a)} readonly=true/>
                            } else {
                                <Select<IdOrNew> value={Some(duct.a)} options={schaechte.clone()}
                                    onchange={link.callback(|v| Msg::Edit(Edit::SchachtA(v)))}/>
                            }
                        </FormGroup>
                        <FormGroup label="Schacht Z" helper_text={ends_help}>
                            if fixed {
                                <TextInput value={model.schacht_name(duct.z)} readonly=true/>
                            } else {
                                <Select<IdOrNew> value={Some(duct.z)} options={schaechte}
                                    onchange={link.callback(|v| Msg::Edit(Edit::SchachtZ(v)))}/>
                            }
                        </FormGroup>
                        <FormGroup label="Beschreibung">
                            <TextInput value={duct.description.clone()} {placeholder}
                                onchange={link.callback(|v| Msg::Edit(Edit::Description(v)))}/>
                        </FormGroup>
                        <FormGroup label="Eigentümer">
                            <Select<i32> value={Some(duct.owner)} options={self.owner_options()}
                                onchange={link.callback(|v| Msg::Edit(Edit::Owner(v)))}/>
                        </FormGroup>
                        <FormGroup label="Leitungskataster">
                            <Checkbox label="An den Leitungskataster liefern (grundstücksübergreifend)" {checked}
                                onchange={link.callback(|state: CheckboxState| Msg::Edit(Edit::Leitungskataster(state == CheckboxState::Checked)))}/>
                        </FormGroup>
                        <FormGroup label="Lagebestimmung">
                            <Select<Genauigkeit> value={Some(duct.lagebestimmung)} options={Self::lage_options()}
                                onchange={link.callback(|v| Msg::Edit(Edit::Lagebestimmung(v)))}/>
                        </FormGroup>
                        <FormGroup label="Breite (mm)">
                            <TextInput r#type={TextInputType::Number}
                                value={duct.width_mm.map(|w| w.to_string()).unwrap_or_default()}
                                onchange={link.callback(|v| Msg::Edit(Edit::Width(v)))}/>
                        </FormGroup>
                        {self.view_course(ctx, model, duct)}
                    </Form>
                    {related}
                    {page}
                    {delete}
                </DrawerPanelContent>
            </>
        }
    }

    /// The course: its points on the map, straight, or from a file.
    fn view_course(&self, ctx: &Context<Self>, model: &Model, duct: &Duct) -> Html {
        let link = ctx.link();
        let stored_ends = matches!((duct.a, duct.z), (IdOrNew::Id(_), IdOrNew::Id(_)))
            && [duct.a, duct.z].iter().all(|key| {
                model.schacht(*key).map(|s| s.location)
                    == model.saved_schacht(*key).map(|s| s.location)
            });
        let file = self.file.as_ref().map(|file| self.view_file(ctx, file));
        html! {
            <FormGroup label="Verlauf">
                <p class="map-page__note">{format!(
                    "{} Knickpunkte. Auf der Karte ziehen; am halben Punkt ziehen fügt einen ein, ein Klick auf einen Punkt entfernt ihn.",
                    duct.inner.len()
                )}</p>
                <div class="map-page__buttons">
                    if self.vertex.is_some() {
                        <Button variant={ButtonVariant::Secondary} label="Punkt entfernen"
                            onclick={link.callback(|_| Msg::RemoveVertex)}/>
                    }
                    <Button variant={ButtonVariant::Secondary} label="Gerade Linie" disabled={duct.inner.is_empty()}
                        onclick={link.callback(|_| Msg::StraightLine)}/>
                    <Button variant={ButtonVariant::Secondary} icon={Icon::Upload} label="Verlauf aus Datei …"
                        disabled={!stored_ends}
                        onclick={link.callback(|_| Msg::ChooseFile)}/>
                </div>
                if !stored_ends {
                    <p class="map-page__note">{"Aus einer Datei geht erst, wenn beide Schächte gespeichert sind."}</p>
                }
                {file}
            </FormGroup>
        }
    }

    fn view_file(&self, ctx: &Context<Self>, file: &FileImport) -> Html {
        let link = ctx.link();
        let choice = (file.content.lines.len() > 1).then(|| {
            let options: Box<[(usize, String)]> = file
                .content
                .lines
                .iter()
                .enumerate()
                .map(|(i, line)| (i, if line.name.is_empty() { format!("Linie {}", i + 1) } else { line.name.clone() }))
                .collect();
            html! {
                <Select<usize> value={Some(file.line)} {options}
                    onchange={link.callback(|v: Option<usize>| Msg::FileLine(v.unwrap_or_default()))}/>
            }
        });
        let check = match &file.check {
            None => html!(<Spinner size={patternfly_yew::prelude::SpinnerSize::Md}/>),
            Some(Err(error)) => html!(<p class="map-page__error">{error.clone()}</p>),
            Some(Ok(check)) => {
                let warning = check.needs_confirmation.then(|| {
                    html!(<p class="map-page__error">{format!(
                        "Die Linie endet {:.0} m bzw. {:.0} m von den Schächten entfernt. Ist das die richtige Linie?",
                        check.start_distance, check.end_distance
                    )}</p>)
                });
                html! {
                    <>
                        <p class="map-page__note">{format!("{:.1} m lang{}.", check.length, if check.reversed { ", umgedreht" } else { "" })}</p>
                        {warning}
                    </>
                }
            }
        };
        let ready = matches!(file.check, Some(Ok(_)));
        html! {
            <div class="map-page__file-import">
                <p>{format!("Aus {}", file.name)}</p>
                {choice}
                {check}
                <ActionGroup>
                    <Button variant={ButtonVariant::Primary} label="Verlauf übernehmen" disabled={!ready}
                        onclick={link.callback(|_| Msg::ApplyFile)}/>
                    <Button variant={ButtonVariant::Link} label="Abbrechen"
                        onclick={link.callback(|_| Msg::DiscardFile)}/>
                </ActionGroup>
            </div>
        }
    }

    fn view_cable(&self, ctx: &Context<Self>, model: &Model, cable: &Cable) -> Html {
        let link = ctx.link();
        let key = cable.key;
        let head = self.head(
            ctx,
            None,
            format!("Kabel {}", Model::cable_title(cable)),
            Some((Kind::Cable, key)),
        );
        let sequence = model.sequence(cable);
        let length: f64 = cable
            .path
            .iter()
            .filter_map(|d| model.duct(*d))
            .filter_map(|d| model.length(d))
            .sum();
        let path = if cable.path.is_empty() {
            html!(<span>{"Noch kein Weg"}</span>)
        } else {
            html! {
                <ol class="map-page__path">
                    {for sequence.iter().enumerate().map(|(i, schacht)| {
                        let segment = cable.path.get(i).and_then(|d| model.duct(*d)).and_then(|d| model.length(d));
                        html! {
                            <li>
                                {self.schacht_button(ctx, model, *schacht)}
                                if let Some(segment) = segment {
                                    <span class="map-page__segment">{format!("↓ {segment:.0} m")}</span>
                                }
                            </li>
                        }
                    })}
                </ol>
            }
        };
        let facts = html! {
            <DescriptionList compact=true mode={WithBreakpoints::from(DescriptionListMode::Horizontal)}>
                <DescriptionGroup term="Fasern">{format!("{} × {}", cable.bundles, cable.fibers)}</DescriptionGroup>
                <DescriptionGroup term="Länge">{format!("{length:.0} m")}</DescriptionGroup>
                <DescriptionGroup term="Weg">{path}</DescriptionGroup>
            </DescriptionList>
        };
        if !self.can_edit(ctx) || cable.deleted {
            return html! {
                <>
                    {head}
                    <DrawerPanelContent>
                        if cable.deleted {
                            {self.deleted_note(ctx)}
                        }
                        {facts}
                    </DrawerPanelContent>
                </>
            };
        }
        let name_help = cable
            .name
            .trim()
            .is_empty()
            .then(|| FormHelperText::from(("Der Name fehlt", InputState::Error)));
        let delete = self.can_delete(ctx).then(|| self.delete_button(ctx, None));
        html! {
            <>
                {head}
                <DrawerPanelContent>
                    <Form>
                        <FormGroup label="Name" required=true helper_text={name_help}>
                            <TextInput value={cable.name.clone()} placeholder="z. B. K-1005"
                                onchange={link.callback(|v| Msg::Edit(Edit::Name(v)))}/>
                        </FormGroup>
                        <div class="map-page__fibers">
                            <FormGroup label="Bündel">
                                <TextInput r#type={TextInputType::Number} value={cable.bundles.to_string()}
                                    onchange={link.callback(|v| Msg::Edit(Edit::Bundles(v)))}/>
                            </FormGroup>
                            <FormGroup label="Fasern pro Bündel">
                                <TextInput r#type={TextInputType::Number} value={cable.fibers.to_string()}
                                    onchange={link.callback(|v| Msg::Edit(Edit::Fibers(v)))}/>
                            </FormGroup>
                        </div>
                    </Form>
                    {facts}
                    <p class="map-page__note">{"Sind Fasern an Ports aufgelegt, prüft das Speichern, ob die Belegungen zu den Fasern und den Enden noch passen."}</p>
                    <div class="map-page__buttons">
                        if self.cable_edit {
                            <Button variant={ButtonVariant::Primary} label="Fertig"
                                onclick={link.callback(|_| Msg::EditCablePath(false))}/>
                        } else {
                            <Button variant={ButtonVariant::Secondary} label="Weg bearbeiten"
                                onclick={link.callback(|_| Msg::EditCablePath(true))}/>
                        }
                    </div>
                    {delete}
                </DrawerPanelContent>
            </>
        }
    }
}

fn selected(kind: Kind, key: IdOrNew) -> Selected {
    match kind {
        Kind::Schacht => Selected::Schacht(key),
        Kind::Duct => Selected::Duct(key),
        Kind::Cable => Selected::Cable(key),
    }
}

/// A typed position, LV95 or WGS84 as the numbers suggest; what is wrong with it otherwise.
pub(super) fn parse_position(text: &str) -> Result<PositionInput, PositionState> {
    let (first, second) = split_pair(text).ok_or_else(|| {
        PositionState::Invalid(
            "Bitte beide Werte eingeben, z. B. 2 709 812 / 1 262 154".to_string(),
        )
    })?;
    let (Some(first), Some(second)) = (parse_number(&first), parse_number(&second)) else {
        return Err(PositionState::Invalid(
            "Bitte beide Werte als Zahl eingeben".to_string(),
        ));
    };
    let lv95 = check(CoordinateSystem::Lv95, first, second);
    let checked = match lv95 {
        Check::Valid(..) | Check::Proposal { .. } => (CoordinateSystem::Lv95, lv95),
        Check::Invalid(_) => (
            CoordinateSystem::Wgs84,
            check(CoordinateSystem::Wgs84, first, second),
        ),
    };
    match checked {
        (system, Check::Valid(first, second)) => Ok(system.input(first, second)),
        (
            system,
            Check::Proposal {
                reason,
                first,
                second,
            },
        ) => Err(PositionState::Proposal {
            reason,
            position: system.input(first, second),
        }),
        (_, Check::Invalid(_)) => Err(PositionState::Invalid(
            "Die Position liegt nicht in der Schweiz".to_string(),
        )),
    }
}
