#!/usr/bin/env python3
"""Gera cards SEO dos aplicativos com o modelo visual do site principal."""

import argparse
import json
import shutil
import subprocess
import textwrap
from pathlib import Path

from generate_seo_assets import CARDS, PUBLIC, ROOT, card_svg, render_png

APPS = {
    "social": {
        "asset": "social-feedback.png",
        "accent": "#8bb5da",
        "pages": {
            "home": None,
            "search": "social_search_banner",
            "profile": "social_profile_banner",
            "notifications": "social_notifications_banner",
        },
        "description": "social_description",
    },
    "loja": {
        "asset": "store-discovery.png",
        "accent": "#fbbf24",
        "pages": {"home": None, "browse": "store_browse_title"},
        "description": "store_description",
    },
}


def two_lines(value, width):
    lines = textwrap.wrap(value, width=width, break_long_words=False, break_on_hyphens=False)
    return (lines[0] if lines else "", " ".join(lines[1:]))


def generate(app):
    config = APPS[app]
    destination = ROOT / "apps" / app / "public" / "banners"
    assets = destination / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(PUBLIC / "brand/favicon-options/favicon-option-3-128.png", assets / "logo.png")
    # Mantém a ilustração com tamanho adequado ao card, preservando a transparência.
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-i",
        str(PUBLIC / "images/platform" / config["asset"]),
        "-vf", "scale=520:450:force_original_aspect_ratio=decrease:flags=lanczos",
        "-frames:v", "1", str(assets / "illustration.png"),
    ], check=True)
    for locale in (("pt", "en", "es") if app == "social" else ("pt", "en")):
        messages = json.loads((ROOT / "packages/i18n/messages" / (locale + ".json")).read_text())
        for page, title_key in config["pages"].items():
            if title_key is None:
                title_one, title_two, copy_one, copy_two = CARDS[
                    "social" if app == "social" else "store"
                ][locale]
            else:
                title_one, title_two = two_lines(messages[title_key], 22)
                copy_one, copy_two = two_lines(messages[config["description"]], 39)
            data = {
                "asset": config["asset"],
                "accent": config["accent"],
                locale: (title_one, title_two, copy_one, copy_two),
            }
            svg = card_svg(page, locale, data)
            svg = svg.replace('href="brand/favicon-options/favicon-option-3-128.png"', 'href="assets/logo.png"')
            svg = svg.replace('href="images/platform/' + config["asset"] + '"', 'href="assets/illustration.png"')
            if app == "social":
                svg = svg.replace("Berries Bounty", "Baú de Berries")
                svg = svg.replace("BERRIES BOUNTY", "BAÚ DE BERRIES · SOCIAL")
                svg = svg.replace(">BAÚ DE BERRIES</text>", ">BAÚ DE BERRIES · SOCIAL</text>")
                svg = svg.replace(" | Baú de Berries</title>", " | Baú de Berries Social</title>")
                svg = svg.replace("#15121a", "#1c1917").replace("#fda4af", "#b6b6d8")
                circles = '<g fill="none" stroke="#8bb5da" stroke-opacity=".3" stroke-width="3"><circle cx="1060" cy="110" r="150"/><circle cx="1060" cy="110" r="205"/><circle cx="1150" cy="430" r="155"/></g>'
                svg = svg.replace('<image href="assets/illustration.png"', circles + '\n  <image href="assets/illustration.png"')
            path = destination / f"{page}-{locale}.svg"
            path.write_text(svg, encoding="utf-8")
            render_png(path, path.with_suffix(".png"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", choices=APPS)
    args = parser.parse_args()
    for name in ([args.app] if args.app else APPS):
        generate(name)
