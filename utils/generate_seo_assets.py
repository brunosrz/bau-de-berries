#!/usr/bin/env python3
"""Generate localized social cards and site icons from SVG source assets."""

import struct
import subprocess
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "public"

CARDS = {
    "pt": {
        "kicker": "Uma comunidade de 350 membros com projetos próprios",
        "line_one": "Cinco admins.",
        "line_two": "Zero plano.",
        "line_three": "Muita zueira.",
        "subtitle_one": "Tutoriais, dúvidas, consultoria e divulgação de projetos",
        "subtitle_two": "próprios. Cada dev cuida do seu jogo; ajuda, ideias e resenha",
        "subtitle_three": "são coletivas.",
        "cta": "Conheça os admins",
        "join": "Entrar no grupo",
        "panel": "PAINEL DA COMUNIDADE",
        "status": "MODO RESENHA",
        "focus": "Cada um no seu jogo",
        "focus_detail": "Ajuda, ideias e divulgação circulam por aqui.",
        "tutorials": "Tutoriais",
        "advice": "Consultoria",
        "showcase": "Divulgação",
        "members": "MEMBROS NA RESENHA",
        "admins": "5 ADMINS",
    },
    "en": {
        "kicker": "A community of 350 members with independent projects",
        "line_one": "Five admins.",
        "line_two": "No plan.",
        "line_three": "More chaos.",
        "subtitle_one": "Tutorials, questions, advice, and a place to share",
        "subtitle_two": "independent projects. Everyone makes their own game;",
        "subtitle_three": "help, ideas, and banter are shared.",
        "cta": "Meet the admins",
        "join": "Join the group",
        "panel": "COMMUNITY DASHBOARD",
        "status": "BANTER MODE",
        "focus": "Everyone on their own game",
        "focus_detail": "Help, ideas, and project spotlights are shared here.",
        "tutorials": "Tutorials",
        "advice": "Peer advice",
        "showcase": "Showcase",
        "members": "MEMBERS IN THE CHAT",
        "admins": "5 ADMINS",
    },
}


def svg_definitions() -> str:
    return """  <defs>
    <linearGradient id="background" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#101012"/><stop offset="1" stop-color="#101012"/></linearGradient>
    <linearGradient id="accent" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fde68a"/><stop offset=".48" stop-color="#fda4af"/><stop offset="1" stop-color="#c4b5fd"/></linearGradient>
    <radialGradient id="right-glow"><stop offset="0" stop-color="#7542aa" stop-opacity=".2"/><stop offset="1" stop-color="#7542aa" stop-opacity="0"/></radialGradient>
    <radialGradient id="left-glow"><stop offset="0" stop-color="#cf4347" stop-opacity=".12"/><stop offset="1" stop-color="#cf4347" stop-opacity="0"/></radialGradient>
  </defs>
"""


def svg_background() -> str:
    return """  <rect width="1200" height="630" fill="url(#background)"/>
  <ellipse cx="935" cy="312" rx="410" ry="300" fill="url(#right-glow)"/>
  <ellipse cx="72" cy="560" rx="400" ry="260" fill="url(#left-glow)"/>

"""


def svg_orbit() -> str:
    return """  <!-- Decorative orbit reconstructed from public/hero-community.svg. -->
  <g transform="translate(678 78) scale(.72)" fill="none">
    <circle cx="320" cy="320" r="238" stroke="url(#accent)" stroke-opacity=".45"/>
    <circle cx="320" cy="320" r="204" stroke="#fff" stroke-opacity=".07" stroke-dasharray="2 11"/>
    <ellipse cx="320" cy="320" rx="252" ry="122" transform="rotate(-31 320 320)" stroke="url(#accent)" stroke-opacity=".35"/>
    <ellipse cx="320" cy="320" rx="252" ry="122" transform="rotate(31 320 320)" stroke="#fff" stroke-opacity=".07"/>
    <path d="M125 164 220 231M515 162 420 231M126 478l96-67m291 67-94-67M320 82v102" stroke="url(#accent)" stroke-opacity=".32" stroke-dasharray="3 8"/>
    <circle cx="125" cy="164" r="14" fill="#fde68a" fill-opacity=".18" stroke="none"/><circle cx="125" cy="164" r="6" fill="#fde68a" stroke="none"/>
    <circle cx="515" cy="162" r="14" fill="#fda4af" fill-opacity=".18" stroke="none"/><circle cx="515" cy="162" r="6" fill="#fda4af" stroke="none"/>
    <circle cx="126" cy="478" r="14" fill="#6ee7b7" fill-opacity=".18" stroke="none"/><circle cx="126" cy="478" r="6" fill="#6ee7b7" stroke="none"/>
    <circle cx="513" cy="478" r="14" fill="#c4b5fd" fill-opacity=".18" stroke="none"/><circle cx="513" cy="478" r="6" fill="#c4b5fd" stroke="none"/>
    <circle cx="320" cy="82" r="14" fill="#fdba74" fill-opacity=".18" stroke="none"/><circle cx="320" cy="82" r="6" fill="#fdba74" stroke="none"/>
  </g>

"""


