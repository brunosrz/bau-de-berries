#!/usr/bin/env python3
"""Generate the Baú de Berries identity, SEO cards, and campaign banners."""

from __future__ import annotations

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
    background: str
    accent: str
    secondary: str
    headline: tuple[str, str]
    detail: str
    art: str


BANNER_STYLES: list[BannerStyle] = [
    {
        "slug": "feira-de-mundos",
        "name": "Feira de mundos",
        "background": "#211716",
        "accent": "#f1bd5b",
        "secondary": "#ee7d83",
        "headline": ("Ideias que viram", "jogos e jornadas."),
        "detail": "Comunidade brasileira de desenvolvimento de jogos",
        "art": "feira",
    },
    {
        "slug": "pixelaria",
        "name": "Pixelaria",
        "background": "#171329",
        "accent": "#e99bff",
        "secondary": "#73e8c5",
        "headline": ("Cada projeto", "abre um mundo."),
        "detail": "Compartilhe o que você está criando",
        "art": "pixel",
    },
    {
        "slug": "oficina-de-jogos",
        "name": "Oficina de jogos",
        "background": "#102334",
        "accent": "#8cdbef",
        "secondary": "#f1bd5b",
        "headline": ("Jogos se fazem", "em comunidade."),
        "detail": "Troque ideias, tire dúvidas e mostre seu projeto",
        "art": "blueprint",
    },
    {
        "slug": "mapa-de-aventuras",
        "name": "Mapa de aventuras",
        "background": "#202015",
        "accent": "#e8c76c",
        "secondary": "#b2d18f",
        "headline": ("Toda jornada", "começa criando."),
        "detail": "Um ponto de encontro para quem faz jogos",
        "art": "mapa",
    },
    {
        "slug": "arcade-noturno",
        "name": "Arcade noturno",
        "background": "#100d24",
        "accent": "#fa66c5",
        "secondary": "#63eaff",
        "headline": ("Crie seu jogo.", "Chame a galera."),
        "detail": "Projetos independentes e conversas de devs",
        "art": "arcade",
    },
    {
        "slug": "colheita-cosmica",
        "name": "Colheita cósmica",
        "background": "#101623",
        "accent": "#f3aa70",
        "secondary": "#ca9bfa",
        "headline": ("Mundos novos", "nascem de ideias."),
        "detail": "Encontre gente que também vive criando jogos",
        "art": "cosmico",
    },
    {
        "slug": "impressao-independente",
        "name": "Impressão independente",
        "background": "#2b1721",
        "accent": "#ffb1a4",
        "secondary": "#f1c75b",
        "headline": ("Feito por devs.", "Cresce em grupo."),
        "detail": "Uma comunidade aberta a projetos de todo tamanho",
        "art": "risografia",
    },
    {
        "slug": "mundos-em-construcao",
        "name": "Mundos em construção",
        "background": "#12251f",
        "accent": "#8fe0b2",
        "secondary": "#f1bd5b",
        "headline": ("Seu próximo jogo", "começa por aqui."),
        "detail": "Ajuda, ideias e projetos próprios em movimento",
        "art": "isometrico",
    },
    {
        "slug": "bazar-de-criadores",
        "name": "Bazar de criadores",
        "background": "#21182c",
        "accent": "#d5a4ff",
        "secondary": "#ffcf70",
        "headline": ("Uma comunidade", "cheia de mundos."),
        "detail": "Desenvolvimento de jogos independente no Brasil",
        "art": "colagem",
    },
    {
        "slug": "festival-de-jogos",
        "name": "Festival de jogos",
        "background": "#211526",
        "accent": "#ff9f6e",
        "secondary": "#ffda71",
        "headline": ("Jogo bom", "também é feito junto."),
        "detail": "Conheça o Baú de Berries e venha criar com a gente",
        "art": "festival",
    },
]


