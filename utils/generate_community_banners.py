#!/usr/bin/env python3
"""Generate the selected Baú de Berries campaign banners."""

from __future__ import annotations

import base64
import subprocess
from html import escape
from pathlib import Path
from typing import TypedDict

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "apps" / "web" / "public"
BANNERS = PUBLIC / "brand" / "banners"
ASSETS = BANNERS / "assets"
NAME = "Baú de Berries"


class BannerStyle(TypedDict):
    slug: str
    name: str
    asset: str
    background: str
    accent: str
    secondary: str
    headline: tuple[str, str]
    detail: str
    cta: str
    art: str


BANNER_STYLES: list[BannerStyle] = [
    {
        "slug": "oficina-de-jogos",
        "name": "Oficina de jogos",
        "asset": "01-dev-gato-cafe.png",
        "background": "#102334",
        "accent": "#8cdbef",
        "secondary": "#f1bd5b",
        "headline": ("Build feita.", "Café servido."),
        "detail": "Seu projeto também pode avançar com uma boa conversa.",
        "cta": "Troque uma ideia com a gente",
        "art": "blueprint",
    },
    {
        "slug": "mapa-de-aventuras",
        "name": "Mapa de aventuras",
        "asset": "02-mapa-de-prototipo.png",
        "background": "#202015",
        "accent": "#e8c76c",
        "secondary": "#b2d18f",
        "headline": ("Toda jornada", "começa no papel."),
        "detail": "Rascunhe, teste, mude o caminho e continue.",
        "cta": "Converse com outros devs",
        "art": "mapa",
    },
    {
        "slug": "impressao-independente",
        "name": "Impressão independente",
        "asset": "03-impressao-independente.png",
        "background": "#2b1721",
        "accent": "#ffb1a4",
        "secondary": "#f1c75b",
        "headline": ("Feito por devs.", "Cresce em grupo."),
        "detail": "Mostre seu projeto e compartilhe o processo.",
        "cta": "Apresente seu jogo",
        "art": "risografia",
    },
    {
        "slug": "bazar-de-criadores",
        "name": "Bazar de criadores",
        "asset": "04-mesa-de-criacao.png",
        "background": "#21182c",
        "accent": "#d5a4ff",
        "secondary": "#ffcf70",
        "headline": ("Projetos diferentes.", "Uma comunidade."),
        "detail": "Arte, código, áudio e ideias na mesma conversa.",
        "cta": "Encontre sua turma",
        "art": "colagem",
    },
    {
        "slug": "festival-de-jogos",
        "name": "Festival de jogos",
        "asset": "05-comunidade-festival.png",
        "background": "#211526",
        "accent": "#ff9f6e",
        "secondary": "#ffda71",
        "headline": ("O tesouro", "somos nós."),
        "detail": "Conheça a comunidade e venha criar com a gente.",
        "cta": "Conheça a comunidade",
        "art": "festival",
    },
]


def raster_image(href: str, x: int, y: int, size: int) -> str:
    """Place a transparent raster illustration into a vector composition."""
    return (
        f'<image href="assets/{href}" x="{x}" y="{y}" width="{size}" '
        f'height="{size}" preserveAspectRatio="xMidYMid meet"/>'
    )


def logo_image(x: int, y: int, size: int) -> str:
    """Embed the existing site mark so exported banners use the current logo."""
    logo_path = PUBLIC / "brand" / "favicon-options" / "favicon-option-3-128.png"
    logo_data = base64.b64encode(logo_path.read_bytes()).decode("ascii")
    return (
        f'<image href="data:image/png;base64,{logo_data}" x="{x}" y="{y}" '
        f'width="{size}" height="{size}" preserveAspectRatio="xMidYMid meet"/>'
    )


def defs(accent: str, secondary: str, background: str) -> str:
    return f"""<defs>
  <linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{background}"/><stop offset="1" stop-color="#0c0b11"/></linearGradient>
  <linearGradient id="word" x1="0" y1="0" x2="1" y2="0"><stop stop-color="{accent}"/><stop offset="1" stop-color="{secondary}"/></linearGradient>
  <radialGradient id="halo"><stop stop-color="{secondary}" stop-opacity=".36"/><stop offset="1" stop-color="{secondary}" stop-opacity="0"/></radialGradient>
  <pattern id="grid" width="36" height="36" patternUnits="userSpaceOnUse"><path d="M36 0H0V36" fill="none" stroke="{accent}" stroke-opacity=".13"/></pattern>
</defs>"""


