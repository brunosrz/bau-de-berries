#!/usr/bin/env python3
"""Generate the editable Baú de Berries ecosystem pitch deck.

Run from the repository root with:
    uv run --no-project --with-requirements utils/requirements-pitch.txt \
        python utils/generate_pitch_deck.py

All copy and diagrams are editable PowerPoint shapes. Illustrations are embedded
from the project's existing public assets and compressed for a portable deck.
"""

from __future__ import annotations

import argparse
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageOps
from pptx import Presentation
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
from pptx.util import Inches, Pt

ROOT = Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "apps" / "web" / "public"
DEFAULT_OUTPUT = ROOT / "docs" / "pitch-ecossistema-bau-de-berries.pptx"

COLORS = {
    "plum": "17111B",
    "plum_light": "211625",
    "panel": "2B1E30",
    "panel_light": "332337",
    "cream": "F4EAD7",
    "muted": "C5B8C5",
    "soft": "988A9A",
    "gold": "EFBC66",
    "coral": "DF7D70",
    "berry": "C96D83",
    "sage": "AEB58B",
    "blue": "9DB8D0",
    "line": "59475A",
    "ink": "251A27",
    "paper_muted": "6F625F",
}

ACCENTS = ["gold", "coral", "blue", "sage", "berry", "gold"]
FONT_DISPLAY = "Georgia"
FONT_BODY = "Aptos"


def rgb(name_or_hex: str) -> RGBColor:
    value = COLORS.get(name_or_hex, name_or_hex).lstrip("#")
    return RGBColor.from_string(value.upper())


def add_box(slide, x, y, width, height, color, *, rounded=False, line=None):
    shape = slide.shapes.add_shape(
        MSO_SHAPE.ROUNDED_RECTANGLE if rounded else MSO_SHAPE.RECTANGLE,
        Inches(x),
        Inches(y),
        Inches(width),
        Inches(height),
    )
    shape.fill.solid()
    shape.fill.fore_color.rgb = rgb(color)
    shape.line.fill.background() if line is None else None
    if line is not None:
        shape.line.color.rgb = rgb(line)
        shape.line.width = Pt(0.8)
    if rounded:
        shape.adjustments[0] = 0.12
    return shape


def add_text(
    slide,
    text: str,
    x: float,
    y: float,
    width: float,
    height: float,
    *,
    size: float = 15,
    color: str = "cream",
    bold: bool = False,
    font: str = FONT_BODY,
    align: str = "left",
    valign: str = "top",
    margin: float = 0,
    italic: bool = False,
):
    shape = slide.shapes.add_textbox(
        Inches(x), Inches(y), Inches(width), Inches(height)
    )
    frame = shape.text_frame
    frame.clear()
    frame.word_wrap = True
    frame.margin_left = Inches(margin)
    frame.margin_right = Inches(margin)
    frame.margin_top = Inches(margin)
    frame.margin_bottom = Inches(margin)
    frame.vertical_anchor = {
        "top": MSO_ANCHOR.TOP,
        "middle": MSO_ANCHOR.MIDDLE,
        "bottom": MSO_ANCHOR.BOTTOM,
    }[valign]
    paragraph = frame.paragraphs[0]
    paragraph.alignment = {
        "left": PP_ALIGN.LEFT,
        "center": PP_ALIGN.CENTER,
        "right": PP_ALIGN.RIGHT,
    }[align]
    paragraph.space_after = Pt(0)
    paragraph.space_before = Pt(0)
    paragraph.line_spacing = 1.02
    run = paragraph.add_run()
    run.text = text
    run.font.name = font
    run.font.size = Pt(size)
    run.font.bold = bold
    run.font.italic = italic
    run.font.color.rgb = rgb(color)
    return shape


def add_rule(slide, x, y, width, color="line", height=0.018):
    return add_box(slide, x, y, width, height, color)


def add_dot(slide, x, y, diameter, color):
    shape = slide.shapes.add_shape(
        MSO_SHAPE.OVAL, Inches(x), Inches(y), Inches(diameter), Inches(diameter)
    )
    shape.fill.solid()
    shape.fill.fore_color.rgb = rgb(color)
    shape.line.fill.background()
    return shape


def image_bytes(path: Path, *, size: tuple[int, int] | None = None) -> BytesIO:
    with Image.open(path) as source:
        image = ImageOps.exif_transpose(source).convert("RGB")
        if size:
            image = ImageOps.fit(
                image,
                size,
                method=Image.Resampling.LANCZOS,
                centering=(0.55, 0.5),
            )
        else:
            image.thumbnail((1600, 1200), Image.Resampling.LANCZOS)
        output = BytesIO()
        image.save(output, format="JPEG", quality=82, optimize=True, progressive=True)
        output.seek(0)
        return output


