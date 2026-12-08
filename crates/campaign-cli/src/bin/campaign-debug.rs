//! Development-only deterministic diagnostics. Never accepts campaign paths.
use campaign_core::campaign::{Clock, IdSource, Session};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> String {
        "2026-01-01T00:00:00Z".into()
    }
}

#[derive(Default)]
struct FixtureIds(AtomicU64);
impl IdSource for FixtureIds {
    fn next_id(&self) -> String {
        format!("fixture-{}", self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

fn session() -> Session {
    Session::with_dependencies(Box::new(FixedClock), Box::new(FixtureIds::default()))
}

fn require(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

async fn self_test() -> Result<Value, Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let package = folder.path().join("fixture.campaign");
    let occupied = folder.path().join("occupied.campaign");
    std::fs::create_dir(&occupied)?;
    std::fs::write(occupied.join("sentinel"), "synthetic existing data")?;

    let mut app = session();
    let created = app
        .execute(
            "campaign.new",
            json!({"name": "Synthetic diagnostic", "expectedRevision": 0}),
        )
        .await?;
    require(
        created["campaign"]["id"] == "fixture-1",
        "Unexpected fixture ID",
    )?;
    let npc = app
        .execute(
            "npc.create",
            json!({"name":"Fixture NPC","expectedRevision":1}),
        )
        .await?;
    require(npc["npc"]["id"] == "fixture-2", "Unexpected NPC ID")?;
    let before = app.inspect();
    require(
        before["campaign"]["createdAt"] == "2026-01-01T00:00:00Z"
            && before["campaign"]["updatedAt"] == "2026-01-01T00:00:00Z",
        "Unexpected fixture timestamp",
    )?;
    let history = app.execute("history.status", json!({})).await?;

    // Exercise the real validation and persistence boundaries, rather than
    // adding failure switches to the distributed core or public RPC catalog.
    let stale = app
        .execute(
            "npc.create",
            json!({"name":"Rejected","expectedRevision":1}),
        )
        .await
        .err()
        .ok_or("Stale write unexpectedly succeeded")?;
    require(
        stale.code == "conflict"
            && stale.expected_revision == Some(1)
            && stale.actual_revision == Some(2),
        "Unexpected stale-write error",
    )?;
    let save_error = app
        .execute(
            "campaign.save",
            json!({"path":occupied,"expectedRevision":2}),
        )
        .await
        .err()
        .ok_or("Occupied destination unexpectedly accepted")?;
    require(
        save_error.code == "storage",
        "Unexpected occupied-destination error",
    )?;
    require(app.inspect() == before, "Rejected action changed campaign")?;
    require(
        app.execute("history.status", json!({})).await? == history,
        "Rejected action changed history",
    )?;
    require(
        std::fs::read_to_string(occupied.join("sentinel"))? == "synthetic existing data",
        "Rejected save changed occupied destination",
    )?;

    app.execute(
        "campaign.save",
        json!({"path":package,"expectedRevision":2}),
    )
    .await?;
    drop(app);
    let mut reopened = session();
    let reopened_state = reopened
        .execute(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        )
        .await?;
    require(
        reopened_state["campaign"] == before["campaign"],
        "Synthetic campaign failed save/reopen comparison",
    )?;
    drop(reopened);
    folder.close()?;

    Ok(json!({
        "diagnostic": "synthetic-round-trip",
        "status": "passed",
        "checks": ["deterministic-fixture", "stale-revision-rejection",
            "occupied-destination-rejection", "state-and-history-preservation",
            "save-and-reopen", "temporary-fixture-cleanup"]
    }))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command] if command == "self-test" => match self_test().await {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        },
        [command] if command == "--help" || command == "-h" => {
            println!("campaign-debug self-test — development-only synthetic diagnostics (no campaign path accepted)");
        }
        _ => {
            eprintln!("Usage: campaign-debug self-test");
            std::process::exit(2);
        }
    }
}
