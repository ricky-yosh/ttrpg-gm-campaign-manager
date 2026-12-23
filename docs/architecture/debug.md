# What may Debug do to a campaign?

[Architecture](README.md) · **Development only.** The [Debug CLI](../../cmd/labtool/main.blood) prepares disposable cases on a [lab owner](../../cmd/labowner/main.blood). The [ordinary CLI](../../cmd/campaign/README.md) exercises the same campaign operations as a user.

Build both configurations from the [beta guide](../beta.md#building-and-checking-changes). The test launcher passes a private control socket and a fresh data socket to each Debug command. Only help works on its own. Try the named rollback case from the repository root.

```sh
build/dev/campaign-debug --help
PYTHONPATH=tests python3 -B -m unittest -v lab.test_debug.Debug.test_j2_s6_fault_targets_one_write
```

Use [Trial](../../tests/lab/host.py) to explore the command set from a development checkout. This example creates a new scratch package, seeds the small `clue-v1` recipe and arms one operation. Leaving the block discards the unused arm and the fixture.

```sh
PYTHONPATH=tests python3 -B - <<'PY'
from lab.host import Trial
with Trial() as trial:
    trial.clue()
    print(trial.arm("k9"))
PY
```

## Disposable setup

The harness creates a private scratch root per trial for the package, runtime and diagnostics. Bind a separate inherited test channel to this launch, owner instance, package and epoch. Accept only harness-created targets. Reject supplied paths, escaping links, unrelated sessions and stale bindings before access. Only Debug help lists test commands. No SQL, arbitrary patches, script execution or Presenter authority. An intentional restart keeps the scratch data. Bind a fresh channel to the new owner nonce and recheck package and epoch. The previous channel and all arms expire. On final teardown, including cancellation or failure, stop processes and clean scratch data.

- `campaign-debug seed large-v1 --seed 17` generates linked records in bounded groups via the usual guarded commands. Pin the recipe, seed, counts and expected relationships. Resolve symbolic names to allocated IDs each run.
- A prebuilt fixture, if needed, is a hash-pinned, closed synthetic package including schema, sidecars and media. Clone and check it through [normal admission](migration.md#format-and-compatibility). For [quarantine tests](save.md#failure-semantics) prepare a named variant such as `missing-required-map` on a separate offline clone.

## One named fault

`campaign-debug arm save.before_commit --key k9` targets one fresh operation in that trial. The harness holds the channel open across Debug invocations while the regular CLI submits the edit. After validation and transactional writes, fail just before commit and use the normal rollback and [error path](save.md#failure-semantics). Consume once. Clear any unused arm on harness disconnect, owner restart or teardown. Never persist it. Record arm and hit separately in the test trace. A missed hit proves nothing about rollback.

Only the test build includes that handler and hook. Exclude Debug, fixtures and seed tools, inherited test channels, fault hooks, [verification tools](verification.md) including `pkg/verify`, model, process driver, runner, replay artifacts and any Tear host, GM adapter and substitute display from distribution. If trialing [binary profiles](../research/codec-wire.md#inspect-without-collecting-campaign-traffic), also exclude their test inspector and capture hooks. Keep the production GM control channel separate. Neither a flag nor a claimed role can enable them. Even in development the ordinary socket rejects Debug. [Prove release denial](diagnostic-checks.md#release-boundary) independently of generated replay.

Next → [Generated fault trial](presenter-checks.md#using-debug-for-setup) · [Setup check](diagnostic-checks.md#disposable-setup) · [Matrix](matrix.md#debug-and-diagnostics)
