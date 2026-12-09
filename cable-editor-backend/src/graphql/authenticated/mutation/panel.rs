//! Panels, their ports and the ports' usage by fibres.

use crate::db::entity::plan::BASELINE_PLAN_ID;
use crate::graphql::error::ApiResult;
use crate::{
    db::{
        entity::{
            panel::{InsertPanel, InsertPanelPort, PanelPortType, PortSide, PortUsage},
            port_usage_issue::{IssueCheck, IssueScope},
        },
        schema,
    },
    graphql::authenticated,
    graphql::authorization::{Role, RoleGuard},
};
use async_graphql::{Context, InputObject, Object, OneofObject};
use async_recursion::async_recursion;
use cable_editor_common::{UserError, error::PlanPorts};
use diesel::{
    AggregateExpressionMethods, ExpressionMethods, QueryDsl,
    associations::HasTable,
    dsl::{count, exists, max},
};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct PanelMutation;

#[Object]
impl PanelMutation {
    #[graphql(guard = "RoleGuard(Role::Planner)")]
    async fn create_panel(
        &self,
        ctx: &Context<'_>,
        panel: CreatePanel,
        parent_panel: Option<i32>,
    ) -> ApiResult<bool> {
        let mut connection = authenticated::get_connection(ctx).await?;
        let conn: &mut AsyncPgConnection = &mut connection;
        ensure_panels_in_schacht(conn, panel.schacht_id, parent_panel.as_slice()).await?;
        let parent_order = if let Some(parent_id) = parent_panel {
            let max_order: Option<i32> = schema::panel::table
                .filter(schema::panel::parent_panel.eq(parent_id))
                .select(max(schema::panel::parent_order))
                .first(conn)
                .await?;
            Some(max_order.unwrap_or(0) + 1)
        } else {
            None
        };
        insert_panel_tree_recursive(conn, panel, parent_panel, parent_order).await?;
        Ok(true)
    }
    #[graphql(guard = "RoleGuard(Role::Planner)")]
    async fn update_cabinet_panels(
        &self,
        ctx: &Context<'_>,
        cabinet_id: i32,
        changes: Vec<FlatPanelInput>,
        deletes: Vec<i32>,
    ) -> ApiResult<bool> {
        let mut connection = authenticated::get_connection(ctx).await?;

        let conn: &mut AsyncPgConnection = &mut connection;
        // Only the Schacht's own panels, as deleted, changed or a parent
        let stored: Vec<i32> = deletes
            .iter()
            .copied()
            .chain(changes.iter().filter_map(|change| change.id.id))
            .chain(
                changes
                    .iter()
                    .filter_map(|change| change.parent_id.as_ref().and_then(|parent| parent.id)),
            )
            .collect();
        ensure_panels_in_schacht(conn, cabinet_id, &stored).await?;

        // 1. The deletions first, with their ports if no plan uses them
        if !deletes.is_empty() {
            let ports: Vec<i32> = schema::panel_port::table
                .filter(schema::panel_port::panel_id.eq_any(&deletes))
                .select(schema::panel_port::id)
                .load(conn)
                .await?;
            ensure_ports_unused(conn, &ports).await?;
            diesel::delete(
                schema::panel_port::table.filter(schema::panel_port::panel_id.eq_any(&deletes)),
            )
            .execute(conn)
            .await?;
            diesel::delete(schema::panel::table.filter(schema::panel::id.eq_any(&deletes)))
                .execute(conn)
                .await?;
        }

        // The temporary ids of the frontend and the database ids they got
        let mut temp_id_map: HashMap<String, i32> = HashMap::new();

        // 2. Creations and updates (the frontend sends them in the right order)
        for change in changes {
            // The parent's id: stored, or from the map of temporary ids
            let resolved_parent_id = match change.parent_id {
                Some(p_id) => {
                    if let Some(id) = p_id.id {
                        Some(id)
                    } else if let Some(temp) = p_id.temporary {
                        // The frontend sends parents before their children
                        Some(*temp_id_map.get(&temp).ok_or(UserError::InvalidRequest)?)
                    } else {
                        None
                    }
                }
                None => None,
            };

            if let Some(panel_id) = change.id.id {
                // UPDATE: a stored panel
                diesel::update(schema::panel::table.find(panel_id))
                    .set((
                        schema::panel::name.eq(change.name),
                        schema::panel::parent_panel.eq(resolved_parent_id),
                        schema::panel::parent_order.eq(change.order),
                        schema::panel::netbox_device_id.eq(change.netbox_device_id),
                    ))
                    .execute(conn)
                    .await?;
            } else if let Some(temp_id) = change.id.temporary {
                // CREATE: a new panel
                let new_panel = InsertPanel {
                    name: change.name,
                    schacht_id: cabinet_id,
                    parent_panel: resolved_parent_id,
                    parent_order: Some(change.order),
                };

                let inserted_id: i32 = diesel::insert_into(schema::panel::table)
                    .values(new_panel)
                    .returning(schema::panel::id)
                    .get_result(conn)
                    .await?;

                // The new id, for its children that follow
                temp_id_map.insert(temp_id, inserted_id);
            } else {
                // Either id or temporary id
                return Err(UserError::InvalidRequest.into());
            }
        }

        Ok(true)
    }
    #[graphql(guard = "RoleGuard(Role::Planner)")]
    async fn update_panel_ports(
        &self,
        ctx: &Context<'_>,
        panel_id: i32,
        changes: Vec<FlatPortInput>,
        deletes: Vec<i32>,
    ) -> ApiResult<bool> {
        let mut connection = authenticated::get_connection(ctx).await?;

        let conn: &mut AsyncPgConnection = &mut connection;
        // Only the panel's own ports, as deleted or changed
        let stored: Vec<i32> = deletes
            .iter()
            .copied()
            .chain(changes.iter().filter_map(|change| change.id.id))
            .collect();
        ensure_ports_of_panel(conn, panel_id, &stored).await?;

        // 1. The deletions first, if no plan uses them
        if !deletes.is_empty() {
            ensure_ports_unused(conn, &deletes).await?;
            diesel::delete(
                schema::panel_port::table.filter(schema::panel_port::id.eq_any(&deletes)),
            )
            .execute(conn)
            .await?;
        }

        // 2. Creations and updates
        for change in changes {
            // An empty label from the UI is NULL
            let label_opt = if change.label.trim().is_empty() {
                None
            } else {
                Some(change.label)
            };

            if let Some(port_id) = change.id.id {
                // UPDATE: a stored port of this panel
                diesel::update(schema::panel_port::table.find(port_id))
                    .set((
                        schema::panel_port::port_order.eq(change.order),
                        schema::panel_port::label.eq(label_opt),
                        schema::panel_port::port_type.eq(change.port_type),
                        schema::panel_port::netbox_port_id.eq(change.netbox_port_id),
                    ))
                    .execute(conn)
                    .await?;
            } else if change.id.temporary.is_some() {
                // CREATE: a new port
                let new_port = InsertPanelPort {
                    panel_id,
                    port_order: change.order,
                    port_type: change.port_type,
                    label: label_opt,
                    netbox_port_id: change.netbox_port_id,
                };

                diesel::insert_into(schema::panel_port::table)
                    .values(new_port)
                    .execute(conn)
                    .await?;
            } else {
                // Either id or temporary id
                return Err(UserError::InvalidRequest.into());
            }
        }

        Ok(true)
    }
    #[graphql(guard = "RoleGuard(Role::Planner)")]
    async fn set_port_usage(
        &self,
        ctx: &Context<'_>,
        plan_id: i32,
        changes: Vec<PortUsageInput>,
    ) -> ApiResult<bool> {
        if plan_id == BASELINE_PLAN_ID {
            return Err(UserError::BaselineUnchangeable.into());
        }
        let mut connection = authenticated::get_connection(ctx).await?;
        let conn: &mut AsyncPgConnection = &mut connection;
        let port_ids: Box<[i32]> = changes.iter().map(|change| change.port_id).collect();
        let check = IssueCheck::before(
            conn,
            IssueScope::Ports {
                plan_id,
                port_ids: &port_ids,
            },
        )
        .await?;
        for PortUsageInput {
            port_id,
            side,
            fiber,
        } in changes
        {
            let (port_update, remove_plan) = match fiber {
                PortUsageUpdateAction::Remove(_) => (
                    Some(PortUsage {
                        port_id,
                        plan_id,
                        side,
                        cable: None,
                        fiber: None,
                        bundle: None,
                    }),
                    false,
                ),
                PortUsageUpdateAction::Reset(_) => (None, true),
                PortUsageUpdateAction::Attach(FiberKeyInput {
                    cable_id,
                    bundle,
                    fiber,
                }) => (
                    Some(PortUsage {
                        port_id,
                        plan_id,
                        side,
                        cable: Some(cable_id),
                        fiber: Some(fiber),
                        bundle: Some(bundle),
                    }),
                    false,
                ),
            };
            if let Some(usage) = port_update {
                diesel::insert_into(schema::port_usage::dsl::port_usage::table())
                    .values(&usage)
                    .on_conflict((
                        schema::port_usage::port_id,
                        schema::port_usage::plan_id,
                        schema::port_usage::side,
                    ))
                    .do_update()
                    .set((
                        schema::port_usage::cable.eq(usage.cable),
                        schema::port_usage::fiber.eq(usage.fiber),
                        schema::port_usage::bundle.eq(usage.bundle),
                    ))
                    .execute(conn)
                    .await?;
            }
            if remove_plan {
                diesel::delete(schema::port_usage::dsl::port_usage::table())
                    .filter(schema::port_usage::port_id.eq(port_id))
                    .filter(schema::port_usage::plan_id.eq(plan_id))
                    .filter(schema::port_usage::side.eq(side))
                    .execute(conn)
                    .await?;
            }
        }
        check.after(conn).await?;

        Ok(true)
    }
    /// Removes port usages not fitting their cables (docs/datenpruefung.md): a row of the
    /// baseline is deleted, one of a plan removes the fiber there. A usage fitting by now (e.g.
    /// the other of a fiber attached twice, once the first is removed) stays. The baseline
    /// changes here only because its rows are wrong. Returns how many were removed.
    #[graphql(guard = "RoleGuard(Role::Admin)")]
    async fn remove_broken_port_usages(
        &self,
        ctx: &Context<'_>,
        usages: Vec<PortUsageKeyInput>,
    ) -> ApiResult<usize> {
        let mut connection = authenticated::get_connection(ctx).await?;
        let conn: &mut AsyncPgConnection = &mut connection;
        let mut removed = 0;
        for PortUsageKeyInput {
            port_id,
            plan_id,
            side,
        } in usages
        {
            let broken: bool = diesel::select(exists(
                schema::port_usage_issue::table
                    .filter(schema::port_usage_issue::port_id.eq(port_id))
                    .filter(schema::port_usage_issue::plan_id.eq(plan_id))
                    .filter(schema::port_usage_issue::side.eq(side)),
            ))
            .get_result(conn)
            .await?;
            if !broken {
                continue;
            }
            let row = schema::port_usage::table
                .filter(schema::port_usage::port_id.eq(port_id))
                .filter(schema::port_usage::plan_id.eq(plan_id))
                .filter(schema::port_usage::side.eq(side));
            if plan_id == BASELINE_PLAN_ID {
                diesel::delete(row).execute(conn).await?;
            } else {
                diesel::update(row)
                    .set((
                        schema::port_usage::cable.eq(None::<i32>),
                        schema::port_usage::bundle.eq(None::<i32>),
                        schema::port_usage::fiber.eq(None::<i32>),
                    ))
                    .execute(conn)
                    .await?;
            }
            removed += 1;
        }
        Ok(removed)
    }
}

