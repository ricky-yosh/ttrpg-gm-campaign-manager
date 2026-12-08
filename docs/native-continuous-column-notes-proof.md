# Native continuous private paragraph runs inside columns

**Status:** verified bounded nested-column slice (RN-02/RN-03/RN-05/RN-06/RN-09)
on `rust/native-parity`, extending the
[root paragraph proof](native-continuous-rich-note-proof.md).
No original campaign, physical display, or platform input method was used.

## Exact editing boundary

Continuous run discovery now follows the existing validated structural
block-container route through recognized `column_group` or `columnGroup`
and their direct `column` children, including bounded nested groups.
One selected run is confined to one exact root or column parent and its
adjacent strictly canonical paragraphs. Opaque nodes, images, unknown
marks/attributes, false or empty marked leaves, mentions, lists and their
children are barriers, not traversable editor containers. The chooser
distinguishes root and column paths; it never concatenates sibling columns.
Traversal is capped at 4096 recognized structural nodes, 16 column-path
indices, 64 choices, and the existing per-run/per-paragraph text budgets.

The local structural patch is parent-scoped instead of root-only. Existing
explicit root range operations still use the empty parent path. A
continuous Keep requires the unchanged owner and mount lease, exact
structure epoch, complete document fingerprint and exact raw run in the
validated parent; only that raw sibling range is replaced. Undo/Redo
preserve the exact inverse and remap retained structural paths in the
same parent. Column members, widths, group/column metadata, other roots,
other columns, private media/opaque values and false-mark barriers are
not reconstructed. Keep remains local; owner Apply and campaign Save
remain explicit and distinct.

## Focused tests

All previous continuous tests plus the new nested-choice and actual Rune
viewport-resize/owner-history tests passed: **8/8**, direct pinned test
process exit 0, with the exact existing sibling host.

- Test executable SHA-256:
  `e5bdebee652ce5cbab8f819228123560b45be9fc840e18a06c98d34ea2f34949`
- `/tmp/native-parity-rich-columns/unit-rechecked.log` SHA-256:
  `a56621f323e2ac2eca965587efb2be8287e05ab9397c80cf084fef317243ca53`

The first direct invocation printed the same 8/8 but had an inconsistent
outer command exit status; its log remains at
`/tmp/native-parity-rich-columns/unit.log`
(`684d1216d932bd1971ee09f0686441189190b13982a178805da4884bc36951c6`).
The separate recheck explicitly recorded the actual process exit 0.
The nested path selection test includes a nested alias group, sibling
columns, false mark barriers, and invalid opaque/list/wrong-column path
refusal. The actual Rune test replaces a two-paragraph left-column run
with one marked paragraph while retaining an exact right column,
metadata, opaque sibling and false-mark sibling; owner-local Undo and
Redo recover both exact raw documents.

## Actual X11 proof

The exact third combined development pair contains the reviewed nested
editor changes along with the current acknowledged Presenter mode
transition and other parity slices. This is a focused result for this
scenario, not a claim about every other combined change. Both native
launches used their real, direct sibling host without a test fixture or
host proxy; executable identities were unchanged after the run.

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-note-continuous-x11.py \
  /tmp/native-parity-third-pair/campaign-native /tmp/native-parity-rich-columns/first --columns
```

| Evidence | SHA-256 |
| --- | --- |
| General host `campaign` | `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9` |
| Native GUI `campaign-native` | `92472255434b2763f5441a1c0f0005f0df94f1fa56b40764422aac3550fbc02d` |
| Verifier | `ebe017512f9d2ca9367a9cbb352489d0eba6cc4b8c788deac3ed02c53d8e4577` |
| Shared X11 helper | `ca12e58800f15d6a01472f107510e41a740cf52d06ca729611ce4fc1abed993e` |
| Presenter mode helper | `92e9ed1e904501576f23693406128f0e19871fdb834667fba1128315e2802092` |
| `first/report.json` | `ad16c44cd5857970c1bc857f1c0f92e6d0258a9d049642ef14228e478dc81ca2` |
| `first/clipboard.json` | `7390f590179c23fcea6e9fe54d609504956ee60adb6eb50586ae87c8beb39a3f` |
| Both independent fresh readbacks | `ff6f753d8789c5855d738585ec1bd785b5ca35ed14268aab351e21ed23569be1` |
| Actual narrow edited GM screenshot | `10d696d9a4d8a13bf8bf774d0ac8579013ab47c53e19229a0950b11f46afacef` |
| Actual restored wide GM screenshot | `44026615b79006e24f946a7b9086b7f7066c7fee3609efe56dca5a86466d201a` |

**PASS, exit 0.** The synthetic note offered distinct root, left-column
and right-column run choices, with no input until an exact choice.
Selecting the left column exposed exactly its two paragraphs, not the
root/right/opaque/false content. A replacement was discarded back to
the original leaves. Actual native Ctrl+A/U/C produced correct marked
HTML and plain text on the private X11 OS clipboard; Ctrl+X/Ctrl+Z and
Ctrl+V exercised native Cut/Undo and marked paste.

The GM NPC dossier changed from a 1900-pixel wide window to an actual
1100-pixel stacked window. The exact pending left-column input remained
mounted and editable; typing a visible narrow suffix and Undo restored
the exact text. Returning to the wide dossier retained the same draft.
Keep produced one owner-local history edit; Undo/Redo, owner Apply and
explicit Save followed. The exact saved left-column marks changed;
root note, right column, 42%/58% stored widths, group/column metadata,
opaque and false-mark siblings, and the untouched NPC remained identical
to the synthetic baseline. Independent whole-campaign CLI readback and
fresh GUI reopen passed. The private payload never appeared in the
player accessibility tree. Four held player frame captures (before,
after Keep, after Apply, after Save) each had SHA-256
`9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`.
The public-only projection remained exact; fresh Presenter was stopped
and Live null.

The original root-variant journey was also rerun on the **same third
pair**, now explicitly choosing the root run after the acknowledged
Presenter entry and deliberate GM return. Exit 0; exact raw root marks
changed, both column widths/content and opaque/false-mark siblings
remained unchanged, the same four held PNGs matched, and independent
fresh CLI/GUI readback passed. The retained
`/tmp/native-parity-rich-columns/root-recheck/report.json` SHA-256 is
`b2620fe481d20e50a6a188582e95726e9433dc12567b754fb8a51908d59396f0`;
the two identical readback JSON files have SHA-256
`61b48f62c6ab509799a95ec81601d2500e34920858bb27410602baa296897e46`.

## Remaining boundaries

This extends continuous editing within one recognized column, not across
columns or unsupported nested layouts. Arbitrary column width
authoring, continuous heading/list/quote and inline mention/link
editing, image resizing and rich RTF fidelity remain separate gaps.
The narrow viewport interaction above does not replace real desktop IME,
screen reader, keyboard-only complete traversal, representative existing
campaign, physical projector, or release acceptance. Preserve the
legacy behavior reference until those gates pass.
