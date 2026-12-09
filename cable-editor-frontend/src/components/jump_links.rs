//! Jump links: links to the sections of the page, PatternFly's JumpLinks
//! (<https://www.patternfly.org/components/jump-links>), which patternfly-yew doesn't have.
//!
//! Written like patternfly-yew's components, so it could go there: vertical or horizontal,
//! centered, with a label, expandable (also only below a breakpoint) and with subsections.
//! It doesn't follow the scrolling to mark the section shown (React's `scrollableSelector`):
//! the page marks it with `active`.

use patternfly_yew::prelude::{AsClasses, ExtendClasses, Icon, WithBreakpoints};
use yew::{
    AttrValue, Callback, ChildrenWithProps, Classes, Html, Properties, classes, function_component,
    html, use_callback, use_state_eq,
};

/// Whether jump links can be collapsed behind a toggle, for [`JumpLinksProperties::expandable`]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JumpLinksExpandable {
    Expandable,
    NonExpandable,
}

impl AsClasses for JumpLinksExpandable {
    fn extend_classes(&self, classes: &mut Classes) {
        classes.push(match self {
            Self::Expandable => "pf-m-expandable",
            Self::NonExpandable => "pf-m-non-expandable",
        });
    }
}

/// Properties for [`JumpLinks`]
#[derive(Clone, Debug, PartialEq, Properties)]
pub struct JumpLinksProperties {
    /// The links, one [`JumpLinksItem`] per section
    #[prop_or_default]
    pub children: ChildrenWithProps<JumpLinksItem>,
    /// The accessible name of the navigation
    pub aria_label: AttrValue,
    /// A label before the links, also the text of the toggle when expandable
    #[prop_or_default]
    pub label: Option<AttrValue>,
    /// The links below each other instead of beside
    #[prop_or_default]
    pub vertical: bool,
    /// Centers the label and the links (horizontal only)
    #[prop_or_default]
    pub center: bool,
    /// Collapsed behind a toggle, e.g. `[Expandable.all(), NonExpandable.md()]` only on phones;
    /// vertical only
    #[prop_or_default]
    pub expandable: WithBreakpoints<JumpLinksExpandable>,
    /// Expanded at first, while `expanded` doesn't control it
    #[prop_or_default]
    pub initially_expanded: bool,
    /// Controls whether it is expanded
    #[prop_or_default]
    pub expanded: Option<bool>,
    /// Called with the new state when the toggle is clicked
    #[prop_or_default]
    pub ontoggle: Callback<bool>,
    #[prop_or_default]
    pub id: Option<AttrValue>,
}

/// Jump links component
///
/// > **Jump links** allow users to navigate to sections within a page.
///
/// See: <https://www.patternfly.org/components/jump-links>
#[function_component]
pub fn JumpLinks(props: &JumpLinksProperties) -> Html {
    let expanded_state = use_state_eq(|| props.initially_expanded);
    let ontoggle = use_callback(
        (
            props.ontoggle.clone(),
            expanded_state.clone(),
            props.expanded,
        ),
        |(), (ontoggle, expanded_state, expanded)| {
            let new_state = !expanded.unwrap_or(**expanded_state);
            expanded_state.set(new_state);
            ontoggle.emit(new_state);
        },
    );
    let expanded = props.expanded.unwrap_or(*expanded_state);
    let expandable = !props.expandable.is_empty();

    let mut class = classes!("pf-v6-c-jump-links");
    if props.vertical {
        class.push("pf-m-vertical");
    }
    if props.center {
        class.push("pf-m-center");
    }
    class.extend_from(&props.expandable);
    if expandable && expanded {
        class.push("pf-m-expanded");
    }

    let header_id = props.id.as_ref().map(|id| format!("{id}-header"));
    let header = (props.label.is_some() || expandable).then(|| {
        let toggle = expandable.then(|| {
            html! {
                <div class="pf-v6-c-jump-links__toggle">
                    <button
                        class="pf-v6-c-button pf-m-plain"
                        type="button"
                        aria-expanded={expanded.to_string()}
                        onclick={ontoggle.reform(|_| ())}
                    >
                        <span class="pf-v6-c-button__icon pf-m-start">
                            <span class="pf-v6-c-jump-links__toggle-icon">{Icon::AngleDown}</span>
                        </span>
                        if let Some(label) = &props.label {
                            <span class="pf-v6-c-button__text">{label.clone()}</span>
                        }
                    </button>
                </div>
            }
        });
        // PatternFly's examples name it pf-v6-c-jump-links__header, a class without styles
        html! {
            <div id={header_id.clone()}>
                {toggle}
                if let Some(label) = &props.label {
                    <div class="pf-v6-c-jump-links__label">{label.clone()}</div>
                }
            </div>
        }
    });

    html! {
        <nav {class} id={props.id.clone()} aria-label={props.aria_label.clone()}>
            {header}
            <ul class="pf-v6-c-jump-links__list" role="list" aria-labelledby={header_id}>
                {for props.children.iter()}
            </ul>
        </nav>
    }
}

/// Properties for [`JumpLinksItem`]
#[derive(Clone, Debug, PartialEq, Properties)]
pub struct JumpLinksItemProperties {
    /// The section's anchor, e.g. `#ports`
    pub href: AttrValue,
    /// The link's text
    pub label: Html,
    /// The section shown now
    #[prop_or_default]
    pub active: bool,
    /// Its subsections (vertical only)
    #[prop_or_default]
    pub children: ChildrenWithProps<JumpLinksItem>,
}

/// A link to a section in [`JumpLinks`], with its subsections
#[function_component]
pub fn JumpLinksItem(props: &JumpLinksItemProperties) -> Html {
    let mut class = classes!("pf-v6-c-jump-links__item");
    if props.active {
        class.push("pf-m-current");
    }
    html! {
        <li {class} aria-current={props.active.then_some("location")}>
            <span class="pf-v6-c-jump-links__link">
                <a class="pf-v6-c-button pf-m-link" href={props.href.clone()}>
                    <span class="pf-v6-c-button__text">
                        <span class="pf-v6-c-jump-links__link-text">{props.label.clone()}</span>
                    </span>
                </a>
            </span>
            if !props.children.is_empty() {
                <ul class="pf-v6-c-jump-links__list" role="list">
                    {for props.children.iter()}
                </ul>
            }
        </li>
    }
}
