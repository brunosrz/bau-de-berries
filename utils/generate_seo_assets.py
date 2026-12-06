#!/usr/bin/env python3
"""Generate the Baú de Berries identity, SEO cards, and campaign banners."""

from __future__ import annotations

import base64
import struct
import subprocess
from html import escape
from pathlib import Path
from typing import TypedDict

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "public"
BRAND = PUBLIC / "brand"
BANNERS = BRAND / "banners"

NAME = "Baú de Berries"
ACCENT = "#f1bd5b"
BERRY = "#d95c85"
INK = "#151116"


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
        "slug": "feira-de-mundos",
        "name": "Feira de mundos",
        "asset": "01-feira-de-mundos.png",
        "background": "#211716",
        "accent": "#f1bd5b",
        "secondary": "#ee7d83",
        "headline": ("Cada dev,", "um universo."),
        "detail": "Uma comunidade brasileira para quem cria jogos.",
        "cta": "Conheça a comunidade",
        "art": "feira",
    },
    {
        "slug": "pixelaria",
        "name": "Pixelaria",
        "asset": "02-controle-pixel.png",
        "background": "#171329",
        "accent": "#e99bff",
        "secondary": "#73e8c5",
        "headline": ("Seu jogo começa", "com um pixel."),
        "detail": "Ideias, protótipos e aprendizado compartilhado.",
        "cta": "Compartilhe o que está criando",
        "art": "pixel",
    },
    {
        "slug": "oficina-de-jogos",
        "name": "Oficina de jogos",
        "asset": "03-dev-gato-cafe.png",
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
        "asset": "04-mapa-de-prototipo.png",
        "background": "#202015",
        "accent": "#e8c76c",
        "secondary": "#b2d18f",
        "headline": ("Toda jornada", "começa no papel."),
        "detail": "Rascunhe, teste, mude o caminho e continue.",
        "cta": "Converse com outros devs",
        "art": "mapa",
    },
    {
        "slug": "arcade-noturno",
        "name": "Arcade noturno",
        "asset": "05-arcade-gameplay.png",
        "background": "#100d24",
        "accent": "#fa66c5",
        "secondary": "#63eaff",
        "headline": ("Crie. Teste.", "Jogue de novo."),
        "detail": "Desenvolvimento de jogos feito em comunidade.",
        "cta": "Entre no grupo",
        "art": "arcade",
    },
    {
        "slug": "colheita-cosmica",
        "name": "Colheita cósmica",
        "asset": "06-pet-jogo-cozy.png",
        "background": "#101623",
        "accent": "#f3aa70",
        "secondary": "#ca9bfa",
        "headline": ("Toda ideia", "merece crescer."),
        "detail": "Errar, aprender e criar também faz parte da jornada.",
        "cta": "Venha criar com a gente",
        "art": "cosmico",
    },
    {
        "slug": "impressao-independente",
        "name": "Impressão independente",
        "asset": "07-impressao-independente.png",
        "background": "#2b1721",
        "accent": "#ffb1a4",
        "secondary": "#f1c75b",
        "headline": ("Feito por devs.", "Cresce em grupo."),
        "detail": "Mostre seu projeto e compartilhe o processo.",
        "cta": "Apresente seu jogo",
        "art": "risografia",
    },
    {
        "slug": "mundos-em-construcao",
        "name": "Mundos em construção",
        "asset": "08-build-low-poly.png",
        "background": "#12251f",
        "accent": "#8fe0b2",
        "secondary": "#f1bd5b",
        "headline": ("Seu mundo", "começa numa build."),
        "detail": "Cada protótipo abre um caminho novo.",
        "cta": "Compartilhe seu projeto",
        "art": "isometrico",
    },
    {
        "slug": "bazar-de-criadores",
        "name": "Bazar de criadores",
        "asset": "09-mesa-de-criacao.png",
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
        "asset": "10-comunidade-festival.png",
        "background": "#211526",
        "accent": "#ff9f6e",
        "secondary": "#ffda71",
        "headline": ("O tesouro", "somos nós."),
        "detail": "Conheça o Baú de Berries e venha criar com a gente",
        "cta": "Conheça a comunidade",
        "art": "festival",
    },
]


