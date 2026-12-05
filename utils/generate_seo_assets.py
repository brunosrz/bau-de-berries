#!/usr/bin/env python3
"""Generate localized social cards and site icons from SVG source assets."""

from pathlib import Path
import struct
import subprocess


ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "public"

CARDS = {
    "pt": {
        "line_one": "Cinco admins.",
        "line_two": "Zero plano.",
        "line_three": "Muita zueira.",
        "subtitle": "Comunidade de devs, ajuda mútua e muita resenha.",
        "label": "APRESENTAÇÃO NADA OFICIAL",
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
        "line_one": "Five admins.",
        "line_two": "No plan.",
        "line_three": "More chaos.",
        "subtitle": "Game devs, peer support, and plenty of banter.",
        "label": "A VERY UNOFFICIAL INTRODUCTION",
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


def card_svg(locale: str, copy: dict[str, str]) -> str:
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <defs>
    <linearGradient id="background" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#09090b" />
      <stop offset="1" stop-color="#17131f" />
    </linearGradient>
    <linearGradient id="accent" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#fde68a" />
      <stop offset=".48" stop-color="#fda4af" />
      <stop offset="1" stop-color="#c4b5fd" />
    </linearGradient>
    <radialGradient id="glow">
      <stop offset="0" stop-color="#8b5cf6" stop-opacity=".28" />
      <stop offset="1" stop-color="#8b5cf6" stop-opacity="0" />
    </radialGradient>
  </defs>
  <rect width="1200" height="630" fill="url(#background)" />
  <circle cx="890" cy="314" r="340" fill="url(#glow)" />
  <rect x="34" y="34" width="1132" height="562" rx="32" fill="none" stroke="#ffffff" stroke-opacity=".1" />
  <circle cx="890" cy="320" r="218" fill="none" stroke="url(#accent)" stroke-opacity=".2" stroke-width="2" />
  <circle cx="890" cy="320" r="185" fill="none" stroke="#ffffff" stroke-opacity=".08" stroke-dasharray="2 12" stroke-width="2" />
  <path d="M890 102v58M672 320h32M1076 320h32M735 166l42 42m226 226 42 42M1045 166l-42 42m-226 226-42 42" stroke="url(#accent)" stroke-opacity=".22" stroke-width="2" />
  <circle cx="890" cy="102" r="7" fill="#fbbf77" />
  <circle cx="672" cy="320" r="6" fill="#fda4af" />
  <circle cx="1108" cy="320" r="6" fill="#c4b5fd" />

  <rect x="642" y="176" width="496" height="306" rx="28" fill="#111114" stroke="#ffffff" stroke-opacity=".16" />
  <path d="M642 235h496" stroke="#ffffff" stroke-opacity=".1" />
  <circle cx="674" cy="207" r="6" fill="#fb7185" />
  <circle cx="695" cy="207" r="6" fill="#facc15" />
  <circle cx="716" cy="207" r="6" fill="#34d399" />
  <text x="738" y="212" fill="#a1a1aa" font-family="'DM Mono', monospace" font-size="12" letter-spacing="2">{copy['panel']}</text>
  <rect x="976" y="191" width="139" height="31" rx="15.5" fill="#10231e" stroke="#34d399" stroke-opacity=".35" />
  <text x="1045.5" y="211" text-anchor="middle" fill="#6ee7b7" font-family="'DM Mono', monospace" font-size="10" letter-spacing="1">{copy['status']}</text>

  <rect x="668" y="254" width="444" height="88" rx="20" fill="#1b1b20" stroke="#ffffff" stroke-opacity=".1" />
  <rect x="688" y="270" width="56" height="56" rx="14" fill="url(#accent)" fill-opacity=".16" />
  <g transform="translate(107.85 45) scale(.85)">
    <path d="M701 295h10m-5-5v10m20-3h.1m9 7h.1m-35 12c-5 0-8-4-7-9l2-13c.5-4 4-7 8-7h35c4 0 7.5 3 8 7l2 13c1 5-2 9-7 9-3 0-5-1-7-4l-2-3h-20l-2 3c-2 3-4 4-7 4Z" fill="none" stroke="url(#accent)" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" />
  </g>
  <text x="760" y="290" fill="#f4f4f5" font-family="Inter, Arial, sans-serif" font-size="17" font-weight="600">{copy['focus']}</text>
  <text x="760" y="316" fill="#a1a1aa" font-family="Inter, Arial, sans-serif" font-size="13">{copy['focus_detail']}</text>

  <rect x="668" y="357" width="139" height="91" rx="17" fill="#19191e" stroke="#ffffff" stroke-opacity=".1" />
  <rect x="819" y="357" width="139" height="91" rx="17" fill="#19191e" stroke="#ffffff" stroke-opacity=".1" />
  <rect x="970" y="357" width="142" height="91" rx="17" fill="#19191e" stroke="#ffffff" stroke-opacity=".1" />
  <path d="M731 378v20m0-20h14a4 4 0 0 1 4 4v13h-18Zm0 4h18m-9-4v5" stroke="#fde68a" stroke-width="2" stroke-linejoin="round" />
  <path d="M880 378h14a4 4 0 0 1 4 4v11h-5l-5 5v-5h-8v-11a4 4 0 0 1 4-4Zm-8 8v13h8v5l5-5" fill="none" stroke="#fda4af" stroke-width="2" stroke-linejoin="round" />
  <path d="m1027 385 17-6v18l-17-6v-6Zm0 6-3 10h7l3-8m10-13 4-4" fill="none" stroke="#c4b5fd" stroke-width="2" stroke-linejoin="round" />
  <text x="737.5" y="430" text-anchor="middle" fill="#d4d4d8" font-family="Inter, Arial, sans-serif" font-size="11">{copy['tutorials']}</text>
  <text x="888.5" y="430" text-anchor="middle" fill="#d4d4d8" font-family="Inter, Arial, sans-serif" font-size="11">{copy['advice']}</text>
  <text x="1041" y="430" text-anchor="middle" fill="#d4d4d8" font-family="Inter, Arial, sans-serif" font-size="11">{copy['showcase']}</text>

  <rect x="850" y="94" width="270" height="70" rx="20" fill="#19191e" stroke="#ffffff" stroke-opacity=".16" />
  <rect x="867" y="109" width="40" height="40" rx="13" fill="#8b5cf6" fill-opacity=".14" />
  <circle cx="880" cy="122" r="4" fill="none" stroke="#c4b5fd" stroke-width="1.8" />
  <circle cx="895" cy="122" r="4" fill="none" stroke="#c4b5fd" stroke-width="1.8" />
  <path d="M873 138c0-7 3-11 7-11s7 4 7 11m2 0c0-7 3-11 7-11s7 4 7 11" fill="none" stroke="#c4b5fd" stroke-width="1.8" stroke-linecap="round" />
  <text x="922" y="121" fill="#fafafa" font-family="Inter, Arial, sans-serif" font-size="22" font-weight="700">350</text>
  <text x="922" y="143" fill="#a1a1aa" font-family="'DM Mono', monospace" font-size="10" letter-spacing="1">{copy['members']}</text>

  <rect x="625" y="500" width="282" height="67" rx="19" fill="#19191e" stroke="#ffffff" stroke-opacity=".16" />
  <circle cx="660" cy="533.5" r="15" fill="#fb7185" /><circle cx="688" cy="533.5" r="15" fill="#38bdf8" /><circle cx="716" cy="533.5" r="15" fill="#a78bfa" /><circle cx="744" cy="533.5" r="15" fill="#fbbf24" /><circle cx="772" cy="533.5" r="15" fill="#10b981" />
  <text x="660" y="537.5" text-anchor="middle" fill="#18181b" font-family="Inter, Arial, sans-serif" font-size="10" font-weight="700">B</text>
  <text x="688" y="537.5" text-anchor="middle" fill="#18181b" font-family="Inter, Arial, sans-serif" font-size="10" font-weight="700">D</text>
  <text x="716" y="537.5" text-anchor="middle" fill="#18181b" font-family="Inter, Arial, sans-serif" font-size="10" font-weight="700">L</text>
  <text x="744" y="537.5" text-anchor="middle" fill="#18181b" font-family="Inter, Arial, sans-serif" font-size="10" font-weight="700">P</text>
  <text x="772" y="537.5" text-anchor="middle" fill="#18181b" font-family="Inter, Arial, sans-serif" font-size="10" font-weight="700">K</text>
  <text x="801" y="538" fill="#a1a1aa" font-family="'DM Mono', monospace" font-size="10" letter-spacing="1">{copy['admins']}</text>
  <rect x="84" y="88" width="10" height="10" rx="5" fill="url(#accent)" />
  <text x="110" y="99" fill="#fda4af" font-family="Inter, Arial, sans-serif" font-size="17" font-weight="600" letter-spacing="4">{copy['label']}</text>
  <text x="82" y="228" fill="#fafafa" font-family="Inter, Arial, sans-serif" font-size="72" font-weight="700" letter-spacing="-3">{copy['line_one']}</text>
  <text x="82" y="318" fill="#fafafa" font-family="Inter, Arial, sans-serif" font-size="72" font-weight="700" letter-spacing="-3">{copy['line_two']}</text>
  <text x="82" y="408" fill="url(#accent)" font-family="Inter, Arial, sans-serif" font-size="72" font-weight="700" letter-spacing="-3">{copy['line_three']}</text>
  <text x="86" y="468" fill="#d4d4d8" font-family="Inter, Arial, sans-serif" font-size="22">{copy['subtitle']}</text>
  <path d="M86 518h84" stroke="url(#accent)" stroke-width="4" stroke-linecap="round" />
  <text x="86" y="558" fill="#a1a1aa" font-family="'DM Mono', monospace" font-size="18" letter-spacing="1">Desenvolvedores de Jogos</text>
  <text x="1090" y="558" text-anchor="end" fill="#71717a" font-family="'DM Mono', monospace" font-size="14">{locale.upper()} · 5 ADMINS</text>
</svg>
'''


def icon_svg() -> str:
    return '''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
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
'''


def render_png(svg_path: Path, output_path: Path, size: int | None = None) -> None:
    command = ["rsvg-convert", "--format=png"]
    if size is None:
        command.extend(["--width=1200", "--height=630"])
    else:
        command.extend([f"--width={size}", f"--height={size}"])
    command.extend([f"--output={output_path}", str(svg_path)])
    subprocess.run(command, check=True)


def main() -> None:
    PUBLIC.mkdir(exist_ok=True)
    for locale, copy in CARDS.items():
        svg_path = PUBLIC / f"social-card-{locale}.svg"
        svg_path.write_text(card_svg(locale, copy), encoding="utf-8")
        render_png(svg_path, PUBLIC / f"social-card-{locale}.png")

    icon_path = PUBLIC / "favicon.svg"
    icon_path.write_text(icon_svg(), encoding="utf-8")
    for size in (16, 32, 48, 180, 192, 512):
        output = "apple-touch-icon.png" if size == 180 else f"favicon-{size}x{size}.png"
        render_png(icon_path, PUBLIC / output, size)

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
