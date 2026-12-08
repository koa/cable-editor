//! The types of Schächte (see docs/stammdaten.md), each linked to its page.

use crate::components::load::Load;
use crate::{
    components::{
        page_layout::PageLayout,
        plan_link::{PlanButton, PlanLink},
        table::{SortableRow, SortedListTable},
    },
    error::FrontendError,
    graphql::authenticated::{
        current_user::Role,
        schacht_types::{SchachtTypEntry, fetch_schacht_typ_list, icon_src},
    },
    pages::router::PlanView,
    util::{get_credentials, get_role},
};
use patternfly_yew::prelude::{
    ButtonVariant, Cell, CellContext, TableColumn, TableEntryRenderer, TableHeader,
};
use std::{cmp::Ordering, rc::Rc};
use uuid::Uuid;
use yew::{
    Component, Context, Html, html, html::IntoPropValue, html_nested, platform::spawn_local,
};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Columns {
    Icon,
    Name,
    Objektart,
    Dimensions,
    Schaechte,
}

impl TableEntryRenderer<Columns> for SchachtTypEntry {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Icon => Cell::new(html! {
                <img class="cabinet-type__icon" src={icon_src(&self.icon)} alt=""/>
            }),
            Columns::Name => Cell::new(html! {
                <PlanLink to={PlanView::CabinetType { id: self.id }}>{self.title()}</PlanLink>
            }),
            Columns::Objektart => Cell::new(self.lkmap_objektart.title().into_prop_value()),
            Columns::Dimensions => Cell::new(match self.dimensions() {
                Some(dimensions) => html!(dimensions),
                None => html!("–"),
            }),
            Columns::Schaechte => Cell::new(self.schacht_count.into_prop_value()),
        }
    }
}

impl SortableRow<Columns> for SchachtTypEntry {
    fn sortable(column: &Columns) -> bool {
        *column != Columns::Icon
    }

    fn compare(&self, other: &Self, column: &Columns) -> Ordering {
        match column {
            Columns::Icon => Ordering::Equal,
            Columns::Name => self.title().cmp(other.title()),
            Columns::Objektart => self
                .lkmap_objektart
                .title()
                .cmp(other.lkmap_objektart.title()),
            Columns::Dimensions => (self.dimension1_mm, self.dimension2_mm)
                .cmp(&(other.dimension1_mm, other.dimension2_mm)),
            Columns::Schaechte => self.schacht_count.cmp(&other.schacht_count),
        }
    }
}

/// All types of Schächte; admins create new ones.
pub struct ListOfCabinetTypes {
    /// `None` while loading
    types: Load<Rc<Vec<SchachtTypEntry>>>,
}

pub enum Msg {
    Loaded(Result<Vec<SchachtTypEntry>, FrontendError>),
}

impl Component for ListOfCabinetTypes {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            scope.send_message(Msg::Loaded(
                fetch_schacht_typ_list(credentials.as_ref()).await,
            ));
        });
        Self {
            types: Load::Pending,
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Loaded(types) => self.types = Load::from(types.map(Rc::new)),
        }
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let content = self.types.view(|types| {
                let header = html_nested! {
                    <TableHeader<Columns>>
                        <TableColumn<Columns> index={Columns::Icon}/>
                        <TableColumn<Columns> label="Name" index={Columns::Name}/>
                        <TableColumn<Columns> label="Objektart" index={Columns::Objektart}/>
                        <TableColumn<Columns> label="Innenmasse" index={Columns::Dimensions}/>
                        <TableColumn<Columns> label="Schächte" index={Columns::Schaechte}/>
                    </TableHeader<Columns>>
                };
                let actions = (get_role(ctx.link()) >= Role::Admin).then(|| html! {
                    <PlanButton to={PlanView::NewCabinetType { id: Uuid::new_v4() }} label="Neuer Schachttyp" variant={ButtonVariant::Primary}/>
                });
                html! {
                    <SortedListTable<Columns, SchachtTypEntry>
                        {header}
                        rows={types.clone()}
                        empty="Keine Schachttypen."
                        {actions}
                    />
                }
        });
        html!(<PageLayout title="Schachttypen">{content}</PageLayout>)
    }
}
