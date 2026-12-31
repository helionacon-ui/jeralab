#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Builds docs/manual/JeraMath - Manual de uso.pdf. Needs reportlab and the DejaVu fonts.
The examples come from apps/jeralab/src/examples.rs; their outputs, from a program that runs a
script through the engine and prints what the command window would (argument: --runner PATH).
Run from the repository root: python3 docs/manual/make_manual.py --runner PATH"""
import re, subprocess, sys, os, html
from reportlab.lib.pagesizes import A4
from reportlab.lib.units import mm
from reportlab.lib import colors
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.enums import TA_CENTER
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (BaseDocTemplate, PageTemplate, Frame, Paragraph, Spacer, PageBreak, Table, TableStyle,
                                Image, KeepTogether, Preformatted, NextPageTemplate)
from reportlab.platypus.tableofcontents import TableOfContents

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
from ref import REFERENCE, BLOCKS, MISSING  # noqa: E402

FONTS = "/usr/share/fonts/truetype/dejavu/"
for name, file in [("Sans", "DejaVuSans.ttf"), ("Sans-Bold", "DejaVuSans-Bold.ttf"), ("Sans-Oblique", "DejaVuSans-Oblique.ttf"),
                   ("Mono", "DejaVuSansMono.ttf"), ("Mono-Bold", "DejaVuSansMono-Bold.ttf")]:
    pdfmetrics.registerFont(TTFont(name, FONTS + file))
pdfmetrics.registerFontFamily("Sans", normal="Sans", bold="Sans-Bold", italic="Sans-Oblique", boldItalic="Sans-Bold")

BLUE = colors.HexColor("#1f4fd1")
DEEP = colors.HexColor("#1638a0")
TINT = colors.HexColor("#eef2fb")
RULE = colors.HexColor("#c9d3ec")
INK = colors.HexColor("#1c2333")
DIM = colors.HexColor("#5b6478")
GREEN = colors.HexColor("#1e7a36")

body = ParagraphStyle("body", fontName="Sans", fontSize=9.6, leading=13.6, textColor=INK, spaceAfter=5)
small = ParagraphStyle("small", parent=body, fontSize=8.4, leading=11.4, textColor=DIM)
h1 = ParagraphStyle("h1", fontName="Sans-Bold", fontSize=19, leading=23, textColor=BLUE, spaceBefore=0, spaceAfter=9)
h2 = ParagraphStyle("h2", fontName="Sans-Bold", fontSize=12.5, leading=16, textColor=DEEP, spaceBefore=10, spaceAfter=5)
h3 = ParagraphStyle("h3", fontName="Sans-Bold", fontSize=10.2, leading=13, textColor=INK, spaceBefore=7, spaceAfter=3)
cell = ParagraphStyle("cell", parent=body, fontSize=8.7, leading=11.6, spaceAfter=0)
code_cell = ParagraphStyle("code_cell", fontName="Mono", fontSize=8.1, leading=11, textColor=INK)
head_cell = ParagraphStyle("head_cell", fontName="Sans-Bold", fontSize=8.7, leading=11, textColor=colors.white)
code = ParagraphStyle("code", fontName="Mono", fontSize=8, leading=10.6, textColor=INK)
toc1 = ParagraphStyle("toc1", fontName="Sans-Bold", fontSize=10.5, leading=17, textColor=INK)
toc2 = ParagraphStyle("toc2", fontName="Sans", fontSize=9.2, leading=13.5, leftIndent=14, textColor=DIM)


def esc(s):
    return html.escape(s, quote=False)


def P(text, style=body):
    return Paragraph(text, style)


def table(rows, widths, header=True, mono_first=False):
    data = []
    for k, row in enumerate(rows):
        line = []
        for j, c in enumerate(row):
            if header and k == 0:
                line.append(Paragraph(esc(c), head_cell))
            elif mono_first and j == 0:
                line.append(Paragraph(esc(c).replace("   ", "<br/>"), code_cell))
            else:
                line.append(Paragraph(c if ("<" in c or "&" in c) else esc(c), cell))
        data.append(line)
    t = Table(data, colWidths=widths, repeatRows=1 if header else 0)
    style = [("VALIGN", (0, 0), (-1, -1), "TOP"), ("LINEBELOW", (0, 0), (-1, -1), 0.4, RULE),
             ("LEFTPADDING", (0, 0), (-1, -1), 5), ("RIGHTPADDING", (0, 0), (-1, -1), 5),
             ("TOPPADDING", (0, 0), (-1, -1), 3.5), ("BOTTOMPADDING", (0, 0), (-1, -1), 3.5)]
    if header:
        style += [("BACKGROUND", (0, 0), (-1, 0), BLUE)]
        style += [("BACKGROUND", (0, k), (-1, k), TINT) for k in range(2, len(rows), 2)]
    t.setStyle(TableStyle(style))
    return t


def box(lines, width):
    """A command-window listing in a tinted box."""
    text = "\n".join(lines)
    t = Table([[Preformatted(text, code)]], colWidths=[width])
    t.setStyle(TableStyle([("BACKGROUND", (0, 0), (-1, -1), TINT), ("BOX", (0, 0), (-1, -1), 0.5, RULE),
                           ("LEFTPADDING", (0, 0), (-1, -1), 7), ("TOPPADDING", (0, 0), (-1, -1), 5), ("BOTTOMPADDING", (0, 0), (-1, -1), 5)]))
    return t


def picture(name, width):
    from reportlab.lib.utils import ImageReader
    path = os.path.join(HERE, "img", name)
    w, h = ImageReader(path).getSize()
    img = Image(path, width=width, height=width * h / w)
    t = Table([[img]], colWidths=[width + 2])
    t.setStyle(TableStyle([("BOX", (0, 0), (-1, -1), 0.6, RULE), ("LEFTPADDING", (0, 0), (-1, -1), 1), ("RIGHTPADDING", (0, 0), (-1, -1), 1),
                           ("TOPPADDING", (0, 0), (-1, -1), 1), ("BOTTOMPADDING", (0, 0), (-1, -1), 1), ("ALIGN", (0, 0), (-1, -1), "CENTER")]))
    return t


def examples():
    """The subjects and their examples, read from the app's own list."""
    src = open(os.path.join(ROOT, "apps", "jeralab", "src", "examples.rs"), encoding="utf-8").read()
    src = src[src.index("pub(crate) const SUBJECTS"):src.index("impl Example")]
    out = []
    for block in src.split("Subject {")[1:]:
        name = re.search(r'name: "((?:[^"\\]|\\.)*)"', block).group(1)
        about = re.search(r'about: "((?:[^"\\]|\\.)*)"', block).group(1)
        exs = []
        for eb in block.split("Example {")[1:]:
            title = re.search(r'title: "((?:[^"\\]|\\.)*)"', eb).group(1)
            lines = re.findall(r'\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)', eb)
            un = lambda s: s.replace('\\\\', '\x00').replace('\\"', '"').replace('\\n', '\\n').replace('\x00', '\\')
            exs.append((title, [(un(c), un(n)) for c, n in lines]))
        out.append((name, about, exs))
    return out


