//! The workspaces that windows are sorted into.

use crate::domain::WorkspaceId;

/// The workspace in which every session begins.
pub const FIRST_WORKSPACE: WorkspaceId = WorkspaceId(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
}

/// The workspaces of a new session. Their ids match their indices.
pub fn first_session() -> Vec<Workspace> {
    let names = ["Prime", "Andromeda", "Triangulum", "Sombrero"];
    let workspaces = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| Workspace {
            id: WorkspaceId(index),
            name: name.to_string(),
        });
    workspaces.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_begins_in_a_workspace_that_exists() {
        let workspaces = first_session();
        let first = workspaces.get(FIRST_WORKSPACE.0).expect("a workspace");
        assert_eq!(first.name, "Prime");
    }

    #[test]
    fn ids_match_the_indices() {
        for (index, workspace) in first_session().iter().enumerate() {
            assert_eq!(workspace.id, WorkspaceId(index));
        }
    }
}
