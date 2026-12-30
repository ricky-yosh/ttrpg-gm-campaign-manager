# Campaign GM

Campaign GM is an offline tabletop RPG campaign manager for macOS. The GM
works privately and explicitly publishes reviewed output to a separate,
read-only player display. Linux is a headless owner and CLI target.

For a first session, disconnect the projector, choose a local folder and select **Create and open** with a new campaign name. Keep earlier campaigns and backups closed.

## Build from source

Use an Apple Silicon Mac with Xcode Command Line Tools and Python 3. The
repository pins Blood v0.0.28 and uses Git to fetch locked packages.

```sh
scripts/bootstrap-blood.sh
scripts/blood pkg fetch
BLOOD_JOBS=1 scripts/build.sh release
open "build/Campaign GM.app"
```

See [build and release instructions](docs/builds.md). A Linux headless build
contains the owner and CLI only. Development builds are ad hoc signed on macOS.

## Development

Use [GitHub Issues](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues) for planned work and bug reports. Keep campaign content out of public reports.

Run focused checks for the package you changed, then use the full uncached
qualification path at integrated milestones:

```sh
scripts/test.sh pkg/presenter
BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh
```

See the [CLI examples](cmd/campaign/README.md), [native process trials](tests/native/README.md),
and [development and release workflow](docs/builds.md).

Use disposable synthetic campaigns and fixtures for development and tests.
