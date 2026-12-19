#!/usr/bin/env python3
"""Generate localized, route-specific social cards and site icons."""

import struct
import subprocess
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "apps" / "web" / "public"

# Each public page gets its own message and illustration in both languages.
CARDS = {
    "home": {
        "asset": "home-developer.png",
        "accent": "#38bdf8",
        "pt": (
            "Jogos nascem de ideias.",
            "Crescem em comunidade.",
            "Um lugar para criar, conversar e",
            "descobrir jogos independentes.",
        ),
        "en": (
            "Games begin with ideas.",
            "They grow in community.",
            "A place to create, connect, and",
            "discover independent games.",
        ),
    },
    "about": {
        "asset": "community-testing.png",
        "accent": "#34d399",
        "pt": (
            "Uma comunidade.",
            "Cada dev, seu jogo.",
            "Conheça as pessoas e os projetos",
            "que fazem parte dessa jornada.",
        ),
        "en": (
            "One community.",
            "Every dev, their game.",
            "Meet the people and projects",
            "that make up this journey.",
        ),
    },
    "social": {
        "asset": "social-feedback.png",
        "es": (
            "Las ideas crecen",
            "con la conversación.",
            "Comparte experiencias y proyectos",
            "con otros desarrolladores.",
        ),
        "accent": "#38bdf8",
        "pt": (
            "Ideias crescem",
            "na conversa.",
            "Troque experiências e compartilhe",
            "seus projetos com outros devs.",
        ),
        "en": (
            "Ideas grow",
            "through conversation.",
            "Exchange experience and share",
            "your projects with other developers.",
        ),
    },
    "store": {
        "asset": "store-discovery.png",
        "accent": "#fbbf24",
        "pt": (
            "Criações independentes.",
            "Novas descobertas.",
            "Encontre jogos, assets e projetos",
            "feitos por quem cria.",
        ),
        "en": (
            "Independent creations.",
            "New discoveries.",
            "Find games, assets, and projects",
            "made by their creators.",
        ),
    },
    "compilado": {
        "asset": "weekly-editorial.png",
        "accent": "#a78bfa",
        "pt": (
            "A semana dos jogos,",
            "em um só lugar.",
            "Notícias, novidades e lançamentos",
            "no Compilado semanal.",
        ),
        "en": (
            "This week in games,",
            "in one place.",
            "News, updates, and releases",
            "in the weekly Compilation.",
        ),
    },
    "podcast": {
        "asset": "podcast.png",
        "accent": "#fb7185",
        "pt": (
            "Boas conversas",
            "sobre jogos.",
            "Compilado, gameplays e entrevistas",
            "com quem desenvolve.",
        ),
        "en": (
            "Good conversations",
            "about games.",
            "Compilation, gameplay, and interviews",
            "with game developers.",
        ),
    },
    "roadmap": {
        "asset": None,
        "accent": "#fbbf24",
        "pt": (
            "Uma jornada",
            "em construção.",
            "Acompanhe os planos e as",
            "atualizações da comunidade.",
        ),
        "en": (
            "A journey",
            "taking shape.",
            "Follow the community's plans",
            "and updates.",
        ),
    },
    "privacy": {
        "asset": None,
        "accent": "#34d399",
        "pt": (
            "Privacidade",
            "com clareza.",
            "Entenda como o site trata dados",
            "e controle suas preferências.",
        ),
        "en": (
            "Privacy",
            "with clarity.",
            "Learn how the site handles data",
            "and manage your preferences.",
        ),
    },
    "gallery": {
        "asset": "community-testing.png",
        "accent": "#38bdf8",
        "pt": (
            "Artes da",
            "comunidade.",
            "Ilustrações, banners e identidade",
            "visual de quem cria jogos.",
        ),
        "en": (
            "Community",
            "artwork.",
            "Illustrations, banners, and visual",
            "identity for game creators.",
        ),
    },
    "contributions": {
        "asset": "community-testing.png",
        "accent": "#34d399",
        "pt": (
            "Impulso",
            "coletivo.",
            "Uma comunidade cresce com",
            "quem acredita nela.",
        ),
        "en": (
            "Community",
            "contributions.",
            "A community grows with",
            "the people who believe in it.",
        ),
    },
}


