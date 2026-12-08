//! Turso adapter for the existing campaign schema. No UI or RPC dependencies.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
};
use turso::{params, Connection};

type Result<T> = std::result::Result<T, String>;

// All JSON columns defined by the campaign database schema, across supported
// database versions. Update when a schema migration adds a JSON column. Read
// every row in each existing table, including legacy fields the current typed
// model does not deserialize; arbitrary external tables are outside the asset
// schema and cannot define managed image references.
const BACKUP_JSON_COLUMNS: &[(&str, &[&str])] = &[
    ("npc_notes", &["document_json"]),
    ("party_knowledge", &["knowledge_json"]),
    ("player_link_reveals", &["reveals_json"]),
    ("record_lifecycle", &["lifecycle_json"]),
    ("campaign_settings", &["statblock_field_set_json"]),
    ("npc_presentation", &["presentation_json"]),
    ("workspace_state", &["value_json"]),
    ("location", &["record_json"]),
    ("faction", &["record_json"]),
    ("party_inventory", &["inventory_json"]),
    ("map_record", &["record_json"]),
    ("scene_record", &["record_json"]),
    ("story_thread", &["record_json"]),
    ("item_catalog", &["items_json", "fields_json"]),
    ("session_record", &["record_json"]),
    ("creature_catalog", &["definitions_json", "instances_json"]),
    ("presentation_checkpoint", &["checkpoint_json"]),
    ("native_workspace_state", &["state_json"]),
];

pub(super) struct Storage {
    connection: Connection,
    // Keep the database and advisory package lock alive for the entire session.
    _database: turso::Database,
    _lock: File,
    pub folder: PathBuf,
}

pub(super) struct CopyReport {
    pub path: PathBuf,
    pub asset_count: usize,
    pub database_version: i64,
}

/// Failure before publication leaves no requested destination. A publication
/// can succeed even if the writer lock cannot be reacquired; never roll back
/// or delete that already verified, visible package.
#[derive(Debug)]
pub(super) enum InitialSaveError {
    BeforePublish(String),
    PublishedNotAdopted { path: PathBuf, reason: String },
}

impl From<String> for InitialSaveError {
    fn from(error: String) -> Self {
        Self::BeforePublish(error)
    }
}

/// Internal test seam for deterministic I/O failures and publication races.
/// The production caller supplies a no-op closure; it is not an RPC method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InitialSavePhase {
    AfterWrite,
    BeforePublish,
    AfterPublish,
}

#[derive(PartialEq)]
struct InitialSnapshot {
    campaign: Value,
    workspace: Option<native_workspace::State>,
    checkpoint: presenter::Checkpoint,
    checkpoint_present: bool,
    database_version: i64,
}

pub(super) fn lock_package(folder: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(".campaign.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|e| format!("Campaign is busy or cannot be locked: {e}"))?;
    Ok(file)
}

impl Storage {
    pub async fn open(folder: &Path, create: bool) -> Result<Self> {
        if folder.extension().and_then(|s| s.to_str()) != Some("campaign") {
            return Err("Choose a folder ending in .campaign.".into());
        }
        if create {
            // Never initialize over an existing package, even an empty one.
            fs::create_dir(folder).map_err(|e| e.to_string())?;
        } else if !folder.join("campaign.sqlite").is_file() {
            return Err("Campaign database does not exist.".into());
        }
        let folder = folder.canonicalize().map_err(|e| e.to_string())?;
        let lock = lock_package(&folder)?;
        let db_path = folder.join("campaign.sqlite");
        if db_path.exists()
            && !db_path
                .canonicalize()
                .map_err(|e| e.to_string())?
                .starts_with(&folder)
        {
            return Err("Database resolves outside the campaign package.".into());
        }
        let database =
            turso::Builder::new_local(db_path.to_str().ok_or("Campaign path must be UTF-8.")?)
                .build()
                .await
                .map_err(|e| e.to_string())?;
        let connection = database.connect().map_err(|e| e.to_string())?;
        connection
            .execute("PRAGMA foreign_keys = ON", ())
            .await
            .map_err(|e| e.to_string())?;
        let mut storage = Self {
            connection,
            _database: database,
            _lock: lock,
            folder,
        };
        let version = storage.version().await?;
        if (create && version != 0) || (!create && !(1..=30).contains(&version)) {
            return Err(format!("Unsupported campaign database version {version}."));
        }
        // Existing packages are migrated on explicit Save or checkpoint mutation.
        if create {
            storage.migrate().await?;
        }
        Ok(storage)
    }

    /// Initialize, verify, atomically publish, and then acquire a normal
    /// writer lock for a first save. The requested path is never passed to
    /// the create-open path.
    pub(super) async fn create_committed(
        destination: &Path,
        campaign: &Campaign,
        workspace: &native_workspace::State,
    ) -> std::result::Result<Self, InitialSaveError> {
        Self::create_committed_with_hook(destination, campaign, workspace, |_, _| Ok(())).await
    }

    pub(super) async fn create_committed_with_hook(
        destination: &Path,
        campaign: &Campaign,
        workspace: &native_workspace::State,
        mut hook: impl FnMut(InitialSavePhase, &Path) -> Result<()>,
    ) -> std::result::Result<Self, InitialSaveError> {
        campaign.validate()?;
        workspace.validate()?;
        let staging = backup::CopyDestination::prepare_initial(destination)?;
        let mut writer = Self::open(staging.staging_package(), true).await?;
        // Use the canonical record representation actually written by the
        // save path (relative content-hashed URLs), then hydrate its expected
        // representation without installing any additional assets.
        let stored = writer
            .save_impl(campaign, None, Some(workspace), true)
            .await?;
        let mut expected_campaign =
            serde_json::to_value(stored).map_err(|error| error.to_string())?;
        transform_images(&mut expected_campaign, &writer.folder, false)?;
        let expected = InitialSnapshot {
            campaign: expected_campaign,
            workspace: Some(workspace.clone()),
            checkpoint: presenter::Checkpoint::default(),
            checkpoint_present: false,
            database_version: writer.version().await?,
        };
        drop(writer);
        hook(InitialSavePhase::AfterWrite, staging.staging_package())?;

        // Independent reopen exercises the same persisted-record validation,
        // image/hash resolution and checkpoints as an ordinary campaign open.
        let verification = Self::open(staging.staging_package(), false).await?;
        let verified = verification.initial_snapshot().await?;
        if verified != expected {
            return Err(
                "First-save staging verification did not match the intended campaign."
                    .to_owned()
                    .into(),
            );
        }
        drop(expected);
        drop(verification);
        hook(InitialSavePhase::BeforePublish, staging.destination())?;

        // All staged DB and advisory lock handles are closed before the
        // same-filesystem no-replace directory rename (also on Windows).
        let published = staging.publish()?;
        let adopted = async {
            hook(InitialSavePhase::AfterPublish, &published)?;
            let metadata = fs::symlink_metadata(&published).map_err(|error| error.to_string())?;
            if !metadata.is_dir()
                || published
                    .canonicalize()
                    .map_err(|error| error.to_string())?
                    != published
            {
                return Err("The published campaign path changed before writer adoption.".into());
            }
            let storage = Self::open(&published, false).await?;
            // Another writer can acquire the lock between publication and
            // adoption. Do not silently adopt an edited/replaced package.
            if storage.folder != published || storage.initial_snapshot().await? != verified {
                return Err(
                    "The published campaign changed before its writer could be adopted.".into(),
                );
            }
            Ok(storage)
        }
        .await;
        adopted.map_err(|reason| InitialSaveError::PublishedNotAdopted {
            path: published,
            reason,
        })
    }

    async fn initial_snapshot(&self) -> Result<InitialSnapshot> {
        let campaign = self.load().await?;
        let workspace = self.load_workspace(&campaign.id).await?;
        let checkpoint = self.load_checkpoint(&campaign.id).await?;
        let checkpoint_present = self
            .json_row::<Value>("presentation_checkpoint", "checkpoint_json", &campaign.id)
            .await?
            .is_some();
        Ok(InitialSnapshot {
            campaign: serde_json::to_value(campaign).map_err(|error| error.to_string())?,
            workspace,
            checkpoint,
            checkpoint_present,
            database_version: self.version().await?,
        })
    }

    async fn version(&self) -> Result<i64> {
        let mut rows = self
            .connection
            .query("PRAGMA user_version", ())
            .await
            .map_err(|e| e.to_string())?;
        rows.next()
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Database has no version.")?
            .get::<i64>(0)
            .map_err(|e| e.to_string())
    }

    async fn migrate(&mut self) -> Result<()> {
        let tx = self
            .connection
            .transaction()
            .await
            .map_err(|e| e.to_string())?;
        for sql in include_str!("schema.sql")
            .split(';')
            .filter(|s| !s.trim().is_empty())
        {
            tx.execute(sql, ()).await.map_err(|e| e.to_string())?;
        }
        tx.commit().await.map_err(|e| e.to_string())
    }

    #[cfg(test)]
    pub(super) async fn test_fail_checkpoint(&self, fail: bool) -> Result<()> {
        let sql = if fail {
            "CREATE TRIGGER fail_heartbeat BEFORE UPDATE ON presentation_checkpoint BEGIN SELECT RAISE(ABORT, 'fixture heartbeat failure'); END"
        } else {
            "DROP TRIGGER fail_heartbeat"
        };
        self.connection
            .execute(sql, ())
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    #[cfg(test)]
    pub async fn save(&mut self, campaign: &Campaign) -> Result<()> {
        self.save_with_checkpoint(campaign, None).await
    }

    #[cfg(test)]
    pub async fn save_with_checkpoint(
        &mut self,
        campaign: &Campaign,
        checkpoint: Option<&presenter::Checkpoint>,
    ) -> Result<()> {
        // Compatibility fixture writer: emulate the snapshotted legacy
        // workspace being updated by its original frontend.
        self.save_impl(campaign, checkpoint, None, false)
            .await
            .map(|_| ())
    }

    /// Save authoring records and any supplied independent checkpoints in
    /// the same transaction, including the workspace on a new package's
    /// first save. Absent checkpoints leave their existing rows unchanged.
    pub async fn save_with_state(
        &mut self,
        campaign: &Campaign,
        checkpoint: Option<&presenter::Checkpoint>,
        workspace: Option<&native_workspace::State>,
    ) -> Result<()> {
        self.save_impl(campaign, checkpoint, workspace, true)
            .await
            .map(|_| ())
    }

    async fn save_impl(
        &mut self,
        campaign: &Campaign,
        checkpoint: Option<&presenter::Checkpoint>,
        workspace: Option<&native_workspace::State>,
        preserve_existing_legacy_workspace: bool,
    ) -> Result<Campaign> {
        let checkpoint = checkpoint
            .map(|checkpoint| self.prepare_checkpoint(checkpoint, &campaign.id))
            .transpose()?;
        let workspace = workspace.map(Self::prepare_workspace).transpose()?;
        campaign.validate()?;
        let mut document = serde_json::to_value(campaign).map_err(|e| e.to_string())?;
        assets::prepare_asset_directory(&self.folder)?;
        transform_images(&mut document, &self.folder, true)?;
        let campaign: Campaign = serde_json::from_value(document).map_err(|e| e.to_string())?;
        let version = self.version().await?;
        if !(1..=30).contains(&version) {
            return Err(format!("Unsupported campaign database version {version}."));
        }
        let tx = self
            .connection
            .transaction()
            .await
            .map_err(|e| e.to_string())?;
        let result = async {
            for sql in include_str!("schema.sql")
                .split(';')
                .filter(|s| !s.trim().is_empty())
            {
                tx.execute(sql, ()).await.map_err(|e| e.to_string())?;
            }
            write(&tx, &campaign, preserve_existing_legacy_workspace).await?;
            if let Some(checkpoint) = checkpoint {
                Self::write_checkpoint(&tx, &campaign.id, checkpoint).await?;
            }
            if let Some(workspace) = workspace {
                Self::write_workspace(&tx, &campaign.id, workspace).await?;
            }
            Ok::<(), String>(())
        }
        .await;
        match result {
            Ok(()) => {
                tx.commit().await.map_err(|e| e.to_string())?;
                Ok(campaign)
            }
            Err(error) => {
                tx.rollback()
                    .await
                    .map_err(|rollback| format!("{error}; rollback failed: {rollback}"))?;
                Err(error)
            }
        }
    }

    fn prepare_checkpoint(
        &self,
        checkpoint: &presenter::Checkpoint,
        campaign_id: &str,
    ) -> Result<String> {
        checkpoint.validate()?;
        checkpoint.validate_status_budget(campaign_id)?;
        let mut document = serde_json::to_value(checkpoint).map_err(|error| error.to_string())?;
        transform_images(&mut document, &self.folder, true)?;
        serde_json::to_string(&document).map_err(|error| error.to_string())
    }

    async fn write_checkpoint(
        connection: &Connection,
        campaign_id: &str,
        document: String,
    ) -> Result<()> {
        connection
            .execute(
                "INSERT INTO presentation_checkpoint(campaign_id,checkpoint_json) VALUES (?1,?2)
             ON CONFLICT(campaign_id) DO UPDATE SET checkpoint_json=excluded.checkpoint_json",
                params![campaign_id.to_owned(), document],
            )
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn prepare_workspace(workspace: &native_workspace::State) -> Result<String> {
        workspace.validate()?;
        serde_json::to_string(workspace).map_err(|error| error.to_string())
    }

    async fn write_workspace(
        connection: &Connection,
        campaign_id: &str,
        document: String,
    ) -> Result<()> {
        connection
            .execute(
                "INSERT INTO native_workspace_state(campaign_id,state_json) VALUES (?1,?2)
                 ON CONFLICT(campaign_id) DO UPDATE SET state_json=excluded.state_json",
                params![campaign_id.to_owned(), document],
            )
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Save presentation state without saving dirty campaign authoring changes.
    pub async fn save_checkpoint(
        &mut self,
        campaign_id: &str,
        checkpoint: &presenter::Checkpoint,
    ) -> Result<()> {
        let version = self.version().await?;
        if !(1..=30).contains(&version) {
            return Err(format!("Unsupported campaign database version {version}."));
        }
        let document = self.prepare_checkpoint(checkpoint, campaign_id)?;
        let tx = self
            .connection
            .transaction()
            .await
            .map_err(|error| error.to_string())?;
        let result = async {
            // As with campaign.save, an explicit mutation upgrades older packages.
            for sql in include_str!("schema.sql")
                .split(';')
                .filter(|sql| !sql.trim().is_empty())
            {
                tx.execute(sql, ())
                    .await
                    .map_err(|error| error.to_string())?;
            }
            Self::write_checkpoint(&tx, campaign_id, document).await
        }
        .await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| error.to_string()),
            Err(error) => {
                tx.rollback()
                    .await
                    .map_err(|rollback| format!("{error}; rollback failed: {rollback}"))?;
                Err(error)
            }
        }
    }

    pub async fn load_checkpoint(&self, campaign_id: &str) -> Result<presenter::Checkpoint> {
        if !self.table_exists("presentation_checkpoint").await? {
            return Ok(presenter::Checkpoint::default());
        }
        let rows = self
            .rows(
                "SELECT checkpoint_json FROM presentation_checkpoint WHERE campaign_id=?1",
                [campaign_id],
            )
            .await?;
        let Some(row) = rows.first() else {
            return Ok(presenter::Checkpoint::default());
        };
        let document: String = row.get(0).map_err(|error| error.to_string())?;
        presenter::Checkpoint::validate_version(self.version().await?, &document)?;
        let mut checkpoint = presenter::Checkpoint::decode(&document)?;
        // Both sides' typed metadata and cardinality validate before any
        // asset hydration, which is separately budgeted for each base/layer.
        checkpoint.hydrate(&self.folder)?;
        checkpoint.validate_loaded()?;
        checkpoint.validate_status_budget(campaign_id)?;
        Ok(checkpoint)
    }

    /// Persist only the GM workspace, without committing any working
    /// campaign edits or changing the Presenter checkpoint.
    pub async fn save_workspace(
        &mut self,
        campaign_id: &str,
        workspace: &native_workspace::State,
    ) -> Result<()> {
        let version = self.version().await?;
        if !(1..=30).contains(&version) {
            return Err(format!("Unsupported campaign database version {version}."));
        }
        let document = Self::prepare_workspace(workspace)?;
        let tx = self
            .connection
            .transaction()
            .await
            .map_err(|error| error.to_string())?;
        let result = async {
            // A workspace edit is an intentional write, so migrate a
            // historical package atomically with the new checkpoint.
            for sql in include_str!("schema.sql")
                .split(';')
                .filter(|sql| !sql.trim().is_empty())
            {
                tx.execute(sql, ())
                    .await
                    .map_err(|error| error.to_string())?;
            }
            Self::write_workspace(&tx, campaign_id, document).await
        }
        .await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| error.to_string()),
            Err(error) => {
                tx.rollback()
                    .await
                    .map_err(|rollback| format!("{error}; rollback failed: {rollback}"))?;
                Err(error)
            }
        }
    }

    /// Missing rows are expected on historical packages. Invalid native
    /// rows are errors rather than silently falling back and losing state.
    pub async fn load_workspace(
        &self,
        campaign_id: &str,
    ) -> Result<Option<native_workspace::State>> {
        let workspace: Option<native_workspace::State> = self
            .json_row("native_workspace_state", "state_json", campaign_id)
            .await?;
        if let Some(workspace) = &workspace {
            // Direct typed deserialization retains duplicate-field rejection.
            // A v26 reader strictly rejected any new workspace state field.
            if workspace.has_presenter_sidebar_preference() && self.version().await? < 27 {
                return Err(
                    "Presenter sidebar preference requires campaign database version 27.".into(),
                );
            }
            workspace.validate()?;
        }
        Ok(workspace)
    }

    pub async fn load(&self) -> Result<Campaign> {
        let version = self.version().await?;
        let rows = self.rows("SELECT id,name,schema_version,created_at,updated_at,section,sidebar_width,sidebar_open FROM campaign", ()).await?;
        if rows.len() != 1 {
            return Err("Campaign database must contain exactly one campaign.".into());
        }
        let row = &rows[0];
        let id = row.get::<String>(0).map_err(|e| e.to_string())?;
        let (items, item_fields) = self.item_catalog(&id).await?;
        let (creature_definitions, creature_instances) = self.creature_catalog(&id).await?;
        let mut campaign = Campaign {
            format: "ttrpg-campaign".into(),
            schema_version: row
                .get::<i64>(2)
                .map_err(|e| e.to_string())?
                .try_into()
                .map_err(|_| "Invalid schema version.")?,
            id: id.clone(),
            name: row.get(1).map_err(|e| e.to_string())?,
            created_at: row.get(3).map_err(|e| e.to_string())?,
            updated_at: row.get(4).map_err(|e| e.to_string())?,
            section: row.get(5).map_err(|e| e.to_string())?,
            sidebar: Sidebar {
                width: row.get(6).map_err(|e| e.to_string())?,
                open: row.get::<i64>(7).map_err(|e| e.to_string())? != 0,
            },
            statblock_field_set: self
                .json_row("campaign_settings", "statblock_field_set_json", &id)
                .await?
                .unwrap_or_default(),
            party_knowledge: self
                .json_row("party_knowledge", "knowledge_json", &id)
                .await?
                .unwrap_or_default(),
            record_lifecycle: self
                .json_row("record_lifecycle", "lifecycle_json", &id)
                .await?
                .unwrap_or_default(),
            player_link_reveals: self
                .json_row("player_link_reveals", "reveals_json", &id)
                .await?
                .unwrap_or_default(),
            inventory: self
                .json_row("party_inventory", "inventory_json", &id)
                .await?
                .unwrap_or_default(),
            items,
            item_fields,
            threads: self.records("story_thread", &id).await?,
            sessions: self.records("session_record", &id).await?,
            creature_definitions,
            creature_instances,
            scenes: self.scene_records(&id).await?,
            npcs: Vec::new(),
            locations: self.records("location", &id).await?,
            factions: self.records("faction", &id).await?,
            maps: self.records("map_record", &id).await?,
            workspace: None,
        };
        for row in self.rows("SELECT npc.id,npc.name,npc_notes.document_json FROM npc LEFT JOIN npc_notes ON npc_notes.npc_id=npc.id WHERE npc.campaign_id=?1 ORDER BY npc.sort_order", [id.clone()]).await? {
            let npc_id: String = row.get(0).map_err(|e| e.to_string())?;
            let presentation = if self.table_exists("npc_presentation").await? {
                let rows = self.rows("SELECT presentation_json FROM npc_presentation WHERE npc_id=?1", [npc_id.clone()]).await?;
                rows.first().map(|row| {
                    let value:Value=decode(row,0)?;
                    validation::validate_artwork_raw_version(version,"npc",&value)?;
                    serde_json::from_value(value).map_err(|e|e.to_string())
                }).transpose()?.unwrap_or_default()
            } else { NpcPresentation::default() };
            campaign.npcs.push(Npc {
                id: npc_id,
                name: row.get(1).map_err(|e| e.to_string())?,
                notes: decode(&row, 2)?,
                presentation,
            });
        }
        let rows = self
            .rows(
                "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
                (),
            )
            .await?;
        campaign.workspace = rows.first().map(|row| decode(row, 0)).transpose()?;
        note_mentions::validate_version(version, &campaign)?;
        campaign.validate()?;
        // Bound and verify dedicated scene rasters before generic asset
        // hydration; they have their own aggregate encoded-byte limit.
        let mut scenes = std::mem::take(&mut campaign.scenes);
        scene::hydrate_library(&mut scenes, &self.folder)?;
        let mut value = serde_json::to_value(campaign).map_err(|e| e.to_string())?;
        transform_images(&mut value, &self.folder, false)?;
        let mut campaign: Campaign = serde_json::from_value(value).map_err(|e| e.to_string())?;
        campaign.scenes = scenes;
        Ok(campaign)
    }

    /// Copy the last committed database and every referenced immutable asset,
    /// including images in the persisted Presenter checkpoint. This does not
    /// save working state or migrate the source package.
    pub(super) async fn copy_committed(&self, destination: &Path) -> Result<CopyReport> {
        let copy = backup::CopyDestination::prepare(&self.folder, destination)?;
        let database_version = self.version().await?;
        self.connection
            .execute(copy.database_copy_statement()?, ())
            .await
            .map_err(|error| error.to_string())?;
        let copied = Self::open(copy.staging_package(), false).await?;
        if copied.version().await? != database_version {
            return Err("Copied database version differs from the source.".into());
        }
        // Extract references from the snapshot's raw JSON columns. A
        // typed round trip could silently drop tolerated legacy fields,
        // even though VACUUM INTO preserves them in the copied database.
        let references = copied.raw_asset_references().await?;
        let asset_count = references.copy_into(&self.folder, copy.staging_package())?;
        // Exercise the normal reopen path to verify both typed records and
        // every copied asset's content hash before publishing the directory.
        let campaign = copied.load().await?;
        copied.load_checkpoint(&campaign.id).await?;
        copied.load_workspace(&campaign.id).await?;
        drop(copied);
        let path = copy.publish()?;
        Ok(CopyReport {
            path,
            asset_count,
            database_version,
        })
    }

    async fn raw_asset_references(&self) -> Result<backup::AssetReferences> {
        let mut references = backup::AssetReferences::default();
        for (table, columns) in BACKUP_JSON_COLUMNS {
            // Historical versions lack some of the later schema tables.
            if !self.table_exists(table).await? {
                continue;
            }
            let sql = if *table == "scene_record" {
                format!("SELECT CASE WHEN length(CAST(record_json AS BLOB))<={} THEN record_json END FROM scene_record LIMIT {}",scene::MAX_STORED_RECORD_BYTES,scene::MAX_SCENES+1)
            } else {
                format!("SELECT {} FROM {table}", columns.join(", "))
            };
            let mut rows = self
                .connection
                .query(sql, ())
                .await
                .map_err(|error| error.to_string())?;
            let mut scene_count = 0usize;
            while let Some(row) = rows.next().await.map_err(|error| error.to_string())? {
                if *table == "scene_record" {
                    scene_count += 1;
                    if scene_count > scene::MAX_SCENES {
                        return Err("At most 256 scene cues are supported.".into());
                    }
                }
                for (index, column) in columns.iter().enumerate() {
                    let document: Value = decode(&row, index)
                        .map_err(|error| format!("Invalid {table}.{column}: {error}"))?;
                    references.collect(&document).map_err(|error| {
                        format!("Invalid image reference in {table}.{column}: {error}")
                    })?;
                }
            }
        }
        Ok(references)
    }

    async fn rows(&self, sql: &str, params: impl turso::IntoParams) -> Result<Vec<turso::Row>> {
        let mut rows = self
            .connection
            .query(sql, params)
            .await
            .map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
            result.push(row);
        }
        Ok(result)
    }

    async fn table_exists(&self, table: &str) -> Result<bool> {
        Ok(!self
            .rows(
                "SELECT name FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
            )
            .await?
            .is_empty())
    }

    async fn json_row<T: serde::de::DeserializeOwned>(
        &self,
        table: &str,
        column: &str,
        id: &str,
    ) -> Result<Option<T>> {
        if !self.table_exists(table).await? {
            return Ok(None);
        }
        let rows = self
            .rows(
                &format!("SELECT {column} FROM {table} WHERE campaign_id=?1"),
                [id],
            )
            .await?;
        rows.first().map(|row| decode(row, 0)).transpose()
    }

    async fn creature_catalog(
        &self,
        id: &str,
    ) -> Result<(Vec<CreatureDefinition>, Vec<CreatureInstance>)> {
        if !self.table_exists("creature_catalog").await? {
            return Ok((Vec::new(), Vec::new()));
        }
        let rows = self
            .rows(
                "SELECT definitions_json,instances_json FROM creature_catalog WHERE campaign_id=?1",
                [id.to_owned()],
            )
            .await?;
        match rows.first() {
            Some(row) => Ok((decode(row, 0)?, decode(row, 1)?)),
            None => Ok((Vec::new(), Vec::new())),
        }
    }

    async fn item_catalog(
        &self,
        id: &str,
    ) -> Result<(Vec<CampaignItem>, Vec<ItemFieldDefinition>)> {
        if !self.table_exists("item_catalog").await? {
            return Ok((Vec::new(), Vec::new()));
        }
        let rows = self
            .rows(
                "SELECT items_json,fields_json FROM item_catalog WHERE campaign_id=?1",
                [id],
            )
            .await?;
        match rows.first() {
            Some(row) => Ok((decode(row, 0)?, decode(row, 1)?)),
            None => Ok((Vec::new(), Vec::new())),
        }
    }

    async fn scene_records(&self, id: &str) -> Result<Vec<scene::SceneCue>> {
        if !self.table_exists("scene_record").await? {
            return Ok(Vec::new());
        }
        let rows = self.rows(scene::STORED_RECORD_QUERY, [id]).await?;
        if rows.len() > scene::MAX_SCENES {
            return Err("At most 256 scene cues are supported.".into());
        }
        rows.iter()
            .map(|row| {
                let id: Option<String> = row.get(0).map_err(|e| e.to_string())?;
                let raw: Option<String> = row.get(1).map_err(|e| e.to_string())?;
                let id = id.ok_or("Stored scene ID exceeds its byte limit.")?;
                let raw = raw.ok_or("Stored scene record exceeds its byte limit.")?;
                let scene: scene::SceneCue =
                    serde_json::from_str(&raw).map_err(|e| e.to_string())?;
                if scene.id != id {
                    return Err("Scene row identity mismatch.".into());
                }
                Ok(scene)
            })
            .collect()
    }

    async fn records<T: serde::de::DeserializeOwned>(
        &self,
        table: &str,
        id: &str,
    ) -> Result<Vec<T>> {
        if !self.table_exists(table).await? {
            return Ok(Vec::new());
        }
        let rows = self
            .rows(
                &format!(
                    "SELECT id,record_json FROM {table} WHERE campaign_id=?1 ORDER BY sort_order"
                ),
                [id],
            )
            .await?;
        let version = if table == "faction" {
            self.version().await?
        } else {
            30
        };
        rows.iter()
            .map(|row| {
                let value: Value = decode(row, 1)?;
                if table == "faction" {
                    validation::validate_artwork_raw_version(version, "faction", &value)?;
                }
                let id: String = row.get(0).map_err(|e| e.to_string())?;
                if value["id"].as_str() != Some(&id) {
                    return Err("Record ID does not match stored ID.".into());
                }
                serde_json::from_value(value).map_err(|e| e.to_string())
            })
            .collect()
    }
}

