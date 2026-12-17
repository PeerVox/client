//! Explore, annuaire (directory) et disposition des espaces. Sources : `routes/explore.ts`,
//! `routes/directory.ts`, `routes/users.ts` (`PUT /users/@me/space-layout`), `types.ts`
//! (`ExploreSpace` :163, `DirectoryEntry` :205, `SpaceFolder` :265, `SpaceLayoutItem` :276).
//! Il n'existe ni `/api/directory/explore`, ni `/api/layout/:id`, ni `/api/fan-out`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Espace découvrable de cette instance (`GET /api/spaces/explore`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreSpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub avatar_color: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// `public | request`.
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub member_count: u64,
    #[serde(default)]
    pub created_at: i64,
    /// Absent sur les anciens serveurs.
    #[serde(default)]
    pub joined: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreResponse {
    #[serde(default)]
    pub spaces: Vec<ExploreSpace>,
    #[serde(default)]
    pub total: u64,
    /// Absent quand la découverte est désactivée (réponse `{spaces:[],total:0}`).
    #[serde(default)]
    pub total_all: u64,
    #[serde(default)]
    pub discovery_enabled: bool,
}

/// Espace d'une autre instance, tel que listé par le hub (`GET /api/directory`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub origin: String,
    #[serde(default)]
    pub instance_name: String,
    #[serde(default)]
    pub federated_registration_open: bool,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub avatar_color: Option<String>,
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub member_count: u64,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DirectoryFeed {
    #[serde(default)]
    pub spaces: Vec<DirectoryEntry>,
}

/// Élément de la barre latérale : `{t:'s'|'f', id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum SpaceLayoutItem {
    #[serde(rename = "s")]
    Space { id: String },
    #[serde(rename = "f")]
    Folder { id: String },
}

/// Dossier renvoyé par le serveur.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceFolder {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub space_ids: Vec<String>,
}

/// Dossier envoyé (clé = id existant, ou `new:*` pour un nouveau dossier).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInput {
    pub name: Option<String>,
    pub color: Option<String>,
    pub space_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceLayoutPut<'a> {
    pub items: &'a [SpaceLayoutItem],
    pub folders: &'a BTreeMap<String, FolderInput>,
    pub updated_at: i64,
}

/// Réponse du `PUT` (et état courant si l'écriture était périmée).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceLayoutResponse {
    #[serde(default)]
    pub items: Vec<SpaceLayoutItem>,
    #[serde(default)]
    pub folders: Vec<SpaceFolder>,
    #[serde(default)]
    pub updated_at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explore_tolerates_disabled_discovery() {
        let r: ExploreResponse =
            serde_json::from_str(r#"{"spaces":[],"total":0,"discoveryEnabled":false}"#).unwrap();
        assert!(!r.discovery_enabled && r.spaces.is_empty());
        let r: ExploreResponse = serde_json::from_str(r#"{"spaces":[{"id":"1","name":"S","icon":null,"visibility":"public","memberCount":3,"createdAt":5,"joined":true}],"total":1,"totalAll":4,"discoveryEnabled":true}"#).unwrap();
        assert_eq!(
            (r.spaces[0].member_count, r.spaces[0].joined, r.total_all),
            (3, true, 4)
        );
    }
    #[test]
    fn directory_entry_parses() {
        let f: DirectoryFeed = serde_json::from_str(r#"{"schema":1,"spaces":[{"origin":"https://o.example","instanceName":"O","federatedRegistrationOpen":true,"id":"9","name":"N","description":null,"icon":null,"banner":null,"avatarColor":null,"visibility":"request","memberCount":2,"createdAt":1}]}"#).unwrap();
        assert_eq!(
            (
                f.spaces[0].origin.as_str(),
                f.spaces[0].federated_registration_open
            ),
            ("https://o.example", true)
        );
    }
    #[test]
    fn layout_wire_format() {
        let items = vec![
            SpaceLayoutItem::Space { id: "1".into() },
            SpaceLayoutItem::Folder { id: "new:a".into() },
        ];
        let mut folders = BTreeMap::new();
        folders.insert(
            "new:a".to_owned(),
            FolderInput {
                name: None,
                color: Some("red".into()),
                space_ids: vec!["1".into()],
            },
        );
        let j = serde_json::to_value(SpaceLayoutPut {
            items: &items,
            folders: &folders,
            updated_at: 7,
        })
        .unwrap();
        assert_eq!(j["items"][0], serde_json::json!({"t":"s","id":"1"}));
        assert_eq!(j["items"][1], serde_json::json!({"t":"f","id":"new:a"}));
        assert_eq!(
            j["folders"]["new:a"],
            serde_json::json!({"name":null,"color":"red","spaceIds":["1"]})
        );
        assert_eq!(j["updatedAt"], 7);
        let r: SpaceLayoutResponse = serde_json::from_str(r#"{"items":[{"t":"f","id":"5"}],"folders":[{"id":"5","userId":"1","name":"F","color":null,"position":0,"spaceIds":["1"]}],"updatedAt":9}"#).unwrap();
        assert_eq!(
            (r.items.len(), r.folders[0].space_ids.len(), r.updated_at),
            (1, 1, 9)
        );
    }
}
