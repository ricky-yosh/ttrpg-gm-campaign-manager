"""Protect the intentionally separate headless and GUI Cargo workspaces."""
from pathlib import Path
import json
import subprocess
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]


def manifest(path: Path) -> dict:
    with path.open("rb") as stream:
        return tomllib.load(stream)


class WorkspaceBoundaryTests(unittest.TestCase):
    def test_root_workspace_is_headless(self) -> None:
        root = manifest(ROOT / "Cargo.toml")
        workspace = root["workspace"]
        self.assertEqual(
            workspace["members"],
            ["crates/campaign-core", "crates/campaign-cli", "crates/campaign-media"],
        )
        self.assertIn("ttrpg-gm-cm-app/src-tauri", workspace["exclude"])
        self.assertTrue((ROOT / "apps/campaign-native/Cargo.lock").is_file())

        metadata = json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--format-version=1", "--all-features", "--locked"],
                cwd=ROOT,
                text=True,
            )
        )
        packages = {package["id"]: package for package in metadata["packages"]}
        nodes = {
            node["id"]: {dependency["pkg"] for dependency in node["deps"]}
            for node in metadata["resolve"]["nodes"]
        }
        pending = list(metadata["workspace_members"])
        reachable: set[str] = set()
        while pending:
            package_id = pending.pop()
            if package_id in reachable:
                continue
            reachable.add(package_id)
            pending.extend(nodes.get(package_id, set()) - reachable)

        excluded = {
            package["name"]
            for package_id, package in packages.items()
            if package_id in reachable
            and package["name"].lower() in {"rune", "rune-kit", "tauri", "tauri-build", "wgpu", "winit"}
        }
        self.assertFalse(excluded, f"GUI dependencies entered the headless package graph: {excluded}")

    def test_native_gui_owns_an_isolated_workspace(self) -> None:
        native = manifest(ROOT / "apps/campaign-native/Cargo.toml")
        self.assertIn("workspace", native)
        self.assertEqual(native["package"]["name"], "campaign-native")
        self.assertTrue((ROOT / "apps/campaign-native/Cargo.lock").is_file())

    def test_debug_binary_is_opt_in(self) -> None:
        cli = manifest(ROOT / "crates/campaign-cli/Cargo.toml")
        debug = next(
            target
            for target in cli["bin"]
            if target["name"] == "campaign-debug"
        )
        self.assertIn("development-diagnostics", debug["required-features"])
        self.assertNotIn("development-diagnostics", cli["features"].get("default", []))
        self.assertEqual(cli["package"]["default-run"], "campaign")


if __name__ == "__main__":
    unittest.main()
