"""Integration tests for protocol SQL against the complete D1 migration schema."""
import json
import sqlite3
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class ProtocolSqlTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys=ON")
        for migration in sorted((ROOT / "migrations").glob("*.sql")):
            self.db.executescript(migration.read_text())
        self.addCleanup(self.db.close)

    def account(self, name):
        self.db.execute(
            "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,age_attested_at,handle) "
            "VALUES (?,'local',?,?,CURRENT_TIMESTAMP,?)", (name, name, name, name)
        )

    def test_pending_handle_cannot_be_claimed_by_another_account(self):
        self.account("alice")
        self.account("bob")
        self.db.execute(
            "INSERT INTO atproto_handle_updates(account_id,did,handle) VALUES ('alice','did:plc:alice','newname')"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE forum_accounts SET handle='newname' WHERE id='bob'")
        self.db.execute("UPDATE forum_accounts SET handle='newname' WHERE id='alice'")
        self.db.execute("DELETE FROM atproto_handle_updates WHERE account_id='alice'")
        self.db.execute("UPDATE forum_accounts SET handle='alice' WHERE id='bob'")

    def test_signature_correlation_requires_all_accounts_and_excludes_expired(self):
        for name in ("alice", "bob", "carol"):
            self.account(name)
        dids = dict(self.db.execute("SELECT id,atproto_did FROM forum_accounts"))
        self.db.executemany(
            "INSERT INTO ozone_threat_signatures(account_id,property,value) VALUES (?,'loginIpHmacV1',?)",
            [("alice", "shared"), ("bob", "shared"), ("carol", "other")]
        )
        self.db.execute(
            "INSERT INTO ozone_threat_signatures(account_id,property,value,observed_at) VALUES ('alice','loginIpHmacV1','old',0)"
        )
        self.db.execute(
            "INSERT INTO ozone_threat_signatures(account_id,property,value) VALUES ('bob','loginIpHmacV1','old')"
        )
        sql = (ROOT / "crates/api/src/ozone_signature_correlation.sql").read_text()
        self.assertEqual(self.db.execute(sql, (json.dumps([dids["alice"], dids["bob"]]), 2)).fetchall(),
                         [("loginIpHmacV1", "shared")])
        self.assertEqual(self.db.execute(sql, (json.dumps(list(dids.values())), 3)).fetchall(), [])

    def test_topic_prefix_counts_unique_posts_and_respects_takedown(self):
        for did in ("did:plc:one", "did:plc:two"):
            self.db.execute(
                "INSERT INTO atproto_federated_repos(did,pds,rev,commit_cid,indexed_at) VALUES (?, 'https://example.com', 'rev', 'cid', CURRENT_TIMESTAMP)",
                (did,)
            )
        records = [
            {"tags": ["Rust", "rust"], "facets": [{"features": [{"$type": "app.bsky.richtext.facet#tag", "tag": "Rust"}]}]},
            {"tags": ["rustlang", "rust"]},
        ]
        for did, record in zip(("did:plc:one", "did:plc:two"), records):
            self.db.execute(
                "INSERT INTO atproto_federated_records(did,collection,rkey,cid,value_json) VALUES (?, 'app.bsky.feed.post', 'key', 'cid', ?)",
                (did, json.dumps(record))
            )
        sql = (ROOT / "crates/api/src/atproto_topic_search.sql").read_text()
        rows = self.db.execute(sql, ("", "Ru", 10)).fetchall()
        self.assertEqual(rows, [("rust", 2, 2), ("rustlang", 1, 1)])
        self.db.execute(
            "INSERT INTO atproto_subject_status(subject_key,subject_json,takedown,updated_by) VALUES ('did:plc:two','{}',1,'test')"
        )
        self.assertEqual(self.db.execute(sql, ("", "rust", 10)).fetchall(), [("rust", 1, 1)])


if __name__ == "__main__":
    unittest.main()