def raster_image(href: str, x: int, y: int, size: int, *, embed: bool = False) -> str:
    """Place a transparent raster illustration into a vector composition."""
    if embed:
        candidates = (PUBLIC / href, BRAND / href, BANNERS / href)
        image_path = next((path for path in candidates if path.is_file()), None)
        if image_path is None:
            raise FileNotFoundError(f"Could not resolve SVG image asset: {href}")
        encoded_image = base64.b64encode(image_path.read_bytes()).decode("ascii")
        href = f"data:image/png;base64,{encoded_image}"

    return (
        f'<image href="{href}" x="{x}" y="{y}" width="{size}" '
        f'height="{size}" preserveAspectRatio="xMidYMid meet"/>'
    )


def defs(accent: str, secondary: str, background: str) -> str:
    return f"""<defs>
  <linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{background}"/><stop offset="1" stop-color="#0c0b11"/></linearGradient>
  <linearGradient id="word" x1="0" y1="0" x2="1" y2="0"><stop stop-color="{accent}"/><stop offset="1" stop-color="{secondary}"/></linearGradient>
  <radialGradient id="halo"><stop stop-color="{secondary}" stop-opacity=".36"/><stop offset="1" stop-color="{secondary}" stop-opacity="0"/></radialGradient>
  <pattern id="grid" width="36" height="36" patternUnits="userSpaceOnUse"><path d="M36 0H0V36" fill="none" stroke="{accent}" stroke-opacity=".13"/></pattern>
  <filter id="glow" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="7" result="blur"/><feMerge><feMergeNode in="blur"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
</defs>"""