def chest_illustration(style: str = "standard") -> str:
    """Draw an original open chest overflowing with gold berry coins."""
    stroke = "#9edcf0" if style == "blueprint" else "#5d3542"
    outline = style == "blueprint"
    pixel = 'shape-rendering="crispEdges"' if style == "pixel" else ""
    chest_fill = "none" if outline else "url(#wood)"
    coin_fill = "#171329" if outline else "url(#coinGold)"

    # Each berry coin has its own engraved three-berry mark, not an existing
    # franchise's currency emblem. Their overlaps read as a generous pile.
    coin_positions = (
        (62, 115, 20, -12),
        (91, 91, 19, 12),
        (124, 111, 22, -7),
        (157, 84, 20, 10),
        (190, 106, 23, -14),
        (225, 86, 20, 14),
        (259, 108, 22, -9),
        (291, 91, 19, 8),
        (320, 116, 18, 15),
        (78, 143, 18, 10),
        (111, 137, 21, -13),
        (146, 142, 19, 8),
        (181, 137, 22, -9),
        (217, 143, 20, 13),
        (252, 137, 21, -11),
        (287, 143, 19, 9),
    )
    coins = "".join(
        f'''<g transform="translate({x} {y}) rotate({angle})">
  <ellipse cy="5" rx="{radius}" ry="{radius * 0.76:.1f}" fill="#120d12" opacity=".36"/>
  <ellipse rx="{radius}" ry="{radius * 0.76:.1f}" fill="#9a5c24" stroke="#ffe6a0" stroke-width="2"/>
  <ellipse rx="{radius - 4}" ry="{(radius - 4) * 0.76:.1f}" fill="{coin_fill}" stroke="#d89439" stroke-width="2"/>
  <g transform="scale(.72 .68)" fill="#a86b30" stroke="#fff0bd" stroke-width="1.4">
    <circle cx="-6" cy="-3" r="5"/><circle cx="5" cy="-4" r="5"/><circle cx="0" cy="5" r="5"/>
    <path d="M-2 -10q-1-5 3-7m5 13q4-4 8-2" fill="none" stroke-width="2"/>
  </g>
  <ellipse rx="{radius - 7}" ry="{(radius - 7) * 0.76:.1f}" fill="none" stroke="#fff0bd" stroke-opacity=".55" stroke-width="1.5"/>
</g>'''
        for x, y, radius, angle in coin_positions
    )

    return f'''<g transform="translate(754 166)" stroke-linejoin="round" stroke-linecap="round" {pixel}>
  <ellipse cx="190" cy="290" rx="170" ry="18" fill="#07060a" opacity=".42"/>
  <!-- Raised lid behind the treasure: its dark inner panel makes the chest read open. -->
  <path d="M43 145 65 76q6-18 25-18h198q19 0 25 18l23 69-26 17H69z" fill="{chest_fill}" stroke="{stroke}" stroke-width="7"/>
  <path d="M73 133 89 83q3-9 14-9h172q11 0 14 9l16 50-28 15H99z" fill="#2a1720" stroke="{ACCENT}" stroke-width="5"/>
  <path d="M102 122 114 91h150l12 31-28 14H130z" fill="url(#coinGold)" opacity=".3"/>
  <!-- A heap of individual round berry coins rises above the rim. -->
  {coins}
  <!-- Chest body, front rim, and broad bands. -->
  <path d="M35 146h310l-12 119q-2 20-23 20H70q-21 0-23-20z" fill="{chest_fill}" stroke="{stroke}" stroke-width="7"/>
  <path d="M48 167h284v91H48z" fill="#633b39" opacity=".55"/>
  <path d="M64 154v112M316 154v112M42 177h296M51 258h278" fill="none" stroke="{ACCENT}" stroke-width="11"/>
  <path d="M75 189h232v60H75z" fill="#3c252e" stroke="{ACCENT}" stroke-width="4"/>
  <path d="M163 194h58v62h-58z" fill="{chest_fill}" stroke="{ACCENT}" stroke-width="6"/>
  <circle cx="192" cy="218" r="8" fill="url(#coinGold)" stroke="#fff0bd" stroke-width="2"/>
  <!-- A few coins have spilled in front of the chest. -->
  <g transform="translate(70 279) rotate(-12)"><ellipse rx="22" ry="10" fill="url(#coinGold)" stroke="#fff0bd" stroke-width="3"/><ellipse rx="11" ry="5" fill="none" stroke="#a86b30" stroke-width="2"/></g>
  <g transform="translate(306 282) rotate(14)"><ellipse rx="24" ry="11" fill="url(#coinGold)" stroke="#fff0bd" stroke-width="3"/><ellipse rx="12" ry="5.5" fill="none" stroke="#a86b30" stroke-width="2"/></g>
  <path d="M51 294h278" stroke="{stroke}" stroke-width="5" opacity=".8"/>
</g>'''