def illustration_svg(page: str, asset: str | None, accent: str) -> str:
    if asset:
        image_path = PUBLIC / "images" / "platform" / asset
        if not image_path.is_file():
            raise FileNotFoundError(f"Ilustração ausente para {page}: {image_path}")
        return f'<image href="images/platform/{escape(asset)}" x="632" y="90" width="520" height="450" preserveAspectRatio="xMidYMid meet"/>'

    if page == "roadmap":
        return f'''<g transform="translate(700 145)" fill="none" stroke="{accent}" stroke-linecap="round" stroke-linejoin="round">
  <path d="M35 250c90-190 175 150 280-45s155-80 175-145" stroke-width="8" stroke-opacity=".75"/>
  <circle cx="35" cy="250" r="17" fill="#101012" stroke-width="7"/><circle cx="175" cy="236" r="17" fill="#101012" stroke-width="7"/><circle cx="315" cy="205" r="17" fill="#101012" stroke-width="7"/><circle cx="490" cy="60" r="17" fill="#101012" stroke-width="7"/>
  <path d="M35 285v42m140-55v55m140-87v48m175-228v48" stroke-width="2" stroke-dasharray="4 8" stroke-opacity=".4"/>
</g>'''
    return f'''<g transform="translate(785 135)" fill="none" stroke="{accent}" stroke-linecap="round" stroke-linejoin="round">
  <path d="M90 35h190l80 80v250H90z" stroke-width="7" stroke-opacity=".8"/><path d="M280 35v80h80M130 165h185M130 210h185M130 255h110" stroke-width="9" stroke-opacity=".55"/>
  <path d="m210 330 40 40 90-105" stroke-width="15"/><circle cx="250" cy="330" r="120" stroke-width="5" stroke-opacity=".25"/>
</g>'''


def card_svg(page: str, locale: str, data: dict[str, object]) -> str:
    line_one, line_two, description_one, description_two = data[locale]  # type: ignore[misc]
    accent = str(data["accent"])
    community_label = (
        "BRAZILIAN GAME DEVELOPMENT COMMUNITY"
        if locale == "en"
        else "COMUNIDAD BRASILEÑA DE DESARROLLO DE JUEGOS"
        if locale == "es"
        else "COMUNIDADE BRASILEIRA DE DESENVOLVIMENTO DE JOGOS"
    )
    title = escape(f"{line_one} {line_two}")
    site_name = "Berries Bounty" if locale == "en" else "Baú de Berries"
    brand_label = escape(site_name.upper())
    copy_one = escape(description_one)
    copy_two = escape(description_two)
    art = illustration_svg(page, data["asset"], accent)  # type: ignore[arg-type]
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title description">
  <defs>
    <linearGradient id="background" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#101012"/><stop offset="1" stop-color="#15121a"/></linearGradient>
    <linearGradient id="title-accent" x1="0" y1="0" x2="1" y2="0"><stop stop-color="{accent}"/><stop offset="1" stop-color="#fda4af"/></linearGradient>
    <radialGradient id="glow"><stop stop-color="{accent}" stop-opacity=".2"/><stop offset="1" stop-color="{accent}" stop-opacity="0"/></radialGradient>
  </defs>
  <title id="title">{title} | {site_name}</title><desc id="description">{copy_one} {copy_two}</desc>
  <rect width="1200" height="630" fill="url(#background)"/><ellipse cx="920" cy="330" rx="420" ry="340" fill="url(#glow)"/>
  <image href="brand/favicon-options/favicon-option-3-128.png" x="58" y="46" width="52" height="52" preserveAspectRatio="xMidYMid meet"/>
  <text x="124" y="82" fill="#faf9f6" font-family="Arial,sans-serif" font-size="22" font-weight="700" letter-spacing="1.2">{brand_label}</text>
  <text x="64" y="245" fill="#faf9f6" font-family="Arial,sans-serif" font-size="52" font-weight="700" letter-spacing="-1.5">{escape(line_one)}</text>
  <text x="64" y="315" fill="url(#title-accent)" font-family="Arial,sans-serif" font-size="52" font-weight="700" letter-spacing="-1.5">{escape(line_two)}</text>
  <path d="M65 365h92" stroke="{accent}" stroke-width="5" stroke-linecap="round"/>
  <text x="64" y="410" fill="#d4d4d8" font-family="Arial,sans-serif" font-size="20">{copy_one}</text>
  <text x="64" y="443" fill="#d4d4d8" font-family="Arial,sans-serif" font-size="20">{copy_two}</text>
  {art}
  <path d="M64 566h1072" stroke="#fff" stroke-opacity=".12"/>
  <text x="64" y="598" fill="#a1a1aa" font-family="Arial,sans-serif" font-size="13" letter-spacing="2">{community_label}</text>
