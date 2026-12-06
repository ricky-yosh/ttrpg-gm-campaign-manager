//! Typed client for the existing, newline-delimited campaign JSON-RPC host.
//! The feasibility app deliberately creates only unsaved synthetic data.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

pub struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

#[derive(Deserialize)]
struct Response<T> {
    jsonrpc: String,
    id: u64,
    result: Option<T>,
    error: Option<RpcError>,
}

#[derive(Deserialize)]
struct RpcError {
    code: i64,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewCampaign<'a> {
    name: &'a str,
    expected_revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateNpc<'a> {
    name: &'a str,
    expected_revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelectNpc<'a> {
    npc_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateNpc<'a> {
    npc_id: &'a str,
    expected_revision: u64,
    presentation: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<Value>,
}

#[derive(Deserialize)]
pub struct Revision {
    pub revision: u64,
}

#[derive(Deserialize)]
pub struct NpcResponse {
    pub revision: u64,
    pub npc: NpcRecord,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NpcRecord {
    pub id: String,
    pub name: String,
    pub notes: Value,
    pub presentation: Value,
}

// A deliberately strict, owned player DTO. GM records cannot be passed into a
// player window, even by mistake, and unexpected projection fields fail decoding.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PublicNpcCard {
    pub kind: CardKind,
    pub name: String,
    pub description: String,
    pub portrait_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CardKind {
    Npc,
}

impl Client {
    pub fn start() -> Result<Self, String> {
        let path = std::env::var_os("CAMPAIGN_HOST")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/debug")
                    .join(format!("campaign{}", std::env::consts::EXE_SUFFIX))
            });
        let mut child = Command::new(&path)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| {
                format!(
                    "Could not start {}: {error}. Build campaign-cli or set CAMPAIGN_HOST.",
                    path.display()
                )
            })?;
        // Both pipes are guaranteed by the explicit Stdio configuration.
        let input = child.stdin.take().expect("piped stdin");
        let output = child.stdout.take().expect("piped stdout");
        Ok(Self {
            child,
            input: Some(input),
            output: BufReader::new(output),
            next_id: 1,
        })
    }

    fn call<P: Serialize, T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: P,
    ) -> Result<T, String> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or("Request identifier overflow.")?;
        let request = json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params});
        let input = self.input.as_mut().ok_or("Host input is closed.")?;
        writeln!(input, "{request}").map_err(|error| error.to_string())?;
        input.flush().map_err(|error| error.to_string())?;
        let mut line = String::new();
        if self
            .output
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Err("Campaign host closed unexpectedly.".into());
        }
        let response: Response<T> = serde_json::from_str(&line)
            .map_err(|error| format!("Invalid response for {method}: {error}"))?;
        if response.id != id || response.jsonrpc != "2.0" {
            return Err(format!("Unexpected response envelope for {method}."));
        }
        match (response.result, response.error) {
            (Some(result), None) => Ok(result),
            (None, Some(error)) => Err(format!("{method}: {} ({})", error.message, error.code)),
            _ => Err(format!("Invalid response result/error for {method}.")),
        }
    }

    pub fn new_fixture(&mut self) -> Result<Revision, String> {
        self.call(
            "campaign.new",
            NewCampaign {
                name: "Lantern Crossing (synthetic)",
                expected_revision: 0,
            },
        )
    }

    pub fn create_npc(
        &mut self,
        name: &str,
        revision: u64,
        description: &str,
        private_note: &str,
    ) -> Result<NpcResponse, String> {
        let created: NpcResponse = self.call(
            "npc.create",
            CreateNpc {
                name,
                expected_revision: revision,
            },
        )?;
        self.update_description(
            &created.npc,
            created.revision,
            description,
            Some(json!([{"type":"p", "children":[{"text":private_note}]}])),
        )
    }

    pub fn npc(&mut self, id: &str) -> Result<NpcResponse, String> {
        self.call("npc.get", SelectNpc { npc_id: id })
    }

    pub fn public_card(&mut self, id: &str) -> Result<PublicNpcCard, String> {
        self.call("presentation.npc", SelectNpc { npc_id: id })
    }

    pub fn update_description(
        &mut self,
        npc: &NpcRecord,
        revision: u64,
        description: &str,
        notes: Option<Value>,
    ) -> Result<NpcResponse, String> {
        // Preserve all backend-owned presentation fields. Only the public
        // description is changed; the host performs revision checks/validation.
        let mut presentation = npc.presentation.clone();
        let fields = presentation
            .as_object_mut()
            .ok_or("Invalid NPC presentation returned by host.")?;
        fields.insert("playerDescription".into(), json!(description));
        self.call(
            "npc.update",
            UpdateNpc {
                npc_id: &npc.id,
                expected_revision: revision,
                presentation,
                notes,
            },
        )
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // This host is exclusively owned by the proof app; closing stdin ends
        // its unsaved campaign. Never attach to or stop another GM process.
        self.input.take();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_player_dto_rejects_private_fields() {
        let result = serde_json::from_value::<PublicNpcCard>(json!({
            "kind":"npc","name":"Public","description":"Public","portraitUrl":null,
            "notes":"Private"
        }));
        assert!(result.is_err());
    }

    #[test]
    fn fixture_uses_real_host_projection_and_revision_validation() {
        let mut client = Client::start().unwrap();
        let revision = client.new_fixture().unwrap().revision;
        let created = client
            .create_npc("Synthetic NPC", revision, "Public", "PRIVATE_FIXTURE")
            .unwrap();
        let card = client.public_card(&created.npc.id).unwrap();
        assert_eq!(card.description, "Public");
        assert!(
            client
                .update_description(&created.npc, revision, "Rejected", None)
                .is_err()
        );
        let updated = client
            .update_description(&created.npc, created.revision, "Edited public", None)
            .unwrap();
        let readback = client.npc(&created.npc.id).unwrap();
        assert_eq!(readback.revision, updated.revision);
        assert_eq!(readback.npc.notes, created.npc.notes);
        assert_eq!(
            client.public_card(&created.npc.id).unwrap().description,
            "Edited public"
        );
    }
}
