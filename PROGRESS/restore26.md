# Where does a restored editor go if its window fails?

[Progress](README.md) · [Q03](../docs/architecture/matrix.md#q03) · [Q59](../docs/architecture/matrix.md#q59) · [J2-U.5](../docs/architecture/workspace-checks.md#native-hosts)

**Recover the original slot when it still exists. Otherwise retain the
editor and let the GM choose.** A delayed Dock action cannot choose a
new destination on the GM’s behalf.

## Debian 13 x86-64, Blood 0.0.26

At `e1a16030` run `scripts/test.sh pkg/desktop pkg/routing`.
212/212 passed, including five focused J2-U.5 checks. See
`dev-evidence/dec29/blood26/joined/place4-{target,unit,full}.log` beside the
checkout. The wrapper reported four lint advisories.

- [Two detached editors](../pkg/desktop/layout_recovery_tests.blood)
  reopen in fresh desktop state with different saved positions. A deleted
  target has no old name. An eligible peer retains the new draft, range,
  command search and Rune focus during recovery. Saving the layout excludes
  draft and record contents. Output stays stopped.
- With no surviving tab neighbour the original editor remains unavailable.
  An old Dock click after switching workspaces is inert. A fresh choice
  returns the session editor to the selected pane.
- [Synthetic display roles](../pkg/routing/routing_tests.blood) cover
  reorder, changed screen ID, role reassignment, loss and absence of a
  confirmed private screen. [Earlier checks](restore-layout25.md) cover
  bad files, wrong epoch and fresh record access.

## Boundary

The first Linux attempt (`088f9a4b`, `place1-unit.log` in the same folder)
referenced Mac-only `cgm_route_release` and omitted a topology field. [Window recovery](../pkg/desktop/host_lifecycle.blood)
now separates native retirement from the same subsequent transition.
The headless fixture starts that transition after marking the host retired.
It supplies no evidence of OS open failure detection, native release,
a fresh process or a real denied read. Keep [Mac return and physical
routing](../docs/architecture/display.md#physical-checks) separate.
