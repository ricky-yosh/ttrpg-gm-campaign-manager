# Can the GM read a session beside the Map?

[Progress](README.md) · [Q05](../docs/architecture/matrix.md#q05) · [J2-U.7](../docs/architecture/workspace-checks.md#editors)

**The Linux retake preserves the Map and restores the visual hierarchy of the notes.**
Compare [UX-08](../docs/design/ux-workspaces.md#ux08),
[session reading and editing](../docs/design/README.md#d31) and
[UX-29](../docs/design/ux-editors.md#ux29).
This is a private editor. Reading, editing and cancelling a close do
not change the paused publication or reviewed Next.

## Read and edit

[Reading](../pkg/gmforms/prep.blood) uses the shared section and reading
styles for the lead and body of blank-separated paragraphs. It does not
assign meaning to a lead line. The stored text, private status, public
fields and real links remain distinct. One paragraph retains its full
accessible label. [Return to Edit](../pkg/gmforms/prep_tests.blood)
checks the same selection, draft and exact text sent to Save.

On Debian 13 x86-64, Blood 0.0.25, compare the synthetic Briar Glen
session under `dev-evidence/dec28/visual/`.

- `sheets/split-read-d.jpg` used one undifferentiated block.
  `sheets/prep-reading25a.jpg` restored the hierarchy. Review caught the
  filled Edit button. Design 31 reserves that emphasis for Save.
- `sheets/prep-reading25b.jpg` and `read-notes-25b/recording.mp4`
  (`b8426b39`, Rune offscreen at 1600 × 1000, 1×) show the outlined
  command, the dirty edit, the Close decision and Cancel. The clip
  keeps 20 timed frames. See `frames.tsv` and `captures.sha` alongside it.
- `studio/prep25-reading{1,2}.log` under the evidence root
  record 71/71 forms tests on `b8426b39` and `e3debed7`. The latter
  replaces the loop with Blood’s native `for … else` expression.

[Short panes](choices25.md#short-split-panes), native composition,
VoiceOver and [Mac comparison](../tests/native/mac-comparison.md)
require their own evidence.
