use crate::components::load::Load;
use crate::{
    components::{icon_button::IconButton, recovery::Recovery},
    graphql::authenticated::current_user::Role,
    pages::router::AppRoute,
};
use patternfly_yew::prelude::{Icon, MenuToggleVariant, Spinner};
use popup::{MenuActionItem, MenuGroup, MenuLinkItem, PopupMenu};
use std::borrow::Cow;
use yew::{
    AttrValue, Html, Properties, classes, function_component, html, html::ChildrenProps,
    use_context, use_effect_with, use_state_eq,
};

pub mod list_cabinet;
pub mod list_cabinet_type;
pub mod list_duct;
pub mod list_panel;
pub mod list_plan;
pub mod popup;

#[derive(Properties, PartialEq)]
pub struct MenuDropdownProps {
    pub title: Cow<'static, str>,
    /// Entries without a group title, shown first
    #[prop_or_default]
    pub entries: Box<[MenuEntry]>,
    /// Titled groups after the entries; empty groups are left out
    #[prop_or_default]
    pub groups: Box<[MenuEntryGroup]>,
}

#[derive(PartialEq, Clone)]
pub struct MenuEntry {
    /// Marked as selected also when `target` is not the current page: the entry the dropdown
    /// shows as its title (e.g. the area or the panel the current page lies in)
    pub selected: bool,
    pub text: Box<str>,
    pub target: AppRoute,
}

#[derive(PartialEq, Clone)]
pub struct MenuEntryGroup {
    pub title: &'static str,
    pub entries: Box<[MenuEntry]>,
}

#[derive(Properties, PartialEq)]
pub struct BreadcrumbProps {
    /// The page, collapsing the levels again when it changes
    pub route: AppRoute,
    /// The first item, the plan, always shown
    pub plan: Html,
    /// The items after it
    pub children: Html,
}

/// The breadcrumb: on phones the plan and the last two levels, the levels between behind „…“,
/// which shows them all until the next page. The menu components render their items
/// themselves (`BreadcrumbItem`), so how many there are is left to the CSS (`.breadcrumb__more`).
#[function_component]
pub fn Breadcrumb(props: &BreadcrumbProps) -> Html {
    let expanded = use_state_eq(|| false);
    {
        let expanded = expanded.clone();
        use_effect_with(props.route.clone(), move |_| expanded.set(false));
    }
    let onclick = {
        let expanded = expanded.clone();
        move |_| expanded.set(true)
    };
    html! {
        <nav
            class={classes!("pf-v6-c-breadcrumb", "breadcrumb", expanded.then_some("breadcrumb--expanded"))}
            aria-label="breadcrumb"
        >
            <ol class="pf-v6-c-breadcrumb__list" role="list">
                {props.plan.clone()}
                <li class="pf-v6-c-breadcrumb__item breadcrumb__more">
                    <span class="pf-v6-c-breadcrumb__item-divider">{Icon::AngleRight}</span>
                    <IconButton icon={html!("…")} name="Alle Ebenen zeigen" {onclick}/>
                </li>
                {props.children.clone()}
            </ol>
        </nav>
    }
}

/// One item of the breadcrumb, with the divider before it (PatternFly hides the first one). The
/// router renders the list itself, as patternfly-yew's `Breadcrumb` takes only its own items,
/// one per child: so a menu component spanning several levels (a Schacht and its view, a
/// panel's path) renders one item per menu.
#[function_component]
pub fn BreadcrumbItem(props: &ChildrenProps) -> Html {
    html! {
        <li class="pf-v6-c-breadcrumb__item">
            <span class="pf-v6-c-breadcrumb__item-divider">{Icon::AngleRight}</span>
            {props.children.clone()}
        </li>
    }
}

/// Dropdown for a breadcrumb item: a `PopupMenu` of router links, the current page marked.
/// Leaves out the pages the user may not open (`AppRoute::required_role`).
#[function_component]
pub fn MenuDropdown(props: &MenuDropdownProps) -> Html {
    let role = use_context::<Role>().unwrap_or(Role::Reader);
    let allowed = |entry: &&MenuEntry| entry.target.required_role() <= role;
    let links = |entries: &[MenuEntry]| {
        entries
            .iter()
            .filter(allowed)
            .map(|entry| {
                html! {
                    <MenuLinkItem
                        key={entry.text.as_ref()}
                        to={entry.target.clone()}
                        selected={entry.selected}
                    >
                        {entry.text.as_ref()}
                    </MenuLinkItem>
                }
            })
            .collect::<Html>()
    };
    let has_entries = props.entries.iter().any(|entry| allowed(&entry));
    let groups = props
        .groups
        .iter()
        .filter(|group| group.entries.iter().any(|entry| allowed(&entry)))
        .enumerate()
        .map(|(i, group)| {
            let divider = has_entries || i > 0;
            html! {
                <MenuGroup title={group.title} {divider}>{links(&group.entries)}</MenuGroup>
            }
        });
    html! {
        <PopupMenu variant={MenuToggleVariant::Plain} text={html!(props.title.as_ref())}>
            if has_entries {
                <MenuGroup>{links(&props.entries)}</MenuGroup>
            }
            {for groups}
        </PopupMenu>
    }
}

#[derive(Properties, PartialEq)]
pub struct MenuErrorProps {
    /// `FrontendError::title`
    pub title: AttrValue,
    /// `FrontendError::details`
    #[prop_or_default]
    pub details: Box<[String]>,
}

/// Breadcrumb item whose menu couldn't be loaded: instead of an alert, which doesn't fit into
/// the breadcrumb, a menu with the error and an entry to load breadcrumb and page anew, so the
/// way on isn't lost.
#[function_component]
pub fn MenuError(props: &MenuErrorProps) -> Html {
    let retry = match use_context::<Recovery>() {
        Some(Recovery::Retry(retry)) => Some(retry),
        _ => None,
    };
    html! {
        <PopupMenu
            variant={MenuToggleVariant::Plain}
            icon={html!(<span class="menu-error__icon">{Icon::ExclamationCircle}</span>)}
            text={html!("Nicht geladen")}
        >
            <div class="menu-error__message">
                <p>{props.title.clone()}</p>
                if !props.details.is_empty() {
                    <ul>{for props.details.iter().map(|detail| html!(<li>{detail}</li>))}</ul>
                }
            </div>
            if let Some(retry) = retry {
                <MenuGroup divider=true>
                    <MenuActionItem onclick={retry}>{"Erneut laden"}</MenuActionItem>
                </MenuGroup>
            }
        </PopupMenu>
    }
}

/// The breadcrumb items of menus once their entries are loaded: an item with a spinner before,
/// with the error as `MenuError` if they couldn't be
pub fn view_load<T>(load: &Load<T>, items: impl FnOnce(&T) -> Html) -> Html {
    match load {
        Load::Pending => html!(<BreadcrumbItem><Spinner/></BreadcrumbItem>),
        Load::Failed(error) => {
            html!(<BreadcrumbItem><MenuError ..MenuErrorProps::from_error(error)/></BreadcrumbItem>)
        }
        Load::Loaded(entries) => items(entries),
    }
}

impl MenuErrorProps {
    pub fn from_error(error: &crate::error::FrontendError) -> Self {
        Self {
            title: error.title().into(),
            details: error.details(),
        }
    }
}