def add_image(slide, relative_path: str, x, y, width, height, *, alt="Ilustração"):
    path = PUBLIC / relative_path
    if not path.is_file():
        raise FileNotFoundError(f"Imagem do pitch deck não encontrada: {path}")
    pixels = (max(1, int(width * 150)), max(1, int(height * 150)))
    stream = image_bytes(path, size=pixels)
    picture = slide.shapes.add_picture(
        stream, Inches(x), Inches(y), Inches(width), Inches(height)
    )
    picture.name = alt
    return picture


def set_background(slide, color: str) -> None:
    fill = slide.background.fill
    fill.solid()
    fill.fore_color.rgb = rgb(color)


def add_footer(slide, number: int, *, light=False) -> None:
    line_color = "D2C2AA" if light else "line"
    text_color = "817773" if light else "soft"
    add_rule(slide, 0.67, 7.0, 12.0, line_color, 0.01)
    add_text(
        slide,
        "BAÚ DE BERRIES  /  PITCH DO ECOSSISTEMA",
        0.67,
        7.09,
        7.3,
        0.18,
        size=8.5,
        color=text_color,
        bold=True,
    )
    add_text(
        slide,
        f"{number:02d}",
        12.03,
        7.07,
        0.62,
        0.22,
        size=10,
        color="ink" if light else "gold",
        bold=True,
        align="right",
    )


def add_header(slide, kicker, title, subtitle, number, *, light=False):
    foreground = "ink" if light else "cream"
    secondary = "paper_muted" if light else "muted"
    add_text(
        slide,
        kicker.upper(),
        0.67,
        0.43,
        11.7,
        0.22,
        size=9.5,
        color="#9A5A37" if light else "gold",
        bold=True,
    )
    add_text(
        slide,
        title,
        0.67,
        0.82,
        12.0,
        0.77,
        size=27,
        color=foreground,
        bold=True,
        font=FONT_DISPLAY,
    )
    add_text(
        slide,
        subtitle,
        0.69,
        1.72,
        11.55,
        0.48,
        size=15,
        color=secondary,
    )
    add_footer(slide, number, light=light)


def new_slide(presentation, color="plum"):
    slide = presentation.slides.add_slide(presentation.slide_layouts[6])
    set_background(slide, color)
    return slide


