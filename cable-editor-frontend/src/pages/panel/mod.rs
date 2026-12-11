pub mod attach_fiber;
pub mod loop_editor;
pub mod port_editor;
pub mod show;

use crate::{
    components::plan_link::PlanButton,
    graphql::authenticated::list_plans::BASELINE_PLAN_ID,
    pages::router::{PanelView, PlanView, PortKinds},
};
use patternfly_yew::prelude::{Flex, FlexItem};
use yew::{Html, html, html_nested};

/// In place of an editor that can do nothing for the panel (`PanelView::offered`), e.g. opened by
/// an old link: why, and the panel's views that can do something
pub fn not_offered(view: PanelView, plan_id: i32, panel_id: i32, kinds: PortKinds) -> Html {
    let reason = match view {
        _ if plan_id == BASELINE_PLAN_ID => {
            "Der Ist-Zustand ändert sich nur, wenn eine Planung umgesetzt wird: Fasern und Loops werden in einer Planung geändert."
        }
        PanelView::Attach => "Dieses Panel hat keine Spleiss- oder Stecker-Ports.",
        PanelView::Loop => "Dieses Panel hat keine Loop-Ports.",
        PanelView::Show | PanelView::Edit => "",
    };
    let others = [
        PanelView::Show,
        PanelView::Edit,
        PanelView::Attach,
        PanelView::Loop,
    ]
    .into_iter()
    .filter(|other| *other != view && other.offered(plan_id, kinds));
    html! {
        <>
            <p class="pf-v6-u-mb-md">{reason}</p>
            <Flex>
                { for others.map(|other| html_nested! {
                    <FlexItem>
                        <PlanButton to={PlanView::Panel { id: panel_id, view: other }} label={other.title()}/>
                    </FlexItem>
                }) }
            </Flex>
        </>
    }
}