fn decode<T: serde::de::DeserializeOwned>(row: &turso::Row, column: usize) -> Result<T> {
    serde_json::from_str(&row.get::<String>(column).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

async fn write(
    connection: &Connection,
    campaign: &Campaign,
    preserve_existing_legacy_workspace: bool,
) -> Result<()> {
    let mut rows = connection
        .query("SELECT id FROM campaign", ())
        .await
        .map_err(|e| e.to_string())?;
    let existing = if let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
        if row.get::<String>(0).map_err(|e| e.to_string())? != campaign.id
            || rows.next().await.map_err(|e| e.to_string())?.is_some()
        {
            return Err(
                "This package belongs to another campaign or contains unexpected records.".into(),
            );
        }
        true
    } else {
        false
    };
    drop(rows);
    connection.execute(
        "INSERT INTO campaign (id,name,schema_version,created_at,updated_at,section,sidebar_width,sidebar_open)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name,updated_at=excluded.updated_at,section=excluded.section,sidebar_width=excluded.sidebar_width,sidebar_open=excluded.sidebar_open",
        params![campaign.id.clone(), campaign.name.clone(), campaign.schema_version as i64,
            campaign.created_at.clone(), campaign.updated_at.clone(), campaign.section.clone(),
            campaign.sidebar.width, campaign.sidebar.open as i64],
    ).await.map_err(|e| e.to_string())?;
    for (table, column, value) in [
        (
            "player_link_reveals",
            "reveals_json",
            serde_json::to_value(&campaign.player_link_reveals),
        ),
        (
            "party_knowledge",
            "knowledge_json",
            serde_json::to_value(&campaign.party_knowledge),
        ),
        (
            "record_lifecycle",
            "lifecycle_json",
            serde_json::to_value(&campaign.record_lifecycle),
        ),
        (
            "campaign_settings",
            "statblock_field_set_json",
            serde_json::to_value(&campaign.statblock_field_set),
        ),
        (
            "party_inventory",
            "inventory_json",
            serde_json::to_value(&campaign.inventory),
        ),
    ] {
        connection.execute(&format!("INSERT INTO {table} (campaign_id,{column}) VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET {column}=excluded.{column}"),
            params![campaign.id.clone(), value.map_err(|e| e.to_string())?.to_string()]).await.map_err(|e| e.to_string())?;
    }
    connection
        .execute(
            "INSERT INTO item_catalog (campaign_id,items_json,fields_json) VALUES (?1,?2,?3)
             ON CONFLICT(campaign_id) DO UPDATE SET items_json=excluded.items_json,fields_json=excluded.fields_json",
            params![
                campaign.id.clone(),
                serde_json::to_string(&campaign.items).map_err(|e| e.to_string())?,
                serde_json::to_string(&campaign.item_fields).map_err(|e| e.to_string())?
            ],
        )
        .await
        .map_err(|e| e.to_string())?;
    connection
        .execute(
            "INSERT INTO creature_catalog (campaign_id,definitions_json,instances_json) VALUES (?1,?2,?3)
             ON CONFLICT(campaign_id) DO UPDATE SET definitions_json=excluded.definitions_json,instances_json=excluded.instances_json",
            params![
                campaign.id.clone(),
                serde_json::to_string(&campaign.creature_definitions).map_err(|e| e.to_string())?,
                serde_json::to_string(&campaign.creature_instances).map_err(|e| e.to_string())?
            ],
        )
        .await
        .map_err(|e| e.to_string())?;
    // Explicit child deletes also keep this safe if FK cascade behavior changes.
    for table in ["npc_notes", "npc_presentation"] {
        connection
            .execute(
                &format!(
                    "DELETE FROM {table} WHERE npc_id IN (SELECT id FROM npc WHERE campaign_id=?1)"
                ),
                [campaign.id.clone()],
            )
            .await
            .map_err(|e| e.to_string())?;
    }
    connection
        .execute(
            "DELETE FROM npc WHERE campaign_id=?1",
            [campaign.id.clone()],
        )
        .await
        .map_err(|e| e.to_string())?;
    for (order, npc) in campaign.npcs.iter().enumerate() {
        connection
            .execute(
                "INSERT INTO npc (id,campaign_id,name,sort_order) VALUES (?1,?2,?3,?4)",
                params![
                    npc.id.clone(),
                    campaign.id.clone(),
                    npc.name.clone(),
                    order as i64
                ],
            )
            .await
            .map_err(|e| e.to_string())?;
        for (table, column, value) in [
            (
                "npc_notes",
                "document_json",
                serde_json::to_value(&npc.notes),
            ),
            (
                "npc_presentation",
                "presentation_json",
                serde_json::to_value(&npc.presentation),
            ),
        ] {
            connection
                .execute(
                    &format!("INSERT INTO {table} (npc_id,{column}) VALUES (?1,?2)"),
                    params![
                        npc.id.clone(),
                        value.map_err(|e| e.to_string())?.to_string()
                    ],
                )
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    for (table, records) in [
        ("location", serde_json::to_value(&campaign.locations)),
        ("faction", serde_json::to_value(&campaign.factions)),
        ("map_record", serde_json::to_value(&campaign.maps)),
        ("scene_record", serde_json::to_value(&campaign.scenes)),
        ("story_thread", serde_json::to_value(&campaign.threads)),
        ("session_record", serde_json::to_value(&campaign.sessions)),
    ] {
        connection
            .execute(
                &format!("DELETE FROM {table} WHERE campaign_id=?1"),
                [campaign.id.clone()],
            )
            .await
            .map_err(|e| e.to_string())?;
        let records = records.map_err(|e| e.to_string())?;
        for (order, record) in records
            .as_array()
            .ok_or("Records must be an array.")?
            .iter()
            .enumerate()
        {
            connection.execute(&format!("INSERT INTO {table} (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)"),
                params![record["id"].as_str().ok_or("Record has no ID.")?, campaign.id.clone(), order as i64, record.to_string()]).await.map_err(|e| e.to_string())?;
        }
    }
    // Native authoring actions never edit Dockview state. Preserve the raw
    // legacy rows (including opaque fields tolerated by its typed model),
    // rather than normalizing or deleting them on an unrelated save.
    if !preserve_existing_legacy_workspace || !existing {
        connection
            .execute("DELETE FROM workspace_state", ())
            .await
            .map_err(|e| e.to_string())?;
        if let Some(workspace) = &campaign.workspace {
            connection
                .execute(
                    "INSERT INTO workspace_state (state_key,value_json) VALUES ('workspace',?1)",
                    [serde_json::to_string(workspace).map_err(|e| e.to_string())?],
                )
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    async fn example() -> Campaign {
        let mut session = Session::default();
        session
            .execute(
                "campaign.new",
                json!({"name":"Storage test","expectedRevision":0}),
            )
            .await
            .unwrap();
        session
            .execute("npc.create", json!({"name":"Scout","expectedRevision":1}))
            .await
            .unwrap();
        serde_json::from_value(session.inspect()["campaign"].clone()).unwrap()
    }

    #[tokio::test]
    async fn backup_reference_inventory_covers_schema_json_columns() {
        use std::collections::BTreeSet;

        let temp = tempfile::tempdir().unwrap();
        let storage = Storage::open(&temp.path().join("schema.campaign"), true)
            .await
            .unwrap();
        let mut actual = BTreeSet::new();
        for row in storage
            .rows("SELECT name FROM sqlite_master WHERE type='table'", ())
            .await
            .unwrap()
        {
            let table: String = row.get(0).unwrap();
            // Names are from our own freshly created fixture schema.
            for column in storage
                .rows(&format!("PRAGMA table_info({table})"), ())
                .await
                .unwrap()
            {
                let name: String = column.get(1).unwrap();
                if name.ends_with("_json") {
                    actual.insert((table.clone(), name));
                }
            }
        }
        let expected: BTreeSet<_> = BACKUP_JSON_COLUMNS
            .iter()
            .flat_map(|(table, columns)| {
                columns
                    .iter()
                    .map(move |column| (table.to_string(), column.to_string()))
            })
            .collect();
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    async fn verified_copy_preserves_assets_in_raw_tolerated_legacy_workspace_fields() {
        let temp = tempfile::tempdir().unwrap();
        let source_path = temp.path().join("source.campaign");
        let destination = temp.path().join("copy.campaign");
        let mut source = Storage::open(&source_path, true).await.unwrap();
        source.save(&example().await).await.unwrap();
        let mut legacy_image = json!({
            "type":"img","url":"data:image/png;base64,bGVnYWN5LXByZXZpZXc="
        });
        transform_images(&mut legacy_image, &source.folder, true).unwrap();
        let url = legacy_image["url"].as_str().unwrap().to_owned();
        let mut extra_state_image = json!({
            "type":"img","url":"data:image/png;base64,ZXh0cmEtc3RhdGU="
        });
        transform_images(&mut extra_state_image, &source.folder, true).unwrap();
        let extra_url = extra_state_image["url"].as_str().unwrap().to_owned();
        let workspace_document = json!({
            "layout": {
                "grid":{"root":{"type":"branch","data":[]},"height":600,"width":800,"orientation":"HORIZONTAL"},
                "panels":{}
            },
            "panels":{},"nextId":3,"sidebarWidth":192,"collapsed":false,
            "history":{
                "entries":[{
                    "workspaceId":"workspace-1","name":"legacy-character",
                    "legacyPreview":legacy_image
                }],
                "index":0
            }
        });
        source
            .connection
            .execute(
                "INSERT INTO workspace_state (state_key,value_json) VALUES ('workspace',?1),('legacyExtra',?2)",
                params![workspace_document.to_string(), extra_state_image.to_string()],
            )
            .await
            .unwrap();

        // Normal open tolerates both the extra legacy destination field and
        // the additional workspace state row; typed serialization omits both.
        let normalized = serde_json::to_value(source.load().await.unwrap()).unwrap();
        assert!(normalized["workspace"]["history"]["entries"][0]["legacyPreview"].is_null());
        assert_eq!(
            normalized["workspace"]["history"]["entries"][0]["characterId"],
            "legacy-character"
        );
        let report = source.copy_committed(&destination).await.unwrap();
        assert_eq!(report.asset_count, 2);
        let copied = Storage::open(&destination, false).await.unwrap();
        assert_eq!(
            serde_json::to_value(copied.load().await.unwrap()).unwrap(),
            normalized
        );
        let documents = copied
            .rows(
                "SELECT value_json FROM workspace_state ORDER BY state_key",
                (),
            )
            .await
            .unwrap();
        assert_eq!(
            decode::<Value>(&documents[0], 0).unwrap(),
            extra_state_image
        );
        assert_eq!(
            decode::<Value>(&documents[1], 0).unwrap(),
            workspace_document
        );
        for image_url in [&url, &extra_url] {
            assert_eq!(
                assets::read_image_data_url(image_url, &copied.folder).unwrap(),
                assets::read_image_data_url(image_url, &source.folder).unwrap()
            );
        }

        // A broken reference in an ignored legacy field must still prevent
        // publication, even if normal typed campaign load continues to work.
        fs::remove_file(source.folder.join(&url)).unwrap();
        assert!(source.load().await.is_ok());
        let failed_destination = temp.path().join("failed.campaign");
        assert!(source.copy_committed(&failed_destination).await.is_err());
        assert!(!failed_destination.exists());
        assert!(assets::read_image_data_url(&url, &copied.folder).is_ok());
    }

    #[tokio::test]
    async fn checkpoint_failure_rolls_back_campaign_and_previous_checkpoint() {
        use std::time::Instant;

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("checkpoint-rollback.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = example().await;
        storage.save(&original).await.unwrap();
        let now = Instant::now();
        let initial = presenter::Presenter::default()
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Npc {
                    npc_id: original.npcs[0].id.clone(),
                }),
                &original,
                &path,
                now,
            )
            .unwrap();
        storage
            .save_checkpoint(&original.id, initial.checkpoint())
            .await
            .unwrap();
        storage.connection.execute(
            "CREATE TRIGGER fail_checkpoint BEFORE UPDATE ON presentation_checkpoint BEGIN SELECT RAISE(ABORT, 'fixture checkpoint failure'); END",
            (),
        ).await.unwrap();
        let mut changed = original.clone();
        changed.npcs[0].name = "Must roll back".into();
        let candidate = initial
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Npc {
                    npc_id: original.npcs[0].id.clone(),
                }),
                &changed,
                &path,
                now,
            )
            .unwrap();
        assert_ne!(candidate.checkpoint(), initial.checkpoint());
        assert!(storage
            .save_with_checkpoint(&changed, Some(candidate.checkpoint()))
            .await
            .is_err());
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            original.npcs[0].name
        );
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            *initial.checkpoint()
        );

        storage
            .connection
            .execute("DROP TRIGGER fail_checkpoint", ())
            .await
            .unwrap();
        storage
            .save_with_checkpoint(&changed, Some(candidate.checkpoint()))
            .await
            .unwrap();
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            changed.npcs[0].name
        );
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            *candidate.checkpoint()
        );
    }

    #[tokio::test]
    async fn workspace_checkpoint_failure_preserves_session_and_committed_records() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("workspace-rollback.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = example().await;
        let initial = native_workspace::State::default();
        storage
            .save_with_state(&original, None, Some(&initial))
            .await
            .unwrap();
        storage.connection.execute(
            "CREATE TRIGGER fail_workspace BEFORE UPDATE ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture workspace failure'); END",
            (),
        ).await.unwrap();

        let mut candidate = initial.clone();
        candidate
            .apply(
                native_workspace::Action::Open {
                    destination: native_workspace::Destination::Inventory {},
                    pane_id: None,
                },
                |_| true,
            )
            .unwrap();
        let mut changed = original.clone();
        changed.npcs[0].name = "Must roll back".into();
        assert!(storage
            .save_with_state(&changed, None, Some(&candidate))
            .await
            .is_err());
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            original.npcs[0].name
        );
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(initial.clone())
        );
        drop(storage);

        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        session
            .execute(
                "npc.update",
                json!({
                    "npcId":original.npcs[0].id,"name":"Unsaved edit","expectedRevision":1
                }),
            )
            .await
            .unwrap();
        let workspace_before = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        let campaign_before = session.inspect();
        let history_before = session.execute("history.status", json!({})).await.unwrap();
        let presenter_before = session
            .execute("presentation.status", json!({}))
            .await
            .unwrap();
        let request = json!({
            "campaignId":original.id,
            "expectedWorkspaceRevision":workspace_before["workspaceRevision"],
            "action":{"kind":"open","destination":{"kind":"inventory"}}
        });
        let error = session
            .execute("workspace.apply", request.clone())
            .await
            .unwrap_err();
        assert_eq!(error.code, "storage");
        assert_eq!(
            session
                .execute("workspace.status", json!({}))
                .await
                .unwrap(),
            workspace_before
        );
        assert_eq!(session.inspect(), campaign_before);
        assert_eq!(
            session.execute("history.status", json!({})).await.unwrap(),
            history_before
        );
        assert_eq!(
            session
                .execute("presentation.status", json!({}))
                .await
                .unwrap(),
            presenter_before
        );
        drop(session);

        let mut storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(initial)
        );
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            original.npcs[0].name
        );
        storage
            .connection
            .execute("DROP TRIGGER fail_workspace", ())
            .await
            .unwrap();
        storage
            .save_workspace(&original.id, &candidate)
            .await
            .unwrap();
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(candidate)
        );
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            original.npcs[0].name
        );
    }

    #[tokio::test]
    async fn presenter_sidebar_v26_read_default_and_v27_atomic_checkpoint() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v26-presenter-sidebar.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = example().await;
        let mut initial = native_workspace::State::default();
        initial
            .apply(
                native_workspace::Action::SetSidebar {
                    open: false,
                    width: 299.5,
                },
                |_| true,
            )
            .unwrap();
        storage
            .save_with_state(&campaign, None, Some(&initial))
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version = 26", ())
            .await
            .unwrap();
        let saved = serde_json::to_value(storage.load().await.unwrap()).unwrap();
        let raw = serde_json::to_value(&initial).unwrap();
        assert!(raw.get("presenterSidebar").is_none());
        assert_eq!(
            storage.load_workspace(&campaign.id).await.unwrap(),
            Some(initial.clone())
        );
        assert_eq!(storage.version().await.unwrap(), 26);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let copy = temp.path().join("untouched-v26.campaign");
            let report = storage.copy_committed(&copy).await.unwrap();
            assert_eq!(report.database_version, 26);
            let copied = Storage::open(&copy, false).await.unwrap();
            assert_eq!(
                copied.load_workspace(&campaign.id).await.unwrap(),
                Some(initial.clone())
            );
            assert_eq!(copied.version().await.unwrap(), 26);
        }
        let mut changed = initial.clone();
        changed
            .apply(
                native_workspace::Action::SetPresenterSidebar {
                    open: false,
                    width: 340.75,
                },
                |_| true,
            )
            .unwrap();
        let document = serde_json::to_string(&changed).unwrap();
        // A malformed pre-v27 package must not masquerade new fields under an old version.
        storage
            .connection
            .execute(
                "UPDATE native_workspace_state SET state_json=?1 WHERE campaign_id=?2",
                params![document.clone(), campaign.id.clone()],
            )
            .await
            .unwrap();
        assert!(storage.load_workspace(&campaign.id).await.is_err());
        storage
            .connection
            .execute(
                "UPDATE native_workspace_state SET state_json=?1 WHERE campaign_id=?2",
                params![
                    serde_json::to_string(&initial).unwrap(),
                    campaign.id.clone()
                ],
            )
            .await
            .unwrap();
        storage.connection.execute("CREATE TRIGGER fail_sidebar BEFORE UPDATE ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END",()).await.unwrap();
        assert!(storage
            .save_workspace(&campaign.id, &changed)
            .await
            .is_err());
        assert_eq!(storage.version().await.unwrap(), 26);
        assert_eq!(
            storage.load_workspace(&campaign.id).await.unwrap(),
            Some(initial.clone())
        );
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            saved
        );
        storage
            .connection
            .execute("DROP TRIGGER fail_sidebar", ())
            .await
            .unwrap();
        storage
            .save_workspace(&campaign.id, &changed)
            .await
            .unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(
            storage.load_workspace(&campaign.id).await.unwrap(),
            Some(changed.clone())
        );
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            saved
        );
        drop(storage);
        let restored = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            restored.load_workspace(&campaign.id).await.unwrap(),
            Some(changed.clone())
        );
        assert_eq!(restored.version().await.unwrap(), 30);
        drop(restored);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.name = "Synthetic legacy edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_workspace(&campaign.id).await.unwrap(),
                Some(changed)
            );
            assert_eq!(storage.version().await.unwrap(), 30);
            assert_eq!(storage.load().await.unwrap().name, "Synthetic legacy edit");
        }
    }
    #[tokio::test]
    async fn invalid_native_workspace_row_rejects_open_without_replacing_working_session() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("workspace-invalid.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = example().await;
        storage.save(&original).await.unwrap();
        let mut bad = serde_json::to_value(native_workspace::State::default()).unwrap();
        bad["working"]["focusedPane"] = json!(999);
        storage
            .connection
            .execute(
                "INSERT INTO native_workspace_state(campaign_id,state_json) VALUES (?1,?2)",
                params![original.id.clone(), bad.to_string()],
            )
            .await
            .unwrap();
        assert!(storage.load_workspace(&original.id).await.is_err());
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let destination = temp.path().join("invalid-copy.campaign");
            assert!(storage.copy_committed(&destination).await.is_err());
            assert!(!destination.exists());
        }
        drop(storage);
        let mut session = Session::default();
        session
            .execute(
                "campaign.new",
                json!({"name":"Current campaign","expectedRevision":0}),
            )
            .await
            .unwrap();
        let before = session.inspect();
        let workspace_before = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        let error = session
            .execute(
                "campaign.open",
                json!({
                    "path":path,"expectedRevision":1,"discardChanges":true
                }),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, "storage");
        assert_eq!(session.inspect(), before);
        assert_eq!(
            session
                .execute("workspace.status", json!({}))
                .await
                .unwrap(),
            workspace_before
        );
    }

    #[tokio::test]
    async fn first_save_workspace_insert_failure_does_not_commit_campaign_records() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("workspace-first-save.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = example().await;
        let workspace = native_workspace::State::default();
        storage.connection.execute(
            "CREATE TRIGGER fail_workspace BEFORE INSERT ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture first save failure'); END",
            (),
        ).await.unwrap();
        assert!(storage
            .save_with_state(&original, None, Some(&workspace))
            .await
            .is_err());
        assert!(storage
            .rows("SELECT id FROM campaign", ())
            .await
            .unwrap()
            .is_empty());
        assert!(storage
            .rows("SELECT id FROM npc", ())
            .await
            .unwrap()
            .is_empty());
        assert!(storage
            .load_workspace(&original.id)
            .await
            .unwrap()
            .is_none());
        storage
            .connection
            .execute("DROP TRIGGER fail_workspace", ())
            .await
            .unwrap();
        storage
            .save_with_state(&original, None, Some(&workspace))
            .await
            .unwrap();
        assert_eq!(storage.load().await.unwrap().id, original.id);
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(workspace)
        );
    }

    #[tokio::test]
    async fn legacy_dockview_import_is_lazy_and_native_checkpoint_preserves_original_row() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("workspace-v10.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut original = example().await;
        let legacy = json!({
            "layout":{
                "grid":{"width":800,"height":600,"orientation":"HORIZONTAL","root":{
                    "type":"leaf","data":{"id":"outer","views":["work"],"activeView":"work"}
                }},
                "panels":{"work":{"id":"work","contentComponent":"workspace","title":"Legacy Prep"}},
                "activeGroup":"outer"
            },
            "panels":{"work":{
                "grid":{"width":800,"height":600,"orientation":"HORIZONTAL","root":{
                    "type":"leaf","data":{"id":"inner","views":["npc"],"activeView":"npc"}
                }},
                "panels":{"npc":{"id":"npc","contentComponent":"character","params":{
                    "name":original.npcs[0].id,"scrollTop":97
                }}},
                "activeGroup":"inner"
            }},
            "nextId":2,"sidebarWidth":192,"collapsed":false,
            "history":{"entries":[{
                "kind":"character","workspaceId":"work","characterId":original.npcs[0].id,"section":"Characters"
            }],"index":0}
        });
        original.workspace = Some(serde_json::from_value(legacy).unwrap());
        storage.save(&original).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE native_workspace_state", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=10", ())
            .await
            .unwrap();
        let row = storage
            .rows(
                "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
                (),
            )
            .await
            .unwrap();
        let mut raw_document: Value = decode(&row[0], 0).unwrap();
        raw_document["history"]["entries"][0]["legacyExtra"] = json!({"rendererOnly":"preserve"});
        let raw_legacy = raw_document.to_string();
        let extra_raw = json!({"otherRendererState":true}).to_string();
        storage
            .connection
            .execute(
                "UPDATE workspace_state SET value_json=?1 WHERE state_key='workspace'",
                [raw_legacy.clone()],
            )
            .await
            .unwrap();
        storage
            .connection
            .execute(
                "INSERT INTO workspace_state(state_key,value_json) VALUES ('legacyExtra',?1)",
                [extra_raw.clone()],
            )
            .await
            .unwrap();
        drop(storage);

        // Opening imports the old view for inspection without changing schema
        // or writing a native checkpoint.
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let status = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        assert_eq!(status["persisted"], false);
        assert_eq!(status["state"]["layouts"][0]["name"], "Legacy Prep");
        assert_eq!(
            status["state"]["working"]["tree"]["tabs"][0]["destination"],
            json!({
                "kind":"record","recordKind":"npc","recordId":original.npcs[0].id
            })
        );
        assert_eq!(
            status["state"]["working"]["tree"]["tabs"][0]["position"]["scrollY"],
            97.0
        );
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 10);
        assert!(!storage
            .table_exists("native_workspace_state")
            .await
            .unwrap());
        drop(storage);

        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let status = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        let changed = session.execute("workspace.apply", json!({
            "campaignId":original.id,
            "expectedWorkspaceRevision":status["workspaceRevision"],
            "action":{"kind":"setPosition","tabId":status["state"]["working"]["tree"]["tabs"][0]["id"],
                "position":{"scrollY":123}}
        })).await.unwrap();
        assert_eq!(changed["persisted"], true);
        assert_eq!(session.inspect(), opened);
        session
            .execute(
                "npc.update",
                json!({
                    "npcId":original.npcs[0].id,"name":"Native authoring edit","expectedRevision":1
                }),
            )
            .await
            .unwrap();
        session
            .execute("campaign.save", json!({"expectedRevision":2}))
            .await
            .unwrap();
        assert_eq!(
            session
                .execute("workspace.status", json!({}))
                .await
                .unwrap(),
            changed
        );
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        let row = storage
            .rows(
                "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
                (),
            )
            .await
            .unwrap();
        assert_eq!(row[0].get::<String>(0).unwrap(), raw_legacy);
        let extra = storage
            .rows(
                "SELECT value_json FROM workspace_state WHERE state_key='legacyExtra'",
                (),
            )
            .await
            .unwrap();
        assert_eq!(extra[0].get::<String>(0).unwrap(), extra_raw);
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            "Native authoring edit"
        );
        let native = storage.load_workspace(&original.id).await.unwrap().unwrap();
        assert_eq!(serde_json::to_value(&native).unwrap(), changed["state"]);
        drop(storage);

        #[cfg(feature = "legacy-sqlite")]
        {
            let mut campaign = CampaignRepository::load(&path).unwrap();
            campaign.name = "Legacy adapter edit".into();
            CampaignRepository::save(&path, campaign).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_workspace(&original.id).await.unwrap(),
                Some(native)
            );
            assert_eq!(
                serde_json::to_value(storage.load().await.unwrap().workspace).unwrap(),
                serde_json::to_value(serde_json::from_str::<Workspace>(&raw_legacy).unwrap())
                    .unwrap()
            );
        }
    }

    #[cfg(feature = "legacy-sqlite")]
    #[tokio::test]
    async fn historical_checkpoint_migrates_and_survives_legacy_adapter_save() {
        use std::time::Instant;

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("checkpoint-legacy.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut original = example().await;
        original.npcs[0].presentation.portrait = Some(NpcImage {
            kind: "img".into(),
            url: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=".into(),
        });
        storage.save(&original).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE presentation_checkpoint", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("DROP TABLE native_workspace_state", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=9", ())
            .await
            .unwrap();
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            presenter::Checkpoint::default()
        );
        let now = Instant::now();
        let selected = presenter::Presenter::default()
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Npc {
                    npc_id: original.npcs[0].id.clone(),
                }),
                &original,
                &path,
                now,
            )
            .unwrap();
        storage
            .save_checkpoint(&original.id, selected.checkpoint())
            .await
            .unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);

        // The reference adapter can read/write campaign records without
        // knowing presentation runtime state; it must preserve the table.
        let mut legacy = CampaignRepository::load(&path).unwrap();
        legacy.npcs[0].presentation.portrait = None;
        legacy.npcs[0].name = "Legacy edit".into();
        CampaignRepository::save(&path, legacy).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(storage.load().await.unwrap().npcs[0].name, "Legacy edit");
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            *selected.checkpoint()
        );
    }

    #[tokio::test]
    async fn failed_write_rolls_back_and_next_save_can_succeed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rollback.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = example().await;
        storage.save(&original).await.unwrap();
        // Fail late, after the campaign and NPC rows have already been written.
        storage.connection.execute(
            "CREATE TRIGGER fail_notes BEFORE INSERT ON npc_notes BEGIN SELECT RAISE(ABORT, 'fixture failure'); END",
            (),
        ).await.unwrap();
        let mut changed = original.clone();
        changed.name = "Must roll back".into();
        changed.npcs[0].name = "Must also roll back".into();
        assert!(storage.save(&changed).await.is_err());
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        storage
            .connection
            .execute("DROP TRIGGER fail_notes", ())
            .await
            .unwrap();
        storage.save(&changed).await.unwrap();
        assert_eq!(storage.load().await.unwrap().name, changed.name);
    }

    #[tokio::test]
    async fn unknown_versions_and_existing_destinations_are_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("future.campaign");
        let storage = Storage::open(&path, true).await.unwrap();
        storage
            .connection
            .execute("PRAGMA user_version = 999", ())
            .await
            .unwrap();
        drop(storage);
        assert!(Storage::open(&path, false)
            .await
            .err()
            .unwrap()
            .contains("999"));
        assert!(Storage::open(&path, true).await.is_err());
    }

    #[tokio::test]
    async fn constraints_and_missing_assets_are_checked() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("constraints.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        assert!(storage.connection.execute(
            "INSERT INTO npc (id,campaign_id,name,sort_order) VALUES ('orphan','missing','Orphan',0)", ()
        ).await.is_err(), "foreign keys must actually be enforced");
        let mut campaign = example().await;
        campaign.npcs[0].notes = vec![
            json!({"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}]}),
        ];
        storage.save(&campaign).await.unwrap();
        assert_eq!(
            storage.load().await.unwrap().npcs[0].notes,
            campaign.npcs[0].notes
        );
        let asset = fs::read_dir(path.join("assets"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        fs::write(&asset, b"corrupt").unwrap();
        assert!(storage
            .load()
            .await
            .err()
            .unwrap()
            .contains("hash mismatch"));
        fs::remove_file(asset).unwrap();
        assert!(storage
            .load()
            .await
            .err()
            .unwrap()
            .contains("Missing or unreadable"));
    }

    fn session_campaign() -> Campaign {
        let mut value = serde_json::to_value(version_seven_campaign()).unwrap();
        value["sessions"] = json!([{
            "id": "session-1", "title": "The Low Tide", "number": 8,
            "date": "2026-11-14", "previous": false,
            "whereLeftOff": [{"type":"p","children":[{"text":"The party reached the harbor."}]}],
            "prep": [{"type":"p","children":[{"text":"Meet Niya beneath the bell tower."}]}],
            "happened": [{"type":"p","children":[{"text":"The party chose the tunnel."}]}],
            "summary": [{"type":"p","children":[{"text":"A lantern waits below the seawall."}]},
                {"type":"img","url":"data:image/png;base64,c2Vzc2lvbg==","children":[{"text":""}]}],
            "beats": [
                {"id":"beat-1","title":"Meet Niya","notes":[{"type":"p","children":[{"text":"She has a tide chart."}]}],"status":"planned"},
                {"id":"beat-2","title":"Follow the lantern","notes":[{"type":"p","children":[{"text":"The tunnel is one route."}]}],"status":"happened"}
            ],
            "links": [
                {"kind":"npc","targetId":"missing-npc","label":"Witness"},
                {"kind":"location","targetId":"missing-place","label":"Last seen"}
            ]
        }]);
        serde_json::from_value(value).unwrap()
    }

    fn version_seven_campaign() -> Campaign {
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1, "id": "v7-campaign",
            "name": "Version seven", "createdAt": "2026-11-07", "updatedAt": "2026-11-07",
            "section": null, "sidebar": {"width": 256, "open": true},
            "npcs": [], "locations": [], "factions": [], "maps": [],
            "threads": [{"id": "thread-1", "title": "A missing shipment", "status": "active",
                "playerReminder": "A crate vanished.", "origin": "A dock rumor", "sourceLabel": "Rumor",
                "currentSituation": [{"type": "p", "children": [{"text": "The crew is missing."}]},
                    {"type": "img", "url": "data:image/png;base64,dGhyZWFk", "children": [{"text": ""}]}],
                "gmPossibilities": [{"type": "p", "children": [{"text": "A guild negotiator arrives."}]}],
                "people": [], "locations": [], "factions": []}],
            "inventory": {"gold": 12, "entries": [{"id": "rope", "name": "Rope", "kind": "item", "quantity": 2, "note": ""}]},
            "items": [{"id": "item-1", "name": "Compass", "image": {"type": "img", "url": "data:image/png;base64,aXRlbQ=="},
                "description": "Points north", "gmNotes": "Private", "values": {}}],
            "itemFields": [{"id": "tier", "label": "Tier", "kind": "choice",
                "options": [{"id": "c", "label": "C"}, {"id": "b", "label": "B"}]}],
            "workspace": null
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn version_seven_threads_items_and_assets_round_trip_through_turso() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v7.campaign");
        let original = version_seven_campaign();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        // The item/thread image bytes are installed as hashed assets.
        assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 2);
        let stored: String = {
            let mut rows = storage
                .connection
                .query("SELECT items_json FROM item_catalog", ())
                .await
                .unwrap();
            rows.next().await.unwrap().unwrap().get(0).unwrap()
        };
        assert!(stored.contains("assets/"));
        assert!(!stored.contains("data:image"));
        let loaded = storage.load().await.unwrap();
        assert_eq!(loaded.threads.len(), 1);
        assert_eq!(loaded.threads[0].title, "A missing shipment");
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(
            serde_json::to_value(&loaded.items).unwrap(),
            serde_json::to_value(&original.items).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&loaded.item_fields).unwrap(),
            serde_json::to_value(&original.item_fields).unwrap()
        );
        assert_eq!(loaded.inventory.gold, 12);
        drop(storage);
        let moved = temp.path().join("moved.campaign");
        fs::rename(&path, &moved).unwrap();
        let mut reopened = Storage::open(&moved, false).await.unwrap();
        let loaded = reopened.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        // Saving a loaded package keeps the v7 catalog and threads.
        reopened.save(&loaded).await.unwrap();
        assert_eq!(
            serde_json::to_value(&reopened.load().await.unwrap().items).unwrap(),
            serde_json::to_value(&original.items).unwrap()
        );
    }

    #[tokio::test]
    async fn session_places_v12_default_upgrade_and_legacy_snapshot_retention() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("old-places.campaign");
        let original = session_campaign();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        // An actual historical row omitted both additive fields.
        let row = storage
            .rows("SELECT record_json FROM session_record", ())
            .await
            .unwrap();
        let mut document: Value = decode(&row[0], 0).unwrap();
        document.as_object_mut().unwrap().remove("visits");
        for beat in document["beats"].as_array_mut().unwrap() {
            beat.as_object_mut().unwrap().remove("place");
        }
        storage
            .connection
            .execute(
                "UPDATE session_record SET record_json=?1",
                params![document.to_string()],
            )
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=12", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 12);
        let mut loaded = storage.load().await.unwrap();
        assert!(loaded.sessions[0].visits.is_empty());
        assert!(loaded.sessions[0]
            .beats
            .iter()
            .all(|beat| beat.place.is_none()));
        // Historic unavailable references are deliberately valid storage.
        loaded.sessions[0].beats[0].place = Some(session_places::SessionPlaceRef::Pin {
            map_id: "old-map".into(),
            pin_id: "old-pin".into(),
        });
        loaded.sessions[0]
            .visits
            .push(session_places::SessionVisit {
                id: "visit-1".into(),
                location_id: "historic-location".into(),
                pin: None,
                note: "Private visit".into(),
            });
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let original = CampaignRepository::load(&path).unwrap();
            let mut legacy = original.clone();
            legacy.sessions[0].beats.clear();
            legacy.sessions[0].visits.clear();
            legacy.sessions[0].title = "Stale title".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let mut legacy = CampaignRepository::load(&path).unwrap();
            assert_eq!(
                serde_json::to_value(&legacy.sessions).unwrap(),
                serde_json::to_value(&original.sessions).unwrap()
            );
            legacy.sessions.clear();
            CampaignRepository::save(&path, legacy).unwrap();
            let retained = CampaignRepository::load(&path).unwrap();
            assert_eq!(
                serde_json::to_value(&retained.sessions).unwrap(),
                serde_json::to_value(&original.sessions).unwrap()
            );
            let new_path = temp.path().join("unsafe-copy.campaign");
            assert!(CampaignRepository::save(&new_path, original)
                .unwrap_err()
                .contains("campaign.saveCopy"));
            assert!(!new_path.exists());
        }
        let storage = Storage::open(&path, false).await.unwrap();
        let reopened = storage.load().await.unwrap();
        assert_eq!(reopened.sessions[0].visits, loaded.sessions[0].visits);
        assert_eq!(
            reopened.sessions[0].beats[0].place,
            loaded.sessions[0].beats[0].place
        );
        assert_eq!(reopened.sessions[0].title, loaded.sessions[0].title);
    }

    #[tokio::test]
    async fn sessions_round_trip_and_v7_upgrade_adds_empty_session_table() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sessions.campaign");
        let original = session_campaign();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        // Thread, item, and session summary images.
        assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 3);
        let loaded = storage.load().await.unwrap();
        assert_eq!(loaded.sessions.len(), 1);
        assert_eq!(loaded.sessions[0].title, "The Low Tide");
        assert_eq!(loaded.sessions[0].beats.len(), 2);
        assert_eq!(loaded.sessions[0].beats[1].status, "happened");
        assert_eq!(loaded.sessions[0].links[1].target_id, "missing-place");
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        drop(storage);

        let moved = temp.path().join("moved-sessions.campaign");
        fs::rename(&path, &moved).unwrap();
        let mut storage = Storage::open(&moved, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);

        // A v7 package has no session table and loads with an empty collection.
        let v7_path = temp.path().join("v7-no-sessions.campaign");
        let mut v7 = Storage::open(&v7_path, true).await.unwrap();
        v7.save(&version_seven_campaign()).await.unwrap();
        v7.connection
            .execute("DROP TABLE session_record", ())
            .await
            .unwrap();
        v7.connection
            .execute("PRAGMA user_version=7", ())
            .await
            .unwrap();
        drop(v7);
        let mut v7 = Storage::open(&v7_path, false).await.unwrap();
        assert!(v7.load().await.unwrap().sessions.is_empty());
        v7.save(&version_seven_campaign()).await.unwrap();
        assert_eq!(v7.version().await.unwrap(), 30);
        assert!(v7.table_exists("session_record").await.unwrap());
    }

    #[tokio::test]
    async fn version_six_loads_without_items_and_upgrades_on_save() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v6.campaign");
        let original = version_seven_campaign();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE item_catalog", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("DROP TABLE session_record", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=6", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        assert!(loaded.items.is_empty() && loaded.item_fields.is_empty());
        assert!(loaded.sessions.is_empty());
        assert_eq!(loaded.threads.len(), 1);
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert!(storage.table_exists("item_catalog").await.unwrap());
        assert!(storage.table_exists("session_record").await.unwrap());
    }

    #[tokio::test]
    async fn version_five_loads_without_threads_and_upgrades_on_save() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v5.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&version_seven_campaign()).await.unwrap();
        for sql in [
            "DROP TABLE story_thread",
            "DROP TABLE item_catalog",
            "DROP TABLE session_record",
            "PRAGMA user_version=5",
        ] {
            storage.connection.execute(sql, ()).await.unwrap();
        }
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        assert!(loaded.threads.is_empty());
        assert!(loaded.items.is_empty());
        assert!(loaded.sessions.is_empty());
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
    }

    #[cfg(feature = "legacy-sqlite")]
    #[tokio::test]
    async fn legacy_sqlite_and_turso_round_trip_same_package() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("compatibility.campaign");
        let original = example().await;
        CampaignRepository::save(&path, original.clone()).unwrap();
        let mut storage = Storage::open(&path, false).await.unwrap();
        let mut loaded = storage.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        // Legacy and headless adapters honor the same package lock.
        assert!(CampaignRepository::save(&path, original).is_err());
        loaded.npcs[0].name = "Written by Turso".into();
        storage.save(&loaded).await.unwrap();
        drop(storage);
        let legacy = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            serde_json::to_value(loaded).unwrap()
        );
    }

    #[cfg(feature = "legacy-sqlite")]
    #[tokio::test]
    async fn legacy_sqlite_v7_threads_items_and_workspace_round_trip_through_turso() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v7-compatibility.campaign");
        let original = version_seven_campaign();
        CampaignRepository::save(&path, original.clone()).unwrap();
        let mut storage = Storage::open(&path, false).await.unwrap();
        let mut loaded = storage.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        loaded.threads[0].status = "resolved".into();
        storage.save(&loaded).await.unwrap();
        drop(storage);
        let legacy = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&legacy).unwrap(),
            serde_json::to_value(&loaded).unwrap()
        );
    }
}

