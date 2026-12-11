#!/usr/bin/env python3
"""Genera apps/jeralab/src/reference.rs desde ref.py (misma fuente que el manual).
Ejecutar desde la raíz del repositorio: python3 docs/manual/gen_reference.py"""
import importlib.util, os
root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
spec = importlib.util.spec_from_file_location("ref", os.path.join(root, "docs/manual/ref.py"))
ref = importlib.util.module_from_spec(spec); spec.loader.exec_module(ref)
def esc(s): return s.replace('\\', '\\\\').replace('"', '\\"')
out = []
out.append("//! Referencia de comandos para la pantalla «Ver todos los comandos».")
out.append("//! GENERADO desde docs/manual/ref.py (no editar a mano; vuelve a generarlo si cambias ref.py).")
out.append("")
out.append("/// Una fila: firma del comando y su descripción.")
out.append("pub type Row = (&'static str, &'static str);")
out.append("/// Una sección de comandos: título, introducción y sus filas.")
out.append("pub type Section = (&'static str, &'static str, &'static [Row]);")
out.append("")
out.append("/// Secciones de comandos.")
out.append("pub const REFERENCE: &[Section] = &[")
for title, intro, rows in ref.REFERENCE:
    out.append(f'    ("{esc(title)}", "{esc(intro)}", &[')
    for sig, desc in rows:
        out.append(f'        ("{esc(sig)}", "{esc(desc)}"),')
    out.append("    ]),")
out.append("];")
out.append("")
out.append("/// Bloques del editor de modelos: (categoría, nombre, parámetros).")
out.append("pub const BLOCKS: &[(&str, &str, &str)] = &[")
for cat, name, params in ref.BLOCKS:
    out.append(f'    ("{esc(cat)}", "{esc(name)}", "{esc(params)}"),')
out.append("];")
out.append("")
out.append("/// Limitaciones conocidas: (tema, explicación).")
out.append("pub const MISSING: &[(&str, &str)] = &[")
for topic, expl in ref.MISSING:
    out.append(f'    ("{esc(topic)}", "{esc(expl)}"),')
out.append("];")
out.append("")
dst = os.path.join(root, "apps/jeralab/src/reference.rs")
open(dst, "w").write("\n".join(out))
import subprocess
subprocess.run(["rustfmt", dst], check=False)
print("apps/jeralab/src/reference.rs regenerado y formateado")
