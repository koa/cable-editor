//! The one mark of a change: in the plan shown, or (on the map) not saved yet

use yew::{AttrValue, Html, Properties, function_component, html};

#[derive(Properties, PartialEq)]
pub struct ChangedMarkProps {
    /// What changed, for the tooltip and screen readers
    #[prop_or(AttrValue::Static("In dieser Planung geändert"))]
    pub title: AttrValue,
}

/// A dot in the warning colour, the colour every change has (docs/frontend-konventionen.md,
/// section 7)
#[function_component]
pub fn ChangedMark(props: &ChangedMarkProps) -> Html {
    html! {
        <span class="changed-mark" role="img" title={props.title.clone()} aria-label={props.title.clone()}></span>
    }
}