def add_cover(presentation):
    slide = new_slide(presentation)
    add_box(slide, 0, 0, 7.0, 7.5, "plum")
    add_image(
        slide,
        "tesouros-frutas-bagas-sala-vintage.png",
        7.0,
        0,
        6.333,
        7.5,
        alt="Baú de Berries, oficina de criação e tesouros",
    )
    add_text(
        slide, "BAÚ DE BERRIES", 0.72, 0.65, 5.8, 0.32, size=13, color="gold", bold=True
    )
    add_text(
        slide,
        "Criar, compartilhar\ne encontrar jogos\nindependentes.",
        0.72,
        1.72,
        5.85,
        2.55,
        size=32,
        color="cream",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_text(
        slide, "Pitch do ecossistema", 0.76, 4.7, 5.4, 0.42, size=19, color="cream"
    )
    add_rule(slide, 0.76, 5.36, 2.8, "gold", 0.035)
    add_text(
        slide,
        "COMUNIDADE  ·  CRIAÇÃO  ·  DESCOBERTA",
        0.76,
        5.56,
        5.8,
        0.32,
        size=10,
        color="gold",
        bold=True,
    )
    add_text(
        slide,
        "Visão de produto  •  Dezembro de 2026",
        0.76,
        6.91,
        5.7,
        0.22,
        size=9,
        color="muted",
    )


def add_columns(slide, points, *, light=False, start_y=3.02):
    count = len(points)
    width = 2.75 if count == 4 else 3.63
    gap = 0.38 if count == 4 else 0.42
    left = 0.68
    for index, (title, body) in enumerate(points):
        x = left + index * (width + gap)
        accent = ACCENTS[index % len(ACCENTS)]
        add_rule(slide, x, start_y, width, accent, 0.04)
        add_text(
            slide,
            f"{index + 1:02d}",
            x,
            start_y + 0.18,
            0.55,
            0.35,
            size=19,
            color=accent,
            bold=True,
            font=FONT_DISPLAY,
        )
        add_text(
            slide,
            title,
            x,
            start_y + 0.65,
            width,
            0.65,
            size=15.5,
            color="ink" if light else "cream",
            bold=True,
        )
        add_text(
            slide,
            body,
            x,
            start_y + 1.42,
            width,
            1.0,
            size=12.5,
            color="paper_muted" if light else "muted",
        )


def add_split(slide, lead, points, *, light=False):
    foreground = "ink" if light else "cream"
    secondary = "paper_muted" if light else "muted"
    add_text(
        slide,
        lead,
        0.75,
        2.88,
        5.0,
        2.0,
        size=24,
        color=foreground,
        bold=True,
        font=FONT_DISPLAY,
    )
    add_box(slide, 6.32, 2.78, 0.02, 3.15, "D2C2AA" if light else "line")
    for index, (title, body) in enumerate(points):
        y = 2.9 + index * 1.0
        add_text(
            slide,
            f"{index + 1:02d}",
            6.78,
            y,
            0.43,
            0.26,
            size=9.5,
            color=ACCENTS[index],
            bold=True,
        )
        add_text(
            slide,
            title,
            7.35,
            y - 0.03,
            4.7,
            0.35,
            size=14.5,
            color=foreground,
            bold=True,
        )
        add_text(slide, body, 7.35, y + 0.38, 4.75, 0.48, size=12, color=secondary)


def add_note(slide, text, *, y=6.36, color="soft"):
    add_text(slide, text, 0.76, y, 11.7, 0.35, size=9.8, color=color)


def add_ecosystem_slide(presentation, number):
    slide = new_slide(presentation)
    add_header(
        slide,
        "O ecossistema",
        "Quatro pontos de entrada. Uma comunidade.",
        "Cada app tem uma função clara; identidade e serviços de produto ficam sob o mesmo guarda-chuva.",
        number,
    )
    nodes = [
        ("SITE", "Apresentação, conteúdo e direção.", "gold"),
        ("REDE SOCIAL", "Publicações, perfis, busca e participação.", "coral"),
        ("LOJA", "Descoberta e publicação de jogos e assets.", "sage"),
        ("MOBILE", "Acesso móvel ao ecossistema.", "blue"),
    ]
    for index, (title, body, accent) in enumerate(nodes):
        x = 0.7 + index * 3.02
        add_box(slide, x, 3.03, 2.55, 1.55, "panel", rounded=True, line="line")
        add_dot(slide, x + 0.2, 3.25, 0.14, accent)
        add_text(
            slide, title, x + 0.45, 3.18, 1.9, 0.3, size=11, color=accent, bold=True
        )
        add_text(slide, body, x + 0.22, 3.68, 2.15, 0.65, size=13, bold=True)
        if index < len(nodes) - 1:
            add_rule(slide, x + 2.55, 3.79, 0.47, "gold", 0.025)
    add_box(slide, 1.95, 5.08, 9.4, 0.88, "panel_light", rounded=True, line="line")
    add_text(
        slide,
        "Uma conta  •  sessão compartilhada  •  serviços comuns",
        2.25,
        5.37,
        8.8,
        0.32,
        size=15,
        bold=True,
        align="center",
    )


def add_flow_slide(presentation, number, *, market=False):
    slide = new_slide(presentation)
    if market:
        add_header(
            slide,
            "Entrada no mercado",
            "Começar pela comunidade que já tem motivo para voltar.",
            "Plano de validação proposto: provar hábitos de publicação e descoberta antes de ampliar aquisição.",
            number,
        )
        points = [
            ("Convidar", "Criadores e jogadores próximos."),
            ("Publicar", "Projetos, progresso e histórias."),
            ("Conectar", "Busca, seguidores e conversas."),
            ("Aprender", "Entrevistas, uso e ajustes."),
        ]
    else:
        add_header(
            slide,
            "O ciclo",
            "A comunidade vira parte do percurso do jogo.",
            "O valor cresce quando uma descoberta se transforma em acompanhamento, conversa e retorno.",
            number,
        )
        points = [
            ("Descobrir", "Busca, feed, site e referências."),
            ("Acompanhar", "Seguir perfis e voltar às novidades."),
            ("Participar", "Comentar, reagir e compartilhar."),
            ("Publicar", "Mostrar protótipo, progresso ou lançamento."),
            ("Encontrar", "Ir da curiosidade à página do projeto."),
        ]
    width = 2.0 if len(points) == 5 else 2.5
    gap = 0.55 if len(points) == 5 else 0.64
    for index, (title, body) in enumerate(points):
        x = 0.67 + index * (width + gap)
        accent = ACCENTS[index]
        add_dot(slide, x + width / 2 - 0.25, 3.08, 0.5, accent)
        add_text(
            slide,
            str(index + 1),
            x + width / 2 - 0.25,
            3.21,
            0.5,
            0.22,
            size=14,
            color="ink",
            bold=True,
            align="center",
        )
        add_text(slide, title, x, 3.9, width, 0.38, size=14, bold=True, align="center")
        add_text(
            slide, body, x, 4.4, width, 0.76, size=11.5, color="muted", align="center"
        )
        if index < len(points) - 1:
            add_rule(slide, x + width - 0.02, 3.31, gap + 0.03, "line", 0.02)
    note = (
        "Validar: publicar de novo • seguir • encontrar projetos • voltar na semana seguinte."
        if market
        else "Ciclo proposto para validar com os primeiros grupos de criadores e jogadores."
    )
    add_note(slide, note, y=5.9)


def add_identity_slide(presentation, number):
    slide = new_slide(presentation, "cream")
    add_header(
        slide,
        "Identidade",
        "Uma conta Baú. Cada app com seu próprio contexto.",
        "Cadastro, autenticação e identidade pertencem à plataforma; rede social e loja compartilham a mesma conta.",
        number,
        light=True,
    )
    add_box(slide, 4.95, 2.8, 3.45, 0.88, "plum", rounded=True)
    add_text(
        slide,
        "CONTA BAÚ DE BERRIES",
        5.12,
        2.98,
        3.1,
        0.22,
        size=11,
        color="gold",
        bold=True,
        align="center",
    )
    add_text(
        slide,
        "perfil  •  sessão  •  segurança",
        5.12,
        3.27,
        3.1,
        0.22,
        size=12,
        color="cream",
        align="center",
    )
    add_box(slide, 6.65, 3.68, 0.02, 0.36, "#B5A28A")
    add_box(slide, 2.68, 4.03, 7.95, 0.02, "#B5A28A")
    for x, title, body, accent in [
        (1.2, "REDE SOCIAL", "Preferências e atividade social.", "coral"),
        (8.95, "LOJA", "Publicações e compras.", "sage"),
    ]:
        add_box(slide, x + 1.48, 4.05, 0.02, 0.35, "#B5A28A")
        add_box(slide, x, 4.4, 3.0, 0.9, "#FFFAF0", rounded=True, line="#D2C2AA")
        add_text(
            slide, title, x + 0.2, 4.56, 2.6, 0.22, size=10, color=accent, bold=True
        )
        add_text(slide, body, x + 0.2, 4.87, 2.6, 0.28, size=12, color="ink")
    add_text(
        slide,
        "Configurações comuns ficam na conta; cada produto organiza seus próprios recursos.",
        2.1,
        5.75,
        9.1,
        0.35,
        size=13,
        color="paper_muted",
        align="center",
    )


def add_architecture_slide(presentation, number):
    slide = new_slide(presentation)
    add_header(
        slide,
        "Arquitetura",
        "Produtos separados. Base técnica compartilhada.",
        "A separação permite evolução independente sem duplicar contratos, componentes e identidade.",
        number,
    )
    apps = [
        ("apps/web", "Site"),
        ("apps/social", "Rede social"),
        ("apps/loja", "Loja"),
        ("apps/mobile", "Cliente móvel"),
    ]
    for index, (path, label) in enumerate(apps):
        x = 0.78 + index * 2.98
        add_box(slide, x, 2.84, 2.55, 0.92, "panel", rounded=True, line="line")
        add_text(
            slide, path, x + 0.18, 3.02, 2.15, 0.2, size=9.5, color="gold", bold=True
        )
        add_text(slide, label, x + 0.18, 3.34, 2.15, 0.28, size=14, bold=True)
        add_box(slide, x + 1.26, 3.76, 0.02, 0.39, "line")
    add_box(slide, 2.03, 4.14, 9.05, 0.02, "line")
    add_box(slide, 6.54, 4.14, 0.02, 0.3, "gold")
    add_box(slide, 0.77, 4.44, 11.82, 1.15, "panel_light", rounded=True, line="gold")
    add_text(
        slide,
        "PACOTES COMPARTILHADOS",
        1.02,
        4.63,
        4.0,
        0.2,
        size=9.5,
        color="gold",
        bold=True,
    )
    add_text(
        slide,
        "Tipos  •  UI  •  traduções  •  cliente da API",
        1.02,
        5.0,
        10.9,
        0.28,
        size=15,
        bold=True,
    )
    add_text(
        slide,
        "API modular em Rust  •  Cloudflare Workers  •  D1 e R2",
        1.02,
        5.35,
        10.5,
        0.22,
        size=11.5,
        color="muted",
    )


def add_status_slide(presentation, number):
    slide = new_slide(presentation)
    add_header(
        slide,
        "Estado atual",
        "Uma base em construção, com limites visíveis.",
        "Panorama do repositório em dezembro de 2026; recursos planejados não são tratados como lançados.",
        number,
    )
    points = [
        ("LANÇADO", "Site institucional público.", "sage"),
        (
            "EM IMPLEMENTAÇÃO",
            "Monorepo e separação da rede social em app próprio.",
            "gold",
        ),
        ("BASE CRIADA", "Apps próprios de loja e mobile no workspace.", "blue"),
        (
            "AINDA NÃO LANÇADO",
            "Marketplace comercial e distribuição em lojas móveis.",
            "coral",
        ),
    ]
    for index, (label, body, accent) in enumerate(points):
        y = 2.82 + index * 0.78
        add_dot(slide, 0.78, y + 0.06, 0.14, accent)
        add_text(slide, label, 1.12, y, 2.25, 0.24, size=9.5, color=accent, bold=True)
        add_text(slide, body, 3.7, y - 0.04, 7.9, 0.34, size=14)
    add_box(slide, 0.77, 6.04, 11.82, 0.37, "panel", rounded=True, line="line")
    add_text(
        slide,
        "Estado descritivo; não é promessa de data para lançamento.",
        0.94,
        6.12,
        11.4,
        0.18,
        size=10,
        color="muted",
    )


def build_deck(output: Path) -> None:
    presentation = Presentation()
    presentation.slide_width = Inches(13.333)
    presentation.slide_height = Inches(7.5)
    add_cover(presentation)

    slide = new_slide(presentation)
    add_header(
        slide,
        "A tese",
        "A criação de jogos precisa de um lugar que conecte o caminho inteiro.",
        "Baú de Berries aproxima quem desenvolve jogos de quem quer descobrir, acompanhar e apoiar novas criações.",
        2,
    )
    add_text(slide, "DA IDEIA", 0.75, 2.92, 2.2, 0.25, size=10, color="gold", bold=True)
    add_text(
        slide,
        "Da ideia à comunidade.\nDa comunidade a novos jogos.",
        0.75,
        3.36,
        4.8,
        1.8,
        size=24,
        color="cream",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_box(slide, 6.32, 2.8, 0.02, 3.2, "line")
    for index, (title, body) in enumerate(
        [
            (
                "Mostrar o processo",
                "Publicações dão contexto ao que está sendo criado.",
            ),
            ("Criar relações", "Perfis e seguidores ajudam a acompanhar autores."),
            (
                "Encontrar projetos",
                "Uma loja própria pode levar a descoberta até a publicação.",
            ),
        ]
    ):
        y = 2.88 + index * 1.07
        add_text(
            slide,
            f"{index + 1:02d}",
            6.78,
            y,
            0.48,
            0.24,
            size=10,
            color="coral",
            bold=True,
        )
        add_text(slide, title, 7.36, y - 0.03, 4.8, 0.3, size=15, bold=True)
        add_text(slide, body, 7.36, y + 0.36, 4.8, 0.46, size=12, color="muted")
    add_note(slide, "Visão em evolução; nem todas as peças estão lançadas.", y=6.34)

    slide = new_slide(presentation)
    add_header(
        slide,
        "O problema",
        "A jornada de um projeto independente costuma se partir em pedaços.",
        "Hipótese a validar: descoberta, conversa e distribuição podem se reforçar dentro da mesma comunidade.",
        3,
    )
    add_columns(
        slide,
        [
            (
                "A descoberta se dispersa",
                "Projetos aparecem em feeds que não foram feitos para acompanhá-los ao longo do tempo.",
            ),
            (
                "O contexto se perde",
                "Uma publicação isolada raramente mostra quem cria, como evolui e onde conversar.",
            ),
            (
                "Compartilhar dá trabalho",
                "Criadores reconstroem sua presença em canais diferentes para cada etapa.",
            ),
        ],
        start_y=2.96,
    )
    add_note(slide, "Problema a validar com criadores e jogadores durante os pilotos.")

    slide = new_slide(presentation, "cream")
    add_header(
        slide,
        "Para quem",
        "Dois lados da mesma comunidade.",
        "O produto começa pelas necessidades de quem cria e de quem quer encontrar coisas novas para jogar.",
        4,
        light=True,
    )
    add_box(slide, 6.66, 2.82, 0.02, 3.0, "#D2C2AA")
    add_image(
        slide,
        "images/platform/project-publishing.png",
        0.78,
        2.82,
        2.3,
        2.18,
        alt="Publicação de projeto independente",
    )
    add_text(
        slide,
        "PARA QUEM CRIA",
        3.32,
        2.9,
        2.9,
        0.25,
        size=10,
        color="#9A5A37",
        bold=True,
    )
    add_text(
        slide,
        "Uma vitrine que acompanha mais do que o lançamento.",
        3.32,
        3.3,
        2.95,
        1.0,
        size=18,
        color="ink",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_text(
        slide,
        "Apresentar trabalho • compartilhar progresso • reunir comentários • preparar jogos para publicação.",
        3.32,
        4.44,
        2.95,
        1.0,
        size=12,
        color="paper_muted",
    )
    add_image(
        slide,
        "images/platform/home-developer.png",
        7.05,
        2.82,
        2.3,
        2.18,
        alt="Pessoa desenvolvedora criando um jogo",
    )
    add_text(
        slide,
        "PARA QUEM JOGA",
        9.59,
        2.9,
        2.9,
        0.25,
        size=10,
        color="#6B6A43",
        bold=True,
    )
    add_text(
        slide,
        "Encontrar projetos por pessoas, assuntos e conversas.",
        9.59,
        3.3,
        2.95,
        1.0,
        size=18,
        color="ink",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_text(
        slide,
        "Explorar e buscar • seguir criadores • conversar em público • descobrir jogos e assets.",
        9.59,
        4.44,
        2.95,
        1.0,
        size=12,
        color="paper_muted",
    )

    add_ecosystem_slide(presentation, 5)
    add_flow_slide(presentation, 6)

    slide = new_slide(presentation)
    add_header(
        slide,
        "Rede social / rede social",
        "Uma rede pública para acompanhar quem cria.",
        "O espaço de participação recorrente: conversa aberta, perfis persistentes e descoberta por busca.",
        7,
    )
    add_image(
        slide,
        "images/platform/social-feedback.png",
        8.95,
        2.78,
        3.55,
        2.6,
        alt="Ilustração de conversa e feedback de projeto",
    )
    for index, (title, body) in enumerate(
        [
            ("Feed público", "Leitura aberta para visitantes."),
            ("Busca", "Pessoas e publicações encontráveis."),
            ("Perfis e seguidores", "Histórico e relações visíveis."),
            ("Interações", "Comentários, reações e notificações."),
            ("Mídia e links", "Imagens e vídeos incorporados."),
            ("Moderação", "Denúncia e ferramentas administrativas."),
        ]
    ):
        col, row = index % 2, index // 2
        x, y = 0.78 + col * 4.05, 2.88 + row * 0.92
        add_dot(slide, x, y + 0.05, 0.12, ACCENTS[index % len(ACCENTS)])
        add_text(slide, title, x + 0.25, y, 2.1, 0.26, size=13, bold=True)
        add_text(slide, body, x + 0.25, y + 0.33, 3.2, 0.36, size=10.7, color="muted")
    add_box(slide, 0.78, 5.9, 11.75, 0.4, "panel", rounded=True, line="line")
    add_text(
        slide,
        "Princípio: publicações públicas, sem mensagens diretas privadas.",
        0.96,
        5.98,
        11.3,
        0.22,
        size=10.5,
        bold=True,
    )

    add_identity_slide(presentation, 8)

    slide = new_slide(presentation)
    add_header(
        slide,
        "Loja",
        "A descoberta pode terminar em um jogo para levar.",
        "A direção anunciada reduz barreiras para publicar jogos e assets independentes.",
        9,
    )
    add_text(
        slide,
        "Publicar sem taxa de entrada.\nEscolher como cada projeto quer ser encontrado.",
        0.78,
        2.9,
        4.8,
        1.5,
        size=24,
        color="cream",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_text(
        slide,
        "A proposta prevê que cada criador defina preço ou ofereça gratuitamente, com opção de contribuição voluntária.",
        0.8,
        4.66,
        4.7,
        0.85,
        size=12,
        color="muted",
    )
    add_image(
        slide,
        "images/platform/store-discovery.png",
        6.02,
        2.78,
        3.05,
        2.48,
        alt="Descoberta de jogos e projetos na loja",
    )
    add_box(slide, 9.34, 2.78, 3.1, 2.48, "panel", rounded=True, line="line")
    add_text(
        slide,
        "O QUE A LOJA PRECISA RESOLVER",
        9.6,
        3.02,
        2.6,
        0.35,
        size=9.5,
        color="gold",
        bold=True,
    )
    for index, item in enumerate(
        [
            "Produto e arquivos",
            "Preços e contribuições",
            "Entrega e suporte",
            "Direitos e operação",
        ]
    ):
        y = 3.57 + index * 0.38
        add_dot(slide, 9.62, y + 0.05, 0.1, ACCENTS[index])
        add_text(slide, item, 9.84, y, 2.25, 0.26, size=10.5)
    add_note(
        slide,
        "Planejada; não apresentada como marketplace já lançado. Taxas, tributos, reembolsos e disputas ainda dependem de definição.",
        y=6.2,
    )

    slide = new_slide(presentation, "cream")
    add_header(
        slide,
        "Descoberta e conteúdo",
        "O site dá contexto. A comunidade dá continuidade.",
        "Canais editoriais apresentam a comunidade e organizam referências além do feed.",
        10,
        light=True,
    )
    editorial = [
        ("SITE", "Missão, grupo e direção.", "images/platform/community-testing.png"),
        (
            "GALERIA",
            "Projetos e referências visuais.",
            "brand/banners/assets/03-impressao-independente.png",
        ),
        (
            "COMPILADO",
            "Curadoria de novidades.",
            "images/platform/weekly-editorial.png",
        ),
        ("PODCAST", "Histórias e conversas.", "images/platform/podcast.png"),
    ]
    for index, (label, description, asset) in enumerate(editorial):
        x = 0.72 + index * 3.12
        add_image(
            slide, asset, x, 2.85, 2.72, 1.75, alt=f"{label.title()} do Baú de Berries"
        )
        add_text(
            slide, label, x, 4.78, 2.72, 0.24, size=10, color=ACCENTS[index], bold=True
        )
        add_text(slide, description, x, 5.14, 2.72, 0.56, size=12, color="paper_muted")
    add_note(
        slide,
        "O site institucional está lançado. Compilado e podcast fazem parte da direção editorial anunciada.",
        y=6.28,
        color="paper_muted",
    )

    add_architecture_slide(presentation, 11)

    slide = new_slide(presentation)
    add_header(
        slide,
        "Confiança e segurança",
        "Participar deve ser simples. Moderar também precisa ser.",
        "Uma comunidade aberta depende de fronteiras claras, controles verificáveis e regras compreensíveis.",
        12,
    )
    for index, (title, body) in enumerate(
        [
            (
                "Público por padrão",
                "Posts e conversas são visíveis; não há chat privado.",
            ),
            (
                "Acesso por função",
                "Papéis e permissões definem ações de participante e administração.",
            ),
            (
                "Participação responsável",
                "Termos, privacidade, denúncia e resposta à moderação.",
            ),
            (
                "Dados sob controle",
                "Identidade, permissões e arquivos exigem controles no servidor.",
            ),
        ]
    ):
        y = 2.92 + index * 0.73
        add_dot(slide, 0.8, y + 0.03, 0.15, ACCENTS[index])
        add_text(slide, title, 1.12, y - 0.02, 3.3, 0.3, size=14, bold=True)
        add_text(slide, body, 4.65, y - 0.02, 7.1, 0.42, size=12, color="muted")
    add_box(slide, 0.78, 6.03, 11.75, 0.38, "panel", rounded=True, line="line")
    add_text(
        slide,
        "Confiança é trabalho contínuo de produto e operação.",
        0.96,
        6.1,
        11.3,
        0.2,
        size=10.5,
        color="muted",
    )

    slide = new_slide(presentation, "cream")
    add_header(
        slide,
        "Sustentabilidade",
        "A loja deve ajudar a manter o espaço comum.",
        "A diretriz anunciada prevê reinvestir a receita líquida em game jams, manutenção e custos operacionais.",
        13,
        light=True,
    )
    add_image(
        slide,
        "brand/banners/assets/04-mesa-de-criacao.png",
        0.75,
        2.82,
        4.0,
        2.72,
        alt="Mesa de criação de jogos",
    )
    add_text(
        slide,
        "Publicação sem taxa.\nReceita com propósito.",
        0.88,
        5.67,
        4.0,
        0.77,
        size=21,
        color="ink",
        bold=True,
        font=FONT_DISPLAY,
    )
    for index, (title, body) in enumerate(
        [
            ("Game jams", "Atividades para criar e compartilhar jogos."),
            ("Manutenção", "Produto, site, acessibilidade e melhorias."),
            ("Operação", "Domínio, infraestrutura, armazenamento e tributos."),
        ]
    ):
        y = 2.95 + index * 0.98
        add_dot(slide, 5.45, y + 0.03, 0.22, ["coral", "sage", "gold"][index])
        add_text(
            slide, title, 5.92, y - 0.02, 4.3, 0.3, size=15, color="ink", bold=True
        )
        add_text(slide, body, 5.92, y + 0.36, 5.65, 0.43, size=12, color="paper_muted")
    add_note(
        slide,
        "Taxas, política financeira e prestação de contas precisam ser definidas antes da operação comercial.",
        y=6.44,
        color="paper_muted",
    )

    add_flow_slide(presentation, 14, market=True)

    slide = new_slide(presentation)
    add_header(
        slide,
        "Diferenciação",
        "Uma plataforma com identidade própria e compromissos claros.",
        "A proposta combina comunidade aberta, descoberta de projetos e infraestrutura sob uma marca brasileira.",
        15,
    )
    differentiators = [
        (
            "Comunidade pública",
            "A conversa acontece em espaços públicos; não há mensagens diretas.",
        ),
        (
            "Feita para criadores",
            "Perfis e publicações destacam processo, projeto e autoria.",
        ),
        ("Código aberto", "O repositório está licenciado sob GNU AGPL v3."),
        (
            "Valor que retorna",
            "A diretriz prevê reinvestir receita líquida na comunidade.",
        ),
    ]
    for index, (title, body) in enumerate(differentiators):
        col, row = index % 2, index // 2
        x, y = 0.78 + col * 6.1, 2.9 + row * 1.42
        add_box(slide, x, y, 0.035, 0.94, ACCENTS[index])
        add_text(slide, title, x + 0.24, y, 5.5, 0.34, size=15, bold=True)
        add_text(slide, body, x + 0.24, y + 0.47, 5.5, 0.46, size=12, color="muted")
    add_image(
        slide,
        "brand/banners/assets/03-impressao-independente.png",
        9.05,
        5.65,
        3.1,
        0.62,
        alt="Arte sobre criação independente",
    )
    add_note(
        slide,
        "Uma intenção de produto, não uma afirmação de liderança de mercado.",
        y=6.38,
    )

    add_status_slide(presentation, 16)

    slide = new_slide(presentation)
    add_header(
        slide,
        "Roadmap",
        "Construir a fundação, separar os produtos, validar o uso.",
        "A ordem indica prioridade de trabalho; não há datas prometidas.",
        17,
    )
    phases = [
        (
            "AGORA",
            "Base compartilhada",
            "Monorepo, contratos tipados, UI, traduções, API e deploy por ambiente.",
        ),
        (
            "A SEGUIR",
            "Apps independentes",
            "Site, rede social e loja com experiências próprias e identidade comum.",
        ),
        (
            "DEPOIS",
            "Operar e escalar",
            "Publicação, moderação, loja e mobile conforme validação.",
        ),
    ]
    for index, (label, title, body) in enumerate(phases):
        x = 0.78 + index * 4.05
        add_box(slide, x, 2.9, 3.62, 2.72, "panel", rounded=True, line="line")
        add_text(
            slide,
            label,
            x + 0.22,
            3.14,
            3.0,
            0.23,
            size=9.5,
            color=ACCENTS[index],
            bold=True,
        )
        add_text(
            slide,
            title,
            x + 0.22,
            3.62,
            3.12,
            0.64,
            size=20,
            color="cream",
            bold=True,
            font=FONT_DISPLAY,
        )
        add_text(slide, body, x + 0.22, 4.45, 3.12, 0.88, size=12, color="muted")
    add_note(
        slide,
        "Pagamentos, moderação e operação comercial exigem decisões próprias antes do lançamento.",
        y=5.95,
    )

    slide = new_slide(presentation)
    add_header(
        slide,
        "Como medir",
        "Medir hábitos, não só cadastros.",
        "Indicadores sugeridos para um piloto. Nenhuma meta numérica é assumida neste pitch.",
        18,
    )
    metrics = [
        ("Ativação", "Perfil concluído e primeira ação."),
        ("Criação", "Autores que voltam a publicar."),
        ("Relação", "Seguimentos e conversas relevantes."),
        ("Descoberta", "Projetos encontrados por busca."),
        ("Retorno", "Participação após 7 e 30 dias."),
        ("Confiança", "Denúncias e tempo de resposta."),
    ]
    for index, (title, body) in enumerate(metrics):
        col, row = index % 3, index // 3
        x, y = 0.78 + col * 4.08, 2.88 + row * 1.35
        add_rule(slide, x, y, 3.45, "line", 0.025)
        add_text(
            slide,
            title,
            x,
            y + 0.18,
            3.4,
            0.3,
            size=14,
            color=ACCENTS[index],
            bold=True,
        )
        add_text(slide, body, x, y + 0.57, 3.4, 0.48, size=11.5, color="muted")
    add_box(slide, 0.78, 5.78, 11.75, 0.55, "panel", rounded=True, line="line")
    add_text(
        slide,
        "Decidir grupo piloto, primeira experiência de publicação e critérios para abrir a loja.",
        0.98,
        5.92,
        11.2,
        0.25,
        size=12,
        bold=True,
    )

    slide = new_slide(presentation, "plum_light")
    add_text(
        slide,
        "BAÚ DE BERRIES",
        0.78,
        0.58,
        11.5,
        0.24,
        size=10,
        color="gold",
        bold=True,
    )
    add_text(
        slide,
        "Um espaço para jogos independentes começarem a ser encontrados.",
        0.78,
        1.25,
        11.4,
        1.3,
        size=29,
        color="cream",
        bold=True,
        font=FONT_DISPLAY,
    )
    add_rule(slide, 0.78, 3.0, 11.78, "gold", 0.025)
    add_text(
        slide, "O convite", 0.78, 3.42, 2.0, 0.25, size=10, color="gold", bold=True
    )
    add_text(
        slide,
        "Testar com criadores. Aprender com a comunidade. Crescer com responsabilidade.",
        0.78,
        3.95,
        11.3,
        0.8,
        size=19,
        color="cream",
        bold=True,
    )
    add_text(
        slide,
        "Baú de Berries  •  Comunidade, criação e descoberta",
        0.78,
        6.28,
        10.5,
        0.3,
        size=12,
        color="muted",
    )
    add_footer(slide, 19)

    output.parent.mkdir(parents=True, exist_ok=True)
    presentation.save(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--output",
        type=Path,
        default=DEFAULT_OUTPUT,
        help="caminho do arquivo PPTX editável a gerar",
    )
    args = parser.parse_args()
    build_deck(args.output.resolve())
    print(f"Pitch deck editável gerado: {args.output.resolve()}")


if __name__ == "__main__":
    main()