def svg_hero_copy(text: dict[str, str]) -> str:
    return f"""  <!-- Homepage hero copy only; the site header is intentionally omitted. -->
  <circle cx="27" cy="58" r="7" fill="#6ee7b7" fill-opacity=".12"/><circle cx="27" cy="58" r="3.5" fill="#6ee7b7"/>
  <text x="45" y="62" fill="#a1a1aa" font-family="'DM Mono',monospace" font-size="11" letter-spacing="2.1">{text["kicker"].upper()}</text>
  <text x="25" y="174" fill="#faf9f6" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="82" font-weight="600" letter-spacing="-5.5">{text["line_one"]}</text>
  <text x="25" y="269" fill="url(#accent)" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="82" font-weight="600" letter-spacing="-5.5">{text["line_two"]}</text>
  <text x="25" y="364" fill="url(#accent)" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="82" font-weight="600" letter-spacing="-5.5">{text["line_three"]}</text>
  <text x="25" y="424" fill="#a1a1aa" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="19">{text["subtitle_one"]}</text>
  <text x="25" y="459" fill="#a1a1aa" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="19">{text["subtitle_two"]}</text>
  <text x="25" y="494" fill="#a1a1aa" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="19">{text["subtitle_three"]}</text>
  <rect x="24" y="539" width="215" height="52" rx="26" fill="#fff"/>
  <text x="45" y="571" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="14" font-weight="600">{text["cta"]}</text>
  <path d="M202 557v14m-6-6 6 6 6-6" fill="none" stroke="#18181b" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
  <rect x="252" y="539" width="184" height="52" rx="26" fill="#16151b" fill-opacity=".82" stroke="#fff" stroke-opacity=".16"/>
  <text x="275" y="571" fill="#d4d4d8" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="14" font-weight="500">{text["join"]}</text>
  <path d="M410 557h10v10m0-10-11 11m5-11h-4a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h7a2 2 0 0 0 2-2v-4" fill="none" stroke="#d4d4d8" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>

"""