/// A port usage: the side of a port in a plan.
#[derive(Debug, Clone, Copy, PartialEq, InputObject)]
struct PortUsageKeyInput {
    port_id: i32,
    plan_id: i32,
    side: PortSide,
}

#[derive(Debug, Clone, PartialEq, InputObject, Copy)]
struct PortUsageInput {
    port_id: i32,
    side: PortSide,
    fiber: PortUsageUpdateAction,
}

#[derive(Debug, Clone, PartialEq, OneofObject, Copy)]
enum PortUsageUpdateAction {
    Remove(bool),
    Reset(bool),
    Attach(FiberKeyInput),
}

#[derive(Debug, Clone, PartialEq, InputObject, Copy)]
pub struct FiberKeyInput {
    cable_id: i32,
    bundle: i32,
    fiber: i32,
}

#[derive(Debug, Clone, PartialEq, InputObject)]
pub struct CreatePanel {
    pub name: Option<String>,
    pub schacht_id: i32,
    pub children: Box<[CreatePanel]>,
}

#[async_recursion]
async fn insert_panel_tree_recursive(
    conn: &mut AsyncPgConnection,
    node: CreatePanel,
    parent_id: Option<i32>,
    parent_order_val: Option<i32>,
) -> ApiResult<()> {
    // A panel's children are in its Schacht
    if node
        .children
        .iter()
        .any(|child| child.schacht_id != node.schacht_id)
    {
        return Err(UserError::InvalidRequest.into());
    }
    // 1. The panel itself
    let new_panel = InsertPanel {
        name: node.name.clone(),
        schacht_id: node.schacht_id,
        parent_panel: parent_id,
        parent_order: parent_order_val,
    };

    let inserted_panel_id: i32 = diesel::insert_into(schema::panel::table)
        .values(new_panel)
        .returning(schema::panel::id)
        .get_result(conn)
        .await?;

    // 2. Its children, recursively
    for (index, child) in node.children.into_iter().enumerate() {
        insert_panel_tree_recursive(
            conn,
            child,
            Some(inserted_panel_id),
            Some((index + 1) as i32), // parent_order starts at 1
        )
        .await?;
    }
    Ok(())
}