def run(runner, lines):
    if not runner:
        return []
    script = "\n".join(c for c, _ in lines)
    try:
        r = subprocess.run([runner, script], capture_output=True, text=True, timeout=60)
    except Exception:
        return []
    out = [l.rstrip() for l in r.stdout.splitlines()]
    out = [l for l in out if not l.startswith("[figure")]
    # Drop the blank lines the display leaves between a name and its value.
    tidy = []
    for l in out:
        if l == "" and (not tidy or tidy[-1] == ""):
            continue
        tidy.append(l)
    while tidy and tidy[-1] == "":
        tidy.pop()
    return tidy


class Doc(BaseDocTemplate):
    def afterFlowable(self, f):
        if isinstance(f, Paragraph):
            if f.style.name == "h1":
                key = "h1-" + re.sub(r"\W+", "_", f.getPlainText())
                self.canv.bookmarkPage(key)
                self.canv.addOutlineEntry(f.getPlainText(), key, 0)
                self.notify("TOCEntry", (0, f.getPlainText(), self.page, key))
            elif f.style.name == "h2":
                key = "h2-" + re.sub(r"\W+", "_", f.getPlainText())
                self.canv.bookmarkPage(key)
                self.canv.addOutlineEntry(f.getPlainText(), key, 1)
                self.notify("TOCEntry", (1, f.getPlainText(), self.page, key))