def svg_community_panel(text: dict[str, str]) -> str:
    return f"""  <!-- CommunityHeroVisual panel -->
  <rect x="679" y="174" width="460" height="285" rx="28" fill="#111114" fill-opacity=".94" stroke="#fff" stroke-opacity=".1"/>
  <path d="M679 226h460" stroke="#fff" stroke-opacity=".1"/>
  <circle cx="705" cy="201" r="4.5" fill="#fb7185"/><circle cx="720" cy="201" r="4.5" fill="#facc15"/><circle cx="735" cy="201" r="4.5" fill="#34d399"/>
  <text x="751" y="205" fill="#a1a1aa" font-family="'DM Mono',monospace" font-size="10" letter-spacing="1.7">{text["panel"]}</text>
  <rect x="1012" y="188" width="104" height="26" rx="13" fill="#10231e" stroke="#34d399" stroke-opacity=".25"/>
  <text x="1064" y="205" text-anchor="middle" fill="#6ee7b7" font-family="'DM Mono',monospace" font-size="8.5" letter-spacing=".8">{text["status"]}</text>
  <rect x="701" y="252" width="416" height="97" rx="19" fill="#1b1b20" stroke="#fff" stroke-opacity=".08"/>
  <rect x="719" y="269" width="61" height="61" rx="14" fill="url(#accent)" fill-opacity=".16"/>
  <g transform="translate(738 287)" fill="none" stroke="#fde7a4" stroke-linecap="round" stroke-linejoin="round" stroke-width="2">
    <path d="M6 11h4m-2-2v4m7-1h.01M18 10h.01"/>
    <path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59q-.008.077-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258q-.01-.075-.017-.151A4 4 0 0 0 17.32 5"/>
  </g>
  <text x="797" y="293" fill="#f4f4f5" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="14" font-weight="600">{text["focus"]}</text>
  <text x="797" y="318" fill="#a1a1aa" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="12">{text["focus_detail"]}</text>
  <rect x="701" y="366" width="127" height="75" rx="14" fill="#19191e" stroke="#fff" stroke-opacity=".08"/>
  <rect x="840" y="366" width="127" height="75" rx="14" fill="#19191e" stroke="#fff" stroke-opacity=".08"/>
  <rect x="979" y="366" width="138" height="75" rx="14" fill="#19191e" stroke="#fff" stroke-opacity=".08"/>
  <g transform="translate(752.5 381)" fill="none" stroke="#fde68a" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8">
    <path d="M12 5v16"/>
    <path d="M20.001 19A2 2 0 0 0 22 17V5a2 2 0 0 0-1.999-2L16 3.002A5 5 0 0 0 12 5a5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 1.999 2H8a5 5 0 0 1 4 2 5 5 0 0 1 4-2z"/>
  </g>
  <g transform="translate(891.5 381)" fill="none" stroke="#fda4af" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8">
    <path d="M16 10a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 14.286V4a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>
    <path d="M20 9a2 2 0 0 1 2 2v10.286a.71.71 0 0 1-1.212.502l-2.202-2.202A2 2 0 0 0 17.172 19H10a2 2 0 0 1-2-2v-1"/>
  </g>
  <g transform="translate(1036 381)" fill="none" stroke="#c4b5fd" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8">
    <path d="M11 6a13 13 0 0 0 8.4-2.8A1 1 0 0 1 21 4v12a1 1 0 0 1-1.6.8A13 13 0 0 0 11 14H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z"/>
    <path d="M6 14a12 12 0 0 0 2.4 7.2 2 2 0 0 0 3.2-2.4A8 8 0 0 1 10 14"/>
    <path d="M8 6v8"/>
  </g>
  <text x="764.5" y="425" text-anchor="middle" fill="#d4d4d8" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9.5">{text["tutorials"]}</text>
  <text x="903.5" y="425" text-anchor="middle" fill="#d4d4d8" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9.5">{text["advice"]}</text>
  <text x="1048" y="425" text-anchor="middle" fill="#d4d4d8" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9.5">{text["showcase"]}</text>

"""


def svg_hero_badges(text: dict[str, str]) -> str:
    return f"""  <!-- Floating membership stamp and admin strip from the real hero. -->
  <rect x="966" y="100" width="216" height="66" rx="17" fill="#16151b" stroke="#fff" stroke-opacity=".1"/>
  <rect x="984" y="114" width="39" height="39" rx="12" fill="#c4b5fd" fill-opacity=".1"/>
  <g transform="translate(991.5 121.5)" fill="none" stroke="#c4b5fd" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
    <path d="M18 21a8 8 0 0 0-16 0"/>
    <circle cx="10" cy="8" r="5"/>
    <path d="M22 20c0-3.37-2-6.5-4-8a5 5 0 0 0-.45-8.3"/>
  </g>
  <text x="1035" y="127" fill="#fafafa" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="17" font-weight="600">350</text>
  <text x="1035" y="145" fill="#a1a1aa" font-family="'DM Mono',monospace" font-size="8" letter-spacing=".8">{text["members"]}</text>
  <rect x="637" y="476" width="244" height="62" rx="17" fill="#16151b" stroke="#fff" stroke-opacity=".1"/>
  <circle cx="672" cy="507" r="15.5" fill="#fb7185"/><circle cx="698" cy="507" r="15.5" fill="#38bdf8"/><circle cx="724" cy="507" r="15.5" fill="#a78bfa"/><circle cx="750" cy="507" r="15.5" fill="#fbbf24"/><circle cx="776" cy="507" r="15.5" fill="#10b981"/>
  <text x="672" y="511" text-anchor="middle" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9" font-weight="700">B</text><text x="698" y="511" text-anchor="middle" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9" font-weight="700">D</text><text x="724" y="511" text-anchor="middle" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9" font-weight="700">L</text><text x="750" y="511" text-anchor="middle" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9" font-weight="700">P</text><text x="776" y="511" text-anchor="middle" fill="#18181b" font-family="'Space Grotesk','Noto Sans',sans-serif" font-size="9" font-weight="700">K</text>
  <text x="803" y="511" fill="#a1a1aa" font-family="'DM Mono',monospace" font-size="8" letter-spacing=".8">{text["admins"]}</text>
"""