def motif(style: str, accent: str, secondary: str) -> str:
    if style == "feira":
        return f'''<path d="M720 223c105-148 286-176 420-57" fill="none" stroke="{accent}" stroke-width="5" stroke-dasharray="2 15" stroke-linecap="round" opacity=".6"/><circle cx="1068" cy="134" r="62" fill="url(#halo)"/>'''
    if style == "pixel":
        return f'''<rect x="710" y="96" width="440" height="410" fill="url(#grid)"/><path d="M742 176h32v32h-32zm320 208h32v32h-32zm-64-272h32v32h-32zm-256 288h32v32h-32z" fill="{accent}"/><circle cx="1080" cy="167" r="95" fill="url(#halo)"/>'''
    if style == "blueprint":
        return f'''<rect x="690" y="48" width="510" height="530" fill="url(#grid)"/><path d="M718 96h425v420H718z" fill="none" stroke="{accent}" stroke-opacity=".3" stroke-dasharray="6 9"/><path d="M735 110h24m-12-12v24m370 368h24m-12-12v24" stroke="{secondary}" stroke-width="4"/>'''
    if style == "mapa":
        return f'''<path d="M720 177c106-102 185 62 300-27s153 51 78 168-192 93-228 215-179 59-195-27 112-119 45-193-62-101 0-136Zm80 6c78-68 152 51 240-17s120 40 60 126-153 77-183 176-142 45-153-21 87-92 35-150-49-78 1-114Zm59 17c52-43 113 35 174-8s87 27 42 86-111 56-132 127-101 31-109-14 61-67 24-107-35-55 1-84Z" fill="none" stroke="{accent}" stroke-opacity=".45" stroke-width="2"/><path d="M780 138 1080 445" stroke="{secondary}" stroke-width="3" stroke-dasharray="6 12"/>'''
    if style == "arcade":
        return f'''<rect x="710" y="80" width="435" height="450" rx="30" fill="none" stroke="{accent}" stroke-width="3" filter="url(#glow)"/><path d="M710 143h435M752 490h350" stroke="{secondary}" stroke-opacity=".55"/><circle cx="1082" cy="114" r="9" fill="{secondary}" filter="url(#glow)"/>'''
    if style == "cosmico":
        return f'''<circle cx="930" cy="310" r="252" fill="url(#halo)"/><ellipse cx="930" cy="312" rx="252" ry="122" transform="rotate(-28 930 312)" fill="none" stroke="{accent}" stroke-opacity=".55"/><ellipse cx="930" cy="312" rx="252" ry="122" transform="rotate(28 930 312)" fill="none" stroke="{secondary}" stroke-opacity=".34"/><circle cx="1110" cy="211" r="11" fill="{accent}"/><circle cx="762" cy="381" r="8" fill="{secondary}"/><circle cx="987" cy="77" r="7" fill="{accent}"/>'''
    if style == "risografia":
        return f'''<circle cx="950" cy="303" r="210" fill="{secondary}" opacity=".18"/><circle cx="916" cy="281" r="210" fill="{accent}" opacity=".16"/><path d="M720 477c111-60 269-70 445-2" fill="none" stroke="{accent}" stroke-width="4" stroke-dasharray="4 12"/>'''
    if style == "isometrico":
        return f'''<path d="M934 82 1183 226v216L934 586 685 442V226z" fill="none" stroke="{accent}" stroke-opacity=".38" stroke-width="3"/><path d="m934 82 0 216m249-72-249 72-249-72m249 72v288" fill="none" stroke="{secondary}" stroke-opacity=".32" stroke-width="3"/>'''
    if style == "colagem":
        return f'''<path d="m746 100 230-50 168 102-48 82-172-27-140 44z" fill="{accent}" opacity=".15"/><path d="m724 423 91-88 145 33 88 112-198 88z" fill="{secondary}" opacity=".18"/><circle cx="1090" cy="143" r="72" fill="none" stroke="{accent}" stroke-width="3" stroke-dasharray="12 9"/>'''
    return f'''<path d="M704 410c45-164 92-230 192-260m34-3c101 35 179 143 208 276" fill="none" stroke="{accent}" stroke-width="5" stroke-linecap="round"/><path d="M735 436 830 478l94-49 108 62 104-57" fill="none" stroke="{secondary}" stroke-width="5" stroke-linecap="round"/><circle cx="928" cy="119" r="15" fill="{accent}"/><circle cx="1060" cy="184" r="10" fill="{secondary}"/>'''


def icon_svg(chest_href: str) -> str:
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512" role="img" aria-labelledby="title desc">
  <title id="title">{NAME}</title><desc id="desc">Um baú aberto e cheio de moedas Berries, referência ao tesouro da comunidade.</desc>
  {defs(ACCENT, BERRY, INK)}
  <rect x="14" y="14" width="484" height="484" rx="138" fill="url(#sky)" stroke="{ACCENT}" stroke-opacity=".65" stroke-width="5"/>
  <circle cx="256" cy="250" r="190" fill="url(#halo)"/>
  {raster_image(chest_href, 20, 20, 472, embed=True)}
  <path d="M130 410h252" stroke="{ACCENT}" stroke-opacity=".5" stroke-width="4" stroke-linecap="round"/>
