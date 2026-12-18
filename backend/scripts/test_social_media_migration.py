"""Regressão dos links de imagens publicados no antigo fórum."""
import sqlite3
import unittest
from pathlib import Path

MIGRATION = Path(__file__).resolve().parents[1] / "migrations/0109_social_media_urls.sql"


class SocialMediaMigrationTests(unittest.TestCase):
    def test_updates_posts_and_comments_without_changing_other_hosts(self):
        with sqlite3.connect(":memory:") as db:
            for table in ("forum_posts", "forum_comments"):
                db.execute(f"CREATE TABLE {table} (body_markdown TEXT NOT NULL)")
                db.execute(
                    f"INSERT INTO {table} VALUES (?)",
                    ("![foto](https://api.baudeberries.com/forum/media/id) "
                     "https://outro.example/forum/media/id",),
                )
            db.executescript(MIGRATION.read_text(encoding="utf-8"))
            db.executescript(MIGRATION.read_text(encoding="utf-8"))
            for table in ("forum_posts", "forum_comments"):
                body = db.execute(f"SELECT body_markdown FROM {table}").fetchone()[0]
                self.assertEqual(body, "![foto](https://api.baudeberries.com/social/media/id) "
                                 "https://outro.example/forum/media/id")


if __name__ == "__main__":
    unittest.main()
