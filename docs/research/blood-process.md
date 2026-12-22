# Can Blood shrink an input sent to a real child?

[Release checks](blood-verification.md) · **Yes, in an ordinary native test
that owns its tape.** This is a disposable toolchain probe. Campaign GM
still needs [Gate E](../architecture/presenter-checks.md#qualification-and-replay).

## Why use a local tape?

The [test schema](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/compiler/query/close/test_schema.blood#L149-L151)
requires the VM for a tape parameter. [Engine selection](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/compiler/runner/selected_test_exec.blood#L167-L191)
requires native execution for host effects. On the [same Mac](blood-macos.md)
a `test "echo" (seed: u64, mut t: std.Tape)` calling
`std.sys.Process.run` through `std.sys.Host` was refused under
`blood test -k echo --engine native --seed 0` with exit 2 and
`host effects require native execution`. Release mode also refused it.

## Reproduce the positive control

In the disposable `probe` directory from the [release checks](blood-verification.md#reproduce-the-release-checks),
run `blood new child` and add the package to the workspace.

```sh
echo 'Workspace { members: ["pkg/verify", "child"] }' > workspace.blood
```

Add these fields inside `child/package.blood` using the [test dependency](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/pkg/csv/package.blood)
pattern. Keep process access in tests.

```blood
    test_deps: [Dep { name: "verify" }]
    test_caps: [.Process]
```

Append this test to `child/main.blood`. Use a fixed failing tape. Slot zero
specifies the length of the argument list, with each argument drawn from
0, 1 or 2. The synthetic failure is an adjacent `1 2` in the child reply. Each valid candidate starts a new process.

```blood
test "external" {
    provide { std.sys.Host } {
        let original = std.Tape.replaying_strict([4, 0, 1, 2, 0])
        let c = verify.ShrinkCursor.new(original, 192)
        loop {
            let .Some(t) = c.next_candidate() else { break () }
            t.spans.clear()
            let count = t.pick(8)
            let cmd = std.sys.command("/bin/echo")
            for _ in 0..count {
                let start = t.at
                let n = t.pick(3)
                t.mark(0, start)
                std.sys.arg(mut cmd, "$n")
            }
            if t.rejected || t.draw_limit_triggered || std.tape.check_exact(t) is .Some {
                c.record_reject()
                continue
            }
            let out = std.sys.Process.run(cmd)?
            if out.stdout.contains("1 2") {
                let _ = c.record_tape(move t)
            } else { c.record_reject() }
        }
        assert c.stats().accepted > 0 && !c.stats().exhausted
        let token = std.tape.replay_token("echo", 0, c.best().draws)
        assert token == "bt1_4_echo_0_2_1_2"
        for _ in 0..2 {
            let replay = std.tape.decode_token(token)?
            assert replay.suite == "echo" && replay.seed == 0
            let t = std.Tape.replaying_strict(replay.draws)
            let cmd = std.sys.command("/bin/echo")
            let count = t.pick(8)
            for _ in 0..count {
                let n = t.pick(3)
                std.sys.arg(mut cmd, "$n")
            }
            assert std.tape.check_exact(t) is .None
            let out = std.sys.Process.run(cmd)?
            assert out.stdout == "1 2\n"
        }
    }
}
```

On 2026-12-22, `BLOOD_NO_VERDICT_CACHE=1 blood test child -k external --engine native`
passed 1/1. Repeating with `--release` in place of `--engine native` also
passed 1/1. `blood check child` passed and `blood lint child` had zero findings.
The test reduced `0 1 2 0` to `1 2` and decoded the
[driver token](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/std/tape.blood#L451-L484)
twice. Both fresh children returned `1 2`. The test itself consumed the token.
`blood test --replay` expects a matching runner test.

This demonstrates shrinking an argument list and capturing one reply per child.
It leaves multi-command sessions, identity matching across multiple failures, inherited
channels, database reset and complete output observation unverified.

Next → [Real process contract](../architecture/presenter-checks.md#drive-real-processes) · [Verification](../architecture/verification.md)
