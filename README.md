![Campaign GM](docs/campaign-gm.svg)

<p align="center"><strong>An offline tabletop RPG campaign manager for macOS</strong></p>

<p align="center">
  <a href="#build-from-source">Get started</a> ·
  <a href="docs/builds.md">Build guide</a> ·
  <a href="cmd/campaign/README.md">CLI</a> ·
  <a href="https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues">Issues</a> ·
  <a href="LICENSE">Apache 2.0</a>
</p>

Keep your NPCs, maps, notes and puzzles together on your Mac. When the party
reaches a hidden passage, preview the reveal and publish it to a separate,
read-only player display. Pause the view while you prepare what comes next.

## Build from source

On an Apple Silicon Mac with Xcode Command Line Tools, Git and Python 3,
run these commands from the repository root.

```sh
scripts/bootstrap-blood.sh
scripts/blood pkg fetch
BLOOD_JOBS=1 scripts/build.sh release
open "build/Campaign GM.app"
```

The app uses Blood v0.0.28. Linux supports the headless campaign owner and CLI.

## Try a first session

Leave the projector disconnected and existing campaigns and backups closed.
Choose a local folder, enter **River Crossing** and select **Create and open**.
In **NPCs**, choose **New NPC** and add a ferryman who knows about the passage.
Save, then reopen the campaign to find him again.

## Contributing

Use disposable campaigns with made-up data. Run a focused check such as
`scripts/test.sh pkg/presenter` and see the [native trials](tests/native/README.md)
for integration checks. Keep private campaign content out of public reports.