/// Refuses panels that aren't the Schacht's: a request changes only what it names
async fn ensure_panels_in_schacht(
    conn: &mut AsyncPgConnection,
    schacht_id: i32,
    panel_ids: &[i32],
) -> ApiResult<()> {
    let ids: HashSet<i32> = panel_ids.iter().copied().collect();
    if ids.is_empty() {
        return Ok(());
    }
    let found: i64 = schema::panel::table
        .filter(schema::panel::id.eq_any(&ids))
        .filter(schema::panel::schacht_id.eq(schacht_id))
        .count()
        .get_result(conn)
        .await?;
    if found == ids.len() as i64 {
        Ok(())
    } else {
        Err(UserError::InvalidRequest.into())
    }
}

/// Refuses to delete ports holding a fiber or changed in a plan (a row without fiber removes the
/// baseline's), naming the plans with how many of the ports each uses
async fn ensure_ports_unused(conn: &mut AsyncPgConnection, port_ids: &[i32]) -> ApiResult<()> {
    if port_ids.is_empty() {
        return Ok(());
    }
    let usages: Vec<(String, i64)> = schema::port_usage::table
        .inner_join(schema::plan::table)
        .filter(schema::port_usage::port_id.eq_any(port_ids))
        .group_by(schema::plan::name)
        .select((
            schema::plan::name,
            count(schema::port_usage::port_id).aggregate_distinct(),
        ))
        .order_by(schema::plan::name)
        .load(conn)
        .await?;
    if usages.is_empty() {
        Ok(())
    } else {
        let plans = usages
            .into_iter()
            .map(|(plan, ports)| PlanPorts {
                plan: plan.into(),
                ports,
            })
            .collect();
        Err(UserError::PortsInUse { plans }.into())
    }
}

