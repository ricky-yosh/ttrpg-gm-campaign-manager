use super::*;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub(super) fn write_campaign(folder: &Path, mut campaign: Campaign) -> Result<(), String> {
    // A reference UI can omit native-only fields or carry an older copy of
    // visibility while editing placement links. Validate its ordinary record
    // shape first, then reconcile protected fields with the locked package.
    if note_mentions::has_mentions(&campaign)? {
        return Err("Use the native app to author or save private record mentions.".into());
    }
    let supplied_visibility: Vec<_> = campaign
        .maps
        .iter_mut()
        .map(|map| std::mem::take(&mut map.visibility))
        .collect();
    // An older snapshot may omit calibration or echo stale overlays. Strip
    // native-only retained geometry before validating the reference shape;
    // the locked persisted record is authoritative for retained maps.
    let supplied_templates: Vec<_> = campaign
        .maps
        .iter_mut()
        .map(|map| std::mem::take(&mut map.templates))
        .collect();
    let supplied_knowledge = std::mem::take(&mut campaign.party_knowledge);
    let supplied_lifecycle = std::mem::take(&mut campaign.record_lifecycle);
    let supplied_links = std::mem::take(&mut campaign.player_link_reveals);
    // The old UI does not author the native creature catalog. Strip both
    // arrays before ordinary snapshot validation so stale echoed native
    // values cannot replace (or conflict with) authoritative stored records.
    let supplied_creature_catalog =
        !campaign.creature_definitions.is_empty() || !campaign.creature_instances.is_empty();
    campaign.creature_definitions.clear();
    campaign.creature_instances.clear();
    let supplied_scenes = !campaign.scenes.is_empty();
    campaign.scenes.clear();
    // Native thread origin links are not authored by the old snapshot UI.
    let supplied_thread_origins: Vec<_> = campaign
        .threads
        .iter_mut()
        .map(|thread| thread.origin_ref.take())
        .collect();
    // The old snapshot UI cannot author native faction membership or structure.
    // Strip stale fields before ordinary validation and restore the canonical
    // persisted source after acquiring the package writer lock.
    let supplied_factions = strip_native_faction_fields(&mut campaign);
    let supplied_public_cards = strip_native_public_cards(&mut campaign);
    let supplied_artwork = campaign
        .npcs
        .iter()
        .any(|npc| npc.presentation.has_gm_focal())
        || campaign
            .factions
            .iter()
            .any(|faction| faction.gm_banner.is_some());
    for npc in &mut campaign.npcs {
        npc.presentation.gm_banner_focal = None;
        npc.presentation.gm_portrait_focal = None;
    }
    for faction in &mut campaign.factions {
        faction.gm_banner = None;
    }
    if supplied_artwork && !folder.join("campaign.sqlite").is_file() {
        return Err("Use native campaign.saveCopy to copy private GM artwork metadata.".into());
    }
    campaign.validate()?;
    if folder.extension().and_then(|ext| ext.to_str()) != Some("campaign") {
        return Err("Choose a folder ending in .campaign.".into());
    }
    if folder.exists() && !folder.is_dir() {
        return Err("Campaign package must be a folder.".into());
    }
    if !folder.join("campaign.sqlite").is_file()
        && supplied_visibility
            .iter()
            .any(|visibility| !visibility.is_default_hidden())
    {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with player map visibility.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file()
        && supplied_templates
            .iter()
            .any(|templates| !templates.is_empty())
    {
        return Err("Use native campaign.saveCopy to copy a map with retained overlays.".into());
    }
    if !folder.join("campaign.sqlite").is_file()
        && campaign.sessions.iter().any(|session| {
            !session.visits.is_empty() || session.beats.iter().any(|beat| beat.place.is_some())
        })
    {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with native session places.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file() && supplied_scenes {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with native scene cues.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file() && supplied_creature_catalog {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with native creature records.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file() && !supplied_links.is_empty() {
        return Err("Use native campaign.saveCopy to copy player link permissions.".into());
    }
    if !folder.join("campaign.sqlite").is_file() && supplied_knowledge != Default::default() {
        return Err("Use native campaign.saveCopy to copy a campaign with party knowledge.".into());
    }
    if !folder.join("campaign.sqlite").is_file()
        && supplied_thread_origins.iter().any(Option::is_some)
    {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with thread origin links.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file() && !supplied_factions.is_empty() {
        return Err(
            "Use native campaign.saveCopy to copy native faction affiliations or structure.".into(),
        );
    }
    if !folder.join("campaign.sqlite").is_file() && !supplied_public_cards.is_empty() {
        return Err(
            "Use native campaign.saveCopy to copy explicitly authored public cards.".into(),
        );
    }
    if !supplied_lifecycle.is_empty() {
        return Err(
            "Use the native app to edit or campaign.saveCopy to copy a campaign with archived records.".into(),
        );
    }
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let _lock = super::storage::lock_package(folder)?;
    reject_legacy_archived_write(folder, &campaign.id)?;
    reject_legacy_mention_write(folder, &campaign.id)?;
    reconcile_legacy_creature_catalog(folder, &mut campaign, supplied_creature_catalog)?;
    reconcile_legacy_scenes(folder, &mut campaign, supplied_scenes)?;
    reconcile_legacy_map_native_state(
        folder,
        &mut campaign,
        supplied_visibility,
        supplied_templates,
    )?;
    reconcile_legacy_session_places(folder, &mut campaign)?;
    reconcile_legacy_thread_origins(folder, &mut campaign, supplied_thread_origins)?;
    reconcile_legacy_factions(folder, &mut campaign, supplied_factions)?;
    reconcile_legacy_public_cards(folder, &mut campaign, supplied_public_cards)?;
    reconcile_legacy_knowledge(folder, &mut campaign)?;
    if folder.join("campaign.sqlite").is_file() {
        let connection = Connection::open_with_flags(
            folder.join("campaign.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| e.to_string())?;
        let mut reveals = load_player_links(&connection, &campaign.id)?;
        reveals.prune(&campaign);
        campaign.player_link_reveals = reveals;
    }
    campaign.validate()?;
    assets::prepare_asset_directory(folder)?;
    for npc in &mut campaign.npcs {
        for node in &mut npc.notes {
            transform_images(node, folder, true)?;
        }
        transform_presentation_images(&mut npc.presentation, folder, true)?;
    }

    for location in &mut campaign.locations {
        transform_location_image(location, folder, true)?;
    }
    for faction in &mut campaign.factions {
        transform_faction_image(faction, folder, true)?;
    }

    for item in &mut campaign.items {
        items::transform_item_image(item, folder, true)?;
    }
    for definition in &mut campaign.creature_definitions {
        transform_statblock_image(&mut definition.statblock, folder, true)?;
    }
    for instance in &mut campaign.creature_instances {
        transform_statblock_image(&mut instance.statblock, folder, true)?;
    }
    for thread in &mut campaign.threads {
        for node in thread
            .current_situation
            .iter_mut()
            .chain(thread.gm_possibilities.iter_mut())
        {
            transform_images(node, folder, true)?;
        }
    }
    for session in &mut campaign.sessions {
        for node in session
            .where_left_off
            .iter_mut()
            .chain(session.prep.iter_mut())
            .chain(session.happened.iter_mut())
            .chain(session.summary.iter_mut())
        {
            transform_images(node, folder, true)?;
        }
        for beat in &mut session.beats {
            for node in &mut beat.notes {
                transform_images(node, folder, true)?;
            }
        }
    }
    for map in &mut campaign.maps {
        let mut image = serde_json::to_value(&map.image).map_err(|e| e.to_string())?;
        transform_images(&mut image, folder, true)?;
        map.image = serde_json::from_value(image).map_err(|e| e.to_string())?;
    }
    for scene in &mut campaign.scenes {
        let mut image = serde_json::to_value(&scene.image).map_err(|e| e.to_string())?;
        transform_images(&mut image, folder, true)?;
        scene.image = serde_json::from_value(image).map_err(|e| e.to_string())?;
    }
    let db_path = folder.join("campaign.sqlite");
    let mut connection = Connection::open(&db_path).map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    connection
        .pragma_update(None, "journal_mode", "DELETE")
        .map_err(|e| e.to_string())?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| e.to_string())?;
    ensure_schema(&mut connection)?;
    let transaction = connection.transaction().map_err(|e| e.to_string())?;
    write_transaction(&transaction, &campaign)?;
    transaction.commit().map_err(|e| e.to_string())
}

/// The React reference snapshot is not an authority for native visibility or
/// native tactical settings. Persisted state is authoritative for retained maps
/// even when the reference UI echoes stale native values on later autosaves.
/// Prune only objects the legacy UI actually removes/relinks; reject unsafe
/// artwork changes and new-package nondefault visibility (use Save Copy).
fn validate_legacy_checkpoint_version(
    connection: &Connection,
    campaign_id: &str,
    version: i64,
) -> Result<(), String> {
    if version >= 30 || !table_exists(connection, "presentation_checkpoint")? {
        return Ok(());
    }
    let raw: Option<String> = connection
        .query_row(
            "SELECT checkpoint_json FROM presentation_checkpoint WHERE campaign_id=?1",
            [campaign_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(raw) = raw {
        presenter::Checkpoint::validate_version(version, &raw)?;
    }
    Ok(())
}
fn reject_legacy_mention_write(folder: &Path, campaign_id: &str) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;
    validate_legacy_checkpoint_version(&connection, campaign_id, version)?;
    for (table,sql) in [
        ("npc_notes","SELECT n.document_json FROM npc_notes n JOIN npc ON n.npc_id=npc.id WHERE npc.campaign_id=?1"),
        ("story_thread","SELECT record_json FROM story_thread WHERE campaign_id=?1"),
        ("session_record","SELECT record_json FROM session_record WHERE campaign_id=?1"),
    ]{
        if !table_exists(&connection,table)?{continue;}
        let mut statement=connection.prepare(sql).map_err(|e|e.to_string())?;
        let rows=statement.query_map([campaign_id],|row|row.get::<_,String>(0)).map_err(|e|e.to_string())?;
        for row in rows{
            let value:Value=serde_json::from_str(&row.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            if note_mentions::legacy_record_mentions(table,value)?{return Err("This package contains native private record mentions; save in the native app to preserve them.".into());}
        }
    }
    Ok(())
}
fn reconcile_legacy_map_native_state(
    folder: &Path,
    campaign: &mut Campaign,
    supplied_visibility: Vec<map_visibility::MapVisibility>,
    supplied_templates: Vec<Vec<map_templates::MapTemplate>>,
) -> Result<(), String> {
    let mut saved = HashMap::<String, CampaignMap>::new();
    let path = folder.join("campaign.sqlite");
    if path.is_file() {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|error| error.to_string())?;
        let version: i32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if version > 30 {
            return Err(format!(
                "Campaign database version {version} is newer than this app supports."
            ));
        }
        if table_exists(&connection, "map_record")? {
            let mut statement = connection
                .prepare("SELECT id,record_json FROM map_record WHERE campaign_id=?1")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&campaign.id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|error| error.to_string())?;
            for row in rows {
                let (id, json) = row.map_err(|error| error.to_string())?;
                let map: CampaignMap =
                    serde_json::from_str(&json).map_err(|error| error.to_string())?;
                if map.id != id {
                    return Err("Map record ID does not match its stored ID.".into());
                }
                map.visibility
                    .validate(&map.pins, &map.tokens, map.party.as_ref())?;
                map_templates::validate_templates(&map, &map.templates)?;
                saved.insert(id, map);
            }
        }
    }
    for ((map, supplied), templates) in campaign
        .maps
        .iter_mut()
        .zip(supplied_visibility)
        .zip(supplied_templates)
    {
        let Some(previous) = saved.remove(&map.id) else {
            if !templates.is_empty() {
                return Err(
                    "Use native campaign.saveCopy to copy a map with retained overlays.".into(),
                );
            }
            if !supplied.is_default_hidden() {
                return Err(
                    "Use native campaign.saveCopy to copy a map with player visibility.".into(),
                );
            }
            continue;
        };
        if !previous.visibility.is_default_hidden()
            && !map_visibility::same_artwork(&previous, map, Some(folder))?
        {
            return Err(
                "Reset map visibility in the native app before replacing artwork or dimensions."
                    .into(),
            );
        }
        if !previous.templates.is_empty()
            && !map_visibility::same_artwork(&previous, map, Some(folder))?
        {
            return Err(
                "Remove retained map overlays in the native app before replacing artwork or dimensions.".into(),
            );
        }
        // The legacy UI has no native token or grid/calibration authoring
        // surface. Do not let omissions or stale echoes overwrite them.
        map.tokens = previous.tokens.clone();
        map.grid = previous.grid;
        map.calibration = previous.calibration;
        map.snap = previous.snap;
        map.visibility = previous.visibility;
        map.templates = previous.templates;
        map.visibility.retain_unchanged_placements(
            &previous.pins,
            &map.pins,
            &previous.tokens,
            &map.tokens,
            previous.party.as_ref(),
            map.party.as_ref(),
        );
    }
    Ok(())
}

/// Game sessions in the reference frontend are memory-only. Existing saved
/// native sessions are authoritative, including sessions and beats omitted
/// entirely by an old snapshot. Plain new sessions remain accepted for
/// compatibility fixtures; importing native-only visit/plan data is not a
/// supported legacy Save As path.
fn reconcile_legacy_session_places(folder: &Path, campaign: &mut Campaign) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    let mut saved = Vec::<CampaignSession>::new();
    if path.is_file() {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|error| error.to_string())?;
        if table_exists(&connection, "session_record")? {
            let mut statement = connection.prepare(
                "SELECT id,record_json FROM session_record WHERE campaign_id=?1 ORDER BY sort_order"
            ).map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&campaign.id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|error| error.to_string())?;
            for row in rows {
                let (id, json) = row.map_err(|error| error.to_string())?;
                let session: CampaignSession =
                    serde_json::from_str(&json).map_err(|error| error.to_string())?;
                if session.id != id {
                    return Err("Session record ID does not match its stored ID.".into());
                }
                saved.push(session);
            }
        }
    }
    for session in std::mem::take(&mut campaign.sessions) {
        if saved.iter().any(|previous| previous.id == session.id) {
            // The snapshot has no authority over existing native sessions.
            continue;
        }
        if !session.visits.is_empty() || session.beats.iter().any(|beat| beat.place.is_some()) {
            return Err("Use the native session place actions to author visits/plans, or campaign.saveCopy to make a verified copy of a campaign with native session places.".into());
        }
        saved.push(session);
    }
    campaign.sessions = saved;
    Ok(())
}

/// Load the saved native-only catalog, default-empty on historical
/// packages before its table was introduced. This works on raw references;
/// ordinary save validation and immutable asset verification still run.
fn load_creature_catalog(
    connection: &Connection,
    campaign_id: &str,
) -> Result<(Vec<CreatureDefinition>, Vec<CreatureInstance>), String> {
    if !table_exists(connection, "creature_catalog")? {
        return Ok((Vec::new(), Vec::new()));
    }
    let row: Option<(String, String)> = connection
        .query_row(
            "SELECT definitions_json,instances_json FROM creature_catalog WHERE campaign_id=?1",
            [campaign_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    match row {
        Some((definitions, instances)) => Ok((
            serde_json::from_str(&definitions).map_err(|error| error.to_string())?,
            serde_json::from_str(&instances).map_err(|error| error.to_string())?,
        )),
        None => Ok((Vec::new(), Vec::new())),
    }
}

/// Old snapshot writes never create, modify, or resurrect native-only
/// definitions/instances. This includes a persisted empty catalog, which
/// may reflect accepted native permanent deletion. The package lock is held.
fn load_scenes(connection: &Connection, campaign_id: &str) -> Result<Vec<scene::SceneCue>, String> {
    if !table_exists(connection, "scene_record")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(scene::STORED_RECORD_QUERY)
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([campaign_id], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut scenes = Vec::new();
    for row in rows {
        let (id, raw) = row.map_err(|e| e.to_string())?;
        if scenes.len() == scene::MAX_SCENES {
            return Err("At most 256 scene cues are supported.".into());
        }
        let id = id.ok_or("Stored scene ID exceeds its byte limit.")?;
        let raw = raw.ok_or("Stored scene record exceeds its byte limit.")?;
        let scene: scene::SceneCue = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        if scene.id != id {
            return Err("Scene row identity mismatch.".into());
        }
        scenes.push(scene);
    }
    Ok(scenes)
}

fn reconcile_legacy_scenes(
    folder: &Path,
    campaign: &mut Campaign,
    supplied_nonempty: bool,
) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if path.is_file() {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| e.to_string())?;
        if table_exists(&connection, "campaign")? {
            let exists = connection
                .query_row(
                    "SELECT id FROM campaign WHERE id=?1",
                    [&campaign.id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| e.to_string())?
                .is_some();
            if exists {
                campaign.scenes = load_scenes(&connection, &campaign.id)?;
                scene::hydrate_library(&mut campaign.scenes, folder)?;
                return Ok(());
            }
        }
    }
    if supplied_nonempty {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with native scene cues.".into(),
        );
    }
    Ok(())
}

fn reconcile_legacy_creature_catalog(
    folder: &Path,
    campaign: &mut Campaign,
    supplied_nonempty: bool,
) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if path.is_file() {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|error| error.to_string())?;
        // An empty placeholder database is not an existing authoritative
        // campaign. Recheck under the lock, not just in the preflight.
        if table_exists(&connection, "campaign")? {
            let existing = connection
                .query_row(
                    "SELECT id FROM campaign WHERE id=?1",
                    [&campaign.id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            if existing.is_some() {
                (campaign.creature_definitions, campaign.creature_instances) =
                    load_creature_catalog(&connection, &campaign.id)?;
                return Ok(());
            }
        }
    }
    if supplied_nonempty {
        return Err(
            "Use native campaign.saveCopy to copy a campaign with native creature records.".into(),
        );
    }
    Ok(())
}

#[derive(Default)]
struct SuppliedPublicCards {
    items: HashSet<String>,
    threads: HashSet<String>,
}
impl SuppliedPublicCards {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.threads.is_empty()
    }
}

fn strip_native_public_cards(campaign: &mut Campaign) -> SuppliedPublicCards {
    let mut supplied = SuppliedPublicCards::default();
    for item in &mut campaign.items {
        if item.public_card.take().is_some() {
            supplied.items.insert(item.id.clone());
        }
    }
    for thread in &mut campaign.threads {
        if thread.public_card.take().is_some() {
            supplied.threads.insert(thread.id.clone());
        }
    }
    supplied
}

/// The reference editor cannot author this separate public text or reveal
/// permission. The accepted saved field is authoritative, including None.
fn reconcile_legacy_public_cards(
    folder: &Path,
    campaign: &mut Campaign,
    mut supplied: SuppliedPublicCards,
) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    if table_exists(&connection, "item_catalog")? {
        let saved = connection
            .query_row(
                "SELECT items_json FROM item_catalog WHERE campaign_id=?1",
                [&campaign.id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(json) = saved {
            let items: Vec<CampaignItem> =
                serde_json::from_str(&json).map_err(|error| error.to_string())?;
            for saved in items {
                supplied.items.remove(&saved.id);
                if let Some(item) = campaign.items.iter_mut().find(|item| item.id == saved.id) {
                    item.public_card = saved.public_card;
                } else if saved.public_card.is_some() {
                    return Err(
                        "Legacy snapshot would remove an item with a native public card.".into(),
                    );
                }
            }
        }
    }
    if table_exists(&connection, "story_thread")? {
        let mut statement = connection
            .prepare("SELECT id,record_json FROM story_thread WHERE campaign_id=?1")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([&campaign.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, json) = row.map_err(|error| error.to_string())?;
            let saved: StoryThread =
                serde_json::from_str(&json).map_err(|error| error.to_string())?;
            if saved.id != id {
                return Err("Story thread ID does not match its stored ID.".into());
            }
            supplied.threads.remove(&id);
            if let Some(thread) = campaign.threads.iter_mut().find(|thread| thread.id == id) {
                thread.public_card = saved.public_card;
            } else if saved.public_card.is_some() {
                return Err(
                    "Legacy snapshot would remove a thread with a native public card.".into(),
                );
            }
        }
    }
    if !supplied.is_empty() {
        return Err(
            "Use the native app to author public cards, or campaign.saveCopy to copy them.".into(),
        );
    }
    Ok(())
}

#[derive(Default)]
struct SuppliedNativeFactions {
    npcs: HashSet<String>,
    factions: HashSet<String>,
}
impl SuppliedNativeFactions {
    fn is_empty(&self) -> bool {
        self.npcs.is_empty() && self.factions.is_empty()
    }
}

fn strip_native_faction_fields(campaign: &mut Campaign) -> SuppliedNativeFactions {
    let mut supplied = SuppliedNativeFactions::default();
    for npc in &mut campaign.npcs {
        let native = std::mem::take(&mut npc.presentation.native_faction_affiliations);
        let mut classified = false;
        for link in &mut npc.presentation.factions {
            classified |= link.classification.take().is_some();
        }
        if native || classified {
            supplied.npcs.insert(npc.id.clone());
        }
    }
    for faction in &mut campaign.factions {
        if faction.structure.take().is_some() {
            supplied.factions.insert(faction.id.clone());
        }
    }
    supplied
}

fn reconcile_legacy_factions(
    folder: &Path,
    campaign: &mut Campaign,
    mut supplied: SuppliedNativeFactions,
) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if table_exists(&connection, "npc_presentation")? {
        let mut statement = connection.prepare(
            "SELECT n.id,p.presentation_json FROM npc n JOIN npc_presentation p ON p.npc_id=n.id WHERE n.campaign_id=?1"
        ).map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([&campaign.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, json) = row.map_err(|error| error.to_string())?;
            let echoed_native = supplied.npcs.remove(&id);
            let raw: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            validation::validate_artwork_raw_version(version, "npc", &raw)?;
            let saved: NpcPresentation = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            if !saved.native_faction_affiliations
                && saved
                    .factions
                    .iter()
                    .any(|link| link.classification.is_some())
            {
                return Err("Stored faction membership lacks authoritative ownership.".into());
            }
            if let Some(npc) = campaign.npcs.iter_mut().find(|npc| npc.id == id) {
                // Compare original image bytes rather than hydrated URL vs stored asset reference.
                let same =
                    |old: &Option<NpcImage>, new: &Option<NpcImage>| -> Result<bool, String> {
                        match (old, new) {
                            (Some(old), Some(new)) => Ok(old == new
                                || (old.kind == new.kind
                                    && old.url.starts_with("assets/")
                                    && assets::read_image_data_url(&old.url, folder)?
                                        == new.url.as_str())),
                            (None, None) => Ok(true),
                            _ => Ok(false),
                        }
                    };
                if saved.gm_banner_focal.is_some() && same(&saved.banner, &npc.presentation.banner)?
                {
                    npc.presentation.gm_banner_focal = saved.gm_banner_focal;
                }
                if saved.gm_portrait_focal.is_some()
                    && same(&saved.portrait, &npc.presentation.portrait)?
                {
                    npc.presentation.gm_portrait_focal = saved.gm_portrait_focal;
                }
            } else if saved.has_gm_focal() {
                return Err(
                    "Legacy snapshot would remove an NPC with private GM artwork metadata.".into(),
                );
            }
            // A native edit can itself have been undone and saved. A stale
            // explicit native echo must not become ordinary legacy links
            // after the fields are stripped, even if ownership is now false.
            if saved.native_faction_affiliations || echoed_native {
                let npc = campaign.npcs.iter_mut().find(|npc| npc.id == id).ok_or(
                    "Legacy snapshot would remove an NPC with native faction affiliations.",
                )?;
                npc.presentation.factions = saved.factions;
                npc.presentation.native_faction_affiliations = saved.native_faction_affiliations;
            }
        }
    }
    if table_exists(&connection, "faction")? {
        let mut statement = connection
            .prepare("SELECT id,record_json FROM faction WHERE campaign_id=?1")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([&campaign.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, json) = row.map_err(|error| error.to_string())?;
            supplied.factions.remove(&id);
            let raw: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            validation::validate_artwork_raw_version(version, "faction", &raw)?;
            let saved: Faction = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            if id != saved.id {
                return Err("Faction ID does not match its stored ID.".into());
            }
            if let Some(faction) = campaign
                .factions
                .iter_mut()
                .find(|faction| faction.id == id)
            {
                faction.structure = saved.structure;
                faction.gm_banner = saved.gm_banner;
            } else if saved.structure.is_some() || saved.gm_banner.is_some() {
                return Err("Legacy snapshot would remove a faction with native structure.".into());
            }
        }
    }
    if !supplied.is_empty() {
        return Err("Use the native app to author faction affiliations or structure.".into());
    }
    Ok(())
}

fn reconcile_legacy_thread_origins(
    folder: &Path,
    campaign: &mut Campaign,
    supplied: Vec<Option<thread_origin::ThreadOriginRef>>,
) -> Result<(), String> {
    let mut saved = HashMap::new();
    let path = folder.join("campaign.sqlite");
    if path.is_file() {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|error| error.to_string())?;
        if table_exists(&connection, "story_thread")? {
            let mut statement = connection
                .prepare("SELECT id,record_json FROM story_thread WHERE campaign_id=?1")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&campaign.id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|error| error.to_string())?;
            for row in rows {
                let (id, json) = row.map_err(|error| error.to_string())?;
                let thread: StoryThread =
                    serde_json::from_str(&json).map_err(|error| error.to_string())?;
                if id != thread.id {
                    return Err("Story thread ID does not match its stored ID.".into());
                }
                if let Some(origin) = &thread.origin_ref {
                    origin.validate()?;
                }
                saved.insert(id, thread.origin_ref);
            }
        }
    }
    for (thread, origin) in campaign.threads.iter_mut().zip(supplied) {
        if let Some(previous) = saved.remove(&thread.id) {
            thread.origin_ref = previous;
        } else if origin.is_some() {
            return Err("Use the native app to author thread origin links or campaign.saveCopy to copy them.".into());
        }
    }
    Ok(())
}

fn load_lifecycle(
    connection: &Connection,
    id: &str,
) -> Result<record_lifecycle::RecordLifecycle, String> {
    if !table_exists(connection, "record_lifecycle")? {
        return Ok(Default::default());
    }
    connection
        .query_row(
            "SELECT lifecycle_json FROM record_lifecycle WHERE campaign_id=?1",
            [id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
        .transpose()
        .map(|value| value.unwrap_or_default())
}

fn reject_legacy_archived_write(folder: &Path, id: &str) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    // A legacy snapshot cannot enforce archived read-only records or prevent
    // accidental removal. Refuse writes rather than silently rewriting them.
    if !load_lifecycle(&connection, id)?.is_empty() {
        return Err(
            "This campaign contains archived records. Use the native app to edit or restore them."
                .into(),
        );
    }
    Ok(())
}

fn load_knowledge(
    connection: &Connection,
    id: &str,
) -> Result<party_knowledge::PartyKnowledge, String> {
    if !table_exists(connection, "party_knowledge")? {
        return Ok(Default::default());
    }
    connection
        .query_row(
            "SELECT knowledge_json FROM party_knowledge WHERE campaign_id=?1",
            [id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
        .transpose()
        .map(|value| value.unwrap_or_default())
}

fn load_player_links(connection: &Connection, id: &str) -> Result<player_links::Reveals, String> {
    if !table_exists(connection, "player_link_reveals")? {
        return Ok(Default::default());
    }
    connection
        .query_row(
            "SELECT reveals_json FROM player_link_reveals WHERE campaign_id=?1",
            [id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
        .transpose()
        .map(|value| value.unwrap_or_default())
}

fn reconcile_legacy_knowledge(folder: &Path, campaign: &mut Campaign) -> Result<(), String> {
    let path = folder.join("campaign.sqlite");
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    campaign.party_knowledge = load_knowledge(&connection, &campaign.id)?;
    if table_exists(&connection, "location")? {
        let mut statement = connection
            .prepare("SELECT record_json FROM location WHERE campaign_id=?1")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&campaign.id], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for row in rows {
            let previous: Location = serde_json::from_str(&row.map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            if let Some(location) = campaign.locations.iter_mut().find(|l| l.id == previous.id) {
                location.party_knowledge = previous.party_knowledge;
            }
        }
    }
    Ok(())
}

/// A legacy snapshot can delete active records (including replacing an old
/// ID with a new one in the same collection). If a native checkpoint exists,
/// conservatively mark its held maps stale in the same transaction as actual
/// record removal. This does not rerasterize or rewrite assets, and ordinary
/// legacy edits retain the prior raw checkpoint exactly.
fn invalidate_checkpoint_on_record_removal(
    transaction: &Transaction<'_>,
    campaign: &Campaign,
) -> Result<(), String> {
    let checkpoint = transaction
        .query_row(
            "SELECT checkpoint_json FROM presentation_checkpoint WHERE campaign_id=?1",
            [&campaign.id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(checkpoint) = checkpoint else {
        return Ok(());
    };

    // Identity only: no image hydration or full previous dossier is needed.
    // The migration has already installed all these tables, so absent
    // historical collections contribute no rows.
    let mut current = HashSet::new();
    macro_rules! ids {
        ($list:ident, $kind:literal) => {
            current.extend(
                campaign
                    .$list
                    .iter()
                    .map(|record| ($kind, record.id.as_str())),
            );
        };
    }
    ids!(npcs, "npc");
    ids!(locations, "location");
    ids!(factions, "faction");
    ids!(threads, "thread");
    ids!(sessions, "session");
    ids!(maps, "map");
    ids!(items, "item");
    ids!(creature_definitions, "creatureDefinition");
    ids!(creature_instances, "creatureInstance");
    ids!(scenes, "scene");

    let mut statement = transaction
        .prepare(
            "SELECT 'npc', id FROM npc WHERE campaign_id=?1
         UNION ALL SELECT 'location', id FROM location WHERE campaign_id=?1
         UNION ALL SELECT 'faction', id FROM faction WHERE campaign_id=?1
         UNION ALL SELECT 'thread', id FROM story_thread WHERE campaign_id=?1
         UNION ALL SELECT 'session', id FROM session_record WHERE campaign_id=?1
         UNION ALL SELECT 'map', id FROM map_record WHERE campaign_id=?1
         UNION ALL SELECT 'scene', id FROM scene_record WHERE campaign_id=?1
         UNION ALL SELECT 'item', json_extract(item.value, '$.id')
             FROM item_catalog AS catalog, json_each(catalog.items_json) AS item
             WHERE catalog.campaign_id=?1
         UNION ALL SELECT 'creatureDefinition', json_extract(definition.value, '$.id')
             FROM creature_catalog AS catalog, json_each(catalog.definitions_json) AS definition
             WHERE catalog.campaign_id=?1
         UNION ALL SELECT 'creatureInstance', json_extract(instance.value, '$.id')
             FROM creature_catalog AS catalog, json_each(catalog.instances_json) AS instance
             WHERE catalog.campaign_id=?1",
        )
        .map_err(|error| error.to_string())?;
    let mut rows = statement
        .query([&campaign.id])
        .map_err(|error| error.to_string())?;
    let mut removed = false;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        let kind = row.get::<_, String>(0).map_err(|error| error.to_string())?;
        let id = row.get::<_, String>(1).map_err(|error| error.to_string())?;
        if !current.contains(&(kind.as_str(), id.as_str())) {
            removed = true;
            break;
        }
    }
    drop(rows);
    drop(statement);
    if !removed && !checkpoint.contains("\"links\"") {
        return Ok(());
    }
    // Deserialize without hydrating: checkpoint images are immutable stored
    // asset references. Unknown/malformed shapes fail closed on destructive
    // writes rather than preserving a potentially stale public checkpoint.
    let mut checkpoint: presenter::Checkpoint = presenter::Checkpoint::decode(&checkpoint)
        .map_err(|error| {
            format!("Cannot safely invalidate the existing Presenter checkpoint: {error}")
        })?;
    let link_invalidated = checkpoint.invalidate_legacy_links(campaign)?;
    if (removed && checkpoint.invalidate_legacy_map_frames()) || link_invalidated {
        transaction
            .execute(
                "UPDATE presentation_checkpoint SET checkpoint_json=?1 WHERE campaign_id=?2",
                params![
                    serde_json::to_string(&checkpoint).map_err(|error| error.to_string())?,
                    campaign.id
                ],
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn write_transaction(transaction: &Transaction<'_>, campaign: &Campaign) -> Result<(), String> {
    let existing: Option<String> = transaction
        .query_row("SELECT id FROM campaign LIMIT 1", [], |row| row.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    if existing.as_deref().is_some_and(|id| id != campaign.id) {
        return Err("This package belongs to another campaign.".into());
    }
    if existing.is_some()
        && transaction
            .query_row("SELECT COUNT(*) FROM campaign", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(|e| e.to_string())?
            != 1
    {
        return Err("Campaign database contains unexpected records.".into());
    }
    if existing.is_some() {
        invalidate_checkpoint_on_record_removal(transaction, campaign)?;
    }
    transaction.execute("INSERT INTO campaign (id,name,schema_version,created_at,updated_at,section,sidebar_width,sidebar_open)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
        ON CONFLICT(id) DO UPDATE SET name=excluded.name,schema_version=excluded.schema_version,
        updated_at=excluded.updated_at,section=excluded.section,sidebar_width=excluded.sidebar_width,sidebar_open=excluded.sidebar_open",
        params![campaign.id, campaign.name, campaign.schema_version, campaign.created_at, campaign.updated_at,
            campaign.section, campaign.sidebar.width, campaign.sidebar.open as i32]).map_err(|e| e.to_string())?;
    transaction.execute(
        "INSERT INTO campaign_settings (campaign_id,statblock_field_set_json) VALUES (?1,?2)
         ON CONFLICT(campaign_id) DO UPDATE SET statblock_field_set_json=excluded.statblock_field_set_json",
        params![campaign.id, serde_json::to_string(&campaign.statblock_field_set).map_err(|e| e.to_string())?],
    ).map_err(|e| e.to_string())?;
    transaction.execute("INSERT INTO player_link_reveals (campaign_id,reveals_json) VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET reveals_json=excluded.reveals_json",params![campaign.id,serde_json::to_string(&campaign.player_link_reveals).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
    transaction.execute("INSERT INTO party_knowledge (campaign_id,knowledge_json) VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET knowledge_json=excluded.knowledge_json",params![campaign.id,serde_json::to_string(&campaign.party_knowledge).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
    transaction.execute("INSERT INTO record_lifecycle (campaign_id,lifecycle_json) VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET lifecycle_json=excluded.lifecycle_json",params![campaign.id,serde_json::to_string(&campaign.record_lifecycle).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
    transaction
        .execute(
            "INSERT INTO party_inventory (campaign_id,inventory_json) VALUES (?1,?2)
         ON CONFLICT(campaign_id) DO UPDATE SET inventory_json=excluded.inventory_json",
            params![
                campaign.id,
                serde_json::to_string(&campaign.inventory).map_err(|e| e.to_string())?
            ],
        )
        .map_err(|e| e.to_string())?;
    transaction.execute(
        "INSERT INTO item_catalog (campaign_id,items_json,fields_json) VALUES (?1,?2,?3)
         ON CONFLICT(campaign_id) DO UPDATE SET items_json=excluded.items_json,fields_json=excluded.fields_json",
        params![campaign.id, serde_json::to_string(&campaign.items).map_err(|e| e.to_string())?,
            serde_json::to_string(&campaign.item_fields).map_err(|e| e.to_string())?],
    ).map_err(|e| e.to_string())?;
    transaction.execute(
        "INSERT INTO creature_catalog (campaign_id,definitions_json,instances_json) VALUES (?1,?2,?3)
         ON CONFLICT(campaign_id) DO UPDATE SET definitions_json=excluded.definitions_json,instances_json=excluded.instances_json",
        params![campaign.id,
            serde_json::to_string(&campaign.creature_definitions).map_err(|e| e.to_string())?,
            serde_json::to_string(&campaign.creature_instances).map_err(|e| e.to_string())?],
    ).map_err(|e| e.to_string())?;
    transaction
        .execute(
            "DELETE FROM scene_record WHERE campaign_id=?1",
            [&campaign.id],
        )
        .map_err(|e| e.to_string())?;
    for (index, scene) in campaign.scenes.iter().enumerate() {
        transaction.execute("INSERT INTO scene_record (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
            params![scene.id,campaign.id,index as i64,serde_json::to_string(scene).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
    }
    transaction
        .execute("DELETE FROM npc WHERE campaign_id = ?1", [&campaign.id])
        .map_err(|e| e.to_string())?;
    for (index, npc) in campaign.npcs.iter().enumerate() {
        transaction
            .execute(
                "INSERT INTO npc (id,campaign_id,name,sort_order) VALUES (?1,?2,?3,?4)",
                params![npc.id, campaign.id, npc.name, index as i64],
            )
            .map_err(|e| e.to_string())?;
        transaction
            .execute(
                "INSERT INTO npc_notes (npc_id,document_json) VALUES (?1,?2)",
                params![
                    npc.id,
                    serde_json::to_string(&npc.notes).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;
        transaction
            .execute(
                "INSERT INTO npc_presentation (npc_id,presentation_json) VALUES (?1,?2)",
                params![
                    npc.id,
                    serde_json::to_string(&npc.presentation).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;
    }
    transaction
        .execute("DELETE FROM location WHERE campaign_id=?1", [&campaign.id])
        .map_err(|e| e.to_string())?;
    for (index, location) in campaign.locations.iter().enumerate() {
        transaction
            .execute(
                "INSERT INTO location (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
                params![
                    location.id,
                    campaign.id,
                    index as i64,
                    serde_json::to_string(location).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;
    }
    transaction
        .execute(
            "DELETE FROM story_thread WHERE campaign_id=?1",
            [&campaign.id],
        )
        .map_err(|e| e.to_string())?;
    for (index, thread) in campaign.threads.iter().enumerate() {
        transaction.execute(
            "INSERT INTO story_thread (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
            params![thread.id, campaign.id, index as i64, serde_json::to_string(thread).map_err(|e| e.to_string())?],
        ).map_err(|e| e.to_string())?;
    }
    transaction
        .execute(
            "DELETE FROM session_record WHERE campaign_id=?1",
            [&campaign.id],
        )
        .map_err(|e| e.to_string())?;
    for (index, session) in campaign.sessions.iter().enumerate() {
        transaction
            .execute(
                "INSERT INTO session_record (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
                params![session.id, campaign.id, index as i64, serde_json::to_string(session).map_err(|e| e.to_string())?],
            )
            .map_err(|e| e.to_string())?;
    }
    transaction
        .execute("DELETE FROM faction WHERE campaign_id=?1", [&campaign.id])
        .map_err(|e| e.to_string())?;
    for (index, faction) in campaign.factions.iter().enumerate() {
        transaction
            .execute(
                "INSERT INTO faction (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
                params![
                    faction.id,
                    campaign.id,
                    index as i64,
                    serde_json::to_string(faction).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;
    }
    transaction
        .execute(
            "DELETE FROM map_record WHERE campaign_id=?1",
            [&campaign.id],
        )
        .map_err(|e| e.to_string())?;
    for (index, map) in campaign.maps.iter().enumerate() {
        transaction.execute("INSERT INTO map_record (id,campaign_id,sort_order,record_json) VALUES (?1,?2,?3,?4)",
            params![map.id, campaign.id, index as i64, serde_json::to_string(map).map_err(|e| e.to_string())?]).map_err(|e| e.to_string())?;
    }
    transaction
        .execute("DELETE FROM workspace_state", [])
        .map_err(|e| e.to_string())?;
    if let Some(workspace) = &campaign.workspace {
        transaction
            .execute(
                "INSERT INTO workspace_state (state_key,value_json) VALUES ('workspace',?1)",
                [serde_json::to_string(workspace).map_err(|e| e.to_string())?],
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn read_campaign(folder: &Path) -> Result<Campaign, String> {
    if folder.extension().and_then(|ext| ext.to_str()) != Some("campaign") {
        return Err("Choose a folder ending in .campaign.".into());
    }
    let _lock = super::storage::lock_package(folder)?;
    let connection = Connection::open_with_flags(
        folder.join("campaign.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| e.to_string())?;
    let version: i32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if !(1..=30).contains(&version) {
        return Err(format!("Unsupported campaign database version {version}."));
    }
    let mut statement = connection.prepare("SELECT id,name,schema_version,created_at,updated_at,section,sidebar_width,sidebar_open FROM campaign").map_err(|e| e.to_string())?;
    let campaign_row = statement
        .query_row([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, f64>(6)?,
                row.get::<_, i32>(7)? != 0,
            ))
        })
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("Campaign database has no campaign record.")?;
    let (id, name, schema_version, created_at, updated_at, section, width, open) = campaign_row;
    validate_legacy_checkpoint_version(&connection, &id, i64::from(version))?;
    let statblock_field_set = if table_exists(&connection, "campaign_settings")? {
        connection
            .query_row(
                "SELECT statblock_field_set_json FROM campaign_settings WHERE campaign_id=?1",
                [&id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
            .transpose()?
            .unwrap_or_default()
    } else {
        StatblockFieldSet::default()
    };
    let has_npc_presentation = table_exists(&connection, "npc_presentation")?;
    let mut statement = connection.prepare("SELECT npc.id,npc.name,npc_notes.document_json FROM npc JOIN npc_notes ON npc_notes.npc_id=npc.id WHERE npc.campaign_id=?1 ORDER BY npc.sort_order").map_err(|e| e.to_string())?;
    let npcs = statement
        .query_map([&id], |row| {
            let notes_json: String = row.get(2)?;
            let notes: Vec<Value> = serde_json::from_str(&notes_json).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(Npc {
                id: row.get(0)?,
                name: row.get(1)?,
                notes,
                presentation: NpcPresentation::default(),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut npcs = npcs;
    if has_npc_presentation {
        let mut statement = connection.prepare(
            "SELECT npc_presentation.npc_id,npc_presentation.presentation_json FROM npc_presentation JOIN npc ON npc.id=npc_presentation.npc_id WHERE npc.campaign_id=?1"
        ).map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut saved_presentations = HashMap::new();
        for row in rows {
            let (npc_id, json) = row.map_err(|e| e.to_string())?;
            let raw: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            validation::validate_artwork_raw_version(i64::from(version), "npc", &raw)?;
            saved_presentations.insert(
                npc_id,
                serde_json::from_value::<NpcPresentation>(raw).map_err(|e| e.to_string())?,
            );
        }
        for npc in &mut npcs {
            if let Some(presentation) = saved_presentations.remove(&npc.id) {
                npc.presentation = presentation;
            }
        }
        if !saved_presentations.is_empty() {
            return Err("Campaign contains presentation data for an unknown NPC.".into());
        }
    }
    let workspace_json: Option<String> = connection
        .query_row(
            "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let workspace = workspace_json
        .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
        .transpose()?;
    let mut locations = Vec::new();
    if table_exists(&connection, "location")? {
        let mut statement = connection
            .prepare("SELECT id,record_json FROM location WHERE campaign_id=?1 ORDER BY sort_order")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (record_id, json) = row.map_err(|e| e.to_string())?;
            let location: Location = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            if location.id != record_id {
                return Err("Location record ID does not match its stored ID.".into());
            }
            locations.push(location);
        }
    }
    let mut factions = Vec::new();
    if table_exists(&connection, "faction")? {
        let mut statement = connection
            .prepare("SELECT id,record_json FROM faction WHERE campaign_id=?1 ORDER BY sort_order")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (record_id, json) = row.map_err(|e| e.to_string())?;
            let raw: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            validation::validate_artwork_raw_version(i64::from(version), "faction", &raw)?;
            let faction: Faction = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            if faction.id != record_id {
                return Err("Faction record ID does not match its stored ID.".into());
            }
            factions.push(faction);
        }
    }
    let inventory = if table_exists(&connection, "party_inventory")? {
        let json: Option<String> = connection
            .query_row(
                "SELECT inventory_json FROM party_inventory WHERE campaign_id=?1",
                [&id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        json.map(|value| serde_json::from_str(&value).map_err(|e| e.to_string()))
            .transpose()?
            .unwrap_or_default()
    } else {
        PartyInventory::default()
    };
    let mut maps = Vec::new();
    if table_exists(&connection, "map_record")? {
        let mut statement = connection
            .prepare(
                "SELECT id,record_json FROM map_record WHERE campaign_id=?1 ORDER BY sort_order",
            )
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (record_id, json) = row.map_err(|e| e.to_string())?;
            let map: CampaignMap = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            if map.id != record_id {
                return Err("Map record ID does not match its stored ID.".into());
            }
            maps.push(map);
        }
    }
    let mut threads = Vec::new();
    if table_exists(&connection, "story_thread")? {
        let mut statement = connection
            .prepare(
                "SELECT id,record_json FROM story_thread WHERE campaign_id=?1 ORDER BY sort_order",
            )
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (record_id, json) = row.map_err(|e| e.to_string())?;
            let thread: StoryThread = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            if thread.id != record_id {
                return Err("Story thread ID does not match its stored ID.".into());
            }
            threads.push(thread);
        }
    }
    let mut sessions = Vec::new();
    if table_exists(&connection, "session_record")? {
        let mut statement = connection
            .prepare(
                "SELECT id,record_json FROM session_record WHERE campaign_id=?1 ORDER BY sort_order",
            )
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (record_id, json) = row.map_err(|e| e.to_string())?;
            let session: CampaignSession =
                serde_json::from_str(&json).map_err(|e| e.to_string())?;
            if session.id != record_id {
                return Err("Session record ID does not match its stored ID.".into());
            }
            sessions.push(session);
        }
    }
    let (items, item_fields) = if table_exists(&connection, "item_catalog")? {
        let row: Option<(String, String)> = connection
            .query_row(
                "SELECT items_json,fields_json FROM item_catalog WHERE campaign_id=?1",
                [&id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match row {
            Some((items, fields)) => (
                serde_json::from_str(&items).map_err(|e| e.to_string())?,
                serde_json::from_str(&fields).map_err(|e| e.to_string())?,
            ),
            None => (Vec::new(), Vec::new()),
        }
    } else {
        (Vec::new(), Vec::new())
    };
    let (creature_definitions, creature_instances) = load_creature_catalog(&connection, &id)?;
    let scenes = load_scenes(&connection, &id)?;
    let party_knowledge = load_knowledge(&connection, &id)?;
    let record_lifecycle = load_lifecycle(&connection, &id)?;
    let player_link_reveals = load_player_links(&connection, &id)?;
    let mut campaign = Campaign {
        player_link_reveals,
        party_knowledge,
        record_lifecycle,
        format: "ttrpg-campaign".into(),
        schema_version,
        id,
        name,
        created_at,
        updated_at,
        statblock_field_set,
        npcs,
        locations,
        maps,
        factions,
        threads,
        sessions,
        creature_definitions,
        creature_instances,
        scenes,
        inventory,
        items,
        item_fields,
        workspace,
        section,
        sidebar: Sidebar { width, open },
    };
    note_mentions::validate_version(i64::from(version), &campaign)?;
    campaign.validate()?;
    scene::hydrate_library(&mut campaign.scenes, folder)?;
    for item in &mut campaign.items {
        items::transform_item_image(item, folder, false)?;
    }
    for definition in &mut campaign.creature_definitions {
        transform_statblock_image(&mut definition.statblock, folder, false)?;
    }
    for instance in &mut campaign.creature_instances {
        transform_statblock_image(&mut instance.statblock, folder, false)?;
    }
    for npc in &mut campaign.npcs {
        for node in &mut npc.notes {
            transform_images(node, folder, false)?;
        }
        transform_presentation_images(&mut npc.presentation, folder, false)?;
    }
    for location in &mut campaign.locations {
        transform_location_image(location, folder, false)?;
    }
    for faction in &mut campaign.factions {
        transform_faction_image(faction, folder, false)?;
    }
    for thread in &mut campaign.threads {
        for node in thread
            .current_situation
            .iter_mut()
            .chain(thread.gm_possibilities.iter_mut())
        {
            transform_images(node, folder, false)?;
        }
    }
    for session in &mut campaign.sessions {
        for node in session
            .where_left_off
            .iter_mut()
            .chain(session.prep.iter_mut())
            .chain(session.happened.iter_mut())
            .chain(session.summary.iter_mut())
        {
            transform_images(node, folder, false)?;
        }
        for beat in &mut session.beats {
            for node in &mut beat.notes {
                transform_images(node, folder, false)?;
            }
        }
    }
    for map in &mut campaign.maps {
        let mut image = serde_json::to_value(&map.image).map_err(|e| e.to_string())?;
        transform_images(&mut image, folder, false)?;
        map.image = serde_json::from_value(image).map_err(|e| e.to_string())?;
    }
    Ok(campaign)
}

pub(super) fn table_exists(connection: &Connection, name: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [name],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
}

/// Owns campaign-package reads and writes backed by SQLite and the assets directory.
pub struct CampaignRepository;

impl CampaignRepository {
    pub fn save(folder: &Path, campaign: Campaign) -> Result<(), String> {
        write_campaign(folder, campaign)
    }

    pub fn load(folder: &Path) -> Result<Campaign, String> {
        read_campaign(folder)
    }
}
