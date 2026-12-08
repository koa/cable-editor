use crate::components::load::Load;
use crate::{
    components::{
        links::{CableLink, SchachtLink},
        page_layout::PageLayout,
        plan_link::PlanButton,
        table::{SortableRow, SortedListTable},
    },
    error::FrontendError,
    graphql::authenticated::{
        current_user::Role,
        list_cables::{CableListEntry, fetch_cables_list},
    },
    pages::router::{MapSelection, PlanView},
    util::{get_credentials, get_role},
};
use patternfly_yew::prelude::{
    ButtonVariant, Cell, CellContext, TableColumn, TableEntryRenderer, TableHeader,
};
use std::{cmp::Ordering, rc::Rc};
use yew::{
    Component, Context, Html, html, html::IntoPropValue, html_nested, platform::spawn_local,
};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Columns {
    Name,
    Fibers,
    Length,
    SchachtA,
    SchachtZ,
}
impl TableEntryRenderer<Columns> for CableListEntry {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match &context.column {
            Columns::Name => Cell::new(html!(<CableLink id={self.id} text={self.name.clone()}/>)),
            Columns::Fibers => Cell::new(
                format!(
                    "{} ({}x{})",
                    self.bundle_count * self.fiber_count,
                    self.bundle_count,
                    self.fiber_count
                )
                .into_prop_value(),
            ),
            Columns::Length => {
                Cell::new(self.length.map(|l| format!("{l:.1} m")).into_prop_value())
            }
            Columns::SchachtA => self
                .path
                .as_ref()
                .map(|sch| {
                    let schacht = &sch.near_schacht;
                    Cell::new(html!(<SchachtLink id={schacht.id} text={schacht.name.clone()}/>))
                })
                .unwrap_or_default(),
            Columns::SchachtZ => self
                .path
                .as_ref()
                .map(|sch| {
                    let schacht = &sch.far_schacht;
                    Cell::new(html!(<SchachtLink id={schacht.id} text={schacht.name.clone()}/>))
                })
                .unwrap_or_default(),
        }
    }
}

impl SortableRow<Columns> for CableListEntry {
    fn compare(&self, other: &Self, column: &Columns) -> Ordering {
        // The Schächte by name, as shown
        let near = |cable: &Self| {
            cable
                .path
                .as_ref()
                .map(|path| path.near_schacht.name.clone())
        };
        let far = |cable: &Self| {
            cable
                .path
                .as_ref()
                .map(|path| path.far_schacht.name.clone())
        };
        match column {
            Columns::Name => self.name.cmp(&other.name),
            Columns::Fibers => (self.fiber_count * self.bundle_count)
                .cmp(&(other.fiber_count * other.bundle_count)),
            Columns::Length => self
                .length
                .partial_cmp(&other.length)
                .unwrap_or(Ordering::Equal),
            Columns::SchachtA => near(self).cmp(&near(other)),
            Columns::SchachtZ => far(self).cmp(&far(other)),
        }
    }
}

pub struct ListOfCables {
    /// `None` while loading
    cables: Load<Rc<Vec<CableListEntry>>>,
}

pub enum Msg {
    Fetch,
    Loaded(Result<Box<[CableListEntry]>, FrontendError>),
}

impl Component for ListOfCables {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        ctx.link().send_message(Msg::Fetch);
        Self {
            cables: Load::Pending,
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Fetch => {
                let scope = ctx.link().clone();
                let credentials = get_credentials(&scope);
                spawn_local(async move {
                    let cables = fetch_cables_list(credentials.as_ref()).await;
                    scope.send_message(Msg::Loaded(cables));
                });
                false
            }
            Msg::Loaded(cables) => {
                self.cables = Load::from(cables.map(|cables| Rc::new(cables.into_vec())));
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let content = self.cables.view(|cables| self.view_cables(ctx, cables));
        html!(<PageLayout title="Kabel">{content}</PageLayout>)
    }
}

impl ListOfCables {
    fn view_cables(&self, ctx: &Context<Self>, cables: &Rc<Vec<CableListEntry>>) -> Html {
        let header = html_nested! {
            <TableHeader<Columns>>
                <TableColumn<Columns> label="Name" index={Columns::Name}/>
                <TableColumn<Columns> label="Fasern" index={Columns::Fibers}/>
                <TableColumn<Columns> label="Streckenlänge" index={Columns::Length}/>
                <TableColumn<Columns> label="Von" index={Columns::SchachtA}/>
                <TableColumn<Columns> label="Bis" index={Columns::SchachtZ}/>
            </TableHeader<Columns>>
        };
        let actions = (get_role(ctx.link()) >= Role::Planner).then(|| html! {
            <PlanButton to={PlanView::map_selecting(MapSelection::NewCable)} label="Neues Kabel" variant={ButtonVariant::Primary}/>
        });
        html! {
            <SortedListTable<Columns, CableListEntry>
                {header}
                rows={cables.clone()}
                empty="Keine Kabel."
                {actions}
            />
        }
    }
}
