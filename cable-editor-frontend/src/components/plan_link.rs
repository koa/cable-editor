// The only place allowed to build a router `Link`: everywhere else `PlanLink` and `PlanNameLink`
// take care of the plan in the path (see docs/frontend-konventionen.md, section 3).
#![allow(clippy::disallowed_types)]
use crate::pages::router::{AppRoute, PlanView};
use patternfly_yew::prelude::ButtonVariant;
use yew::{
    AttrValue, Callback, Classes, Component, Context, Html, Properties, classes,
    function_component, html,
};
use yew_nested_router::{
    components::{Link, LinkProperties},
    prelude::RouterContext,
};

/// Link to a view within the plan of the current page.
pub struct PlanLink {}
impl Component for PlanLink {
    type Message = ();
    type Properties = LinkProperties<PlanView>;

    fn create(_ctx: &Context<Self>) -> Self {
        PlanLink {}
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        // The router provides the route as RouterContext; nothing provides a bare AppRoute
        let plan_id = ctx
            .link()
            .context::<RouterContext<AppRoute>>(Callback::noop())
            .and_then(|(router, _)| match router.active_target {
                Some(AppRoute::Plan { plan_id, .. }) => Some(plan_id),
                _ => None,
            })
            .unwrap_or_default();
        let props = ctx.props();
        let to = AppRoute::Plan {
            plan_id,
            view: props.to.clone(),
        };
        let props = LinkProperties {
            children: props.children.clone(),
            id: props.id.clone(),
            to,
            state: props.state.clone(),
            any: props.any,
            predicate: props.predicate.clone().map(|p| {
                Callback::<AppRoute, bool>::from(move |view| {
                    if let AppRoute::Plan { plan_id: pid, view } = view {
                        pid == plan_id && p.emit(view)
                    } else {
                        false
                    }
                })
            }),
            element: props.element.clone(),
            suppress_href: props.suppress_href,
            suppress_hash: props.suppress_hash,
            class: props.class.clone(),
            active: props.active.clone(),
            inactive: props.inactive.clone(),
        };
        html!(<Link<AppRoute> ..props/>)
    }
}

#[derive(Properties, PartialEq)]
pub struct PlanButtonProps {
    pub to: PlanView,
    pub label: AttrValue,
    #[prop_or(ButtonVariant::Secondary)]
    pub variant: ButtonVariant,
    /// A patternfly-yew `Icon` or one of `crate::icons`, before the label
    #[prop_or_default]
    pub icon: Option<Html>,
    /// More classes, e.g. `no-print`
    #[prop_or_default]
    pub class: Classes,
}

/// A link to a view of the plan looking like a button, e.g. „Neuer Schacht“ or „Panels
/// bearbeiten“: navigating is a link (opens in a new tab, shows its address), so it isn't a
/// patternfly-yew `Button`. The one place putting PatternFly's button classes on a link.
#[function_component]
pub fn PlanButton(props: &PlanButtonProps) -> Html {
    let class = classes!(
        "pf-v6-c-button",
        props.variant.as_classes(),
        props.class.clone()
    );
    html! {
        <PlanLink to={props.to.clone()} {class}>
            if let Some(icon) = &props.icon {
                <span class="pf-v6-c-button__icon pf-m-start">{icon.clone()}</span>
            }
            {props.label.clone()}
        </PlanLink>
    }
}

#[derive(Properties, PartialEq)]
pub struct PlanNameLinkProps {
    pub id: i32,
    /// Shown text, the plan's name
    pub text: AttrValue,
}

/// Link to a plan, wherever a page names one: to its map, where its list leads to as well.
#[function_component]
pub fn PlanNameLink(props: &PlanNameLinkProps) -> Html {
    let to = AppRoute::Plan {
        plan_id: props.id,
        view: PlanView::map(),
    };
    html!(<Link<AppRoute> {to}>{props.text.clone()}</Link<AppRoute>>)
}

#[derive(Properties, PartialEq)]
pub struct PlanViewLinkProps {
    pub plan_id: i32,
    pub to: PlanView,
    pub children: Html,
}

/// Link to a view of another plan than the current page's, e.g. to where a problem lies.
#[function_component]
pub fn PlanViewLink(props: &PlanViewLinkProps) -> Html {
    let to = AppRoute::Plan {
        plan_id: props.plan_id,
        view: props.to.clone(),
    };
    html!(<Link<AppRoute> {to}>{props.children.clone()}</Link<AppRoute>>)
}
