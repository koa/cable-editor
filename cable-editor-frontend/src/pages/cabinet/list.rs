use crate::components::load::Load;
use crate::components::page_layout::PageLayout;
use crate::{
    components::{
        links::SchachtLink,
        plan_link::PlanButton,
        table::{SortableRow, SortedListTable},
    },
    error::FrontendError,
    graphql::authenticated::{
        current_user::Role,
        list_schacht::{SchachtListEntry, fetch_schacht_list},
    },
    pages::router::{MapSelection, PlanView},
    util::{get_credentials, get_role},
};
use patternfly_yew::prelude::{
    ButtonVariant, Cell, CellContext, TableColumn, TableEntryRenderer, TableHeader,
};
use std::{cmp::Ordering, rc::Rc};
use yew::{
    Component, Context, Html, Properties, html,
    html::{IntoPropValue, Scope},
    html_nested,
    platform::spawn_local,
};

pub struct ListOfCabinets {
    data: Load<Rc<Vec<SchachtListEntry>>>,
}

pub enum Msg {
    Data(Box<[SchachtListEntry]>),
    Error(FrontendError),
}

#[derive(Clone, PartialEq, Properties)]
pub struct ListOfCabinetProps {
    #[prop_or_default]
    pub plan_id: i32,
}

impl Component for ListOfCabinets {
    type Message = Msg;
    type Properties = ListOfCabinetProps;

    fn create(_ctx: &Context<Self>) -> Self {
        ListOfCabinets {
            data: Load::Pending,
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Data(data) => {
                self.data = Load::Loaded(Rc::new(data.into_vec()));
                true
            }
            Msg::Error(error) => {
                self.data = Load::Failed(error);
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        html! {
            <PageLayout title="Schächte">{self.view_content(ctx)}</PageLayout>
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            fetch_data(ctx.link().clone());
        }
    }
}

impl ListOfCabinets {
    fn view_content(&self, ctx: &Context<Self>) -> Html {
        self.data.view(|data| {
            let header = html_nested! {
                <TableHeader<Columns>>
                    <TableColumn<Columns> label="Name" index={Columns::Name}/>
                    <TableColumn<Columns> label="Panels" index={Columns::Cabinets}/>
                </TableHeader<Columns>>
            };
            let actions = (get_role(ctx.link()) >= Role::Planner).then(|| {
                html! {
                    <PlanButton to={PlanView::map_selecting(MapSelection::NewSchacht)} label="Neuer Schacht" variant={ButtonVariant::Primary}/>
                }
            });
            html! {
                <SortedListTable<Columns, SchachtListEntry>
                    {header}
                    rows={data.clone()}
                    empty="Keine Schächte."
                    {actions}
                />
            }
        })
    }
}

fn fetch_data(scope: Scope<ListOfCabinets>) {
    let credentials = get_credentials(&scope);
    spawn_local(async move {
        scope.send_message(match fetch_schacht_list(credentials.as_ref()).await {
            Ok(data) => Msg::Data(data),
            Err(error) => Msg::Error(error),
        });
    })
}

impl SortableRow<Columns> for SchachtListEntry {
    fn compare(&self, other: &Self, column: &Columns) -> Ordering {
        match column {
            Columns::Name => self.name.cmp(&other.name),
            Columns::Cabinets => self.root_panels.len().cmp(&other.root_panels.len()),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Columns {
    Name,
    Cabinets,
}

impl TableEntryRenderer<Columns> for SchachtListEntry {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Name => Cell::new(html!(<SchachtLink id={self.id} text={self.name.clone()}/>)),
            Columns::Cabinets => Cell::new(self.root_panels.len().into_prop_value()),
        }
    }
}
