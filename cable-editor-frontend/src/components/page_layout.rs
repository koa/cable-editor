use patternfly_yew::prelude::{PageSection, Title, Toolbar, ToolbarContent, ToolbarItem};
use yew::{AttrValue, Html, Properties, function_component, html, html_nested};

#[derive(Properties, PartialEq)]
pub struct PageLayoutProps {
    /// `"<view> – <object>"`, or just the view while the object is loading
    pub title: AttrValue,
    /// What can be done on the page, the primary action first: in a toolbar below the title,
    /// not printed (docs/frontend-konventionen.md, section 6)
    #[prop_or_default]
    pub actions: Vec<Html>,
    #[prop_or_default]
    pub children: Html,
}

/// Title and content of a routed page, each in its own `PageSection` below the breadcrumb
/// (`AppRoute::content`). Headings inside the content start at `h2`.
#[function_component]
pub fn PageLayout(props: &PageLayoutProps) -> Html {
    html! {
        <>
            <PageSection class="page-title">
                <Title>{props.title.clone()}</Title>
                if !props.actions.is_empty() {
                    <Toolbar class="no-print pf-v6-u-pb-0">
                        <ToolbarContent>
                            { for props.actions.iter().map(|action| html_nested!(<ToolbarItem>{action.clone()}</ToolbarItem>)) }
                        </ToolbarContent>
                    </Toolbar>
                }
            </PageSection>
            <PageSection>{props.children.clone()}</PageSection>
        </>
    }
}

/// Page title for a view of an object that may still be loading.
pub fn object_title(view: &str, object: Option<impl std::fmt::Display>) -> AttrValue {
    match object {
        Some(object) => format!("{view} – {object}").into(),
        None => AttrValue::from(view.to_string()),
    }
}
