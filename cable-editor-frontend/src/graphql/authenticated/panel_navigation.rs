use crate::error::FrontendError;
use crate::graphql::authenticated::SchachtId;
use crate::graphql::authenticated::schema;
use crate::graphql::query;
use crate::pages::router::PortKinds;
use cable_editor_common::ObjectKind;
use yew_oauth2::context::OAuth2Context;

#[derive(cynic::QueryVariables, Debug)]
struct FetchPanelVariables {
    panel_id: i32,
}

#[derive(cynic::QueryFragment, Debug)]
#[cynic(graphql_type = "Query", variables = "FetchPanelVariables")]
struct FetchPanelQuery {
    #[arguments(panelId: $panel_id)]
    panel: Option<PanelHierarchy>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Panel")]
pub struct PanelHierarchy {
    pub id: i32,
    pub name: Option<String>,
    pub parent_order: Option<i32>,
    pub schacht: SchachtId,
    pub count_ports: i32,
    #[arguments(portType: "LOOP")]
    #[cynic(rename = "countPorts", alias)]
    pub count_loop_ports: i32,
    pub parent_chain: Vec<ParentChainWithSiblingsPanel>,
    pub siblings: Vec<ChildPanelNav>,
    pub children: Vec<ChildPanelNav>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Panel")]
pub struct ParentChainWithSiblingsPanel {
    pub id: i32,
    pub name: Option<String>,
    pub parent_order: Option<i32>,
    pub count_ports: i32,
    #[arguments(portType: "LOOP")]
    #[cynic(rename = "countPorts", alias)]
    pub count_loop_ports: i32,
    pub siblings: Vec<ChildPanelNav>,
}

#[derive(cynic::QueryFragment, Debug, Clone, PartialEq)]
#[cynic(graphql_type = "Panel")]
pub struct ChildPanelNav {
    pub id: i32,
    pub name: Option<String>,
    pub parent_order: Option<i32>,
}

impl PanelHierarchy {
    pub fn kinds(&self) -> PortKinds {
        PortKinds {
            ports: self.count_ports,
            loops: self.count_loop_ports,
        }
    }

    pub async fn fetch(
        credentials: Option<&OAuth2Context>,
        panel_id: i32,
    ) -> Result<PanelHierarchy, FrontendError> {
        query::<FetchPanelQuery, _>(FetchPanelVariables { panel_id }, credentials)
            .await?
            .panel
            .ok_or(FrontendError::not_found(ObjectKind::Panel, panel_id))
    }
}

impl ParentChainWithSiblingsPanel {
    pub fn kinds(&self) -> PortKinds {
        PortKinds {
            ports: self.count_ports,
            loops: self.count_loop_ports,
        }
    }
}
