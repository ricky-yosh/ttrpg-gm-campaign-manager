# Which map edits may the ordinary CLI make?

[Architecture](README.md) · [Q14](matrix.md#q14) · [Q54](matrix.md#q54) · [Q55](matrix.md#q55) · [Source audit](../audit/maps.md)

**Accepted, qualification pending.** An authorized ordinary caller can
inspect, edit and reverse private map work. The [owner](owner.md) enforces
each operation independently. See [private map permissions](../../cmd/campaign/README.md#private-map-permissions)
for delegated CLI sessions and the [source audit](../audit/maps.md#where-access-can-leak)
for the baseline.

### Caller and policy

The owner checks the local IPC peer and binds sessions to the private
installation, package, campaign, epoch and owner instance. By default the
local account is one caller. A client may request fewer capabilities.
Other processes on that account retain the same local trust. This does
not protect against code with direct access to the account or its files.

Only inherited GM control with linked GM data can inspect or change the
policy (`access.status`, `access.restrict`), issue a delegation
(`access.grant`) or withdraw one (`access.revoke`). The package stores the
mode and policy generation. Switching modes expires ordinary connections,
pending replies, subscriptions, transfers, cursors and proofs. After a
restricted restart only discovery and GM launch remain available without
a fresh delegation. Every delegation is held by that owner until revoked,
the mode changes or the owner exits.

In the private GM window, Settings sends `access.status` with an empty
object and `access.restrict` with the confirmed `restricted` boolean.
`access.grant` carries a list of capability names, a list of rules and
`handoff: true`. Check the reviewed request and the host generation before
sending. The owner returns the caller ID and a one-use pipe path. The pipe
lives under the account's protected runtime directory. The proof exists
only in memory. Reading consumes its bytes. The owner closes and removes
the pipe on delivery, revocation, policy change or exit. Unclaimed grants
expire in two minutes or on control loss. A new lock winner retires stale
names after a crash. An inherited controller that already has a private
recipient can request the binding directly. `access.revoke` uses only the
caller ID. No ordinary endpoint issues, revokes or restores grants.

Use exact operation and stable target IDs in each rule. An omitted field
covers that target's fields. An omitted version covers the history of that
target. Media grants always name a version. A delegation cannot request
control or a full feed. The owner binds retry receipts to the original
caller, policy, negotiated grants and rules. Only the owner-issued binding
may resume the same delegated caller on a new connection. The actor label
is descriptive. Eligibility changes require an explicit trusted Save over
the inherited channel and cannot be restored by reversing history.

## From discovery to commit

Before offering restricted map access, bind each connection to a verified
caller, package, campaign, owner instance and epoch. A grant is a revocable permission. Intersect negotiated
capabilities with current owner policy for that caller, operation, object,
fields, endpoints and permitted use. Reject unprovable scope. A requested
capability, local account, actor label, opaque ID, digest, key or session
proof alone cannot confer a grant. Do not let opening a new full connection
escape a restriction. A shared full-account identity can act only as that account. Never claim isolation between its clients. Keep the [local trust boundary](owner.md#lifetime-and-authority).

Filter connected help, methods and descriptions separately for **each**
action below, including each read and each reversal. A grouped CLI or shared
RPC envelope must still distinguish its variants. Publish closed schemas,
required rights, guards, units, limits, effects, errors and retry semantics.
Label offline reference as static. Check the same rules for direct RPC,
stdio, aliases, grouped edits and GM data calls. Never emulate narrow reads
by fetching a complete snapshot and hiding rows in the client.

Require `state.read` for referenced state and `state.write` for record
changes, each with the specific permission above. Check both sides of a
move, every affected object and all required dependencies. Guard relevant
versions including membership and absence. Resolve hidden constraints
internally and refuse without disclosing restricted values or existence.

| Independently authorized operations | Required scope in addition to the operation |
| --- | --- |
| List, inspect, get versions or fetch changes | Only permitted maps, views, fields and links. Recheck each page. Withhold raw feeds unless authorized in full. |
| Create, rename, recalibrate, link, unlink or delete a map | Map, relevant geometry, old and new links and dependents. No implicit removal or reinterpretation of art, fog or structures. Ordinary writes cannot set eligibility, including via `publicImage`. |
| Create, update or remove a pin, token or fog record. Move a pin or token. Reveal or conceal saved fog. | Specific map, marker or mask, linked endpoints and geometry. Keep [gesture guards](map-edits.md#commit-and-reverse) on every route. |
| Create, rename, group, ungroup, reorder, reparent, show, hide, lock, unlock or remove an empty row | [Tree](map-layers.md#choose-an-edit-target), affected paths, children and insertion point. Moving a row grants no unlock. Reordering needs no upload. |
| Place, duplicate, move, transfer or detach artwork | Placement, layers, bounds and exact admitted [source](source-art.md) version with use rights. No implied access to other copies. |
| Paint or erase | [Leaf, footprint and tiles](terrain.md#commit-or-cancel), prior contents and retained restrictions. Paint also needs the selected texture version. Both require media write even on a deduplication hit. |
| Import, upload, attach or replace | Check destination and source rights separately. Require `media.write` for admission, uploads and [replacement](rpc.md#private-image-replacement). Attaching existing art requires authorized use. A completed upload grants no attach right. |
| Read metadata, read pixels or export | Distinct rights per use and version. No access to siblings sharing a digest. No raw terrain tile export. |
| Transfer chunks or release a hold | Recheck direction, read or write scope, owner, caller, connection, range and limits on each part. Release only one’s own hold, even when denied further reads. |
| Inspect status, reconcile a receipt, Undo or Redo | Scope each to its target. For an inverse require current permission for that direction and underlying change, including affected objects, retained values, references and media. Reject an entire mixed group if any operation is forbidden. Never infer rights from authorship or stack position. |

For a private map link, guard the source record and both sets of references.
Require read access and the link or unlink operation on **both** the record
and map, including on grouped writes and inverses. A grouped write also
requires the corresponding record write. Compare positions among retained
references. Moving a retained map requires both directions. Adding or removing
another link alone does not move it. A dedicated link command changes only
map references in a prep or note links list, or the encounter’s map field.
A [proposal](record-proposals.md) cannot bypass these grants.

Media use, reading bytes, writing bytes and export are distinct. Check
`media.write` for every tile mutation including both reversal directions.
Authorize internal tile reads by map, leaf, coordinate and version. Check
source reads by asset and version. A digest only checks integrity. No generic
lookup, write, batch, deletion, receipt or history route may bypass these rules.

Bind [receipts](save.md#commit-protocol) to the caller and original authority
requirements, operation and exact request in this campaign and epoch.
Reauthorize before lookup, retry or disclosure, including historical scope.
Do not leak saved request content, unauthorized revisions, restricted versions or
foreign keys in responses or conflicts. A narrow caller needs a bounded
permitted result or refusal. Keep the full [watch](rpc.md#catalog-boundaries)
closed unless every value and revision is authorized.
An exact authorized retry returns the saved result before fresh version
checks. Reject changed input. A new write or inverse must pass fresh guards
at serialization, including after background work. Reverse one retained
group with a fresh key. Redo targets its Undo. Never restore eligibility
or approval by replay. Reconcile lost replies without repeating an effect.
Reattach with a proven binding and current grants. No replay across epochs.

On revocation stop pending work, invalidate affected views, readers, caches
and cursors, and deny further disclosure. Recheck before committing or
returning a result. A committed group remains committed. Only an authorized
caller can recover its receipt. Preserve unrelated drafts during [catch-up](sync.md).

Private writes never publish. Reserve eligibility, review, [Live Play](live-play.md)
and display controls for trusted GM actions. [Structural proposals](map-tools.md)
remain separate and proposed. Scope site, search, propose, inspect and
cancel independently to the approved plot, examples or own offer. No ordinary
Apply, structural reversal, self-approval, eligibility change or control.
A map grant confers no offline backup, [collection](history.md#old-map-images)
or Settings authority.

## Scoped map checks

- **J2-S.11** Pending. On matching Linux and Mac builds use disposable maps,
  two callers, duplicate art and a second campaign. Start with flat maps,
  media, pins, tokens, fog, history and control denials. For **each operation**
  compare static reference, connected help, catalog and schema with
  direct RPC and real CLI results. Grant just that operation and required
  inputs. Require the exact permitted result. Remove each required right
  separately, including a destination, media read, media write and inverse.
  Test broad grants alone, mismatched proofs, foreign targets, keys and digests,
  forged roles, generic edits and control requests. Require no disclosure,
  effect or player traffic on denial.
  - Race revocation with a page, chunk, prepared edit, inverse and lost reply.
    Compare both orders, exact retries, changed payloads under one key, stale guards,
    reconnect and epoch change. Check one authorized effect and receipt or
    none, no partial group and no access through stale handles.
  - Reuse the same permission table for every layer operation under [J1-M.11](map-art-checks.md#watermill-fixture), paint under [J1-M.13](map-art-checks.md#stroke-oracle) and proposed structures under [J2-M.4 and J2-M.6](map-authoring-checks.md#tools-and-the-open-window). Record each extension under its own ID. A flat-map pass cannot qualify a missing tool.
  - With Map open on Mac, observe a CLI edit and each inverse once. Check
    hit targets, camera, draft, focus, conflict, disconnect and resync
    with a flat map first, then [Watermill](map-art-checks.md#watermill-fixture) for layers. Inspect the
    ordered player sink both running and paused. Record per-action evidence
    and blocked paths. Verify ordinary writes cannot confer eligibility by
    toggling scan flags or copying a digest. Mix a permitted map move with
    a protected structural change. Deny the entire group. On a separate
    fixture committed by the GM try ordinary Undo and Redo against a
    protected group. For Redo have the GM Undo first. Refuse both
    ordinary calls, preserving the stacks. No qualification until binding and policy are in place.

Next → [Service checks](service-checks.md#scope-and-visibility) · [Transparent artwork](source-art.md) · [Private and public input](map-edits.md)
