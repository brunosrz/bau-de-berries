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
    """Draw an original treasure chest with berry-shaped gems."""
    if style == "pixel":
        return """<g shape-rendering="crispEdges" transform="translate(760 190)">
  <rect x="32" y="46" width="260" height="86" fill="#9c5a50"/><rect x="16" y="62" width="292" height="70" fill="#d99459"/>
  <rect x="32" y="132" width="260" height="142" fill="#9c5a50"/><rect x="48" y="148" width="228" height="110" fill="#bd704f"/>
  <rect x="48" y="148" width="32" height="110" fill="#f1bd5b"/><rect x="244" y="148" width="32" height="110" fill="#f1bd5b"/>
  <rect x="144" y="146" width="40" height="60" fill="#f1bd5b"/><rect x="128" y="176" width="72" height="38" fill="#f1bd5b"/>
  <rect x="144" y="166" width="20" height="20" fill="#d95c85"/><rect x="164" y="156" width="20" height="20" fill="#ee7d83"/><rect x="164" y="176" width="20" height="20" fill="#7653a5"/>
  <rect x="32" y="258" width="260" height="18" fill="#f1bd5b"/>
</g>"""

    if style == "blueprint":
        return """<g transform="translate(748 166)" fill="none" stroke="#8cdbef" stroke-linejoin="round" stroke-linecap="round">
  <path d="M36 122 76 54q7-12 20-12h156q13 0 20 12l40 68" stroke-width="8"/>
  <path d="M48 128h252v146H48z" stroke-width="8"/><path d="M82 130v142m184-142v142M48 174h252" stroke-width="5"/>
  <path d="M154 172h40v46h-40z" stroke="#f1bd5b" stroke-width="6"/><circle cx="164" cy="186" r="5" fill="#f1bd5b"/><circle cx="184" cy="186" r="5" fill="#f1bd5b"/>
  <circle cx="174" cy="199" r="8" fill="#d95c85" stroke="none"/><circle cx="187" cy="192" r="8" fill="#ee7d83" stroke="none"/><circle cx="187" cy="206" r="8" fill="#7653a5" stroke="none"/>
  <path d="M36 292h264m-224 16h184" stroke-width="4" opacity=".65"/>
</g>"""

    if style == "isometrico":
        return """<g transform="translate(746 178)" stroke="#f8dfb0" stroke-width="5" stroke-linejoin="round">
  <path d="M38 118 174 42l136 76-136 78z" fill="#bd704f"/><path d="M38 118v128l136 78V196z" fill="#8e4d52"/>
  <path d="M310 118v128l-136 78V196z" fill="#653f67"/><path d="M62 113 91 63q6-10 18-10h130q12 0 18 10l29 50" fill="#d99459"/>
  <path d="M174 93v161m-100-96v107m200-107v107" fill="none" stroke="#f1bd5b" stroke-width="8"/>
  <path d="M153 151h42v51h-42z" fill="#f1bd5b"/><circle cx="166" cy="166" r="7" fill="#d95c85" stroke="none"/><circle cx="180" cy="158" r="7" fill="#ee7d83" stroke="none"/><circle cx="180" cy="174" r="7" fill="#7653a5" stroke="none"/>
</g>"""

    outline = style in {"blueprint", "mapa", "neon"}
    fill_chest = "none" if outline else "url(#wood)"
    stroke = (
        "#b8e5b4" if style == "mapa" else "#ff8bce" if style == "neon" else "#f2d8b5"
    )
    stroke_width = 8 if style == "neon" else 6
    glow = 'filter="url(#glow)"' if style == "neon" else ""
    return f"""<g transform="translate(754 166)" fill="none" stroke-linecap="round" stroke-linejoin="round" {glow}>
  <path d="M36 116 72 56q9-15 26-15h160q17 0 26 15l36 60" fill="{fill_chest}" stroke="{stroke}" stroke-width="{stroke_width}"/>
  <path d="M46 120h300v152H46z" fill="{fill_chest}" stroke="{stroke}" stroke-width="{stroke_width}"/>
  <path d="M83 124v144m226-144v144M48 170h296" stroke="{ACCENT}" stroke-width="10"/>
  <path d="M151 166h90v82h-90z" fill="{fill_chest}" stroke="{ACCENT}" stroke-width="7"/>
  <circle cx="183" cy="191" r="13" fill="url(#fruit)" stroke="none"/>
  <circle cx="207" cy="191" r="13" fill="url(#fruit)" stroke="none"/>
  <circle cx="195" cy="212" r="13" fill="url(#fruit)" stroke="none"/>
  <path d="M188 177q-4-10 4-13m9 13q2-10 11-11" stroke="#8fe0b2" stroke-width="4"/>
  <circle cx="180" cy="188" r="3" fill="#ffe4a2" stroke="none"/>
  <path d="M54 276h284" stroke="{stroke}" stroke-width="6"/>
</g>"""


def defs(accent: str, secondary: str, background: str) -> str:
    return f"""<defs>
  <linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{background}"/><stop offset="1" stop-color="#0c0b11"/></linearGradient>
  <linearGradient id="wood" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="{accent}"/><stop offset="1" stop-color="{secondary}"/></linearGradient>
  <linearGradient id="fruit" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#ffb1a4"/><stop offset="1" stop-color="#b93f75"/></linearGradient>
  <linearGradient id="word" x1="0" y1="0" x2="1" y2="0"><stop stop-color="{accent}"/><stop offset="1" stop-color="{secondary}"/></linearGradient>
  <radialGradient id="halo"><stop stop-color="{secondary}" stop-opacity=".36"/><stop offset="1" stop-color="{secondary}" stop-opacity="0"/></radialGradient>
  <pattern id="grid" width="36" height="36" patternUnits="userSpaceOnUse"><path d="M36 0H0V36" fill="none" stroke="{accent}" stroke-opacity=".13"/></pattern>
  <filter id="glow" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="7" result="blur"/><feMerge><feMergeNode in="blur"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
</defs>"""


def motif(style: str, accent: str, secondary: str) -> str:
    if style == "feira":
        return f'''<path d="M750 151h310l42 64H708z" fill="{accent}" opacity=".28"/><path d="M708 215h394" stroke="{accent}" stroke-width="8" stroke-dasharray="26 14" opacity=".8"/><circle cx="1068" cy="134" r="62" fill="url(#halo)"/>'''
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
  <title id="title">{NAME}</title><desc id="desc">Um baú aberto com três berries brilhantes.</desc>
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
