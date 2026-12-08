use crate::components::load::Load;
use crate::{
    components::{
        links::{DuctLink, OwnerLink, SchachtLink},
        page_layout::PageLayout,
        plan_link::PlanButton,
        table::{SortableRow, SortedListTable},
    },
    error::FrontendError,
    graphql::authenticated::{
        current_user::Role,
        list_ducts::{DuctListEntry, fetch_duct_list},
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
    SchachtA,
    SchachtZ,
    Length,
    Cables,
    Owner,
    /// Delivered to the Leitungskataster
    Lk,
}

impl TableEntryRenderer<Columns> for DuctListEntry {
    fn render_cell(&self, context: CellContext<'_, Columns>) -> Cell {
        match context.column {
            Columns::Name => Cell::new(html!(<DuctLink id={self.id} text={self.title()}/>)),
            Columns::SchachtA => Cell::new(
                html!(<SchachtLink id={self.schacht_a.id} text={self.schacht_a.name.clone()}/>),
            ),
            Columns::SchachtZ => Cell::new(
                html!(<SchachtLink id={self.schacht_z.id} text={self.schacht_z.name.clone()}/>),
            ),
            Columns::Length => {
                Cell::new(self.length.map(|l| format!("{l:.1} m")).into_prop_value())
            }
            Columns::Cables => Cell::new(self.cables.len().into_prop_value()),
            Columns::Owner => Cell::new(html!(<OwnerLink text={self.owner.name.clone()}/>)),
            Columns::Lk => Cell::new(if self.leitungskataster {
                html!("ja")
            } else {
                html!("–")
            }),
        }
    }
}

impl SortableRow<Columns> for DuctListEntry {
    fn compare(&self, other: &Self, column: &Columns) -> Ordering {
        match column {
            Columns::Name => self.title().cmp(&other.title()),
            Columns::SchachtA => self.schacht_a.name.cmp(&other.schacht_a.name),
            Columns::SchachtZ => self.schacht_z.name.cmp(&other.schacht_z.name),
            Columns::Length => self
                .length
                .partial_cmp(&other.length)
                .unwrap_or(Ordering::Equal),
            Columns::Cables => self.cables.len().cmp(&other.cables.len()),
            Columns::Owner => self.owner.name.cmp(&other.owner.name),
            Columns::Lk => self.leitungskataster.cmp(&other.leitungskataster),
        }
    }
}

/// All ducts, each linked to its page.
pub struct ListOfDucts {
    /// `None` while loading
    ducts: Load<Rc<Vec<DuctListEntry>>>,
}

pub enum Msg {
    Loaded(Result<Box<[DuctListEntry]>, FrontendError>),
}

impl Component for ListOfDucts {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let scope = ctx.link().clone();
        let credentials = get_credentials(&scope);
        spawn_local(async move {
            scope.send_message(Msg::Loaded(fetch_duct_list(credentials.as_ref()).await));
        });
        Self {
            ducts: Load::Pending,
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Loaded(ducts) => {
                self.ducts = Load::from(ducts.map(|ducts| Rc::new(ducts.into_vec())));
            }
        }
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let content = self.ducts.view(|ducts| self.view_ducts(ctx, ducts));
        html!(<PageLayout title="Trassen">{content}</PageLayout>)
    }
}

impl ListOfDucts {
    fn view_ducts(&self, ctx: &Context<Self>, ducts: &Rc<Vec<DuctListEntry>>) -> Html {
        let header = html_nested! {
            <TableHeader<Columns>>
                <TableColumn<Columns> label="Name" index={Columns::Name}/>
                <TableColumn<Columns> label="Von" index={Columns::SchachtA}/>
                <TableColumn<Columns> label="Bis" index={Columns::SchachtZ}/>
                <TableColumn<Columns> label="Länge" index={Columns::Length}/>
                <TableColumn<Columns> label="Kabel" index={Columns::Cables}/>
                <TableColumn<Columns> label="Eigentümer" index={Columns::Owner}/>
                <TableColumn<Columns> label="LK" index={Columns::Lk}/>
            </TableHeader<Columns>>
        };
        let actions = (get_role(ctx.link()) >= Role::Planner).then(|| html! {
            <PlanButton to={PlanView::map_selecting(MapSelection::NewDuct)} label="Neue Trasse" variant={ButtonVariant::Primary}/>
        });
        html! {
            <SortedListTable<Columns, DuctListEntry>
                {header}
                rows={ducts.clone()}
                empty="Keine Trassen."
                {actions}
            />
        }
    }
}