</svg>\n'''


def wordmark_svg() -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="320" viewBox="0 0 1280 320" role="img" aria-labelledby="title desc">
  <title id="title">{NAME}</title><desc id="desc">Baú aberto de moedas Berries e a frase O tesouro somos nós.</desc>
  {defs(ACCENT, BERRY, INK)}
  {raster_image("banners/assets/bau-de-berries-bau-mark.png", 14, 0, 320, embed=True)}
  <text x="360" y="143" fill="#fff9f0" font-family="Space Grotesk, sans-serif" font-size="78" font-weight="700" letter-spacing="-3">BAÚ DE</text>
  <text x="360" y="232" fill="url(#word)" font-family="Space Grotesk, sans-serif" font-size="78" font-weight="700" letter-spacing="-3">BERRIES</text>
  <text x="365" y="278" fill="#c7bbc8" font-family="Space Grotesk, sans-serif" font-size="21" letter-spacing="3">O TESOURO SOMOS NÓS · COMUNIDADE DE JOGOS</text>
</svg>\n"""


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
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title desc">
  <title id="title">{NAME} — {name}</title>
  <desc id="desc">{detail}. Uma ilustração original celebra diferentes formas de criar jogos em comunidade.</desc>
  {defs(accent, secondary, bg)}
  <rect width="1200" height="630" fill="url(#sky)"/>
  <circle cx="940" cy="314" r="340" fill="url(#halo)"/>
  {motif(style["art"], accent, secondary)}
  <path d="M54 62h14" stroke="{accent}" stroke-width="5" stroke-linecap="round"/>
  <text x="82" y="68" fill="#fff8f0" font-family="Space Grotesk, sans-serif" font-size="22" font-weight="700" letter-spacing="1.2">BAÚ DE <tspan fill="{accent}">BERRIES</tspan></text>
  <text x="58" y="105" fill="{accent}" font-family="DM Mono, monospace" font-size="11" letter-spacing="2.5">{name.upper()}</text>
  <text x="58" y="236" fill="{text_color}" font-family="Space Grotesk, sans-serif" font-size="58" font-weight="700" letter-spacing="-2.8">{headline[0]}</text>
  <text x="58" y="306" fill="url(#word)" font-family="Space Grotesk, sans-serif" font-size="58" font-weight="700" letter-spacing="-2.8">{headline[1]}</text>
  <path d="M60 350h88" stroke="{accent}" stroke-width="4" stroke-linecap="round"/>
  <text x="58" y="398" fill="#e9e0e9" font-family="Space Grotesk, sans-serif" font-size="19">{detail}</text>
  <rect x="58" y="438" width="{cta_width}" height="52" rx="26" fill="{accent}"/>
  <text x="{58 + cta_width // 2}" y="471" text-anchor="middle" fill="#151116" font-family="Space Grotesk, sans-serif" font-size="16" font-weight="700">{cta}</text>
  <text x="58" y="564" fill="#c6bbc8" font-family="DM Mono, monospace" font-size="12" letter-spacing="1.2">O TESOURO SOMOS NÓS · DESENVOLVIMENTO DE JOGOS</text>
  {raster_image(f"assets/{style['asset']}", 680, 60, 500)}
  <path d="M58 590h1084" stroke="#ffffff" stroke-opacity=".12"/>
  <text x="1140" y="615" text-anchor="end" fill="#fff8f0" fill-opacity=".55" font-family="DM Mono, monospace" font-size="10">{index:02d} / 10</text>
</svg>\n'''


def social_card_svg(locale: str) -> str:
    if locale == "en":
        kicker = "A BRAZILIAN GAME DEVELOPMENT COMMUNITY"
        line_one, line_two = "Every dev.", "A world of their own."
        detail = "The people who make games are the real treasure."
        description = (
            "A Brazilian game development community for sharing projects and ideas."
        )
    else:
        kicker = "COMUNIDADE BRASILEIRA DE DESENVOLVIMENTO DE JOGOS"
        line_one, line_two = "Cada dev,", "um universo."
        detail = "O tesouro de um jogo são as pessoas que o criam."
        description = "Comunidade brasileira de desenvolvimento de jogos e projetos independentes."
    line_one = escape(line_one)
    line_two = escape(line_two)
    detail = escape(detail)
    closing = (
        "CREATE · SHARE · PLAY" if locale == "en" else "CRIAR · COMPARTILHAR · JOGAR"
    )
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title description">
  <title id="title">{NAME}</title><desc id="description">{description}</desc>
  {defs(ACCENT, BERRY, INK)}
  <rect width="1200" height="630" fill="url(#sky)"/>
  <circle cx="942" cy="310" r="365" fill="url(#halo)"/>
  {motif("cosmico", ACCENT, BERRY)}
  <rect x="24" y="24" width="1152" height="582" rx="28" fill="none" stroke="#fff" stroke-opacity=".11"/>
  <text x="78" y="106" fill="{ACCENT}" font-family="DM Mono, monospace" font-size="12" letter-spacing="2.5">{kicker}</text>
  <text x="76" y="226" fill="#fff9f0" font-family="Space Grotesk, sans-serif" font-size="67" font-weight="700" letter-spacing="-3">{line_one}</text>
  <text x="76" y="306" fill="url(#word)" font-family="Space Grotesk, sans-serif" font-size="58" font-weight="700" letter-spacing="-2.7">{line_two}</text>
  <text x="80" y="367" fill="#d0c6d1" font-family="Space Grotesk, sans-serif" font-size="19">{detail}</text>
  {raster_image("brand/banners/assets/10-comunidade-festival.png", 680, 60, 490)}
  <text x="80" y="532" fill="#fff9f0" font-family="Space Grotesk, sans-serif" font-size="25" font-weight="700">BAÚ DE <tspan fill="{ACCENT}">BERRIES</tspan></text>
  <text x="80" y="561" fill="#c7bbc8" font-family="DM Mono, monospace" font-size="11" letter-spacing="1.8">{closing}</text>