def motif(style: str, accent: str, secondary: str) -> str:
    if style == "blueprint":
        return f'''<rect x="690" y="48" width="510" height="530" fill="url(#grid)"/><path d="M718 96h425v420H718z" fill="none" stroke="{accent}" stroke-opacity=".3" stroke-dasharray="6 9"/><path d="M735 110h24m-12-12v24m370 368h24m-12-12v24" stroke="{secondary}" stroke-width="4"/>'''
    if style == "mapa":
        return f'''<path d="M720 177c106-102 185 62 300-27s153 51 78 168-192 93-228 215-179 59-195-27 112-119 45-193-62-101 0-136Zm80 6c78-68 152 51 240-17s120 40 60 126-153 77-183 176-142 45-153-21 87-92 35-150-49-78 1-114Zm59 17c52-43 113 35 174-8s87 27 42 86-111 56-132 127-101 31-109-14 61-67 24-107-35-55 1-84Z" fill="none" stroke="{accent}" stroke-opacity=".45" stroke-width="2"/><path d="M780 138 1080 445" stroke="{secondary}" stroke-width="3" stroke-dasharray="6 12"/>'''
    if style == "risografia":
        return f'''<circle cx="950" cy="303" r="210" fill="{secondary}" opacity=".18"/><circle cx="916" cy="281" r="210" fill="{accent}" opacity=".16"/><path d="M720 477c111-60 269-70 445-2" fill="none" stroke="{accent}" stroke-width="4" stroke-dasharray="4 12"/>'''
    if style == "colagem":
        return f'''<path d="m746 100 230-50 168 102-48 82-172-27-140 44z" fill="{accent}" opacity=".15"/><path d="m724 423 91-88 145 33 88 112-198 88z" fill="{secondary}" opacity=".18"/><circle cx="1090" cy="143" r="72" fill="none" stroke="{accent}" stroke-width="3" stroke-dasharray="12 9"/>'''
    if style == "festival":
        return f'''<path d="M704 410c45-164 92-230 192-260m34-3c101 35 179 143 208 276" fill="none" stroke="{accent}" stroke-width="5" stroke-linecap="round"/><path d="M735 436 830 478l94-49 108 62 104-57" fill="none" stroke="{secondary}" stroke-width="5" stroke-linecap="round"/><circle cx="928" cy="119" r="15" fill="{accent}"/><circle cx="1060" cy="184" r="10" fill="{secondary}"/>'''
    raise ValueError(f"Unknown banner motif: {style}")


def banner_svg(style: BannerStyle, index: int) -> str:
    bg = style["background"]
    accent = style["accent"]
    secondary = style["secondary"]
    headline = [escape(line) for line in style["headline"]]
    name = escape(style["name"])
    detail = escape(style["detail"])
    cta = escape(style["cta"])
    cta_width = min(max(len(style["cta"]) * 9 + 44, 170), 350)
    text_color = "#fff8f0"
    footer = "COMUNIDADE BRASILEIRA DE DESENVOLVIMENTO DE JOGOS"
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title desc">
  <title id="title">{NAME} — {name}</title>
  <desc id="desc">{detail}. Uma ilustração original celebra diferentes formas de criar jogos em comunidade.</desc>
  {defs(accent, secondary, bg)}
  <rect width="1200" height="630" fill="url(#sky)"/>
  <circle cx="940" cy="314" r="340" fill="url(#halo)"/>
  {motif(style["art"], accent, secondary)}
  {logo_image(48, 37, 36)}
  <text x="96" y="55" dominant-baseline="middle" fill="#fff8f0" font-family="Space Grotesk, sans-serif" font-size="22" font-weight="700" letter-spacing=".1">{NAME}</text>
  <text x="58" y="105" fill="{accent}" font-family="DM Mono, monospace" font-size="11" letter-spacing="2.5">{name.upper()}</text>
  <text x="58" y="236" fill="{text_color}" font-family="Space Grotesk, sans-serif" font-size="58" font-weight="700" letter-spacing="-2.8">{headline[0]}</text>
  <text x="58" y="306" fill="url(#word)" font-family="Space Grotesk, sans-serif" font-size="58" font-weight="700" letter-spacing="-2.8">{headline[1]}</text>
  <path d="M60 350h88" stroke="{accent}" stroke-width="4" stroke-linecap="round"/>
  <text x="58" y="398" fill="#e9e0e9" font-family="Space Grotesk, sans-serif" font-size="19">{detail}</text>
  <rect x="58" y="438" width="{cta_width}" height="52" rx="26" fill="{accent}"/>
  <text x="{58 + cta_width // 2}" y="471" text-anchor="middle" fill="#151116" font-family="Space Grotesk, sans-serif" font-size="16" font-weight="700">{cta}</text>
  <text x="58" y="564" fill="#c6bbc8" font-family="DM Mono, monospace" font-size="12" letter-spacing="1.2">{footer}</text>
  {raster_image(style["asset"], 680, 60, 500)}
  <path d="M58 590h1084" stroke="#ffffff" stroke-opacity=".12"/>
  <text x="1140" y="615" text-anchor="end" fill="#fff8f0" fill-opacity=".55" font-family="DM Mono, monospace" font-size="10">{index:02d} / {len(BANNER_STYLES):02d}</text>
</svg>\n'''


def render_png(svg_path: Path, output_path: Path) -> None:
    subprocess.run(
        [
            "rsvg-convert",
            "--format=png",
            "--width=1200",
            "--height=630",
            f"--output={output_path}",
            str(svg_path),
        ],
        check=True,
    )


def main() -> None:
    BANNERS.mkdir(parents=True, exist_ok=True)
    if not (
        PUBLIC / "brand" / "favicon-options" / "favicon-option-3-128.png"
    ).is_file():
        raise FileNotFoundError(
            "O ícone selecionado deve existir em apps/web/public/brand/favicon-options"
        )

    for index, style in enumerate(BANNER_STYLES, start=1):
        asset_path = ASSETS / style["asset"]
        if not asset_path.is_file():
            raise FileNotFoundError(f"Banner asset not found: {asset_path}")
        svg_path = BANNERS / f"{index:02d}-{style['slug']}.svg"
        svg_contents = banner_svg(style, index)
        svg_path.write_text(svg_contents, encoding="utf-8")
        render_png(svg_path, svg_path.with_suffix(".png"))


if __name__ == "__main__":
    main()