def card_svg(copy: dict[str, str]) -> str:
    text = {key: escape(value) for key, value in copy.items()}
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img" aria-labelledby="title description">\n'
        + svg_definitions()
        + f'<title id="title">Desenvolvedores de Jogos</title><desc id="description">{text["kicker"]}. {text["line_one"]} {text["line_two"]} {text["line_three"]}</desc>\n'
        + svg_background()
        + svg_orbit()
        + svg_hero_copy(text)
        + svg_community_panel(text)
        + svg_hero_badges(text)
        + "</svg>\n"
    )


def icon_svg() -> str:
    return """<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#09090b" />
      <stop offset="1" stop-color="#21172b" />
    </linearGradient>
    <linearGradient id="accent" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#fde68a" />
      <stop offset=".5" stop-color="#fda4af" />
      <stop offset="1" stop-color="#c4b5fd" />
    </linearGradient>
  </defs>
  <rect x="12" y="12" width="488" height="488" rx="128" fill="url(#bg)" stroke="url(#accent)" stroke-width="8" />
  <path d="M140 186h92a70 70 0 0 1 0 140h-92z" fill="none" stroke="url(#accent)" stroke-width="26" stroke-linejoin="round" />
  <circle cx="345" cy="216" r="18" fill="#fda4af" />
  <circle cx="389" cy="260" r="18" fill="#c4b5fd" />
  <circle cx="345" cy="304" r="18" fill="#fde68a" />
</svg>
"""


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
    if not platform_assets.is_dir():
        return

    for png_path in sorted(platform_assets.glob("*.png")):
        render_webp(png_path, png_path.with_suffix(".webp"))


def main() -> None:
    PUBLIC.mkdir(exist_ok=True)
    for locale, copy in CARDS.items():
        svg_path = PUBLIC / f"social-card-{locale}.svg"
        svg_path.write_text(card_svg(copy), encoding="utf-8")
        png_path = PUBLIC / f"social-card-{locale}.png"
        render_png(svg_path, png_path)
        render_webp(png_path, PUBLIC / f"social-card-{locale}.webp")

    icon_path = PUBLIC / "favicon.svg"
    icon_path.write_text(icon_svg(), encoding="utf-8")
    for size in (16, 32, 48, 180, 192, 512):
        output = "apple-touch-icon.png" if size == 180 else f"favicon-{size}x{size}.png"
        render_png(icon_path, PUBLIC / output, size)

    render_platform_webp_fallbacks()

    ico_images = [
        (size, (PUBLIC / f"favicon-{size}x{size}.png").read_bytes())
        for size in (16, 32, 48)
    ]
    directory_size = 6 + (16 * len(ico_images))
    entries = []
    image_offset = directory_size
    for size, image in ico_images:
        entries.append(
            struct.pack(
                "<BBBBHHII",
                size if size < 256 else 0,
                size if size < 256 else 0,
                0,
                0,
                1,
                32,
                len(image),
                image_offset,
            )
        )
        image_offset += len(image)
    ico = struct.pack("<HHH", 0, 1, len(ico_images)) + b"".join(entries)
    ico += b"".join(image for _, image in ico_images)
    (PUBLIC / "favicon.ico").write_bytes(ico)


if __name__ == "__main__":
    main()