</svg>\n'''


def render_png(svg_path: Path, output_path: Path, width: int, height: int) -> None:
    subprocess.run(
        [
            "rsvg-convert",
            "--format=png",
            f"--width={width}",
            f"--height={height}",
            f"--output={output_path}",
            str(svg_path),
        ],
        check=True,
    )


def write_svg(path: Path, contents: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(contents, encoding="utf-8")


def write_ico() -> None:
    images = [
        (size, (PUBLIC / f"favicon-{size}x{size}.png").read_bytes())
        for size in (16, 32, 48)
    ]
    offset = 6 + 16 * len(images)
    entries: list[bytes] = []
    for size, data in images:
        entries.append(
            struct.pack(
                "<BBBBHHII",
                size,
                size,
                0,
                0,
                1,
                32,
                len(data),
                offset,
            )
        )
        offset += len(data)
    contents = struct.pack("<HHH", 0, 1, len(images)) + b"".join(entries)
    (PUBLIC / "favicon.ico").write_bytes(
        contents + b"".join(data for _, data in images)
    )


def main() -> None:
    BRAND.mkdir(parents=True, exist_ok=True)
    brand_icon = icon_svg("banners/assets/bau-de-berries-bau-mark.png")
    site_icon = icon_svg("brand/banners/assets/bau-de-berries-bau-mark.png")
    write_svg(BRAND / "bau-de-berries-marca.svg", brand_icon)
    write_svg(BRAND / "bau-de-berries-logo.svg", wordmark_svg())
    write_svg(BRAND / "whatsapp-grupo.svg", brand_icon)
    write_svg(PUBLIC / "favicon.svg", site_icon)
    render_png(
        BRAND / "bau-de-berries-marca.svg", BRAND / "bau-de-berries-marca.png", 512, 512
    )
    render_png(
        BRAND / "bau-de-berries-logo.svg", BRAND / "bau-de-berries-logo.png", 1280, 320
    )
    render_png(BRAND / "whatsapp-grupo.svg", BRAND / "whatsapp-grupo.png", 512, 512)

    for size in (16, 32, 48, 180, 192, 512):
        output = "apple-touch-icon.png" if size == 180 else f"favicon-{size}x{size}.png"
        render_png(PUBLIC / "favicon.svg", PUBLIC / output, size, size)
    write_ico()

    for locale in ("pt", "en"):
        svg_path = PUBLIC / f"social-card-{locale}.svg"
        write_svg(svg_path, social_card_svg(locale))
        render_png(svg_path, PUBLIC / f"social-card-{locale}.png", 1200, 630)

    for index, style in enumerate(BANNER_STYLES, start=1):
        svg_path = BANNERS / f"{index:02d}-{style['slug']}.svg"
        write_svg(svg_path, banner_svg(style, index))
        render_png(svg_path, svg_path.with_suffix(".png"), 1200, 630)


if __name__ == "__main__":
    main()