def defs(accent: str, secondary: str, background: str) -> str:
    return f"""<defs>
  <linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{background}"/><stop offset="1" stop-color="#0c0b11"/></linearGradient>
  <linearGradient id="wood" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="{accent}"/><stop offset="1" stop-color="{secondary}"/></linearGradient>
  <radialGradient id="coinGold" cx=".35" cy=".25" r=".8"><stop stop-color="#fff2b1"/><stop offset=".48" stop-color="#f3c64f"/><stop offset="1" stop-color="#d88925"/></radialGradient>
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


def icon_svg() -> str:
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512" role="img" aria-labelledby="title desc">
  <title id="title">{NAME}</title><desc id="desc">Um baú aberto transbordando moedas douradas de berries.</desc>
  {defs(ACCENT, BERRY, INK)}
  <rect x="14" y="14" width="484" height="484" rx="138" fill="url(#sky)" stroke="{ACCENT}" stroke-opacity=".65" stroke-width="5"/>
  <circle cx="256" cy="250" r="190" fill="url(#halo)"/>
  <g transform="translate(-650 -30) scale(.95)">{chest_illustration()}</g>
  <path d="M130 410h252" stroke="{ACCENT}" stroke-opacity=".5" stroke-width="4" stroke-linecap="round"/>
</svg>\n'''


def wordmark_svg() -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="320" viewBox="0 0 1280 320" role="img" aria-labelledby="title desc">
  <title id="title">{NAME}</title><desc id="desc">Marca do Baú de Berries, comunidade de desenvolvimento de jogos.</desc>
  {defs(ACCENT, BERRY, INK)}
  <g transform="translate(-475 -68) scale(.72)">{chest_illustration()}</g>
  <text x="360" y="143" fill="#fff9f0" font-family="Space Grotesk, sans-serif" font-size="78" font-weight="700" letter-spacing="-3">BAÚ DE</text>
  <text x="360" y="232" fill="url(#word)" font-family="Space Grotesk, sans-serif" font-size="78" font-weight="700" letter-spacing="-3">BERRIES</text>
  <text x="365" y="278" fill="#c7bbc8" font-family="Space Grotesk, sans-serif" font-size="21" letter-spacing="3">COMUNIDADE DE DESENVOLVIMENTO DE JOGOS</text>
</svg>\n"""


def banner_svg(style: BannerStyle, index: int) -> str:
    bg = style["background"]
    accent = style["accent"]
    secondary = style["secondary"]
    headline = [escape(line) for line in style["headline"]]
    name = escape(style["name"])
    detail = escape(style["detail"])
    icon = chest_illustration(style["art"])
    text_color = "#fff8f0"
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title desc">
  <title id="title">{NAME} — {name}</title>
  <desc id="desc">{detail}. Ilustração original de um baú com berries.</desc>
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
  <text x="58" y="564" fill="#c6bbc8" font-family="DM Mono, monospace" font-size="12" letter-spacing="1.2">DESENVOLVIMENTO DE JOGOS · BRASIL</text>
  <g>{icon}</g>
  <path d="M58 590h1084" stroke="#ffffff" stroke-opacity=".12"/>
  <text x="1140" y="615" text-anchor="end" fill="#fff8f0" fill-opacity=".55" font-family="DM Mono, monospace" font-size="10">{index:02d} / 10</text>
</svg>\n'''


def social_card_svg(locale: str) -> str:
    if locale == "en":
        kicker = "A BRAZILIAN GAME DEVELOPMENT COMMUNITY"
        line_one, line_two = "Every dev.", "A world of their own."
        detail = "Ideas and projects thrive when creators find each other."
        description = (
            "A Brazilian game development community for sharing projects and ideas."
        )
    else:
        kicker = "COMUNIDADE BRASILEIRA DE DESENVOLVIMENTO DE JOGOS"
        line_one, line_two = "Cada dev,", "um universo."
        detail = "Ideias, jogos e jornadas ficam melhores em comunidade."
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
  <g>{chest_illustration()}</g>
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
    icon = icon_svg()
    write_svg(BRAND / "bau-de-berries-marca.svg", icon)
    write_svg(BRAND / "bau-de-berries-logo.svg", wordmark_svg())
    write_svg(BRAND / "whatsapp-grupo.svg", icon)
    write_svg(PUBLIC / "favicon.svg", icon)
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