/// Refuses ports that aren't the panel's: a request changes only what it names
async fn ensure_ports_of_panel(
    conn: &mut AsyncPgConnection,
    panel_id: i32,
    port_ids: &[i32],
) -> ApiResult<()> {
    let ids: HashSet<i32> = port_ids.iter().copied().collect();
    if ids.is_empty() {
        return Ok(());
    }
    let found: i64 = schema::panel_port::table
        .filter(schema::panel_port::id.eq_any(&ids))
        .filter(schema::panel_port::panel_id.eq(panel_id))
        .count()
        .get_result(conn)
        .await?;
    if found == ids.len() as i64 {
        Ok(())
    } else {
        Err(UserError::InvalidRequest.into())
    }
}

#[derive(Debug, Clone, PartialEq, InputObject)]
pub struct IdOrNewInput {
    pub id: Option<i32>,
    pub temporary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, InputObject)]
pub struct FlatPanelInput {
    pub id: IdOrNewInput,
    pub name: Option<String>,
    pub netbox_device_id: Option<i32>,
    pub parent_id: Option<IdOrNewInput>,
    pub order: i32,
}

#[derive(Debug, Clone, PartialEq, InputObject)]
pub struct FlatPortInput {
    pub id: IdOrNewInput,
    pub order: i32,
    pub label: String,
    pub port_type: PanelPortType,
    pub netbox_port_id: Option<i32>,
}
