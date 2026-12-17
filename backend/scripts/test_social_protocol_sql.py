"""Integration tests for protocol SQL against the complete D1 migration schema."""
import json
import re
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

    def test_chat_export_pages_are_scoped_and_hide_deleted_messages(self):
        source = (ROOT / "crates/api/src/social_chat_export.rs").read_text()
        queries = re.findall(r'"([^"]+)"', source.split("const PAGES:")[1].split("];", 1)[0])
        self.assertEqual(len(queries), 4)
        for name in ("alice", "bob", "outsider"):
            self.account(name)
        self.db.execute("INSERT INTO atproto_chat_convos(id,pair_key,created_by) VALUES ('c','a:b','alice')")
        self.db.executemany("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES ('c',?,'accepted')",
                            [("alice",), ("bob",)])
        self.db.executemany("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES (?,'c','alice','{\"text\":\"hello\"}')",
                            [(f"m{i}",) for i in range(105)])
        self.db.execute("INSERT INTO atproto_chat_hidden VALUES ('m0','bob')")
        self.db.execute("INSERT INTO atproto_chat_reactions(message_id,account_id,value) VALUES ('m1','bob','ok')")
        def page(stage, account, cursor=0):
            return self.db.execute(queries[stage], (account, str(cursor))).fetchall()
        first = page(1, "bob")
        second = page(1, "bob", first[-1][0])
        self.assertEqual((len(first), len(second)), (100, 4))
        self.assertNotIn("m0", [json.loads(line)["id"] for _, line in first + second])
        self.assertEqual(page(0, "outsider"), [])
        self.assertEqual(page(1, "outsider"), [])
        self.assertEqual(len(page(2, "bob")), 1)
        self.assertEqual(page(2, "alice"), [])
        self.db.execute("UPDATE atproto_chat_members SET status='left' WHERE account_id='bob'")
        self.assertEqual(page(1, "bob"), [])
        self.assertEqual(page(2, "bob"), [])

    def test_chat_erasure_keeps_other_accounts_and_emits_once(self):
        for name in ("alice", "bob"):
            self.account(name)
        self.db.execute("INSERT INTO atproto_chat_convos(id,pair_key,created_by) VALUES ('c','a:b','alice')")
        self.db.executemany("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES ('c',?,'accepted')",
                            [("alice",), ("bob",)])
        self.db.executemany("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES (?,'c',?,?)",
                            [("a", "alice", '{"text":"secret"}'), ("b", "bob", '{"text":"keep"}')])
        self.db.execute("INSERT INTO atproto_chat_reactions(message_id,account_id,value) VALUES ('a','bob','ok')")
        erase = "UPDATE atproto_chat_messages SET input_json='{}',deleted_at=CURRENT_TIMESTAMP WHERE sender_id='alice' AND deleted_at IS NULL"
        self.db.execute(erase)
        self.db.execute(erase)
        self.assertEqual(self.db.execute("SELECT input_json FROM atproto_chat_messages WHERE id='a'").fetchone()[0], "{}")
        self.assertEqual(json.loads(self.db.execute("SELECT input_json FROM atproto_chat_messages WHERE id='b'").fetchone()[0]), {"text": "keep"})
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_chat_reactions WHERE message_id='a'").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_chat_events WHERE kind='logDeleteMessage' AND account_id='bob'").fetchone()[0], 1)

    def test_chat_access_audit_is_idempotent_and_survives_operator_deletion(self):
        for name in ("alice", "moderator"):
            self.account(name)
        update = """INSERT INTO atproto_chat_actor_access(account_id,allowed,updated_by,reference)
            VALUES ('alice',?,'moderator',?) ON CONFLICT(account_id) DO UPDATE SET
            allowed=excluded.allowed,updated_by=excluded.updated_by,reference=excluded.reference"""
        self.db.execute(update, (0, "case-1"))
        self.db.execute(update, (0, "case-1"))
        self.db.execute(update, (1, "case-1"))
        self.assertEqual(self.db.execute(
            "SELECT allowed FROM atproto_chat_actor_access_audit ORDER BY id").fetchall(), [(0,), (1,)])
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(update, (2, "case-2"))
        self.db.execute("DELETE FROM forum_accounts WHERE id='moderator'")
        self.assertEqual(self.db.execute(
            "SELECT updated_by FROM atproto_chat_actor_access_audit ORDER BY id").fetchall(), [(None,), (None,)])
        self.db.execute("DELETE FROM forum_accounts WHERE id='alice'")
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM atproto_chat_actor_access_audit").fetchone()[0], 0)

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
        sql = (ROOT / "crates/api/src/social_topic_search.sql").read_text()
        rows = self.db.execute(sql, ("", "Ru", 10)).fetchall()
        self.assertEqual(rows, [("rust", 2, 2), ("rustlang", 1, 1)])
        self.db.execute(
            "INSERT INTO atproto_subject_status(subject_key,subject_json,takedown,updated_by) VALUES ('did:plc:two','{}',1,'test')"
        )
        self.assertEqual(self.db.execute(sql, ("", "rust", 10)).fetchall(), [("rust", 1, 1)])

    def test_chat_push_obeys_preferences_and_removes_deleted_messages(self):
        for name in ("alice", "bob"):
            self.account(name)
        self.db.execute("INSERT INTO atproto_push_registrations(id,account_id,service_did,token,platform,app_id) VALUES ('reg','bob','did:web:example.com','device','web','app')")
        self.db.execute("INSERT INTO atproto_chat_convos(id,pair_key,created_by) VALUES ('c','alice:bob','alice')")
        self.db.executemany("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES ('c',?,'accepted')", [("alice",), ("bob",)])
        self.db.execute("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES ('m1','c','alice','{}')")
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_push_outbox").fetchone()[0], 0)
        self.db.execute("INSERT INTO atproto_chat_notification_preferences VALUES ('bob','{\"include\":\"follows\",\"push\":true}','{\"include\":\"all\",\"push\":true}')")
        self.db.execute("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES ('m2','c','alice','{}')")
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_push_outbox").fetchone()[0], 0)
        self.db.execute("UPDATE atproto_chat_notification_preferences SET chat_json='{\"include\":\"all\",\"push\":true}' WHERE account_id='bob'")
        self.db.execute("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES ('m3','c','alice','{}')")
        self.assertEqual(self.db.execute("SELECT notification_id FROM atproto_push_outbox").fetchall(), [("chat:m3",)])
        self.db.execute("UPDATE atproto_chat_members SET muted=1 WHERE account_id='bob'")
        self.assertEqual(self.db.execute("SELECT * FROM atproto_chat_push_eligible WHERE message_id='m3'").fetchall(), [])
        self.db.execute("INSERT INTO atproto_push_delivery_failures(registration_id,notification_id,attempts,reason) VALUES ('reg','chat:m3',6,'retry_exhausted')")
        self.db.execute("DELETE FROM atproto_chat_messages WHERE id='m3'")
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_push_outbox").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM atproto_push_delivery_failures").fetchone()[0], 0)

    def test_video_parts_are_claimed_once_and_garbage_collected(self):
        self.account("alice")
        self.db.execute("INSERT INTO atproto_video_uploads(id,account_id,did,size,part_size,part_count,state,expires_at) VALUES ('u','alice','did:plc:alice',6,3,2,'created','2099-01-01T00:00:00.000Z')")
        claim = """UPDATE atproto_video_uploads SET state='finishing',finish_started_at=unixepoch()
            WHERE id='u' AND state='created' AND expires_at>strftime('%Y-%m-%dT%H:%M:%fZ','now')
            AND (SELECT COUNT(*) FROM atproto_video_parts WHERE upload_id='u')=part_count RETURNING id"""
        self.assertEqual(self.db.execute(claim).fetchall(), [])
        self.db.execute("INSERT INTO atproto_video_parts VALUES ('u',1,'old',3)")
        self.db.execute("UPDATE atproto_video_parts SET object_key='new' WHERE upload_id='u' AND part_number=1")
        self.db.execute("INSERT INTO atproto_video_parts VALUES ('u',2,'second',3)")
        self.assertEqual(self.db.execute(claim).fetchall(), [("u",)])
        self.assertEqual(self.db.execute(claim).fetchall(), [])
        self.db.execute("DELETE FROM atproto_video_parts WHERE upload_id='u'")
        self.assertEqual({r[0] for r in self.db.execute("SELECT object_key FROM atproto_video_garbage")},
                         {"old", "new", "second"})


if __name__ == "__main__":
    unittest.main()
