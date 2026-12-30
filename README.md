![Campaign GM](docs/campaign-gm.svg)

<p align="center"><strong>A private workspace for game masters with a built-in presenter view for players</strong></p>

<p align="center">
  <a href="#build-from-source">Get started</a> ·
  <a href="docs/builds.md">Build guide</a> ·
  <a href="cmd/campaign/README.md">CLI</a> ·
  <a href="https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues">Issues</a> ·
  <a href="LICENSE">Apache 2.0</a>
</p>

Campaign GM brings your notes, NPCs, maps and puzzles together in one private
workspace where you can prepare and run tabletop RPG sessions offline.
Use the built-in presenter view to show players exactly what you choose
to share in a separate, read-only window.

When the party discovers a hidden passage, preview the reveal and publish
it to the player window. Pause the view to keep the map on screen while
you look up what’s waiting on the other side.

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

Found a bug or have an idea? [Open an issue](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues/new).
We don’t accept outside pull requests. See [how to report an issue](CONTRIBUTING.md).
