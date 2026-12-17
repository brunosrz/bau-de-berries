import json
import subprocess
import unittest
from unittest.mock import patch

from cloudflare_auth import merge_environment, resolve_cloudflare_token


class CloudflareAuthTests(unittest.TestCase):
    def test_environment_precedence(self):
        self.assertEqual(
            merge_environment({"A": "file", "B": "file"}, {"A": "", "B": "shell"}, {"B": "arg"}),
            {"A": "file", "B": "arg"},
        )

    @patch("cloudflare_auth.subprocess.run")
    def test_explicit_token_takes_precedence(self, run):
        self.assertEqual(
            resolve_cloudflare_token({"CLOUDFLARE_API_TOKEN": " explicit "}, "wrangler", "."),
            "explicit",
        )
        run.assert_not_called()

    @patch("cloudflare_auth.subprocess.run")
    def test_uses_local_session_without_persisting_it(self, run):
        run.return_value.stdout = json.dumps({"type": "oauth", "token": "session"})
        self.assertEqual(resolve_cloudflare_token({}, "wrangler", "."), "session")

    @patch("cloudflare_auth.subprocess.run")
    def test_missing_or_invalid_session_is_reported_as_absent(self, run):
        run.side_effect = subprocess.CalledProcessError(1, "wrangler")
        self.assertEqual(resolve_cloudflare_token({}, "wrangler", "."), "")
        run.side_effect = None
        run.return_value.stdout = "invalid"
        self.assertEqual(resolve_cloudflare_token({}, "wrangler", "."), "")


if __name__ == "__main__":
    unittest.main()
