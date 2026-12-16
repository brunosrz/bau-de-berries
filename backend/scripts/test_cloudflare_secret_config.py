import unittest

from cloudflare_secret_config import atproto_secret_sources, preview_worker_names


class CloudflareSecretConfigTests(unittest.TestCase):
    def test_production_and_preview_secrets_are_separate(self):
        production = atproto_secret_sources()
        preview = atproto_secret_sources("bau-de-berries-api-pr-46")
        self.assertEqual(production["ATPROTO_JWT_SECRET"], "ATPROTO_JWT_SECRET")
        self.assertEqual(preview["ATPROTO_JWT_SECRET"], "ATPROTO_PREVIEW_JWT_SECRET")
        self.assertEqual(
            preview["ATPROTO_REPO_SIGNING_SECRET"], "ATPROTO_PREVIEW_REPO_SIGNING_SECRET"
        )
        self.assertEqual(preview["FCM_SERVICE_ACCOUNT_JSON"], "FCM_PREVIEW_SERVICE_ACCOUNT_JSON")
        self.assertEqual(production["ATPROTO_PLC_ROTATION_SECRET"], "ATPROTO_PLC_ROTATION_SECRET")
        self.assertNotIn("ATPROTO_PLC_ROTATION_SECRET", preview)
        self.assertEqual(preview["OZONE_THREAT_SIGNAL_SECRET"], "PREVIEW_OZONE_THREAT_SIGNAL_SECRET")
        self.assertEqual(preview["CONTACT_HASH_SECRET"], "PREVIEW_CONTACT_HASH_SECRET")
        self.assertEqual(preview["TWILIO_AUTH_TOKEN"], "PREVIEW_TWILIO_AUTH_TOKEN")
        self.assertTrue(set(production.values()).isdisjoint(preview.values()))
        self.assertEqual(preview["ATPROTO_STREAM_API_TOKEN"], "ATPROTO_PREVIEW_STREAM_API_TOKEN")

    def test_rejects_unrecognized_worker_names(self):
        for name in ("other-worker", "bau-de-berries-api-pr-0", "bau-de-berries-api-pr-46-extra"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                atproto_secret_sources(name)

    def test_only_selects_existing_open_and_local_previews(self):
        workers = [
            {"name": "bau-de-berries-api-pr-46"},
            {"name": "bau-de-berries-api-pr-45"},
            {"name": "bau-de-berries-api-pr-1212"},
            {"name": "bau-de-berries-api"},
            {"name": "bau-de-berries-api-pr-46-extra"},
            {},
        ]
        self.assertEqual(
            preview_worker_names(workers, {46}),
            ["bau-de-berries-api-pr-1212", "bau-de-berries-api-pr-46"],
        )


if __name__ == "__main__":
    unittest.main()