#[cfg(all(test, feature = "legacy-sqlite"))]
mod compatibility_fixture {
    use super::*;
    use serde_json::json;

    fn complex_campaign() -> Campaign {
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1, "id": "complex-campaign",
            "name": "The Lanterns of Greyhaven", "createdAt": "2026-10-01T00:00:00Z",
            "updatedAt": "2026-10-02T00:00:00Z", "section": "Characters",
            "sidebar": {"width": 256, "open": true},
            "workspace": {
                "layout": {
                    "grid": {"root": {"type": "branch", "data": []}, "height": 600,
                        "width": 800, "orientation": "HORIZONTAL"},
                    "panels": {}
                },
                "panels": {}, "nextId": 1, "sidebarWidth": 192, "collapsed": false,
                "history": {"entries": [{"kind": "settings"}], "index": 0}
            },
            "statblockFieldSet": {"id": "dnd-5.5e", "version": 1},
            "npcs": [{
                "id": "npc-1", "name": "Carlos Tree",
                "notes": [
                    {"type": "p", "children": [{"text": "Private ", "bold": true},
                        {"text": "notes", "italic": true}]},
                    {"type": "img", "url": "data:image/png;base64,bm90ZS1pbWFnZQ==",
                        "caption": [{"text": "Forest trail"}], "children": [{"text": ""}]},
                    {"type": "custom-block", "value": {"keep": true},
                        "children": [{"text": "Unknown node"}]}
                ],
                "presentation": {
                    "banner": {"type": "img", "url": "data:image/png;base64,YmFubmVy"},
                    "portrait": {"type": "img", "url": "data:image/jpeg;base64,cG9ydHJhaXQ="},
                    "playerDescription": "A patient scout.",
                    "relationships": [{"targetId": "npc-2", "label": "Ally"}],
                    "locations": [{"targetId": "loc-2", "label": "Home"}],
                    "factions": [{"targetId": "faction-1", "label": "Member"}],
                    "gmReference": {
                        "background": "A traveler.", "wants": "Safety", "ideals": "Truth",
                        "bond": "The village", "flaw": "Distrustful", "secrets": "Knows the pass",
                        "reaction": "Withdraws", "personality": "Patient",
                        "mannerisms": "Studies tracks", "notableActions": "Leaves markers",
                        "voice": "Soft", "allies": "Rangers", "enemies": "Bandits", "other": ""
                    },
                    "statblock": {
                        "fieldSetId": "dnd-5.5e", "fieldSetVersion": 1,
                        "tokenImage": {"type": "img", "url": "data:image/webp;base64,dG9rZW4="},
                        "data": {"armorClass": 15,
                            "actions": [{"name": "Track", "description": "Follow a trail."}]}
                    }
                }
            }, {
                "id": "npc-2", "name": "Guide",
                "notes": [{"type": "p", "children": [{"text": ""}]}]
            }],
            "locations": [{
                "id": "loc-1", "name": "Northern Reach", "image": null,
                "publicDescription": "A rugged region.", "gmNotes": "Old prep.",
                "parentId": null, "locationType": "Region", "tags": ["Forest"],
                "partyKnowledge": "known", "banner": null,
                "gmReference": {"atmosphere": "", "background": "", "currentSituation": "",
                    "secrets": ""},
                "associatedNpcs": [], "associatedFactions": []
            }, {
                "id": "loc-2", "name": "Greyhaven",
                "image": {"type": "img", "url": "data:image/png;base64,bG9jYXRpb24="},
                "banner": {"type": "img", "url": "data:image/png;base64,bG9jLWJhbm5lcg=="},
                "publicDescription": "A harbor city.", "gmNotes": "A drowned shrine.",
                "parentId": "loc-1", "locationType": "City", "tags": ["Harbor"],
                "partyKnowledge": "visited",
                "gmReference": {"atmosphere": "Salt", "background": "Old harbor",
                    "currentSituation": "A festival", "secrets": "A drowned shrine"},
                "associatedNpcs": [{"targetId": "npc-1", "label": "Resident"}],
                "associatedFactions": [{"targetId": "faction-1", "label": "Patrols"}]
            }],
            "factions": [{
                "id": "faction-1", "name": "Harbor Wardens",
                "image": {"type": "img", "url": "data:image/png;base64,ZmFjdGlvbg=="},
                "description": "Protectors.", "gmNotes": "A private suspicion."
            }],
            "maps": [{
                "id": "map-1", "name": "City map", "kind": "City",
                "image": {"type": "img", "url": "data:image/png;base64,bWFwLW9uZQ=="},
                "width": 1400, "height": 900, "locationIds": ["loc-2"],
                "pins": [{"id": "pin-1", "x": 0.5, "y": 0.5, "locationId": "loc-2",
                    "label": "Harbor", "destinationMapId": "map-2"}],
                "party": {"x": 0.2, "y": 0.8}
            }, {
                "id": "map-2", "name": "Inn map", "kind": "Building",
                "image": {"type": "img", "url": "data:image/png;base64,bWFwLXR3bw=="},
                "width": 800, "height": 600, "locationIds": ["loc-2"],
                "pins": [], "party": null
            }],
            "threads": [{
                "id": "thread-1", "title": "The Missing Morrow", "status": "active",
                "playerReminder": "The Morrow vanished.", "origin": "A guild request.",
                "sourceLabel": "Rumor",
                "currentSituation": [
                    {"type": "p", "children": [{"text": "The ledger points to the harbor."}]},
                    {"type": "img", "url": "data:image/png;base64,dGhyZWFk",
                        "caption": [{"text": "A clue"}], "children": [{"text": ""}]}
                ],
                "gmPossibilities": [{"type": "p", "children": [{"text": "A negotiator arrives."}]}],
                "people": [{"targetId": "npc-1", "label": "Witness"}],
                "locations": [{"targetId": "loc-2", "label": "Last seen"}],
                "factions": [{"targetId": "faction-1", "label": "Involved"}]
            }],
            "sessions": [{
                "id": "session-1", "title": "The Low Tide", "number": 8,
                "date": "2026-11-14", "previous": false,
                "whereLeftOff": [{"type": "p", "children": [{"text": "The party reached the harbor."}]}],
                "prep": [{"type": "p", "children": [{"text": "Meet Niya beneath the bell tower."}]}],
                "happened": [{"type": "p", "children": [{"text": "The party chose the tunnel."}]}],
                "summary": [{"type": "p", "children": [{"text": "A lantern waits below the seawall."}]},
                    {"type": "img", "url": "data:image/png;base64,c2Vzc2lvbg==", "children": [{"text": ""}]}],
                "beats": [
                    {"id": "beat-1", "title": "Meet Niya",
                        "notes": [{"type": "p", "children": [{"text": "She has a tide chart."}]}],
                        "status": "planned"},
                    {"id": "beat-2", "title": "Follow the lantern",
                        "notes": [{"type": "p", "children": [{"text": "The tunnel is one route."}]}],
                        "status": "happened"}
                ],
                "links": [{"kind": "npc", "targetId": "npc-1", "label": "Witness"}]
            }],
            "inventory": {"gold": 248, "entries": [
                {"id": "rope", "name": "Rope", "kind": "item", "quantity": 2, "note": "50 feet"},
                {"id": "ore", "name": "Iron ore", "kind": "material", "quantity": 8, "note": ""}
            ]},
            "items": [{
                "id": "item-1", "name": "Tideglass Compass",
                "image": {"type": "img", "url": "data:image/png;base64,aXRlbQ=="},
                "description": "Points toward salt water.", "gmNotes": "A keeper's relic.",
                "values": {"tier": "c", "weight": 0.5, "attune": true,
                    "inscription": "To the harbor"}
            }],
            "itemFields": [
                {"id": "tier", "label": "Tier", "kind": "choice",
                    "options": [{"id": "c", "label": "C"}, {"id": "b", "label": "B"}]},
                {"id": "weight", "label": "Weight", "kind": "number", "options": []},
                {"id": "attune", "label": "Attunement", "kind": "checkbox", "options": []},
                {"id": "inscription", "label": "Inscription", "kind": "text", "options": []}
            ]
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn persisted_player_map_requires_valid_raster_and_matching_dimensions() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("map-checkpoint.campaign");
        let mut original = complex_campaign();
        original.maps[0].width = 4;
        original.maps[0].height = 4;
        original.maps[0].image.url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==".into();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        let selected = presenter::Presenter::default()
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Map {
                    map_id: original.maps[0].id.clone(),
                }),
                &original,
                &path,
                std::time::Instant::now(),
            )
            .unwrap();
        storage
            .save_checkpoint(&original.id, selected.checkpoint())
            .await
            .unwrap();
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            *selected.checkpoint()
        );
        let rows = storage
            .rows("SELECT checkpoint_json FROM presentation_checkpoint", ())
            .await
            .unwrap();
        let valid: Value = decode(&rows[0], 0).unwrap();
        let mut wrong_dimensions = valid.clone();
        for side in ["live", "next"] {
            wrong_dimensions[side]["frame"]["width"] = json!(3);
        }
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![wrong_dimensions.to_string(), original.id.clone()],
            )
            .await
            .unwrap();
        assert!(storage.load_checkpoint(&original.id).await.is_err());
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let copy = temp.path().join("invalid-map-copy.campaign");
            assert!(storage.copy_committed(&copy).await.is_err());
            assert!(!copy.exists());
        }
        // Typed shape and a verified content-addressed asset are not enough:
        // a truncated WebP with a matching asset hash must not be published.
        let mut invalid_image =
            json!({"type":"img","url":"data:image/webp;base64,UklGRgQAAABXRUJQ"});
        transform_images(&mut invalid_image, &path, true).unwrap();
        let mut wrong_raster = valid.clone();
        for side in ["live", "next"] {
            wrong_raster[side]["frame"]["image"] = invalid_image.clone();
        }
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![wrong_raster.to_string(), original.id.clone()],
            )
            .await
            .unwrap();
        assert!(storage.load_checkpoint(&original.id).await.is_err());
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![valid.to_string(), original.id.clone()],
            )
            .await
            .unwrap();
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            *selected.checkpoint()
        );
    }

    #[tokio::test]
    async fn legacy_record_removal_invalidates_historical_player_maps_atomically() {
        for deleted_kind in ["map", "item", "npc"] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("legacy-lifecycle.campaign");
            let mut original = complex_campaign();
            let map = &mut original.maps[0];
            map.width = 4;
            map.height = 4;
            map.image.url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==".into();
            let reveal: map_visibility::FogRect =
                serde_json::from_value(json!({"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}))
                    .unwrap();
            map.visibility
                .fog
                .paint(map_visibility::FogMode::Reveal, &[reveal])
                .unwrap();
            let target = if deleted_kind == "npc" {
                map.tokens.push(MapToken {
                    id: "native-token".into(),
                    source_kind: "npc".into(),
                    source_id: "npc-1".into(),
                    x: 0.5,
                    y: 0.5,
                    anchor: "center".into(),
                    footprint: 1,
                });
                json!({"kind":"token","tokenId":"native-token"})
            } else {
                json!({"kind":"pin","pinId":"pin-1"})
            };
            map.visibility
                .set_marker(
                    &serde_json::from_value(target).unwrap(),
                    true,
                    Some("Former entrance".into()),
                    &map.pins,
                    &map.tokens,
                    map.party.as_ref(),
                )
                .unwrap();
            let mut storage = Storage::open(&path, true).await.unwrap();
            storage.save(&original).await.unwrap();
            let now = std::time::Instant::now();
            let mut selected = presenter::Presenter::default()
                .transition(
                    presenter::Action::Stage,
                    Some(presenter::Selection::Map {
                        map_id: "map-1".into(),
                    }),
                    &original,
                    &path,
                    now,
                )
                .unwrap();
            if deleted_kind == "item" {
                selected = selected
                    .transition(presenter::Action::Play, None, &original, &path, now)
                    .unwrap()
                    .transition(presenter::Action::Pause, None, &original, &path, now)
                    .unwrap()
                    .transition(presenter::Action::Stop, None, &original, &path, now)
                    .unwrap();
            }
            assert_eq!(
                selected.status(now)["live"]["markers"][0]["label"],
                "Former entrance"
            );
            storage
                .save_checkpoint(&original.id, selected.checkpoint())
                .await
                .unwrap();
            drop(storage);

            // Old snapshots with ordinary edits must retain the exact
            // checkpoint. In the item case the held marker predates even the
            // current map: deletion detection must not inspect only current
            // placement links or collection length.
            let mut ordinary = CampaignRepository::load(&path).unwrap();
            ordinary.locations[0].name = "Renamed region".into();
            if deleted_kind == "item" {
                ordinary.maps[0].pins.clear();
            }
            CampaignRepository::save(&path, ordinary).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_checkpoint(&original.id).await.unwrap(),
                *selected.checkpoint()
            );
            drop(storage);

            let mut removed = CampaignRepository::load(&path).unwrap();
            if deleted_kind == "map" {
                removed.maps.retain(|map| map.id != "map-2");
                removed.maps[0].pins[0].destination_map_id = None;
            } else if deleted_kind == "npc" {
                removed.npcs.retain(|npc| npc.id != "npc-1");
            } else {
                // Replacing one identity with another must count as deletion
                // despite unchanged list length.
                removed.items[0].id = "new-item".into();
            }

            let connection = rusqlite::Connection::open(path.join("campaign.sqlite")).unwrap();
            connection
                .execute_batch(
                    "CREATE TRIGGER fail_legacy_checkpoint BEFORE UPDATE ON presentation_checkpoint
                 BEGIN SELECT RAISE(ABORT, 'legacy checkpoint rejected'); END;",
                )
                .unwrap();
            drop(connection);
            assert!(CampaignRepository::save(&path, removed.clone())
                .unwrap_err()
                .contains("legacy checkpoint rejected"));
            let intact = CampaignRepository::load(&path).unwrap();
            assert!(intact.maps.iter().any(|map| map.id == "map-2"));
            assert_eq!(intact.items[0].id, "item-1");
            assert!(intact.npcs.iter().any(|npc| npc.id == "npc-1"));
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_checkpoint(&original.id).await.unwrap(),
                *selected.checkpoint()
            );
            drop(storage);

            let connection = rusqlite::Connection::open(path.join("campaign.sqlite")).unwrap();
            connection
                .execute_batch("DROP TRIGGER fail_legacy_checkpoint")
                .unwrap();
            drop(connection);
            CampaignRepository::save(&path, removed).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            let committed = storage.load().await.unwrap();
            if deleted_kind == "map" {
                assert!(!committed.maps.iter().any(|map| map.id == "map-2"));
            } else if deleted_kind == "npc" {
                assert!(!committed.npcs.iter().any(|npc| npc.id == "npc-1"));
                assert_eq!(
                    committed.maps[0].tokens[0].source_id, "npc-1",
                    "legacy preservation retains the GM-only orphan placement"
                );
            } else {
                assert_eq!(committed.items[0].id, "new-item");
            }
            let checkpoint = storage.load_checkpoint(&original.id).await.unwrap();
            let document = serde_json::to_value(&checkpoint).unwrap();
            assert_eq!(document["live"]["lifecycleInvalidated"], true);
            assert_eq!(document["next"]["lifecycleInvalidated"], true);
            assert_eq!(
                document["live"]["frame"]["markers"][0]["label"],
                "Former entrance"
            );
            let mut reopened = presenter::Presenter::default();
            reopened.restore(checkpoint);
            let playing = reopened
                .transition(presenter::Action::Play, None, &committed, &path, now)
                .unwrap();
            assert_eq!(playing.live()["markers"], json!([]));
            assert!(!playing.live().to_string().contains("Former entrance"));
            assert!(!playing.live().to_string().contains("lifecycleInvalidated"));
        }
    }

    #[tokio::test]
    async fn legacy_map_autosaves_preserve_native_visibility_tokens_and_geometry() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("legacy-visibility.campaign");
        let mut original = complex_campaign();
        let map = &mut original.maps[0];
        map.tokens.push(MapToken {
            id: "native-token".into(),
            source_kind: "npc".into(),
            source_id: "npc-1".into(),
            x: 0.25,
            y: 0.5,
            anchor: "center".into(),
            footprint: 1,
        });
        map.grid.mode = "square".into();
        map.grid.visible = true;
        map.calibration = Some(MapCalibration {
            units: "feet".into(),
            pixels_per_unit: 5.0,
        });
        map.snap = true;
        let rect: map_visibility::FogRect =
            serde_json::from_value(json!({"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}))
                .unwrap();
        map.visibility
            .fog
            .paint(map_visibility::FogMode::Reveal, &[rect])
            .unwrap();
        for target in [
            json!({"kind":"pin","pinId":"pin-1"}),
            json!({"kind":"token","tokenId":"native-token"}),
            json!({"kind":"party"}),
        ] {
            map.visibility
                .set_marker(
                    &serde_json::from_value(target).unwrap(),
                    true,
                    None,
                    &map.pins,
                    &map.tokens,
                    map.party.as_ref(),
                )
                .unwrap();
        }
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        drop(storage);

        let mut legacy = CampaignRepository::load(&path).unwrap();
        // Existing React state can echo stale native visibility after relink,
        // and missing native fields deserialize to defaults.
        legacy.maps[0].pins[0].destination_map_id = None;
        legacy.maps[0].tokens.clear();
        legacy.maps[0].grid = MapGrid::default();
        legacy.maps[0].calibration = None;
        legacy.maps[0].snap = false;
        CampaignRepository::save(&path, legacy.clone()).unwrap();
        CampaignRepository::save(&path, legacy.clone()).unwrap();
        let persisted = CampaignRepository::load(&path).unwrap();
        assert_eq!(persisted.maps[0].pins[0].destination_map_id, None);
        let visibility = serde_json::to_value(&persisted.maps[0].visibility).unwrap();
        assert_eq!(visibility["pins"], json!({})); // Relink resets old exposure.
        assert_eq!(visibility["tokens"]["native-token"]["visible"], true);
        assert_eq!(visibility["partyVisible"], true);
        assert_eq!(persisted.maps[0].tokens, original.maps[0].tokens);
        assert_eq!(persisted.maps[0].grid.mode, "square");
        assert_eq!(persisted.maps[0].calibration, original.maps[0].calibration);
        assert!(persisted.maps[0].snap);
        // Neither a stale nonempty token echo nor omitted visibility wins.
        legacy.maps[0].tokens = original.maps[0].tokens.clone();
        legacy.maps[0].tokens[0].x = 0.9;
        legacy.maps[0].visibility = map_visibility::MapVisibility::default();
        CampaignRepository::save(&path, legacy.clone()).unwrap();
        let retained = CampaignRepository::load(&path).unwrap();
        assert_eq!(retained.maps[0].visibility, persisted.maps[0].visibility);
        assert_eq!(retained.maps[0].tokens, original.maps[0].tokens);
        legacy.maps[0].width += 1;
        assert!(CampaignRepository::save(&path, legacy)
            .unwrap_err()
            .contains("Reset map visibility"));
        let intact = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&intact).unwrap(),
            serde_json::to_value(&retained).unwrap()
        );
        let new_path = temp.path().join("unsafe-save-as.campaign");
        assert!(CampaignRepository::save(&new_path, retained)
            .unwrap_err()
            .contains("campaign.saveCopy"));
        assert!(!new_path.exists());
    }

    #[tokio::test]
    async fn complex_legacy_package_round_trips_through_turso_after_moving() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("complex.campaign");
        let original = complex_campaign();
        CampaignRepository::save(&path, original.clone()).unwrap();
        assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 12);
        let storage = Storage::open(&path, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        assert_eq!(loaded.threads[0].title, "The Missing Morrow");
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.item_fields.len(), 4);
        assert!(loaded.maps[0].calibration.is_none());
        assert_eq!(loaded.maps[0].grid.mode, "none");
        assert!(!loaded.maps[0].grid.visible);
        assert!(!loaded.maps[0].snap);
        assert_eq!(loaded.maps[0].pins[0].x, 0.5);
        assert_eq!(loaded.maps[0].pins[0].y, 0.5);
        assert_eq!(
            loaded.maps[0]
                .party
                .as_ref()
                .map(|point| (point.x, point.y)),
            Some((0.2, 0.8))
        );
        drop(storage);
        let moved = temp.path().join("moved-complex.campaign");
        fs::rename(&path, &moved).unwrap();
        let mut storage = Storage::open(&moved, false).await.unwrap();
        let mut loaded = storage.load().await.unwrap();
        loaded.inventory.gold = 249;
        loaded.maps[0].calibration = Some(MapCalibration {
            units: "metres".into(),
            pixels_per_unit: 2.5,
        });
        loaded.maps[0].grid = MapGrid {
            mode: "hex".into(),
            visible: true,
            size: 50.0,
            offset_x: 12.0,
            offset_y: 8.0,
            orientation: "flat".into(),
        };
        loaded.maps[0].snap = true;
        storage.save(&loaded).await.unwrap();
        drop(storage);
        let legacy = CampaignRepository::load(&moved).unwrap();
        assert_eq!(legacy.inventory.gold, 249);
        assert_eq!(
            legacy.maps[0].calibration,
            Some(MapCalibration {
                units: "metres".into(),
                pixels_per_unit: 2.5,
            })
        );
        assert_eq!(legacy.maps[0].grid.mode, "hex");
        assert_eq!(legacy.maps[0].grid.orientation, "flat");
        assert!(legacy.maps[0].grid.visible);
        assert!(legacy.maps[0].snap);
        assert_eq!(legacy.maps[0].pins[0].x, 0.5);
        assert_eq!(legacy.maps[0].pins[0].y, 0.5);
        assert_eq!(
            legacy.maps[0]
                .party
                .as_ref()
                .map(|point| (point.x, point.y)),
            Some((0.2, 0.8))
        );
        assert_eq!(legacy.locations[1].parent_id.as_deref(), Some("loc-1"));
        assert_eq!(
            legacy.maps[0].pins[0].destination_map_id.as_deref(),
            Some("map-2")
        );
        assert_eq!(legacy.threads[0].people[0].target_id, "npc-1");
        assert_eq!(legacy.sessions[0].title, "The Low Tide");
        assert_eq!(legacy.sessions[0].beats[1].status, "happened");
        assert_eq!(legacy.sessions[0].links[0].target_id, "npc-1");
        assert_eq!(
            legacy.npcs[0].presentation.relationships[0].target_id,
            "npc-2"
        );
        assert_eq!(legacy.npcs[0].notes[2]["type"], "custom-block");
        assert_eq!(legacy.workspace.as_ref().unwrap().history.index, 0);
    }

    #[tokio::test]
    async fn legacy_creature_snapshot_omission_and_stale_echo_preserve_native_catalog_and_checkpoint(
    ) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("legacy-creatures.campaign");
        let mut original = complex_campaign();
        let statblock = json!({"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
            "tokenImage":{"type":"img","url":"data:image/png;base64,Y3JlYXR1cmUtdG9rZW4="},
            "data":{"armorClass":12}});
        original.creature_definitions.push(
            serde_json::from_value(json!({
                "id":" shared ","name":"Catalog creature","sourceId":"catalog","sourceVersion":"1",
                "statblock":statblock
            }))
            .unwrap(),
        );
        original.creature_instances.push(serde_json::from_value(json!({
            "id":" shared ","name":"Placed creature","definitionId":" shared ",
            "sourceId":"catalog","sourceVersion":"1","notes":"Native instance note","statblock":statblock
        })).unwrap());
        let map = &mut original.maps[0];
        map.width = 4;
        map.height = 4;
        map.image.url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==".into();
        map.tokens.push(MapToken {
            id: "native-token".into(),
            source_kind: "creature".into(),
            source_id: " shared ".into(),
            x: 0.5,
            y: 0.5,
            anchor: "center".into(),
            footprint: 1,
        });
        let rect: map_visibility::FogRect =
            serde_json::from_value(json!({"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}))
                .unwrap();
        map.visibility
            .fog
            .paint(map_visibility::FogMode::Reveal, &[rect])
            .unwrap();
        map.visibility
            .set_marker(
                &serde_json::from_value(json!({"kind":"token","tokenId":"native-token"})).unwrap(),
                true,
                Some("Visible guide".into()),
                &map.pins,
                &map.tokens,
                map.party.as_ref(),
            )
            .unwrap();

        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        let now = std::time::Instant::now();
        let selected = presenter::Presenter::default()
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Map {
                    map_id: "map-1".into(),
                }),
                &original,
                &path,
                now,
            )
            .unwrap();
        assert_eq!(
            selected.status(now)["live"]["markers"][0]["label"],
            "Visible guide"
        );
        storage
            .save_checkpoint(&original.id, selected.checkpoint())
            .await
            .unwrap();
        let mut workspace = native_workspace::State::default();
        for kind in [
            native_workspace::RecordKind::CreatureDefinition,
            native_workspace::RecordKind::Creature,
        ] {
            workspace
                .apply(
                    native_workspace::Action::Open {
                        destination: native_workspace::Destination::Record {
                            record_kind: kind,
                            record_id: " shared ".into(),
                        },
                        pane_id: None,
                    },
                    |_| true,
                )
                .unwrap();
        }
        storage
            .save_workspace(&original.id, &workspace)
            .await
            .unwrap();
        let accepted = storage.load().await.unwrap();
        let asset_count = fs::read_dir(path.join("assets")).unwrap().count();
        drop(storage);

        // Simulate a genuinely older JSON client: native keys are absent,
        // not merely an explicitly empty array supplied by newer Rust.
        let mut omitted = serde_json::to_value(&accepted).unwrap();
        omitted
            .as_object_mut()
            .unwrap()
            .remove("creatureDefinitions");
        omitted.as_object_mut().unwrap().remove("creatureInstances");
        omitted["maps"][0].as_object_mut().unwrap().remove("tokens");
        omitted["maps"][0]
            .as_object_mut()
            .unwrap()
            .remove("visibility");
        omitted["npcs"][0]["name"] = json!("Legacy rename");
        let old_snapshot: Campaign = serde_json::from_value(omitted).unwrap();
        assert!(
            old_snapshot.creature_definitions.is_empty()
                && old_snapshot.creature_instances.is_empty()
        );
        CampaignRepository::save(&path, old_snapshot.clone()).unwrap();
        let preserved = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            preserved.creature_definitions,
            accepted.creature_definitions
        );
        assert_eq!(preserved.creature_instances, accepted.creature_instances);
        assert_eq!(preserved.maps[0].tokens, accepted.maps[0].tokens);
        assert_eq!(preserved.maps[0].visibility, accepted.maps[0].visibility);
        assert_eq!(preserved.npcs[0].name, "Legacy rename");

        // A stale full snapshot can echo even invalid/duplicate native-only
        // fields. These have no authority and must not install stale assets.
        let mut stale = accepted.clone();
        stale.npcs[0].name = "Second legacy rename".into();
        stale.creature_definitions[0].name = String::new();
        stale
            .creature_definitions
            .push(stale.creature_definitions[0].clone());
        stale.creature_instances[0].notes = "Stale note".into();
        stale.creature_instances[0].statblock.token_image = Some(NpcImage {
            kind: "img".into(),
            url: "data:image/png;base64,c3RhbGUtaW1hZ2U=".into(),
        });
        CampaignRepository::save(&path, stale).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        let latest = storage.load().await.unwrap();
        assert_eq!(latest.creature_definitions, accepted.creature_definitions);
        assert_eq!(latest.creature_instances, accepted.creature_instances);
        assert_eq!(latest.maps[0].tokens, accepted.maps[0].tokens);
        assert_eq!(latest.maps[0].visibility, accepted.maps[0].visibility);
        assert_eq!(latest.npcs[0].name, "Second legacy rename");
        assert_eq!(storage.load_checkpoint(&original.id).await.unwrap(),*selected.checkpoint(),
            "omitted catalog records are not actual removals and must not invalidate the held public frame");
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(workspace.clone())
        );
        assert_eq!(
            fs::read_dir(path.join("assets")).unwrap().count(),
            asset_count
        );
        drop(storage);

        // Existing archive safety remains stronger than legacy reconciliation:
        // an old snapshot that omits native lifecycle metadata cannot edit
        // an archived package or erase the archived definition.
        let definition = json!({"kind":"creatureDefinition","id":" shared "});
        let instance = json!({"kind":"creatureInstance","id":" shared "});
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let archived = session
            .execute(
                "record.archive",
                json!({
                    "target":definition,"expectedRevision":opened["revision"]
                }),
            )
            .await
            .unwrap();
        session
            .execute(
                "campaign.save",
                json!({"expectedRevision":archived["revision"]}),
            )
            .await
            .unwrap();
        drop(session);
        assert!(CampaignRepository::save(&path, old_snapshot.clone())
            .unwrap_err()
            .contains("archived records"));
        let storage = Storage::open(&path, false).await.unwrap();
        let archived = storage.load().await.unwrap();
        assert_eq!(archived.creature_definitions, accepted.creature_definitions);
        assert!(archived.record_lifecycle.is_archived(
            record_connections::RecordKind::CreatureDefinition,
            " shared "
        ));
        drop(storage);

        // A native accepted permanent deletion is authoritative too: stale
        // snapshots cannot resurrect either records or their old placements.
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let restored = session
            .execute(
                "record.restore",
                json!({
                    "target":definition,"expectedRevision":opened["revision"]
                }),
            )
            .await
            .unwrap();
        let mut revision = restored["revision"].clone();
        for target in [&instance, &definition] {
            revision = session
                .execute(
                    "record.deletePermanent",
                    json!({
                        "target":target,"expectedRevision":revision,
                        "confirmation":{"target":target,"confirmed":true}
                    }),
                )
                .await
                .unwrap()["revision"]
                .clone();
        }
        session
            .execute("campaign.save", json!({"expectedRevision":revision}))
            .await
            .unwrap();
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        let removed = storage.load().await.unwrap();
        assert!(removed.creature_definitions.is_empty() && removed.creature_instances.is_empty());
        assert!(removed.maps[0].tokens.is_empty());
        let removed_checkpoint = storage.load_checkpoint(&original.id).await.unwrap();
        drop(storage);
        CampaignRepository::save(&path, accepted.clone()).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        let final_campaign = storage.load().await.unwrap();
        assert!(
            final_campaign.creature_definitions.is_empty()
                && final_campaign.creature_instances.is_empty()
        );
        assert!(final_campaign.maps[0].tokens.is_empty());
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(workspace)
        );
        assert_eq!(
            storage.load_checkpoint(&original.id).await.unwrap(),
            removed_checkpoint
        );
        let mut reopened = presenter::Presenter::default();
        reopened.restore(removed_checkpoint);
        let played = reopened
            .transition(presenter::Action::Play, None, &final_campaign, &path, now)
            .unwrap();
        assert_eq!(played.live()["markers"], json!([]));
        assert!(!played.live().to_string().contains("Visible guide"));
    }

    #[tokio::test]
    async fn creature_catalog_instances_tokens_and_assets_round_trip_with_legacy_parity() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tokens.campaign");
        let mut session = Session::default();
        let mut revision = session
            .execute(
                "campaign.new",
                json!({"name":"Token storage","expectedRevision":0}),
            )
            .await
            .unwrap()["revision"]
            .as_u64()
            .unwrap();
        let npc = session
            .execute(
                "npc.create",
                json!({"name":"Niya","expectedRevision":revision}),
            )
            .await
            .unwrap();
        revision = npc["revision"].as_u64().unwrap();
        let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
        let mut presentation = npc["npc"]["presentation"].clone();
        presentation["statblock"]["tokenImage"] =
            json!({"type":"img","url":"data:image/png;base64,bml5YS10b2tlbg=="});
        session
            .execute(
                "npc.update",
                json!({"npcId":npc_id,"presentation":presentation,"expectedRevision":revision}),
            )
            .await
            .unwrap();
        revision += 1;
        let map = session
            .execute(
                "map.create",
                json!({
                    "name":"Cave", "kind":"Battle",
                    "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                    "width":1000, "height":500, "expectedRevision":revision
                }),
            )
            .await
            .unwrap();
        revision = map["revision"].as_u64().unwrap();
        let map_id = map["map"]["id"].as_str().unwrap().to_owned();
        let definition = session
            .execute(
                "creature.definition.create",
                json!({
                    "sourceId":"goblin", "sourceVersion":"2024", "name":"Goblin",
                    "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                        "tokenImage":{"type":"img","url":"data:image/png;base64,Z29ibGluLXRva2Vu"},
                        "data":{"armorClass":15,"hitPoints":7}},
                    "expectedRevision":revision
                }),
            )
            .await
            .unwrap();
        revision = definition["revision"].as_u64().unwrap();
        let definition_id = definition["definition"]["id"].as_str().unwrap().to_owned();
        let mut instance_ids = Vec::new();
        for name in ["Goblin A", "Goblin B", "Goblin C"] {
            let instance = session
                .execute(
                    "creature.instance.create",
                    json!({"definitionId":definition_id,"name":name,"expectedRevision":revision}),
                )
                .await
                .unwrap();
            revision = instance["revision"].as_u64().unwrap();
            instance_ids.push(instance["instance"]["id"].as_str().unwrap().to_owned());
        }
        for (kind, source, x) in [
            ("npc", npc_id.as_str(), 0.25),
            ("creature", instance_ids[0].as_str(), 0.35),
            ("creature", instance_ids[1].as_str(), 0.45),
            ("creature", instance_ids[2].as_str(), 0.55),
        ] {
            let token = session
                .execute(
                    "token.create",
                    json!({"mapId":map_id,"sourceKind":kind,"sourceId":source,
                        "x":x,"y":0.2,"expectedRevision":revision}),
                )
                .await
                .unwrap();
            revision = token["revision"].as_u64().unwrap();
        }
        let original: Campaign =
            serde_json::from_value(session.inspect()["campaign"].clone()).unwrap();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert!(storage.table_exists("creature_catalog").await.unwrap());
        assert!(fs::read_dir(path.join("assets")).unwrap().count() >= 3);
        drop(storage);

        let moved = temp.path().join("moved-tokens.campaign");
        fs::rename(&path, &moved).unwrap();
        let storage = Storage::open(&moved, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        assert_eq!(loaded.creature_definitions.len(), 1);
        assert_eq!(loaded.creature_instances.len(), 3);
        assert_eq!(loaded.creature_definitions[0].name, "Goblin");
        assert_eq!(
            loaded.creature_definitions[0].statblock.data["hitPoints"],
            7
        );
        assert!(loaded.creature_definitions[0]
            .statblock
            .token_image
            .is_some());
        assert_eq!(loaded.creature_instances[0].name, "Goblin A");
        assert_eq!(loaded.creature_instances[1].name, "Goblin B");
        assert_eq!(loaded.creature_instances[2].name, "Goblin C");
        assert_ne!(
            loaded.creature_instances[0].id,
            loaded.creature_instances[1].id
        );
        assert_eq!(
            loaded.creature_instances[0].source_id,
            loaded.creature_definitions[0].source_id
        );
        assert!(loaded.creature_instances[0].statblock.token_image.is_some());
        assert_eq!(loaded.maps[0].tokens.len(), 4);
        assert_eq!(loaded.maps[0].tokens[0].source_id, npc_id);
        assert_eq!(loaded.maps[0].tokens[1].source_id, instance_ids[0]);
        assert_eq!(loaded.maps[0].tokens[3].x, 0.55);
        assert_eq!(loaded.maps[0].tokens[3].y, 0.2);

        #[cfg(feature = "legacy-sqlite")]
        {
            let legacy_path = temp.path().join("legacy-tokens.campaign");
            let error = CampaignRepository::save(&legacy_path, loaded.clone()).unwrap_err();
            assert!(
                error.contains("campaign.saveCopy") && error.contains("native creature records")
            );
            assert!(
                !legacy_path.exists(),
                "refuse incompatible legacy Save As before creating a package"
            );
            let placeholder = temp.path().join("empty-placeholder.campaign");
            fs::create_dir(&placeholder).unwrap();
            let connection =
                rusqlite::Connection::open(placeholder.join("campaign.sqlite")).unwrap();
            drop(connection);
            assert!(CampaignRepository::save(&placeholder, loaded.clone())
                .unwrap_err()
                .contains("native creature records"));
            let connection =
                rusqlite::Connection::open(placeholder.join("campaign.sqlite")).unwrap();
            assert!(
                !table_exists(&connection, "campaign").unwrap(),
                "empty placeholder must not silently import or discard native catalog data"
            );
            drop(connection);
            // Ordinary edits to the existing package still round-trip; a
            // new native package must use the verified native copy path.
            drop(storage);
            CampaignRepository::save(&moved, loaded.clone()).unwrap();
            let legacy = CampaignRepository::load(&moved).unwrap();
            assert_eq!(legacy.creature_definitions.len(), 1);
            assert_eq!(legacy.creature_instances.len(), 3);
            assert_eq!(legacy.maps[0].tokens.len(), 4);
            assert!(legacy.creature_definitions[0]
                .statblock
                .token_image
                .is_some());
            assert_eq!(legacy.maps[0].tokens[0].source_id, npc_id);
            let reopened = Storage::open(&moved, false)
                .await
                .unwrap()
                .load()
                .await
                .unwrap();
            assert_eq!(reopened.creature_instances.len(), 3);
            assert_eq!(reopened.maps[0].tokens.len(), 4);
        }
    }
}

