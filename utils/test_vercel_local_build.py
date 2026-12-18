import json
import tempfile
import unittest
from pathlib import Path

from vercel_local_build import (
    deployment_failure_message, local_vercel_config, missing_build_tools, vercel_build_cache,
    validate_prebuilt_sources,
)


class LocalVercelBuildTests(unittest.TestCase):
    def test_cache_restores_original_link_and_output_on_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / ".git").mkdir()
            cache = root / ".vercel"
            cache.mkdir()
            (cache / "project.json").write_text("original")
            with self.assertRaises(RuntimeError):
                with vercel_build_cache(root):
                    self.assertFalse((cache / "project.json").exists())
                    (cache / "project.json").write_text("temporary")
                    raise RuntimeError("build failed")
            self.assertEqual((cache / "project.json").read_text(), "original")

    def test_preserves_project_configuration_and_removes_temporary_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "vercel.json").write_text(
                json.dumps({"buildCommand": "build", "rewrites": [{"source": "/a"}]}),
                encoding="utf-8",
            )
            with local_vercel_config(root) as config:
                data = json.loads(config.read_text())
                self.assertEqual(data["installCommand"], "true")
                self.assertEqual(data["buildCommand"], "build")
                self.assertEqual(data["rewrites"], [{"source": "/a"}])
            self.assertFalse(config.exists())
            self.assertNotIn("installCommand", json.loads((root / "vercel.json").read_text()))

    def test_removes_config_on_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(RuntimeError):
                with local_vercel_config(directory) as config:
                    raise RuntimeError("build failed")
            self.assertFalse(config.exists())

    def test_prebuilt_sources_reject_workspace_directory_links(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / ".vercel/output"
            function = output / "functions/api/test.func"
            function.mkdir(parents=True)
            (output / "config.json").write_text("{}")
            source = root / "apps/social/dist/index.html"
            source.parent.mkdir(parents=True)
            source.write_text("test")
            config = function / ".vc-config.json"
            config.write_text(json.dumps({"filePathMap": {"index.html": str(source.relative_to(root))}}))
            validate_prebuilt_sources(root)
            link = root / "apps/social/node_modules/@baudeberries/api-client"
            link.parent.mkdir(parents=True)
            link.symlink_to(source.parent, target_is_directory=True)
            config.write_text(json.dumps({"filePathMap": {"client": str(link.relative_to(root))}}))
            with self.assertRaises(SystemExit):
                validate_prebuilt_sources(root)

    def test_prebuilt_sources_reject_missing_and_external_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            function = root / ".vercel/output/functions/test.func"
            function.mkdir(parents=True)
            (root / ".vercel/output/config.json").write_text("{}")
            for source in ["missing.html", "../outside", "/etc/passwd"]:
                (function / ".vc-config.json").write_text(json.dumps({"filePathMap": {"file": source}}))
                with self.assertRaises(SystemExit):
                    validate_prebuilt_sources(root)

    def test_translates_only_daily_deployment_quota(self):
        self.assertIn("cota diária", deployment_failure_message("code: api-deployments-free-per-day"))
        self.assertIsNone(deployment_failure_message("Project not found"))

    def test_detects_missing_tools_before_deploy(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertEqual(len(missing_build_tools(directory)), 4)


if __name__ == "__main__":
    unittest.main()