def rune(c, x, y, size, color):
    """The mark: the same two angles as the app's icon, in a square of `size` at (x, y)."""
    c.setStrokeColor(color)
    c.setLineWidth(size * 0.07)
    c.setLineCap(1)
    c.setLineJoin(1)
    for pts in ([(0.549, 0.207), (0.314, 0.441), (0.461, 0.588)], [(0.539, 0.412), (0.686, 0.559), (0.451, 0.793)]):
        p = c.beginPath()
        p.moveTo(x + pts[0][0] * size, y + (1 - pts[0][1]) * size)
        for px, py in pts[1:]:
            p.lineTo(x + px * size, y + (1 - py) * size)
        c.drawPath(p)


def page(c, doc):
    w, h = A4
    c.saveState()
    c.setFillColor(BLUE)
    c.rect(0, h - 11 * mm, w, 11 * mm, stroke=0, fill=1)
    rune(c, 14 * mm, h - 10.2 * mm, 9.4 * mm, colors.white)
    c.setFillColor(colors.white)
    c.setFont("Sans-Bold", 9.5)
    c.drawString(25 * mm, h - 7.2 * mm, "JeraMath · Manual de uso")
    c.setFont("Sans", 8.5)
    c.setFillColor(DIM)
    c.drawCentredString(w / 2, 9 * mm, "%d" % doc.page)
    c.restoreState()


def cover(c, doc):
    w, h = A4
    c.saveState()
    c.setFillColor(BLUE)
    c.rect(0, 0, w, h, stroke=0, fill=1)
    c.setFillColor(DEEP)
    c.rect(0, 0, w, h * 0.34, stroke=0, fill=1)
    rune(c, w / 2 - 45 * mm, h * 0.52, 90 * mm, colors.white)
    c.setFillColor(colors.white)
    c.setFont("Sans-Bold", 44)
    c.drawCentredString(w / 2, h * 0.43, "JeraMath")
    c.setFont("Sans", 17)
    c.drawCentredString(w / 2, h * 0.385, "Manual de uso")
    c.setFont("Sans", 11.5)
    for k, line in enumerate(["Cálculo numérico y simbólico, control, estadística,", "robótica y modelos de bloques en Android",
                              "", "Ventana de comandos · Editor · Modelo · Gráficas", "Referencia de funciones y ejemplos por asignatura"]):
        c.drawCentredString(w / 2, h * 0.26 - k * 16, line)
    c.setFont("Sans", 9)
    c.drawCentredString(w / 2, 16 * mm, "Versión 0.1.0 · diciembre de 2026")
    c.restoreState()