#[cfg(test)]
mod historical_versions {
    use super::*;
    use serde_json::json;

    fn historical_campaign() -> Campaign {
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1, "id": "historical",
            "name": "Historical", "createdAt": "2026-01-01", "updatedAt": "2026-01-02",
            "section": null, "sidebar": {"width": 256, "open": true}, "workspace": null,
            "npcs": [{"id": "npc-1", "name": "Scout",
                "notes": [{"type": "p", "children": [{"text": "Private"}]}],
                "presentation": {
                    "playerDescription": "A scout.",
                    "gmReference": {"background": "", "wants": "", "ideals": "", "bond": "",
                        "flaw": "", "secrets": "", "reaction": "", "personality": "",
                        "mannerisms": "", "notableActions": "", "voice": "", "allies": "",
                        "enemies": "", "other": ""},
                    "statblock": {"fieldSetId": "dnd-5.5e", "fieldSetVersion": 1, "data": {}}
                }}],
            "locations": [{"id": "loc-1", "name": "Village", "image": null,
                "publicDescription": "A village.", "gmNotes": "Private.", "partyKnowledge": "unknown"}],
            "factions": [{"id": "faction-1", "name": "Wardens", "image": null,
                "description": "Protectors.", "gmNotes": ""}],
            "inventory": {"gold": 5, "entries": []},
            "maps": [{"id": "map-1", "name": "Map", "kind": "City",
                "image": {"type": "img", "url": "data:image/png;base64,bWFw"},
                "width": 100, "height": 100, "locationIds": ["loc-1"],
                "pins": [], "party": null}],
            "threads": [{"id": "thread-1", "title": "Thread", "status": "idea",
                "playerReminder": "", "origin": "", "sourceLabel": "",
                "currentSituation": [{"type": "p", "children": [{"text": ""}]}],
                "gmPossibilities": [{"type": "p", "children": [{"text": ""}]}],
                "people": [], "locations": [], "factions": []}],
            "items": [{"id": "item-1", "name": "Rope", "image": null,
                "description": "", "gmNotes": "", "values": {}}],
            "itemFields": []
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn pre_v30_checkpoint_rejects_temporary_image_field_even_null() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v29-checkpoint.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let fixture = historical_campaign();
        storage
            .save_with_state(&fixture, Some(&presenter::Checkpoint::default()), None)
            .await
            .unwrap();
        let mut raw = serde_json::to_value(presenter::Checkpoint::default()).unwrap();
        raw["next"]["layers"]["temporaryImageSpotlight"] = Value::Null;
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                turso::params![serde_json::to_string(&raw).unwrap(), fixture.id.clone()],
            )
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=29", ())
            .await
            .unwrap();
        assert!(storage
            .load_checkpoint(&fixture.id)
            .await
            .unwrap_err()
            .contains("version 30"));
        #[cfg(feature = "legacy-sqlite")]
        {
            drop(storage);
            assert!(repository::read_campaign(&path)
                .unwrap_err()
                .contains("version 30"));
            assert!(repository::write_campaign(&path, fixture)
                .unwrap_err()
                .contains("version 30"));
        }
    }

    #[tokio::test]
    async fn v28_private_artwork_rejects_mislabeled_packages_and_survives_legacy_writer() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("private-artwork.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        let art = NpcImage {
            kind: "img".into(),
            url: "data:image/png;base64,cHJpdmF0ZQ==".into(),
        };
        fixture.npcs[0].presentation.banner = Some(art.clone());
        fixture.npcs[0].presentation.portrait = Some(art.clone());
        fixture.npcs[0].presentation.gm_banner_focal = Some(ArtworkFocal { x: 0.0, y: 1.0 });
        fixture.npcs[0].presentation.gm_portrait_focal = Some(ArtworkFocal { x: 1.0, y: 0.0 });
        fixture.factions[0].gm_banner = Some(art.clone());
        storage.save(&fixture).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        storage
            .connection
            .execute("PRAGMA user_version=27", ())
            .await
            .unwrap();
        assert!(storage.load().await.unwrap_err().contains("version 28"));
        storage
            .connection
            .execute("PRAGMA user_version=28", ())
            .await
            .unwrap();
        let actual = storage.load().await.unwrap();
        assert_eq!(
            actual.npcs[0].presentation.gm_banner_focal,
            fixture.npcs[0].presentation.gm_banner_focal
        );
        assert_eq!(actual.factions[0].gm_banner, Some(art.clone()));
        #[cfg(feature = "legacy-sqlite")]
        {
            drop(storage);
            let mut old = repository::read_campaign(&path).unwrap();
            old.npcs[0].presentation.gm_banner_focal = None;
            old.npcs[0].presentation.gm_portrait_focal = None;
            old.factions[0].gm_banner = None;
            old.npcs[0].name = "Renamed".into();
            old.npcs[0].presentation.banner = None;
            repository::write_campaign(&path, old).unwrap();
            let fresh = Storage::open(&path, false)
                .await
                .unwrap()
                .load()
                .await
                .unwrap();
            assert_eq!(fresh.npcs[0].name, "Renamed");
            assert_eq!(fresh.npcs[0].presentation.gm_banner_focal, None);
            assert_eq!(
                fresh.npcs[0].presentation.gm_portrait_focal,
                fixture.npcs[0].presentation.gm_portrait_focal
            );
            assert_eq!(fresh.factions[0].gm_banner, Some(art));
        }
    }

    fn template_fixture() -> map_templates::MapTemplate {
        serde_json::from_value(json!({
            "id":"overlay-1","origin":{"x":0.4,"y":0.5},
            "shape":{"kind":"circle","radius":20.0,"units":"imagePixels"}
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn version_13_missing_templates_upgrades_and_retains_native_overlays() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v13.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&historical_campaign()).await.unwrap();
        strip_map_field(&storage, "templates").await;
        storage
            .connection
            .execute("DROP TABLE party_knowledge", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=13", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 13);
        let mut loaded = storage.load().await.unwrap();
        assert!(loaded.maps[0].templates.is_empty());
        let template = template_fixture();
        loaded.maps[0].templates.push(template.clone());
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);

        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.maps[0].templates.clear();
            legacy.maps[0].name = "Legacy map edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let retained = CampaignRepository::load(&path).unwrap();
            assert_eq!(retained.maps[0].templates, vec![template.clone()]);
            assert_eq!(retained.maps[0].name, "Legacy map edit");
            let mut stale = retained.clone();
            stale.maps[0].templates[0].origin.x = 0.1;
            CampaignRepository::save(&path, stale).unwrap();
            assert_eq!(
                CampaignRepository::load(&path).unwrap().maps[0].templates,
                vec![template.clone()]
            );
            let mut changed = retained.clone();
            changed.maps[0].width += 1;
            assert!(CampaignRepository::save(&path, changed).is_err());
            let new_path = temp.path().join("legacy-copy.campaign");
            assert!(CampaignRepository::save(&new_path, retained).is_err());
            assert!(!new_path.exists());
        }
        let storage = Storage::open(&path, false).await.unwrap();
        let map = &storage.load().await.unwrap().maps[0];
        assert_eq!(map.templates, vec![template]);
        assert_eq!(map.width, 100);
    }

    #[tokio::test]
    async fn version_14_missing_knowledge_upgrades_and_legacy_retains_membership() {
        use party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v14.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        fixture.locations[0].party_knowledge = "visited".into();
        storage.save(&fixture).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE party_knowledge", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=14", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 14);
        let mut loaded = storage.load().await.unwrap();
        assert_eq!(loaded.party_knowledge, Default::default());
        assert_eq!(loaded.locations[0].party_knowledge, "visited");
        let target = KnowledgeTarget {
            kind: KnowledgeKind::Npc,
            id: "npc-1".into(),
        };
        let mut membership = loaded.party_knowledge.clone();
        membership
            .set(&mut loaded, &target, KnowledgeState::Known)
            .unwrap();
        loaded.party_knowledge = membership;
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut stale = CampaignRepository::load(&path).unwrap();
            stale.party_knowledge = Default::default();
            stale.locations[0].party_knowledge = "unknown".into();
            stale.locations[0].name = "Legacy rename".into();
            CampaignRepository::save(&path, stale).unwrap();
            let retained = CampaignRepository::load(&path).unwrap();
            assert_eq!(retained.party_knowledge, loaded.party_knowledge);
            assert_eq!(retained.locations[0].party_knowledge, "visited");
            assert_eq!(retained.locations[0].name, "Legacy rename");
            let mut omitted = retained.clone();
            omitted.npcs.clear();
            assert!(CampaignRepository::save(&path, omitted).is_err());
            assert_eq!(
                CampaignRepository::load(&path).unwrap().party_knowledge,
                retained.party_knowledge
            );
            let new_path = temp.path().join("legacy-copy.campaign");
            assert!(CampaignRepository::save(&new_path, retained).is_err());
            assert!(!new_path.exists());
        }
        let storage = Storage::open(&path, false).await.unwrap();
        let retained = storage.load().await.unwrap();
        assert_eq!(
            retained.party_knowledge.state(&retained, &target).unwrap(),
            KnowledgeState::Known
        );
    }

    #[tokio::test]
    async fn version_15_default_lifecycle_upgrade_and_legacy_archive_write_rejection() {
        use record_connections::RecordKind;
        use record_lifecycle::{RecordIdentity, RecordStatus};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v15.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let fixture = historical_campaign();
        storage.save(&fixture).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE record_lifecycle", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=15", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        let mut loaded = storage.load().await.unwrap();
        assert!(loaded.record_lifecycle.is_empty());
        assert_eq!(loaded.npcs[0].name, fixture.npcs[0].name);
        assert_eq!(storage.version().await.unwrap(), 15);
        let target = RecordIdentity {
            kind: RecordKind::Npc,
            id: "npc-1".into(),
        };
        let mut lifecycle = loaded.record_lifecycle.clone();
        lifecycle
            .set(&loaded, &target, RecordStatus::Archived)
            .unwrap();
        loaded.record_lifecycle = lifecycle;
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let archived = CampaignRepository::load(&path).unwrap();
            assert_eq!(archived.record_lifecycle, loaded.record_lifecycle);
            let mut stale = archived.clone();
            stale.record_lifecycle = Default::default();
            stale.npcs.clear();
            assert!(CampaignRepository::save(&path, stale)
                .unwrap_err()
                .contains("archived records"));
            let copy = temp.path().join("legacy-copy.campaign");
            assert!(CampaignRepository::save(&copy, archived.clone()).is_err());
            assert!(!copy.exists());
            assert!(CampaignRepository::save(&path, archived).is_err());
        }
        let storage = Storage::open(&path, false).await.unwrap();
        let reopened = storage.load().await.unwrap();
        assert_eq!(
            reopened
                .record_lifecycle
                .status(&reopened, &target)
                .unwrap(),
            RecordStatus::Archived
        );
        assert_eq!(reopened.npcs[0].name, fixture.npcs[0].name);
        storage
            .connection
            .execute(
                "UPDATE record_lifecycle SET lifecycle_json=?1",
                [r#"{"archived":[{"kind":"npc","id":"missing"}]}"#],
            )
            .await
            .unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("existing record"));
    }

    #[tokio::test]
    async fn version_20_scene_collection_defaults_empty_and_legacy_preserves_authoritative_cues() {
        const PNG:&str="iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v20-scenes.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let original = historical_campaign();
        storage.save(&original).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE scene_record", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=20", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        let mut campaign = storage.load().await.unwrap();
        assert!(campaign.scenes.is_empty());
        assert_eq!(storage.version().await.unwrap(), 20);
        let prepared = campaign_media::prepare_image_base64(PNG).unwrap();
        campaign.scenes.push(
            scene::SceneCue::prepare(
                "scene-1".into(),
                "Private cue".into(),
                Some("Public cue".into()),
                &prepared.data_url,
                None,
            )
            .unwrap(),
        );
        let expected = campaign.scenes.clone();
        storage.save(&campaign).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(storage.load().await.unwrap().scenes, expected);
        let row = storage
            .rows(
                "SELECT record_json FROM scene_record WHERE id='scene-1'",
                (),
            )
            .await
            .unwrap();
        let raw: Value = decode(&row[0], 0).unwrap();
        assert!(raw["image"]["url"].as_str().unwrap().starts_with("assets/"));
        let destination = temp.path().join("scene-copy.campaign");
        let copy = storage.copy_committed(&destination).await.unwrap();
        assert_eq!(copy.database_version, 30);
        let copied = Storage::open(&destination, false).await.unwrap();
        assert_eq!(copied.load().await.unwrap().scenes, expected);
        drop(copied);
        // A malformed dimension must be verified against actual bytes.
        let mut altered = raw.clone();
        altered["width"] = json!(4);
        storage
            .connection
            .execute(
                "UPDATE scene_record SET record_json=?1 WHERE id='scene-1'",
                [altered.to_string()],
            )
            .await
            .unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("dimensions do not match"));
        storage
            .connection
            .execute(
                "UPDATE scene_record SET record_json=?1 WHERE id='scene-1'",
                ["A".repeat(scene::MAX_STORED_RECORD_BYTES + 1)],
            )
            .await
            .unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("Stored scene record exceeds"));
        let failed = temp.path().join("oversized-scene-copy.campaign");
        assert!(storage.copy_committed(&failed).await.is_err());
        assert!(!failed.exists());
        storage
            .connection
            .execute(
                "UPDATE scene_record SET record_json=?1 WHERE id='scene-1'",
                [raw.to_string()],
            )
            .await
            .unwrap();
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let accepted = CampaignRepository::load(&path).unwrap();
            assert_eq!(accepted.scenes, expected);
            let destination = temp.path().join("legacy-save-as.campaign");
            assert!(CampaignRepository::save(&destination, accepted.clone()).is_err());
            assert!(!destination.exists());
            let mut omitted = accepted.clone();
            omitted.scenes.clear();
            omitted.npcs[0].name = "Legacy edit".into();
            CampaignRepository::save(&path, omitted).unwrap();
            let mut stale = accepted.clone();
            stale.scenes[0].name = "Stale name".into();
            stale.scenes[0].image.url = "https://example.invalid/private".into();
            CampaignRepository::save(&path, stale).unwrap();
            let mut storage = Storage::open(&path, false).await.unwrap();
            let loaded = storage.load().await.unwrap();
            assert_eq!(loaded.scenes, expected);
            let mut deleted = loaded.clone();
            deleted.scenes.clear();
            storage.save(&deleted).await.unwrap();
            drop(storage);
            CampaignRepository::save(&path, accepted).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert!(storage.load().await.unwrap().scenes.is_empty());
        }
    }

    #[tokio::test]
    async fn version_24_tabs_without_navigation_read_unchanged_then_upgrade_atomically() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v24-tabs.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = historical_campaign();
        storage.save(&campaign).await.unwrap();
        let now = std::time::Instant::now();
        let open = |selection: Value| {
            presenter::Action::Tabs(
                serde_json::from_value(json!({"kind":"open","selection":selection})).unwrap(),
            )
        };
        let initial = presenter::Presenter::default()
            .transition(
                open(json!({"kind":"inventory"})),
                None,
                &campaign,
                &path,
                now,
            )
            .unwrap();
        storage
            .save_checkpoint(&campaign.id, initial.checkpoint())
            .await
            .unwrap();
        // Actual v24 checkpoint has only v20 tab fields, no navigation member.
        let mut raw: Value = storage
            .json_row("presentation_checkpoint", "checkpoint_json", &campaign.id)
            .await
            .unwrap()
            .unwrap();
        assert!(raw["tabs"]
            .as_object_mut()
            .unwrap()
            .remove("navigation")
            .is_some());
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![raw.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=24", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        let old = storage.load_checkpoint(&campaign.id).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 24);
        assert_eq!(serde_json::to_value(&old).unwrap(), raw);
        let old_copy = temp.path().join("old-copy.campaign");
        assert_eq!(
            storage
                .copy_committed(&old_copy)
                .await
                .unwrap()
                .database_version,
            24
        );
        let copied = Storage::open(&old_copy, false).await.unwrap();
        assert_eq!(copied.load_checkpoint(&campaign.id).await.unwrap(), old);
        drop(copied);
        let mut restored = presenter::Presenter::default();
        restored.restore(old.clone());
        // An otherwise unchanged old active selection must not create
        // synthetic history, increment the revision, or trigger migration.
        for action in [
            open(json!({"kind":"inventory"})),
            presenter::Action::Tabs(
                serde_json::from_value(json!({"kind":"activate","tabId":1})).unwrap(),
            ),
            presenter::Action::Stage,
        ] {
            let same = restored
                .transition(
                    action,
                    Some(presenter::Selection::Inventory {}),
                    &campaign,
                    &path,
                    now,
                )
                .unwrap();
            assert_eq!(same.revision, restored.revision);
            assert_eq!(same.checkpoint(), &old);
        }
        assert_eq!(storage.version().await.unwrap(), 24);
        let candidate = restored
            .transition(open(json!({"kind":"blank"})), None, &campaign, &path, now)
            .unwrap();
        let expected = serde_json::to_value(candidate.checkpoint()).unwrap();
        assert_eq!(
            expected["tabs"]["navigation"]["visits"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(expected["tabs"]["navigation"]["historyIndex"], 1);
        storage.test_fail_checkpoint(true).await.unwrap();
        assert!(storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .is_err());
        assert_eq!(storage.version().await.unwrap(), 24);
        assert_eq!(storage.load_checkpoint(&campaign.id).await.unwrap(), old);
        storage.test_fail_checkpoint(false).await.unwrap();
        storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(
            storage.load_checkpoint(&campaign.id).await.unwrap(),
            *candidate.checkpoint()
        );
        let new_copy = temp.path().join("new-copy.campaign");
        assert_eq!(
            storage
                .copy_committed(&new_copy)
                .await
                .unwrap()
                .database_version,
            30
        );
        let copied = Storage::open(&new_copy, false).await.unwrap();
        assert_eq!(
            copied.load_checkpoint(&campaign.id).await.unwrap(),
            *candidate.checkpoint()
        );
        drop(copied);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.npcs[0].name = "Legacy ordinary edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_checkpoint(&campaign.id).await.unwrap(),
                *candidate.checkpoint()
            );
        }
    }

    #[tokio::test]
    async fn version_19_checkpoint_defaults_tabs_and_viewport_and_upgrades_atomically() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v19-presenter.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = historical_campaign();
        storage.save(&campaign).await.unwrap();
        let now = std::time::Instant::now();
        let state = presenter::Presenter::default()
            .transition(
                presenter::Action::Stage,
                Some(presenter::Selection::Inventory {}),
                &campaign,
                &path,
                now,
            )
            .unwrap();
        storage
            .save_checkpoint(&campaign.id, state.checkpoint())
            .await
            .unwrap();
        let old: Value = storage
            .json_row("presentation_checkpoint", "checkpoint_json", &campaign.id)
            .await
            .unwrap()
            .unwrap();
        assert!(old.get("tabs").is_none());
        assert!(old["live"].get("viewport").is_none());
        assert!(old["next"].get("viewport").is_none());
        storage
            .connection
            .execute("PRAGMA user_version=19", ())
            .await
            .unwrap();
        drop(storage);

        let mut storage = Storage::open(&path, false).await.unwrap();
        let loaded = storage.load_checkpoint(&campaign.id).await.unwrap();
        assert_eq!(loaded, *state.checkpoint());
        assert_eq!(storage.version().await.unwrap(), 19);
        let open = serde_json::from_value(json!({"kind":"open","selection":{"kind":"inventory"}}))
            .unwrap();
        let candidate = state
            .transition(presenter::Action::Tabs(open), None, &campaign, &path, now)
            .unwrap();
        let viewport = serde_json::from_value(
            json!({"kind":"setViewport","viewport":{"kind":"scroll","position":0.75}}),
        )
        .unwrap();
        let candidate = candidate
            .transition(
                presenter::Action::Tabs(viewport),
                None,
                &campaign,
                &path,
                now,
            )
            .unwrap();
        storage.test_fail_checkpoint(true).await.unwrap();
        assert!(storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .is_err());
        assert_eq!(storage.version().await.unwrap(), 19);
        assert_eq!(storage.load_checkpoint(&campaign.id).await.unwrap(), loaded);
        storage.test_fail_checkpoint(false).await.unwrap();
        storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(
            storage.load_checkpoint(&campaign.id).await.unwrap(),
            *candidate.checkpoint()
        );
        let destination = temp.path().join("copied.campaign");
        let copy = storage.copy_committed(&destination).await.unwrap();
        assert_eq!(copy.database_version, 30);
        let copied = Storage::open(&destination, false).await.unwrap();
        assert_eq!(
            copied.load_checkpoint(&campaign.id).await.unwrap(),
            *candidate.checkpoint()
        );
        drop(copied);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.npcs[0].name = "Legacy dossier edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(
                storage.load_checkpoint(&campaign.id).await.unwrap(),
                *candidate.checkpoint()
            );
        }
    }

    #[tokio::test]
    async fn version_16_checkpoint_defaults_layers_and_upgrades_on_explicit_checkpoint_write() {
        use std::time::Instant;

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v16.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = historical_campaign();
        storage.save(&campaign).await.unwrap();
        storage
            .save_checkpoint(&campaign.id, &presenter::Checkpoint::default())
            .await
            .unwrap();
        let old: Value = storage
            .json_row("presentation_checkpoint", "checkpoint_json", &campaign.id)
            .await
            .unwrap()
            .unwrap();
        assert!(old["live"].get("layers").is_none());
        assert!(old["next"].get("layers").is_none());
        storage
            .connection
            .execute("PRAGMA user_version=16", ())
            .await
            .unwrap();
        drop(storage);

        let mut storage = Storage::open(&path, false).await.unwrap();
        let original = storage.load_checkpoint(&campaign.id).await.unwrap();
        assert_eq!(original, presenter::Checkpoint::default());
        assert_eq!(storage.version().await.unwrap(), 16);
        let mut state = presenter::Presenter::default();
        state.restore(original);
        let action = serde_json::from_value(json!({"kind":"setPresence","settings":{
            "visible":true,"entries":[{"npcId":"npc-1","speaking":true}]
        }}))
        .unwrap();
        let candidate = state
            .transition(
                presenter::Action::Layer(action),
                None,
                &campaign,
                &storage.folder,
                Instant::now(),
            )
            .unwrap();
        storage.connection.execute(
            "CREATE TRIGGER fail_layer_checkpoint BEFORE UPDATE ON presentation_checkpoint BEGIN SELECT RAISE(ABORT, 'fixture checkpoint failure'); END", (),
        ).await.unwrap();
        assert!(storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .is_err());
        assert_eq!(storage.version().await.unwrap(), 16);
        assert_eq!(
            storage.load_checkpoint(&campaign.id).await.unwrap(),
            presenter::Checkpoint::default()
        );
        storage
            .connection
            .execute("DROP TRIGGER fail_layer_checkpoint", ())
            .await
            .unwrap();
        storage
            .save_checkpoint(&campaign.id, candidate.checkpoint())
            .await
            .unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        let expected = candidate.checkpoint().clone();
        drop(storage);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            storage.load_checkpoint(&campaign.id).await.unwrap(),
            expected
        );
        assert_eq!(
            storage.load().await.unwrap().npcs[0].name,
            campaign.npcs[0].name
        );
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.npcs[0].name = "Legacy edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(storage.version().await.unwrap(), 30);
            assert_eq!(
                storage.load_checkpoint(&campaign.id).await.unwrap(),
                expected
            );
        }
    }

    #[tokio::test]
    async fn malformed_base_metadata_rejects_before_any_checkpoint_asset_hydration() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad-base.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = historical_campaign();
        storage.save(&campaign).await.unwrap();
        let image = json!({"type":"img","url":format!("assets/{}.webp","0".repeat(64))});
        let selected = json!({"selection":{"kind":"map","mapId":"map-1"},"frame":{
            "kind":"map","title":"Map","width":4,"height":4,"image":image,"markers":[]
        }});
        let mut invalid = selected.clone();
        invalid["frame"]["width"] = json!(0);
        let checkpoint = json!({"paused":true,"live":selected,"next":invalid,"elapsedMs":0});
        storage
            .connection
            .execute(
                "INSERT INTO presentation_checkpoint(campaign_id,checkpoint_json) VALUES (?1,?2)",
                params![campaign.id.clone(), checkpoint.to_string()],
            )
            .await
            .unwrap();
        // Live has an unreadable asset, but invalid Next metadata must win.
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(error.contains("Invalid player map dimensions"), "{error}");
        let mut malformed = checkpoint.clone();
        malformed["next"]["frame"]["width"] = json!(4);
        malformed["next"]["frame"]["image"]["url"] = json!("https://example.invalid/private.png");
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![malformed.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(error.contains("not external URLs"), "{error}");
        malformed["next"]["frame"]["image"]["url"] =
            malformed["live"]["frame"]["image"]["url"].clone();
        malformed["next"]["layers"] = json!({"spotlight":{
            "selection":{"kind":"npc","npcId":"npc-1"},
            "frame":{"kind":"npc","name":"Public","description":"","portrait":{"type":"img","url":"assets/not-a-hash.png"}}
        }});
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![malformed.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(error.contains("Invalid image path"), "{error}");
        malformed["next"].as_object_mut().unwrap().remove("layers");
        // Tabs and viewport metadata must fail before attempting to hydrate
        // the valid-looking but unavailable Live asset.
        malformed["tabs"] = json!({"nextId":2,"activeTabId":1,"tabs":[
            {"id":1,"selection":{"kind":"inventory"}}
        ]});
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![malformed.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(
            error.contains("Active Presenter tab does not match"),
            "{error}"
        );
        malformed["tabs"] = json!({"nextId":1,"activeTabId":null,"tabs":[],
            "navigation":{"visits":[],"historyIndex":0,"recentClosed":[]}});
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![malformed.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(error.contains("navigation capacity or cursor"), "{error}");
        malformed.as_object_mut().unwrap().remove("tabs");
        malformed["next"]["viewport"] = json!({"kind":"scroll","position":0.4});
        storage
            .connection
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![malformed.to_string(), campaign.id.clone()],
            )
            .await
            .unwrap();
        let error = storage.load_checkpoint(&campaign.id).await.unwrap_err();
        assert!(error.contains("Invalid viewport kind"), "{error}");
    }

    #[tokio::test]
    async fn malformed_layer_metadata_is_rejected_before_hydrating_checkpoint_assets() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad-layer.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let campaign = historical_campaign();
        storage.save(&campaign).await.unwrap();
        let missing_url = format!("assets/{}.png", "0".repeat(64));
        let entry = json!({
            "selector":{"npcId":"npc-1","identity":"public","speaking":false},
            "snapshot":{"identity":"public","name":"Public","portrait":{"type":"img","url":missing_url}},
        });
        let mut raw = serde_json::to_value(presenter::Checkpoint::default()).unwrap();
        for side in ["live", "next"] {
            raw[side]["layers"] = json!({"presence":{
                "visible":true,"placement":"bottom","entries":[entry,entry],
            }});
        }
        Storage::write_checkpoint(&storage.connection, &campaign.id, raw.to_string())
            .await
            .unwrap();
        assert!(storage
            .load_checkpoint(&campaign.id)
            .await
            .unwrap_err()
            .contains("unique"));
        // The reference deliberately does not exist: lookup must not mask
        // the malformed duplicate/structure rejection.
        assert!(!path.join(missing_url).exists());
    }

    fn origin_session_fixture() -> CampaignSession {
        let notes = json!([{"type":"p","children":[{"text":""}]}]);
        serde_json::from_value(json!({
            "id":"origin-session","title":"Origin session","number":1,
            "whereLeftOff":notes,"prep":notes,"happened":notes,"summary":notes,
            "beats":[{"id":"origin-beat","title":"Origin beat","status":"planned","notes":notes}]
        }))
        .unwrap()
    }

    fn origin_ref_fixture() -> thread_origin::ThreadOriginRef {
        thread_origin::ThreadOriginRef::Beat {
            session_id: "origin-session".into(),
            beat_id: "origin-beat".into(),
        }
    }

    #[tokio::test]
    async fn version_17_missing_thread_origin_upgrades_and_retains_legacy_dossier_links() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v17.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        fixture.sessions.push(origin_session_fixture());
        storage.save(&fixture).await.unwrap();
        let rows = storage
            .rows("SELECT record_json FROM story_thread", ())
            .await
            .unwrap();
        let old: Value = decode(&rows[0], 0).unwrap();
        assert!(old.get("originRef").is_none());
        storage
            .connection
            .execute("PRAGMA user_version=17", ())
            .await
            .unwrap();
        drop(storage);
        let mut storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 17);
        let mut loaded = storage.load().await.unwrap();
        assert!(loaded.threads[0].origin_ref.is_none());
        let origin = origin_ref_fixture();
        origin.ensure_active(&loaded).unwrap();
        loaded.threads[0].origin_ref = Some(origin.clone());
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut stale = CampaignRepository::load(&path).unwrap();
            stale.threads[0].origin_ref = None;
            stale.threads[0].title = "Legacy rename".into();
            stale.sessions.clear();
            CampaignRepository::save(&path, stale).unwrap();
            let retained = CampaignRepository::load(&path).unwrap();
            assert_eq!(retained.threads[0].origin_ref, Some(origin.clone()));
            assert_eq!(retained.threads[0].title, "Legacy rename");
            assert_eq!(retained.sessions.len(), 1);
            let mut stale = retained.clone();
            stale.threads[0].origin_ref = Some(thread_origin::ThreadOriginRef::Session {
                session_id: "stale-session".into(),
            });
            CampaignRepository::save(&path, stale).unwrap();
            assert_eq!(
                CampaignRepository::load(&path).unwrap().threads[0].origin_ref,
                Some(origin.clone())
            );
            let mut new_thread = retained.clone();
            let mut copy = new_thread.threads[0].clone();
            copy.id = "new-thread".into();
            new_thread.threads.push(copy);
            assert!(CampaignRepository::save(&path, new_thread).is_err());
            assert_eq!(CampaignRepository::load(&path).unwrap().threads.len(), 1);
            let new_path = temp.path().join("legacy-copy.campaign");
            assert!(CampaignRepository::save(&new_path, retained).is_err());
            assert!(!new_path.exists());
        }
        let storage = Storage::open(&path, false).await.unwrap();
        let retained = storage.load().await.unwrap();
        assert_eq!(retained.threads[0].origin_ref, Some(origin));
        assert_eq!(retained.sessions.len(), 1);
    }

    #[cfg(feature = "legacy-sqlite")]
    #[tokio::test]
    async fn legacy_version_8_missing_creature_catalog_upgrades_empty_without_importing_stale_data()
    {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("legacy-v8.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&historical_campaign()).await.unwrap();
        for table in [
            "creature_catalog",
            "presentation_checkpoint",
            "native_workspace_state",
            "party_knowledge",
            "record_lifecycle",
        ] {
            storage
                .connection
                .execute(format!("DROP TABLE {table}"), ())
                .await
                .unwrap();
        }
        strip_map_field(&storage, "visibility").await;
        strip_map_field(&storage, "templates").await;
        storage
            .connection
            .execute("PRAGMA user_version=8", ())
            .await
            .unwrap();
        drop(storage);
        let mut legacy = CampaignRepository::load(&path).unwrap();
        assert!(legacy.creature_definitions.is_empty() && legacy.creature_instances.is_empty());
        // Existing historical package has authoritative empty catalog.
        // A stale echo cannot turn this into a native import operation.
        identical_creature_ids_fixture(&mut legacy);
        legacy.npcs[0].name = "Old dossier edit".into();
        CampaignRepository::save(&path, legacy).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert!(storage.table_exists("creature_catalog").await.unwrap());
        let reopened = storage.load().await.unwrap();
        assert!(reopened.creature_definitions.is_empty() && reopened.creature_instances.is_empty());
        assert_eq!(reopened.npcs[0].name, "Old dossier edit");
    }

    fn identical_creature_ids_fixture(campaign: &mut Campaign) {
        // ID equality across kinds is legal. Workspace navigation must use
        // the exact kind and ID, not guess from a shared display name or ID.
        let statblock = json!({"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{}});
        campaign.creature_definitions.push(serde_json::from_value(json!({
            "id":" shared ","name":"Catalog creature","sourceId":"catalog-entry","sourceVersion":"1","statblock":statblock
        })).unwrap());
        campaign.creature_instances.push(
            serde_json::from_value(json!({
                "id":" shared ","name":"Placed creature","definitionId":" shared ",
                "sourceId":"catalog-entry","sourceVersion":"1","statblock":statblock
            }))
            .unwrap(),
        );
    }

    #[tokio::test]
    async fn version_18_workspace_opens_without_write_and_v19_destinations_checkpoint_independently(
    ) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v18-workspace.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        identical_creature_ids_fixture(&mut fixture);
        storage.save(&fixture).await.unwrap();
        let mut previous = native_workspace::State::default();
        previous
            .apply(
                native_workspace::Action::Open {
                    destination: native_workspace::Destination::Settings {},
                    pane_id: None,
                },
                |_| true,
            )
            .unwrap();
        storage
            .save_workspace(&fixture.id, &previous)
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=18", ())
            .await
            .unwrap();
        drop(storage);

        // A genuine persisted old workspace contains only previously
        // supported destination shapes and is not migrated on read.
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 18);
        assert_eq!(
            storage.load_workspace(&fixture.id).await.unwrap(),
            Some(previous.clone())
        );
        let before = serde_json::to_value(storage.load().await.unwrap()).unwrap();
        drop(storage);
        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let mut workspace = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        assert_eq!(workspace["state"], serde_json::to_value(&previous).unwrap());
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            storage.version().await.unwrap(),
            18,
            "Open/status must not migrate"
        );
        assert_eq!(
            storage.load_workspace(&fixture.id).await.unwrap(),
            Some(previous)
        );
        drop(storage);
        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        workspace = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        let campaign_before = session.inspect();
        let history_before = session.execute("history.status", json!({})).await.unwrap();
        for destination in [
            json!({"kind":"directory","directory":"search"}),
            json!({"kind":"directory","directory":"archive"}),
            json!({"kind":"record","recordKind":"creatureDefinition","recordId":" shared "}),
            json!({"kind":"record","recordKind":"creature","recordId":" shared "}),
        ] {
            workspace = session.execute("workspace.apply",json!({
                "campaignId":fixture.id,"expectedWorkspaceRevision":workspace["workspaceRevision"],
                "action":{"kind":"open","destination":destination}
            })).await.unwrap();
            let tree = &workspace["state"]["working"]["tree"];
            let tab = tree["tabs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|tab| tab["id"] == tree["activeTab"])
                .unwrap();
            assert_eq!(tab["destination"], destination);
        }
        assert_eq!(session.inspect(), campaign_before);
        assert_eq!(
            session.execute("history.status", json!({})).await.unwrap(),
            history_before
        );
        let final_state = workspace["state"].clone();
        drop(session);

        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            before
        );
        assert_eq!(
            serde_json::to_value(storage.load_workspace(&fixture.id).await.unwrap().unwrap())
                .unwrap(),
            final_state
        );
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.npcs[0].name = "Legacy ordinary edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(storage.version().await.unwrap(), 30);
            assert_eq!(
                storage.load().await.unwrap().npcs[0].name,
                "Legacy ordinary edit"
            );
            assert_eq!(
                serde_json::to_value(storage.load_workspace(&fixture.id).await.unwrap().unwrap())
                    .unwrap(),
                final_state
            );
        }
    }

    #[tokio::test]
    async fn version_21_workspace_reads_without_migration_and_scenes_directory_checkpoints() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v21-workspace.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let fixture = historical_campaign();
        storage.save(&fixture).await.unwrap();
        let mut previous = native_workspace::State::default();
        previous
            .apply(
                native_workspace::Action::Open {
                    destination: native_workspace::Destination::Settings {},
                    pane_id: None,
                },
                |_| true,
            )
            .unwrap();
        storage
            .save_workspace(&fixture.id, &previous)
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=21", ())
            .await
            .unwrap();
        let campaign_before = storage.load().await.unwrap();
        drop(storage);

        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let workspace = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        assert_eq!(workspace["state"], serde_json::to_value(&previous).unwrap());
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 21);
        assert_eq!(
            storage.load_workspace(&fixture.id).await.unwrap(),
            Some(previous)
        );
        drop(storage);

        let mut session = Session::default();
        session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let workspace = session
            .execute("workspace.status", json!({}))
            .await
            .unwrap();
        let before = session.inspect();
        let history = session.execute("history.status", json!({})).await.unwrap();
        let destination = json!({"kind":"directory","directory":"scenes"});
        let opened = session.execute("workspace.apply",json!({
            "campaignId":fixture.id,"expectedWorkspaceRevision":workspace["workspaceRevision"],
            "action":{"kind":"open","destination":destination}
        })).await.unwrap();
        let tree = &opened["state"]["working"]["tree"];
        assert!(tree["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tab| tab["id"] == tree["activeTab"] && tab["destination"] == destination));
        assert_eq!(session.inspect(), before);
        assert_eq!(
            session.execute("history.status", json!({})).await.unwrap(),
            history
        );
        let final_state = opened["state"].clone();
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            serde_json::to_value(&campaign_before).unwrap()
        );
        assert_eq!(
            serde_json::to_value(storage.load_workspace(&fixture.id).await.unwrap().unwrap())
                .unwrap(),
            final_state
        );
        drop(storage);

        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = CampaignRepository::load(&path).unwrap();
            legacy.npcs[0].name = "Legacy ordinary edit".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let storage = Storage::open(&path, false).await.unwrap();
            assert_eq!(storage.version().await.unwrap(), 30);
            assert_eq!(
                storage.load().await.unwrap().npcs[0].name,
                "Legacy ordinary edit"
            );
            assert_eq!(
                serde_json::to_value(storage.load_workspace(&fixture.id).await.unwrap().unwrap())
                    .unwrap(),
                final_state
            );
        }
    }

    #[tokio::test]
    async fn version_22_faction_affiliations_migrate_without_losing_legacy_labels() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v22-affiliations.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        for (id, label) in [
            ("npc-1", "  Member "),
            ("npc-friend", "Friendly"),
            ("npc-enemy", "Enemy"),
            ("npc-role", "Captain"),
        ] {
            let mut npc = fixture.npcs[0].clone();
            npc.id = id.into();
            npc.presentation.factions = vec![faction_relationships::Affiliation {
                target_id: "faction-1".into(),
                label: label.into(),
                classification: None,
            }];
            if id == "npc-1" {
                fixture.npcs[0] = npc;
            } else {
                fixture.npcs.push(npc);
            }
        }
        let mut parent = fixture.factions[0].clone();
        parent.id = " parent ".into();
        fixture.factions.push(parent);
        storage.save(&fixture).await.unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=22", ())
            .await
            .unwrap();
        let raw: Value = decode(
            &storage
                .rows(
                    "SELECT presentation_json FROM npc_presentation WHERE npc_id='npc-1'",
                    (),
                )
                .await
                .unwrap()[0],
            0,
        )
        .unwrap();
        assert_eq!(
            raw["factions"],
            json!([{"targetId":"faction-1","label":"  Member "}])
        );
        assert!(raw.get("nativeFactionAffiliations").is_none());
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let members = session
            .execute("faction.members", json!({"factionId":"faction-1"}))
            .await
            .unwrap();
        assert_eq!(members["total"], 1);
        assert_eq!(members["members"][0]["role"], Value::Null);
        assert_eq!(
            opened["campaign"]["npcs"][1]["presentation"]["factions"][0]["label"],
            "Friendly"
        );
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 22);
        #[cfg(feature = "legacy-sqlite")]
        let stale = storage.load().await.unwrap();
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let role = session.execute("faction.affiliation.set",json!({
            "npcId":"npc-1","factionId":"faction-1","expectedRevision":opened["revision"],
            "affiliation":{"label":"  Member ","classification":{"kind":"member","role":" Steward "}}
        })).await.unwrap();
        let structure = json!({"parentId":" parent ","allies":[],"rivals":[]});
        let linked = session.execute("faction.structure.set",json!({
            "factionId":"faction-1","expectedRevision":role["revision"],"structure":structure
        })).await.unwrap();
        session
            .execute(
                "campaign.save",
                json!({"expectedRevision":linked["revision"]}),
            )
            .await
            .unwrap();
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        let committed = storage.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&committed.factions[0].structure).unwrap(),
            structure
        );
        assert_eq!(
            committed.npcs[0].presentation.factions[0].label,
            "  Member "
        );
        assert!(committed.npcs[0].presentation.native_faction_affiliations);
        drop(storage);

        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = stale.clone();
            legacy.npcs[0].name = "Ordinary legacy edit".into();
            legacy.npcs[0].presentation.factions.clear();
            CampaignRepository::save(&path, legacy).unwrap();
            let saved = CampaignRepository::load(&path).unwrap();
            assert_eq!(saved.npcs[0].name, "Ordinary legacy edit");
            assert_eq!(
                saved.npcs[0].presentation.factions,
                committed.npcs[0].presentation.factions
            );
            assert_eq!(saved.factions[0].structure, committed.factions[0].structure);
            // Legacy Save As is rejected before creation, and a stale full
            // snapshot cannot erase an entire authoritative source record.
            let refused = temp.path().join("refused.campaign");
            assert!(CampaignRepository::save(&refused, saved.clone())
                .unwrap_err()
                .contains("native faction"));
            assert!(!refused.exists());
            let mut omitted = stale.clone();
            omitted.npcs.remove(0);
            assert!(CampaignRepository::save(&path, omitted)
                .unwrap_err()
                .contains("native faction affiliations"));
            let mut omitted = stale.clone();
            omitted.factions.remove(0);
            assert!(CampaignRepository::save(&path, omitted)
                .unwrap_err()
                .contains("native structure"));
            let unchanged = CampaignRepository::load(&path).unwrap();
            assert_eq!(
                unchanged.npcs[0].presentation.factions,
                committed.npcs[0].presentation.factions
            );
            assert_eq!(
                unchanged.factions[0].structure,
                committed.factions[0].structure
            );

            let mut session = Session::default();
            let opened = session
                .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
                .await
                .unwrap();
            let cleared = session
                .execute(
                    "faction.affiliation.set",
                    json!({
                        "npcId":"npc-1","factionId":"faction-1","affiliation":null,
                        "expectedRevision":opened["revision"]
                    }),
                )
                .await
                .unwrap();
            let cleared = session.execute("faction.structure.set",json!({
                "factionId":"faction-1","structure":null,"expectedRevision":cleared["revision"]
            })).await.unwrap();
            session
                .execute(
                    "campaign.save",
                    json!({"expectedRevision":cleared["revision"]}),
                )
                .await
                .unwrap();
            drop(session);
            // Plain old Member label and echoed native structure cannot be
            // resurrected after deliberate clear/removal.
            let mut stale_native = committed;
            stale_native.npcs[0].name = "Legacy after clear".into();
            CampaignRepository::save(&path, stale_native).unwrap();
            CampaignRepository::save(&path, stale).unwrap();
            let final_campaign = CampaignRepository::load(&path).unwrap();
            assert!(
                final_campaign.npcs[0]
                    .presentation
                    .native_faction_affiliations
            );
            assert!(final_campaign.npcs[0].presentation.factions.is_empty());
            assert!(final_campaign.factions[0].structure.is_none());
        }
    }

    #[tokio::test]
    #[cfg(feature = "legacy-sqlite")]
    async fn stale_native_affiliation_echo_cannot_resurrect_undone_membership() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("undo-member.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        fixture.npcs[0]
            .presentation
            .factions
            .push(faction_relationships::Affiliation {
                target_id: "faction-1".into(),
                label: "Friendly".into(),
                classification: None,
            });
        storage.save(&fixture).await.unwrap();
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let native = session
            .execute(
                "faction.affiliation.set",
                json!({
                    "npcId":"npc-1","factionId":"faction-1","expectedRevision":opened["revision"],
                    "affiliation":{"label":"Member","classification":{"kind":"member","role":null}}
                }),
            )
            .await
            .unwrap();
        let saved = session
            .execute(
                "campaign.save",
                json!({"expectedRevision":native["revision"]}),
            )
            .await
            .unwrap();
        let mut stale: Campaign = serde_json::from_value(saved["campaign"].clone()).unwrap();
        assert!(stale.npcs[0].presentation.native_faction_affiliations);
        let undone = session
            .execute(
                "history.undo",
                json!({"expectedRevision":saved["revision"]}),
            )
            .await
            .unwrap();
        session
            .execute(
                "campaign.save",
                json!({"expectedRevision":undone["revision"]}),
            )
            .await
            .unwrap();
        drop(session);
        stale.npcs[0].name = "Legacy ordinary rename".into();
        CampaignRepository::save(&path, stale).unwrap();
        let preserved = CampaignRepository::load(&path).unwrap();
        assert_eq!(preserved.npcs[0].name, "Legacy ordinary rename");
        assert!(!preserved.npcs[0].presentation.native_faction_affiliations);
        assert_eq!(
            preserved.npcs[0].presentation.factions,
            fixture.npcs[0].presentation.factions
        );
        // No explicit native echo: the retained ordinary legacy link remains
        // editable until a new guarded native membership edit adopts it.
        let mut ordinary = preserved;
        ordinary.npcs[0].presentation.factions[0].label = "Enemy".into();
        CampaignRepository::save(&path, ordinary).unwrap();
        assert_eq!(
            CampaignRepository::load(&path).unwrap().npcs[0]
                .presentation
                .factions[0]
                .label,
            "Enemy"
        );
    }

    #[tokio::test]
    async fn version_23_public_cards_default_private_and_legacy_snapshots_preserve_native_text() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v23-public-cards.campaign");
        let mut storage = Storage::open(&path, true).await.unwrap();
        let mut fixture = historical_campaign();
        fixture.threads[0].player_reminder = "PRIVATE_REMINDER".into();
        storage.save(&fixture).await.unwrap();
        storage
            .connection
            .execute("PRAGMA user_version=23", ())
            .await
            .unwrap();
        let raw: Value = decode(
            &storage
                .rows("SELECT items_json FROM item_catalog", ())
                .await
                .unwrap()[0],
            0,
        )
        .unwrap();
        assert!(raw[0].get("publicCard").is_none());
        let raw: Value = decode(
            &storage
                .rows("SELECT record_json FROM story_thread", ())
                .await
                .unwrap()[0],
            0,
        )
        .unwrap();
        assert!(raw.get("publicCard").is_none());
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        for target in [
            json!({"kind":"item","id":"item-1"}),
            json!({"kind":"thread","id":"thread-1"}),
        ] {
            assert_eq!(
                session
                    .execute("record.publicCard.get", json!({"target":target}))
                    .await
                    .unwrap()["publicCard"],
                Value::Null
            );
        }
        assert!(opened["campaign"]["items"][0].get("publicCard").is_none());
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 23);
        #[cfg(feature = "legacy-sqlite")]
        let stale = storage.load().await.unwrap();
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        let mut rev = opened["revision"].clone();
        for target in [
            json!({"kind":"item","id":"item-1"}),
            json!({"kind":"thread","id":"thread-1"}),
        ] {
            let configured=session.execute("record.publicCard.set",json!({"target":target,
                "card":{"title":"Public title","description":"Separate authored text"},"expectedRevision":rev})).await.unwrap();
            let revealed = session
                .execute(
                    "record.publicCard.reveal",
                    json!({"target":target,"revealed":true,
                "expectedRevision":configured["revision"]}),
                )
                .await
                .unwrap();
            rev = revealed["revision"].clone();
        }
        session
            .execute("campaign.save", json!({"expectedRevision":rev}))
            .await
            .unwrap();
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        let committed = storage.load().await.unwrap();
        assert!(committed.items[0].public_card.as_ref().unwrap().revealed);
        assert!(committed.threads[0].public_card.as_ref().unwrap().revealed);
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut legacy = stale.clone();
            legacy.items[0].name = "Ordinary old item rename".into();
            legacy.threads[0].player_reminder = "PRIVATE_LEGACY_REMINDER".into();
            CampaignRepository::save(&path, legacy).unwrap();
            let saved = CampaignRepository::load(&path).unwrap();
            assert_eq!(saved.items[0].name, "Ordinary old item rename");
            assert_eq!(saved.threads[0].player_reminder, "PRIVATE_LEGACY_REMINDER");
            assert_eq!(saved.items[0].public_card, committed.items[0].public_card);
            assert_eq!(
                saved.threads[0].public_card,
                committed.threads[0].public_card
            );
            let refused = temp.path().join("refused.campaign");
            assert!(CampaignRepository::save(&refused, saved.clone())
                .unwrap_err()
                .contains("public cards"));
            assert!(!refused.exists());
            let mut omitted = stale.clone();
            omitted.items.clear();
            assert!(CampaignRepository::save(&path, omitted)
                .unwrap_err()
                .contains("native public card"));
            let mut omitted = stale.clone();
            omitted.threads.clear();
            assert!(CampaignRepository::save(&path, omitted)
                .unwrap_err()
                .contains("native public card"));
            let mut session = Session::default();
            let opened = session
                .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
                .await
                .unwrap();
            let hidden = session
                .execute(
                    "record.publicCard.reveal",
                    json!({"target":{"kind":"item","id":"item-1"},
                "revealed":false,"expectedRevision":opened["revision"]}),
                )
                .await
                .unwrap();
            let cleared = session
                .execute(
                    "record.publicCard.set",
                    json!({"target":{"kind":"thread","id":"thread-1"},
                "card":null,"expectedRevision":hidden["revision"]}),
                )
                .await
                .unwrap();
            session
                .execute(
                    "campaign.save",
                    json!({"expectedRevision":cleared["revision"]}),
                )
                .await
                .unwrap();
            drop(session);
            // An explicitly stale native echo may not restore a revealed or
            // cleared card. Ordinary private fields can still be edited.
            CampaignRepository::save(&path, committed).unwrap();
            CampaignRepository::save(&path, stale).unwrap();
            let final_campaign = CampaignRepository::load(&path).unwrap();
            assert!(
                !final_campaign.items[0]
                    .public_card
                    .as_ref()
                    .unwrap()
                    .revealed
            );
            assert!(final_campaign.threads[0].public_card.is_none());
        }
    }

    #[tokio::test]
    async fn version_25_player_links_migrate_and_legacy_snapshots_cannot_reauthorize() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("v25-player-links.campaign");
        let mut fixture = historical_campaign();
        fixture.npcs[0].presentation.factions.push(
            serde_json::from_value(json!({"targetId":"faction-1","label":" Member "})).unwrap(),
        );
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&fixture).await.unwrap();
        storage
            .connection
            .execute("DROP TABLE player_link_reveals", ())
            .await
            .unwrap();
        storage
            .connection
            .execute("PRAGMA user_version = 25", ())
            .await
            .unwrap();
        drop(storage);
        let mut session = Session::default();
        let opened = session
            .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
            .await
            .unwrap();
        assert!(opened["campaign"].get("playerLinkReveals").is_none());
        assert_eq!(
            session.execute("playerLink.list", json!({})).await.unwrap()["links"],
            json!([])
        );
        let mut rev = opened["revision"].clone();
        for target in [
            json!({"kind":"npc","id":"npc-1"}),
            json!({"kind":"faction","id":"faction-1"}),
        ] {
            rev = session
                .execute(
                    "knowledge.set",
                    json!({"target":target,"state":"known","expectedRevision":rev}),
                )
                .await
                .unwrap()["revision"]
                .clone();
        }
        let link = json!({"kind":"factionMember","npcId":"npc-1","factionId":"faction-1"});
        rev = session
            .execute(
                "playerLink.set",
                json!({"link":link,"revealed":true,"expectedRevision":rev}),
            )
            .await
            .unwrap()["revision"]
            .clone();
        session
            .execute("campaign.save", json!({"expectedRevision":rev}))
            .await
            .unwrap();

        let status = session
            .execute("presentation.status", json!({}))
            .await
            .unwrap();
        let staged=session.execute("presentation.stage",json!({"campaignId":status["campaignId"],"expectedPresentationRevision":status["presentationRevision"],"selection":{"kind":"faction","factionId":"faction-1"}})).await.unwrap();
        assert_eq!(
            staged["next"]["links"],
            json!([{"kind":"member","name":"Scout"}])
        );
        assert!(staged["next"].get("linkEvidence").is_none());
        drop(session);
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        let authorized = storage.load().await.unwrap();
        assert_eq!(
            serde_json::to_value(&authorized.player_link_reveals).unwrap(),
            json!([link])
        );
        drop(storage);
        #[cfg(feature = "legacy-sqlite")]
        {
            let mut stale = fixture;
            stale.npcs[0].name = "Ordinary rename".into();
            CampaignRepository::save(&path, stale.clone()).unwrap();
            assert_eq!(
                CampaignRepository::load(&path).unwrap().player_link_reveals,
                authorized.player_link_reveals
            );
            let raw: String = rusqlite::Connection::open(path.join("campaign.sqlite"))
                .unwrap()
                .query_row(
                    "SELECT checkpoint_json FROM presentation_checkpoint",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let raw: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(raw["live"]["linkEvidence"][0]["revoked"], true);
            assert_eq!(
                raw["live"]["frame"]["links"],
                json!([{"kind":"member","name":"Scout"}])
            );
            let refused = temp.path().join("refused.campaign");
            assert!(CampaignRepository::save(&refused, authorized.clone())
                .unwrap_err()
                .contains("player link"));
            assert!(!refused.exists());
            stale.npcs[0].presentation.factions.clear();
            CampaignRepository::save(&path, stale.clone()).unwrap();
            assert!(CampaignRepository::load(&path)
                .unwrap()
                .player_link_reveals
                .is_empty());
            CampaignRepository::save(&path, authorized).unwrap();
            assert!(CampaignRepository::load(&path)
                .unwrap()
                .player_link_reveals
                .is_empty());
            let mut fresh = Session::default();
            fresh
                .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
                .await
                .unwrap();
            let status = fresh
                .execute("presentation.status", json!({}))
                .await
                .unwrap();
            let played=fresh.execute("presentation.play",json!({"campaignId":status["campaignId"],"expectedPresentationRevision":status["presentationRevision"]})).await.unwrap();
            assert!(played["live"].get("links").is_none());
        }
    }

    #[tokio::test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    async fn verified_copy_preserves_every_database_version_without_migration() {
        let temp = tempfile::tempdir().unwrap();
        for version in 1..=30 {
            let source_path = temp.path().join(format!("source-v{version}.campaign"));
            let destination = temp.path().join(format!("copy-v{version}.campaign"));
            let mut source = Storage::open(&source_path, true).await.unwrap();
            let mut fixture = historical_campaign();
            if version >= 12 {
                fixture.maps[0]
                    .visibility
                    .set_title(Some("Public map".into()))
                    .unwrap();
            }
            if version >= 14 {
                fixture.maps[0].templates.push(template_fixture());
            }
            if version >= 15 {
                let mut membership = fixture.party_knowledge.clone();
                membership
                    .set(
                        &mut fixture,
                        &party_knowledge::KnowledgeTarget {
                            kind: party_knowledge::KnowledgeKind::Npc,
                            id: "npc-1".into(),
                        },
                        party_knowledge::KnowledgeState::Known,
                    )
                    .unwrap();
                fixture.party_knowledge = membership;
            }
            if version >= 16 {
                let mut lifecycle = fixture.record_lifecycle.clone();
                lifecycle
                    .set(
                        &fixture,
                        &record_lifecycle::RecordIdentity {
                            kind: record_connections::RecordKind::Npc,
                            id: "npc-1".into(),
                        },
                        record_lifecycle::RecordStatus::Archived,
                    )
                    .unwrap();
                fixture.record_lifecycle = lifecycle;
            }
            if version >= 18 {
                fixture.sessions.push(origin_session_fixture());
                fixture.threads[0].origin_ref = Some(origin_ref_fixture());
            }
            if version >= 19 {
                identical_creature_ids_fixture(&mut fixture);
            }
            if version >= 23 {
                fixture.npcs[0].presentation.native_faction_affiliations = true;
                fixture.npcs[0]
                    .presentation
                    .factions
                    .push(faction_relationships::Affiliation {
                        target_id: "faction-1".into(),
                        label: "Member".into(),
                        classification: Some(faction_relationships::Classification::Member {
                            role: None,
                        }),
                    });
                fixture.factions[0].structure = Some(faction_relationships::Structure {
                    parent_id: Some("historically missing faction".into()),
                    allies: vec![],
                    rivals: vec![],
                });
            }
            if version >= 24 {
                fixture.items[0].public_card = Some(public_card::PublicCard {
                    title: "Public item".into(),
                    description: "Explicit card".into(),
                    revealed: false,
                });
                fixture.threads[0].public_card = Some(public_card::PublicCard {
                    title: "Public thread".into(),
                    description: "Explicit card".into(),
                    revealed: true,
                });
            }
            source.save(&fixture).await.unwrap();
            let nav_checkpoint = if version >= 25 {
                let now = std::time::Instant::now();
                let open = |selection: Value| {
                    presenter::Action::Tabs(
                        serde_json::from_value(json!({"kind":"open","selection":selection}))
                            .unwrap(),
                    )
                };
                let presenter = presenter::Presenter::default()
                    .transition(
                        open(json!({"kind":"inventory"})),
                        None,
                        &fixture,
                        &source_path,
                        now,
                    )
                    .unwrap()
                    .transition(
                        open(json!({"kind":"blank"})),
                        None,
                        &fixture,
                        &source_path,
                        now,
                    )
                    .unwrap()
                    .transition(
                        presenter::Action::Tabs(
                            serde_json::from_value(json!({"kind":"close","tabId":1})).unwrap(),
                        ),
                        None,
                        &fixture,
                        &source_path,
                        now,
                    )
                    .unwrap();
                source
                    .save_checkpoint(&fixture.id, presenter.checkpoint())
                    .await
                    .unwrap();
                Some(presenter.checkpoint().clone())
            } else {
                None
            };
            if (5..14).contains(&version) {
                strip_map_field(&source, "templates").await;
            }
            if (5..12).contains(&version) {
                strip_map_field(&source, "visibility").await;
            }
            let workspace = if version >= 11 {
                let mut workspace = native_workspace::State::default();
                workspace
                    .apply(
                        native_workspace::Action::Open {
                            destination: native_workspace::Destination::Settings {},
                            pane_id: None,
                        },
                        |_| true,
                    )
                    .unwrap();
                if version >= 19 {
                    use native_workspace::{Action, Destination, DirectoryKind, RecordKind};
                    for destination in [
                        Destination::Directory {
                            directory: DirectoryKind::Search,
                        },
                        Destination::Directory {
                            directory: DirectoryKind::Archive,
                        },
                        Destination::Record {
                            record_kind: RecordKind::CreatureDefinition,
                            record_id: " shared ".into(),
                        },
                        Destination::Record {
                            record_kind: RecordKind::Creature,
                            record_id: " shared ".into(),
                        },
                    ] {
                        workspace
                            .apply(
                                Action::Open {
                                    destination,
                                    pane_id: None,
                                },
                                |_| true,
                            )
                            .unwrap();
                    }
                }
                if version >= 22 {
                    workspace
                        .apply(
                            native_workspace::Action::Open {
                                destination: native_workspace::Destination::Directory {
                                    directory: native_workspace::DirectoryKind::Scenes,
                                },
                                pane_id: None,
                            },
                            |_| true,
                        )
                        .unwrap();
                }
                if version >= 27 {
                    workspace
                        .apply(
                            native_workspace::Action::SetPresenterSidebar {
                                open: false,
                                width: 337.5,
                            },
                            |_| true,
                        )
                        .unwrap();
                }
                source
                    .save_workspace("historical", &workspace)
                    .await
                    .unwrap();
                Some(workspace)
            } else {
                None
            };
            for (introduced, tables) in [
                (
                    2,
                    &["location", "npc_presentation", "campaign_settings"][..],
                ),
                (3, &["faction"][..]),
                (4, &["party_inventory"][..]),
                (5, &["map_record"][..]),
                (6, &["story_thread"][..]),
                (7, &["item_catalog"][..]),
                (8, &["session_record"][..]),
                (9, &["creature_catalog"][..]),
                (10, &["presentation_checkpoint"][..]),
                (11, &["native_workspace_state"][..]),
                (15, &["party_knowledge"][..]),
                (16, &["record_lifecycle"][..]),
                (21, &["scene_record"][..]),
                (26, &["player_link_reveals"][..]),
            ] {
                if version < introduced {
                    for table in tables {
                        source
                            .connection
                            .execute(format!("DROP TABLE {table}"), ())
                            .await
                            .unwrap();
                    }
                }
            }
            source
                .connection
                .execute(format!("PRAGMA user_version = {version}"), ())
                .await
                .unwrap();
            // Copy the actual database snapshot, not a reconstructed campaign.
            source
                .connection
                .execute("CREATE TABLE copy_probe (value TEXT NOT NULL)", ())
                .await
                .unwrap();
            source
                .connection
                .execute("INSERT INTO copy_probe VALUES ('committed')", ())
                .await
                .unwrap();
            let saved = serde_json::to_value(source.load().await.unwrap()).unwrap();
            let report = source.copy_committed(&destination).await.unwrap();
            assert_eq!(report.path, destination.canonicalize().unwrap());
            assert_eq!(report.database_version, version);
            assert_eq!(report.asset_count, usize::from(version >= 5));
            let copied = Storage::open(&destination, false).await.unwrap();
            assert_eq!(source.version().await.unwrap(), version);
            assert_eq!(copied.version().await.unwrap(), version);
            assert_eq!(
                serde_json::to_value(copied.load().await.unwrap()).unwrap(),
                saved
            );
            assert_eq!(
                serde_json::to_value(source.load().await.unwrap()).unwrap(),
                saved
            );
            let rows = copied
                .rows("SELECT value FROM copy_probe", ())
                .await
                .unwrap();
            assert_eq!(rows[0].get::<String>(0).unwrap(), "committed");
            assert_eq!(
                copied
                    .table_exists("presentation_checkpoint")
                    .await
                    .unwrap(),
                version >= 10
            );
            assert_eq!(
                copied.table_exists("native_workspace_state").await.unwrap(),
                version >= 11
            );
            assert_eq!(
                copied.load_workspace("historical").await.unwrap(),
                workspace
            );
            assert_eq!(
                source.load_workspace("historical").await.unwrap(),
                workspace
            );
            if let Some(checkpoint) = nav_checkpoint {
                assert_eq!(
                    source.load_checkpoint(&fixture.id).await.unwrap(),
                    checkpoint
                );
                assert_eq!(
                    copied.load_checkpoint(&fixture.id).await.unwrap(),
                    checkpoint
                );
            }
        }
    }

    async fn strip_map_field(storage: &Storage, field: &str) {
        for row in storage
            .rows("SELECT id,record_json FROM map_record", ())
            .await
            .unwrap()
        {
            let id: String = row.get(0).unwrap();
            let mut document: Value = decode(&row, 1).unwrap();
            document.as_object_mut().unwrap().remove(field);
            storage
                .connection
                .execute(
                    "UPDATE map_record SET record_json=?1 WHERE id=?2",
                    params![document.to_string(), id],
                )
                .await
                .unwrap();
        }
    }

    async fn assert_version_round_trip(version: i64, drops: &[&str]) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(format!("v{version}.campaign"));
        let original = historical_campaign();
        let mut storage = Storage::open(&path, true).await.unwrap();
        storage.save(&original).await.unwrap();
        if (5..14).contains(&version) {
            strip_map_field(&storage, "templates").await;
        }
        if (5..12).contains(&version) {
            strip_map_field(&storage, "visibility").await;
        }
        for table in drops
            .iter()
            .copied()
            .chain((version < 10).then_some("presentation_checkpoint"))
            .chain((version < 11).then_some("native_workspace_state"))
            .chain((version < 15).then_some("party_knowledge"))
            .chain((version < 16).then_some("record_lifecycle"))
            .chain((version < 21).then_some("scene_record"))
        {
            storage
                .connection
                .execute(&format!("DROP TABLE {table}"), ())
                .await
                .unwrap();
        }
        storage
            .connection
            .execute(&format!("PRAGMA user_version={version}"), ())
            .await
            .unwrap();
        drop(storage);

        let mut storage = Storage::open(&path, false).await.unwrap();
        let loaded = storage.load().await.unwrap();
        assert!(storage.load_workspace(&loaded.id).await.unwrap().is_none());
        assert_eq!(loaded.id, "historical");
        assert_eq!(loaded.npcs.len(), 1);
        if version == 1 {
            assert_eq!(loaded.statblock_field_set.id, "dnd-5.5e");
            assert_eq!(loaded.npcs[0].presentation.player_description, "");
        } else {
            assert_eq!(loaded.npcs[0].presentation.player_description, "A scout.");
        }
        if version >= 2 {
            assert_eq!(loaded.locations.len(), 1);
        } else {
            assert!(loaded.locations.is_empty());
        }
        if version >= 3 {
            assert_eq!(loaded.factions.len(), 1);
        } else {
            assert!(loaded.factions.is_empty());
        }
        if version >= 4 {
            assert_eq!(loaded.inventory.gold, 5);
        } else {
            assert_eq!(loaded.inventory.gold, 0);
        }
        if version >= 5 {
            assert_eq!(loaded.maps.len(), 1);
        } else {
            assert!(loaded.maps.is_empty());
        }
        if version >= 6 {
            assert_eq!(loaded.threads.len(), 1);
        } else {
            assert!(loaded.threads.is_empty());
        }
        if version >= 7 {
            assert_eq!(loaded.items.len(), 1);
        } else {
            assert!(loaded.items.is_empty());
        }
        assert!(loaded.creature_definitions.is_empty());
        assert!(loaded.creature_instances.is_empty());
        assert!(loaded.maps.iter().all(|map| map.tokens.is_empty()));
        assert!(loaded
            .maps
            .iter()
            .all(|map| map.visibility.is_default_hidden()));
        storage.save(&loaded).await.unwrap();
        assert_eq!(storage.version().await.unwrap(), 30);
        assert!(storage.table_exists("item_catalog").await.unwrap());
        assert!(storage.table_exists("story_thread").await.unwrap());
        assert!(storage.table_exists("session_record").await.unwrap());
        assert!(storage.table_exists("creature_catalog").await.unwrap());
        assert!(storage
            .table_exists("native_workspace_state")
            .await
            .unwrap());
        drop(storage);

        let storage = Storage::open(&path, false).await.unwrap();
        let upgraded = storage.load().await.unwrap();
        assert_eq!(upgraded.npcs[0].name, "Scout");
        assert_eq!(upgraded.inventory.gold, if version >= 4 { 5 } else { 0 });
    }

    #[tokio::test]
    async fn turso_reads_and_upgrades_every_historical_version() {
        assert_version_round_trip(
            1,
            &[
                "location",
                "faction",
                "party_inventory",
                "map_record",
                "story_thread",
                "item_catalog",
                "session_record",
                "npc_presentation",
                "campaign_settings",
            ],
        )
        .await;
        assert_version_round_trip(
            2,
            &[
                "faction",
                "party_inventory",
                "map_record",
                "story_thread",
                "item_catalog",
                "session_record",
            ],
        )
        .await;
        assert_version_round_trip(
            3,
            &[
                "party_inventory",
                "map_record",
                "story_thread",
                "item_catalog",
                "session_record",
            ],
        )
        .await;
        assert_version_round_trip(
            4,
            &[
                "map_record",
                "story_thread",
                "item_catalog",
                "session_record",
            ],
        )
        .await;
        assert_version_round_trip(8, &["creature_catalog"]).await;
        assert_version_round_trip(9, &[]).await;
        assert_version_round_trip(10, &[]).await;
        assert_version_round_trip(11, &[]).await;
    }
}
