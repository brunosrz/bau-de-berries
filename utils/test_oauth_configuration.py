import unittest

from oauth_configuration import incomplete_oauth_pairs


class OAuthConfigurationTests(unittest.TestCase):
    def test_empty_and_complete_pairs_are_allowed(self):
        self.assertEqual(incomplete_oauth_pairs({}), [])
        self.assertEqual(incomplete_oauth_pairs({
            "GITHUB_OAUTH_CLIENT_ID": "id",
            "GITHUB_OAUTH_CLIENT_SECRET": "secret",
        }), [])

    def test_partial_pairs_are_reported_without_values(self):
        self.assertEqual(incomplete_oauth_pairs({
            "GITHUB_OAUTH_CLIENT_ID": "id",
            "GITHUB_OAUTH_CLIENT_SECRET": "  ",
            "GOOGLE_OAUTH_CLIENT_SECRET": "secret",
        }), ["GOOGLE", "GITHUB"])