def build(runner, out_path):
    W = A4[0] - 36 * mm
    doc = Doc(out_path, pagesize=A4, leftMargin=18 * mm, rightMargin=18 * mm, topMargin=19 * mm, bottomMargin=16 * mm,
              title="JeraMath - Manual de uso", author="JeraMath", subject="Instrucciones de uso y referencia de funciones")
    frame = Frame(doc.leftMargin, doc.bottomMargin, W, A4[1] - doc.topMargin - doc.bottomMargin, id="f", leftPadding=0, rightPadding=0, topPadding=0, bottomPadding=0)
    doc.addPageTemplates([PageTemplate(id="cover", frames=[frame], onPage=cover), PageTemplate(id="page", frames=[frame], onPage=page)])
    s = [NextPageTemplate("page"), PageBreak()]

    toc = TableOfContents()
    toc.levelStyles = [toc1, toc2]
    s += [Paragraph("Contenido", ParagraphStyle("toc_title", parent=h1)), toc, PageBreak()]

    # ----- 1 -----
    s += [P("1. Primeros pasos", h1),
          P("JeraMath es un entorno de cálculo para Android (tableta y móvil): una ventana de comandos con el indicador <font name='Mono'>&gt;&gt;</font>, "
            "un editor de scripts <font name='Mono'>.m</font>, un editor de modelos de bloques y ventanas de gráficas. Usa la sintaxis habitual de los scripts "
            "de cálculo numérico, de modo que los apuntes y las prácticas de clase se pueden teclear tal cual."),
          P("Instalación", h2),
          table([["Paso", "Qué hacer"],
                 ["1", "Descarga el archivo <font name='Mono'>jeramath-0.1.0-android-aarch64.apk</font> de la página de versiones del repositorio (github.com/helionacon-ui/jeralab)."],
                 ["2", "Ábrelo en el dispositivo y permite instalar aplicaciones de ese origen cuando Android lo pida."],
                 ["3", "Si tenías una versión anterior y la instalación falla, desinstálala antes: mientras las versiones no lleven una firma fija, no se actualizan una sobre otra."],
                 ["4", "Para abrir scripts copiados desde el PC: copia el .m por USB a Android/data/io.github.helionacon.jeralab/files/JeraMath/scripts (en Samsung, con «Mis archivos»). No hace falta ningún permiso."]],
                [14 * mm, W - 14 * mm]),
          P("En el navegador (iPhone, iPad y PC)", h2),
          P("La misma aplicación está también en la web, sin instalar nada: es el mismo programa compilado a WebAssembly. "
            "Abre <font name='Mono'>helionacon-ui.github.io/jeralab</font> en Safari o Chrome. En iPhone o iPad, con "
            "<b>Compartir &gt; Añadir a pantalla de inicio</b> queda como un icono y se abre a pantalla completa, igual que una app."),
          P("Para mover archivos en la web: <b>Abrir</b> abre el selector del navegador y sube un <font name='Mono'>.m</font> "
            "(script) o un <font name='Mono'>.ocd.json</font> (modelo) desde el dispositivo o el PC; <b>Guardar</b> lo descarga "
            "a la carpeta de descargas del navegador. No hay carpeta propia en el dispositivo como en Android, así que lo que "
            "no descargues no se conserva al cerrar: al volver a abrirla empieza de cero, sin el último script ni el último "
            "modelo. Si cierras o recargas la página con cambios sin guardar, el navegador te avisa antes."),
          P("Este mismo manual se descarga desde <b>Ayuda &gt; Descargar manual (PDF)</b>."),
          P("La web puede estar protegida por una <b>contraseña que cambia cada 30 días</b>: al abrirla pide la "
            "clave y solo entra quien la tenga. Si es tu caso, pide la contraseña al propietario de la app."),
          table([["", "Android (APK)", "Navegador (web)"],
                 ["Comandos, scripts y modelos", "Sí", "Sí"],
                 ["Gráficas y simulación de bloques", "Sí", "Sí"],
                 ["Subir un script o modelo desde el dispositivo", "«Abrir con»", "Sí, con «Abrir»"],
                 ["Descargar scripts, modelos y PNG", "Sí", "Sí (descarga del navegador)"],
                 ["Carpeta propia que guarda sola en el dispositivo", "Sí", "No: lo que no descargues no se conserva"]],
                [W - 86 * mm, 30 * mm, 56 * mm]),
          P("La pantalla en una tableta", h2),
          picture("escritorio.png", W),
          Spacer(1, 5),
          table([["Parte", "Dónde", "Para qué"],
                 ["Cinta", "Arriba", "Tres pestañas: INICIO (scripts, variables, ventanas, ejemplos, ayuda), GRÁFICAS (mostrar y cerrar ventanas de figuras y osciloscopios) y MODELO (simular, abrir, guardar, ejemplos)."],
                 ["Carpeta actual", "Izquierda", "Scripts (.m), modelos (.ocd.json) y resultados (.csv). Un toque abre el archivo."],
                 ["Ventana de comandos", "Centro", "Se escribe tras &gt;&gt; y se pulsa Intro. Las flechas recorren el historial."],
                 ["Editor / Modelo", "Centro, arriba", "Aparecen sobre la ventana de comandos al abrir un script o un modelo. «Cerrar» deja solo los comandos."],
                 ["Espacio de trabajo", "Derecha", "Tabla con nombre, valor y clase de cada variable. Un toque en el nombre la muestra."],
                 ["Historial de comandos", "Derecha, abajo", "Un toque devuelve un comando al indicador."],
                 ["Barra de estado", "Abajo", "Último mensaje, y los botones «Ejemplos» y «?»."]],
                [34 * mm, 26 * mm, W - 60 * mm]),
          P("La pantalla en un móvil", h2),
          Table([[picture("movil.png", 52 * mm),
                  [P("En un móvil las mismas partes son páginas, y se cambia de una a otra con la barra inferior: "
                     "<b>Comandos</b>, <b>Editor</b>, <b>Modelo</b>, <b>Gráficas</b>, <b>Variables</b> y <b>Archivos</b>."),
                   P("Sobre el teclado aparece una fila con las teclas que más cuestan de encontrar: flechas del historial, "
                     "<font name='Mono'>( ) [ ] ; , : . ' = + - * / ^ @ %</font> e Intro."),
                   P("Mientras el teclado está abierto, la app muestra solo lo que estás escribiendo (los comandos o el editor) a pantalla completa; "
                     "al cerrarlo vuelve todo lo demás."),
                   P("La tecla Atrás de Android cierra el cuadro o la ventana que esté abierta.")]]],
                colWidths=[56 * mm, W - 56 * mm], style=TableStyle([("VALIGN", (0, 0), (-1, -1), "TOP"), ("LEFTPADDING", (1, 0), (1, 0), 10)])),
          PageBreak()]

    # ----- 2 -----
    s += [P("2. Ventana de comandos y editor", h1),
          P("Ventana de comandos", h2),
          P("Cada línea se ejecuta al pulsar Intro. Sin punto y coma al final se muestra el resultado; con él, se guarda sin mostrarlo."),
          box([">> A = [1 2; 3 4]", "A =", "", "   1   2", "   3   4", "", ">> x = A\\[5; 11];        % con ; no muestra nada",
               ">> x'", "ans =", "", "   1   2", "", ">> G = tf(1, [1 2 1])", "G =", "", "         1", "  -------------", "  s^2 + 2 s + 1", "",
               "Continuous-time transfer function.", "", ">> y = 3 +", "error: unexpected end of the expression"], W),
          Spacer(1, 5),
          table([["Quiero…", "Cómo"],
                 ["Repetir un comando", "Flecha arriba (o el botón ⬆ en pantalla táctil), o tocarlo en el historial."],
                 ["Ver una variable", "Escribir su nombre, o tocarla en el espacio de trabajo."],
                 ["Limpiar la ventana / borrar variables", "<font name='Mono'>clc</font> / <font name='Mono'>clear</font>, o los botones de la cinta."],
                 ["Ayuda de una función", "<font name='Mono'>help step</font> o <font name='Mono'>doc step</font>. <font name='Mono'>help</font> a secas lista todas."],
                 ["Ejecutar un script guardado", "Escribir su nombre, sin .m."],
                 ["Dar un dato a un script", "<font name='Mono'>n = input('n = ')</font>: la app abre un cuadro, y con la respuesta vuelve a ejecutar el código desde el principio."]],
                [58 * mm, W - 58 * mm]),
          P("Los mensajes de error y los rótulos automáticos de las gráficas (Step Response, Bode Diagram…) están en inglés, como en los programas de escritorio; "
            "los menús y la ayuda, en español.", small),
          P("Editor", h2),
          table([["Botón", "Qué hace"],
                 ["Ejecutar (F5)", "Corre el script en el espacio de trabajo; la salida va a la ventana de comandos y las figuras se abren solas."],
                 ["Nuevo / Abrir", "Script en blanco, o uno de la carpeta <font name='Mono'>scripts</font>."],
                 ["Guardar / Guardar como", "Lo guarda en la carpeta JeraMath/scripts de la app con extensión .m."]],
                [44 * mm, W - 44 * mm]),
          P("El editor numera las líneas y colorea palabras clave (azul), comentarios (verde), textos (morado) y números. "
            "Un script puede definir funciones propias con <font name='Mono'>function … end</font> en cualquier parte del archivo."),
          P("Archivos", h2),
          table([["Carpeta", "Contenido"],
                 ["JeraMath/scripts", "Scripts .m"],
                 ["JeraMath/diagramas", "Modelos de bloques (.ocd.json)"],
                 ["JeraMath/exportados", "Resultados de simulación (.csv)"],
                 ["JeraMath (la carpeta de la app)", "Lo que guardan <font name='Mono'>save</font> y <font name='Mono'>csvwrite</font>, y lo que leen <font name='Mono'>load</font> y <font name='Mono'>csvread</font>. Ruta completa: Android/data/io.github.helionacon.jeralab/files/JeraMath"]],
                [64 * mm, W - 64 * mm]),
          P("La carpeta se ve desde la app «Archivos» del dispositivo y desde el PC por USB, y no se borra al desinstalar. "
            "Si el dispositivo no deja escribir en Documentos, la app usa su carpeta privada (Android/data/io.github.helionacon.jeralab/files).", small),
          PageBreak()]

    # ----- 3 -----
    s += [P("3. Modelos de bloques", h1),
          P("La pestaña MODELO es un editor de diagramas de bloques con simulación. A la izquierda está la biblioteca; el resto es el lienzo. "
            "La biblioteca tiene arriba un <b>buscador</b>: escribe parte del nombre de un bloque o de su grupo (sin preocuparte por "
            "acentos ni mayúsculas) y se filtran todos los grupos a la vez; déjalo vacío para ver la biblioteca por grupos."),
          picture("osciloscopio.png", W), Spacer(1, 5),
          table([["Quiero…", "Cómo"],
                 ["Buscar un bloque", "Escribir en «Buscar bloque…» de la biblioteca: filtra por nombre y por grupo (p. ej. «ruido», «discreto», «relé»)."],
                 ["Añadir un bloque", "Tocarlo en la biblioteca, o «Añadir bloque» (Ctrl+K): escribe el nombre y pulsa Intro para añadir el primero."],
                 ["Moverlo", "Arrastrarlo. Arrastrar el fondo desplaza el lienzo; pellizcar amplía. «Encajar» lo centra todo."],
                 ["Unir dos bloques", "Arrastrar desde la salida de uno hasta la entrada de otro, o tocar la salida y después el bloque destino. Una entrada sin conectar se ve en rojo."],
                 ["Cambiar parámetros", "Tocar el bloque: se abre «Parámetros del bloque» con su nombre, sus parámetros y una vista previa."],
                 ["Borrar un bloque", "Seleccionarlo y pulsar «Eliminar», o desde su ventana de parámetros."],
                 ["Simular", "«Simular», con el tiempo final y el paso de la barra. La simulación es de paso fijo (Runge-Kutta de orden 4)."],
                 ["Ver una señal", "Tocar un osciloscopio: simula si hace falta y abre su gráfica. Dentro del bloque se ve una miniatura."],
                 ["Inspeccionar todas las señales", "Tras simular, Ayuda → «Inspector de señales»: una tabla con el mínimo, el máximo, el valor final y una miniatura de la salida de cada bloque."],
                 ["Guardar y exportar", "Menú «Modelo»: guardar, abrir, ejemplos y exportar los resultados a CSV."]],
                [44 * mm, W - 44 * mm]),
          Spacer(1, 6),
          Table([[picture("bloque.png", 50 * mm),
                  [P("Vista previa de un bloque", h3),
                   P("Al tocar una <b>fuente</b> (seno, escalón, rampa, pulsos…) se ve la señal que genera, con una tabla de valores: mínimo, máximo, valor final y la señal en varios instantes."),
                   P("Al tocar un bloque <b>dinámico</b> (función de transferencia, PID, integrador, sistema LTI, bloques discretos) se ve su respuesta a un escalón unitario."),
                   P("Los parámetros son expresiones: admiten números, vectores como <font name='Mono'>[1 2 1]</font>, operaciones como <font name='Mono'>2*pi</font> "
                     "y variables del espacio de trabajo. Así se puede definir <font name='Mono'>K = 5</font> en la ventana de comandos y escribir <font name='Mono'>K</font> en el bloque."),
                   P("Tras simular, el tiempo queda en la variable <font name='Mono'>t_sim</font> y cada osciloscopio en una matriz con su nombre.")]]],
                colWidths=[54 * mm, W - 54 * mm], style=TableStyle([("VALIGN", (0, 0), (-1, -1), "TOP"), ("LEFTPADDING", (1, 0), (1, 0), 10)])),
          P("Bloques disponibles", h2),
          P("La biblioteca cubre fuentes (incluidos generadores de ruido, de pulsos aleatorios y de barrido de frecuencia), operaciones "
            "matemáticas (ganancia, suma, producto, sesgo, mínimo/máximo y combinación ponderada), bloques continuos (integrador, integrador "
            "con límites, derivada, función de transferencia, PID, retardo fijo y variable, sistema LTI), bloques discretos (retenedor, retardo "
            "unitario, función de transferencia discreta, integrador y derivada discretos, filtro exponencial, muestreo con disparo y media "
            "móvil) y bloques no lineales (saturación, valor absoluto, signo, zona muerta, cuantizador, relé con histéresis, limitador de "
            "pendiente, tablas de consulta 1-D y 2-D, conmutador, juego mecánico, comparador, operador lógico, redondeo y detector de cruce "
            "por cero).", small),
          table([["Grupo", "Bloque", "Parámetros"]] + [list(b) for b in BLOCKS], [30 * mm, 58 * mm, W - 88 * mm]),
          P("Modelos de ejemplo (menú «Modelo» o pestaña MODELO de la cinta): <font name='Mono'>primer_orden</font>, <font name='Mono'>lazo_pid</font>, "
            "<font name='Mono'>masa_muelle</font>, <font name='Mono'>control_digital</font> y <font name='Mono'>ep2_directa_ii_t</font> "
            "(la forma directa II traspuesta de un sistema de segundo orden, hecha con retardos, ganancias y sumas junto a la misma H(z) en un solo bloque). "
            "En «Ayuda y ejemplos», Control por computador trae además dos programas de examen resueltos y comentados por secciones: "
            "<font name='Mono'>ep2_parcial</font> y <font name='Mono'>ep2_practicas</font>; una guía los abre con un enlace "
            "<font name='Mono'>…/jeralab/#ej=ep2-parcial</font>.", small),
          PageBreak()]

    # ----- 4 -----
    s += [P("4. Gráficas", h1),
          P("Cada figura y cada osciloscopio tiene su propia ventana. En una tableta flotan sobre el escritorio y se mueven, se redimensionan y se cierran; "
            "en un móvil son pestañas de la página «Gráficas». La pestaña GRÁFICAS de la cinta muestra u oculta cada una."),
          Table([[picture("superficie.png", 62 * mm),
                  [table([["Gesto o botón", "Qué hace"],
                          ["Tocar la gráfica", "Lee el punto más cercano: x e y."],
                          ["Modo «Mover»", "Arrastra para desplazar (y pellizca para ampliar)."],
                          ["Modo «Zoom»", "Arrastra una caja para acercarte a esa región."],
                          ["Modo «Cursor»", "Toca un punto para fijar un cursor con su valor."],
                          ["Doble toque o «Encajar»", "Vuelve a mostrarlo todo."],
                          ["«Ajustes»", "Por línea: color, grosor, nombre, puntos (marcadores) y guiones; y límites, escala, rejilla, título y etiquetas de los ejes."],
                          ["«Guardar PNG»", "Guarda la figura como imagen en «exportados»."],
                          ["«Simular» (osciloscopios)", "Repite la simulación."]], [36 * mm, W - 66 * mm - 36 * mm]),
                   Spacer(1, 6),
                   P("Las gráficas en tres dimensiones (<font name='Mono'>plot3</font>, <font name='Mono'>mesh</font>, <font name='Mono'>surf</font>, robots) "
                     "se dibujan con una vista fija y los valores extremos de cada eje anotados en la caja.", small)]]],
                colWidths=[66 * mm, W - 66 * mm], style=TableStyle([("VALIGN", (0, 0), (-1, -1), "TOP")])),
          P("Ajustes de una gráfica", h2),
          table([["Ajuste", "Opciones"],
                 ["Líneas", "Para cada una: mostrarla u ocultarla, color (selector o colores rápidos), grosor de 0,5 a 6 y nombre en la leyenda."],
                 ["Eje X y eje Y", "Automático, o manual con mínimo y máximo."],
                 ["Escala", "Rejilla, X logarítmico, Y logarítmico."],
                 ["Textos", "Título y rótulos de los ejes."],
                 ["Restablecer ajustes", "Vuelve a como la dibujó el comando."]], [40 * mm, W - 40 * mm]),
          P("Los ajustes son de cada ventana y se conservan al repetir la simulación o el comando.", small),
          PageBreak()]

    # ----- 5 -----
    names = set(open(os.path.join(HERE, "names.txt"), encoding="utf-8").read().split())
    covered = set()
    s += [P("5. Referencia de funciones", h1),
          P("Las funciones están agrupadas por tema. La columna izquierda muestra cómo se escriben; varias formas en la misma celda son variantes o funciones afines. "
            "En la ventana de comandos, <font name='Mono'>help nombre</font> recuerda la sintaxis de las más usadas.")]
    for title, intro, rows in REFERENCE:
        s.append(P(title, h2))
        if intro:
            s.append(P(intro, small))
        s.append(table([["Cómo se escribe", "Qué hace"]] + [list(r) for r in rows], [78 * mm, W - 78 * mm], mono_first=True))
        for syntax, text in rows:
            covered.update(w for w in re.findall(r"[A-Za-z_][A-Za-z_0-9]*", syntax + " " + text) if w in names)
    rest = sorted(names - covered, key=str.lower)
    s += [P("Otras funciones aceptadas", h2),
          P("Además de las anteriores, la app reconoce estos nombres (variantes, sinónimos y utilidades menores):", small),
          P(", ".join(rest), ParagraphStyle("names", parent=code_cell, fontSize=8, leading=11.5)),
          PageBreak()]

    # ----- 6 -----
    s += [P("6. Ejemplos por asignatura", h1),
          P("Estos mismos ejemplos están dentro de la app: escribe <font name='Mono'>ejemplos</font> (o <font name='Mono'>demo</font>) en la ventana de comandos, "
            "o pulsa «Ejemplos». Allí cada uno se puede ejecutar —los comandos se escriben uno a uno tras <font name='Mono'>&gt;&gt;</font>— o abrir como script en el editor."),
          picture("ejemplos.png", W * 0.86), Spacer(1, 6)]
    for name, about, exs in examples():
        s.append(P(name, h2))
        s.append(P(esc(about), small))
        for title, lines in exs:
            width = max(len(c) for c, _ in lines)
            width = min(width, 46)
            listing = []
            for c, n in lines:
                if len(c) <= width:
                    listing.append(">> %s   %% %s" % (c.ljust(width), n))
                else:
                    listing.append(">> %s" % c)
                    listing.append("   %s   %% %s" % (" " * width, n))
            wrapped = []
            for l in listing:
                while len(l) > 104:
                    wrapped.append(l[:104])
                    l = "      " + l[104:]
                wrapped.append(l)
            block = [P(esc(title), h3), box(wrapped, W)]
            out = run(runner, lines)
            if out:
                shown = out[:16]
                shown = [l[:104] for l in shown]
                if len(out) > 16:
                    shown.append("… (%d líneas más)" % (len(out) - 16))
                block += [Spacer(1, 2), P("Lo que responde (principio de la salida; las figuras se abren en sus ventanas):", small),
                          Preformatted("\n".join(shown), ParagraphStyle("out", parent=code, textColor=DIM, leftIndent=8))]
            s.append(KeepTogether(block[:2]))
            s += block[2:]
    s.append(PageBreak())

    # ----- 7 -----
    s += [P("7. Diferencias y límites", h1),
          P("JeraMath sigue la sintaxis de los programas de escritorio, pero es un programa propio y no los reproduce por completo. Esto es lo que conviene saber antes de una práctica:"),
          table([["Qué", "Cómo se comporta JeraMath"]] + [list(m) for m in MISSING], [62 * mm, W - 62 * mm]),
          P("Cuando algo no está disponible, la app lo dice con un mensaje de error en lugar de dar un resultado aproximado sin avisar. "
            "Las aproximaciones (retardos en un lazo, ajuste automático de PID, inversa numérica) se anuncian con una línea <font name='Mono'>warning:</font>.", small),
          P("Problemas frecuentes", h2),
          table([["Síntoma", "Qué hacer"],
                 ["La instalación falla", "Desinstala la versión anterior y vuelve a instalar."],
                 ["No aparece un .m copiado desde el PC", "Cópialo a Android/data/io.github.helionacon.jeralab/files/JeraMath/scripts (en Samsung, con «Mis archivos»); no necesita ningún permiso."],
                 ["<font name='Mono'>error: 'x' undefined</font>", "La variable no existe: revisa mayúsculas y minúsculas, o si un <font name='Mono'>clear</font> la borró."],
                 ["<font name='Mono'>error: nonconformant</font> o tamaños que no cuadran", "Falta un punto: usa <font name='Mono'>.*</font>, <font name='Mono'>./</font> y <font name='Mono'>.^</font> para operar elemento a elemento."],
                 ["La simulación se queja de un bloque", "El bloque queda marcado en rojo: suele ser una entrada sin conectar o un parámetro que no es un número."],
                 ["Una gráfica no aparece", "Pestaña GRÁFICAS de la cinta (o página «Gráficas» en el móvil): puede estar cerrada."]],
                [62 * mm, W - 62 * mm]),
          Spacer(1, 10),
          P("JeraMath es software libre (licencia MIT o Apache-2.0), escrito desde cero en Rust a partir de documentación pública y libros de texto. "
            "No contiene código de otros programas de cálculo ni está afiliado a sus autores.", small)]

    doc.multiBuild(s)
    return len(rest)


if __name__ == "__main__":
    runner = sys.argv[sys.argv.index("--runner") + 1] if "--runner" in sys.argv else None
    out = os.path.join(HERE, "JeraMath - Manual de uso.pdf")
    left = build(runner, out)
    print(out, "| names outside the tables:", left)