</svg>
'''


def render_png(svg_path: Path, output_path: Path, size: int | None = None) -> None:
    command = ["rsvg-convert", "--format=png"]
    if size is None:
        command.extend(["--width=1200", "--height=630"])
    else:
        command.extend([f"--width={size}", f"--height={size}"])
    command.extend([f"--output={output_path}", str(svg_path)])
    subprocess.run(command, check=True)
    if not output_path.is_file() or output_path.stat().st_size == 0:
        raise RuntimeError(f"A conversão não produziu um PNG válido: {output_path}")


def render_png_from_image(source_path: Path, output_path: Path, size: int) -> None:
    command = [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-i",
        str(source_path),
        "-vf",
        f"scale={size}:{size}:force_original_aspect_ratio=decrease:flags=lanczos,pad={size}:{size}:(ow-iw)/2:(oh-ih)/2:color=0x00000000",
        "-frames:v",
        "1",
        "-pix_fmt",
        "rgba",
        str(output_path),
    ]
    subprocess.run(command, check=True)
    if not output_path.is_file() or output_path.stat().st_size == 0:
        raise RuntimeError(f"A conversão não produziu um PNG válido: {output_path}")


def render_webp(png_path: Path, output_path: Path) -> None:
    command = [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-i",
        str(png_path),
        "-frames:v",
        "1",
        "-c:v",
        "libwebp",
        "-quality",
        "95",
        "-compression_level",
        "6",
        "-preset",
        "drawing",
        str(output_path),
    ]
    try:
        subprocess.run(command, check=True)
    except FileNotFoundError as error:
        raise RuntimeError(
            "ffmpeg com suporte a libwebp é necessário para gerar os assets WebP."
        ) from error
    except subprocess.CalledProcessError as error:
        output_path.unlink(missing_ok=True)
        raise RuntimeError(
            "ffmpeg não conseguiu codificar WebP; confira se libwebp está disponível."
        ) from error
    if not output_path.is_file() or output_path.stat().st_size == 0:
        raise RuntimeError(f"A conversão não produziu um WebP válido: {output_path}")


def render_platform_webp_fallbacks() -> None:
    platform_assets = PUBLIC / "images" / "platform"
    if platform_assets.is_dir():
        for png_path in sorted(platform_assets.glob("*.png")):
            render_webp(png_path, png_path.with_suffix(".webp"))


def write_favicon() -> None:
    icon_source = PUBLIC / "brand" / "favicon-options" / "favicon-option-3-128.png"
    original_chest = PUBLIC / "bau-tesouro-frutas-moedas.png"
    for size in (16, 32, 48):
        render_png_from_image(icon_source, PUBLIC / f"favicon-{size}x{size}.png", size)
    for size in (180, 192, 512):
        output = "apple-touch-icon.png" if size == 180 else f"favicon-{size}x{size}.png"
        render_png_from_image(original_chest, PUBLIC / output, size)
    images = [
        (size, (PUBLIC / f"favicon-{size}x{size}.png").read_bytes())
        for size in (16, 32, 48)
    ]
    offset = 6 + (16 * len(images))
    entries = []
    for size, image in images:
        entries.append(
            struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(image), offset)
        )
        offset += len(image)
    ico = (
        struct.pack("<HHH", 0, 1, len(images))
        + b"".join(entries)
        + b"".join(image for _, image in images)
    )
    (PUBLIC / "favicon.ico").write_bytes(ico)


def main() -> None:
    PUBLIC.mkdir(exist_ok=True)
    for page, data in CARDS.items():
        for locale in ("pt", "en"):
            svg_path = PUBLIC / f"social-card-{page}-{locale}.svg"
            svg_path.write_text(card_svg(page, locale, data), encoding="utf-8")
            png_path = svg_path.with_suffix(".png")
            render_png(svg_path, png_path)
            render_webp(png_path, svg_path.with_suffix(".webp"))
    write_favicon()
    render_platform_webp_fallbacks()


if __name__ == "__main__":
    main()
