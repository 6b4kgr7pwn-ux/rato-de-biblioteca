#!/usr/bin/env python3
"""Referência testada do fluxo de OCR, DPI uniforme e teto em MB.

Não faz parte do app: serve para o Claude Code conferir se a versão em Rust dá o mesmo resultado.
Usa as mesmas ferramentas previstas: PDFium (desenha a página) e Tesseract (camada de texto).

  python3 ocr_compactar.py entrada.pdf saida.pdf --idiomas por+fra --dpi 300 --cor cinza [--teto-mb 5]
"""
import argparse, io, os, subprocess, sys, tempfile
import pikepdf, pypdfium2 as pdfium
from PIL import Image


def assinado(pdf):
    """PDF com assinatura digital: qualquer alteração invalida a assinatura."""
    form = pdf.Root.get("/AcroForm")
    if form is None:
        return False
    if int(form.get("/SigFlags", 0)) & 1:
        return True
    return any(c.get("/FT") == "/Sig" for c in form.get("/Fields", []))


def imagem(pagina, dpi, cor):
    im = pagina.render(scale=dpi / 72).to_pil()
    if cor == "cor":
        return im.convert("RGB")
    im = im.convert("L")
    return im.point(lambda v: 255 if v > 160 else 0).convert("1") if cor == "pb" else im


def pagina_imagem(im, dpi, qualidade):
    b = io.BytesIO()
    if im.mode == "1":
        im.save(b, "PDF", resolution=dpi)            # CCITT G4
    else:
        im.save(b, "PDF", resolution=dpi, quality=qualidade)
    return b.getvalue()


def texto(im, dpi, idiomas, pasta):
    """Camada só de texto, invisível, feita pelo Tesseract."""
    f = os.path.join(pasta, "p.png")
    im.save(f, dpi=(dpi, dpi))
    env = dict(os.environ, OMP_THREAD_LIMIT="1")
    subprocess.run(["tesseract", f, f, "-l", idiomas, "--dpi", str(dpi), "-c", "textonly_pdf=1", "pdf"],
                   check=True, capture_output=True, env=env)
    with open(f + ".pdf", "rb") as h:
        return h.read()


def montar(paginas, textos, dpi, qualidade):
    out = pikepdf.new()
    for im, t in zip(paginas, textos):
        base = pikepdf.open(io.BytesIO(pagina_imagem(im, dpi, qualidade)))
        out.pages.extend(base.pages)
        if t:
            camada = pikepdf.open(io.BytesIO(t))
            out.pages[-1].add_overlay(camada.pages[0])
    b = io.BytesIO()
    out.save(b, compress_streams=True, object_stream_mode=pikepdf.ObjectStreamMode.generate)
    return b.getvalue()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("entrada"); p.add_argument("saida")
    p.add_argument("--idiomas", default="por"); p.add_argument("--dpi", type=int, default=300)
    p.add_argument("--cor", choices=["cor", "cinza", "pb"], default="cinza")
    p.add_argument("--teto-mb", type=float)
    a = p.parse_args()
    with pikepdf.open(a.entrada) as pdf:
        if assinado(pdf):
            sys.exit("PDF assinado digitalmente: alterar o arquivo invalidaria a assinatura.")
    doc = pdfium.PdfDocument(a.entrada)
    with tempfile.TemporaryDirectory() as tmp:
        cheias = [imagem(doc[i], a.dpi, a.cor) for i in range(len(doc))]
        textos = [texto(im, a.dpi, a.idiomas, tmp) for im in cheias]
        # O OCR é feito uma vez, na resolução pedida; a escada só mexe na imagem.
        escada = [(a.dpi, q) for q in (75, 60, 45, 32)]
        if a.teto_mb:
            escada += [(d, q) for d in (200, 150) if d < a.dpi for q in (45, 32)]
        for dpi, q in escada:
            pags = cheias if dpi == a.dpi else [imagem(doc[i], dpi, a.cor) for i in range(len(doc))]
            dados = montar(pags, textos, dpi, q)
            if not a.teto_mb or len(dados) <= a.teto_mb * 1_000_000:
                break
    open(a.saida, "wb").write(dados)
    coube = not a.teto_mb or len(dados) <= a.teto_mb * 1_000_000
    print(f"{a.saida}: {len(dados)/1e6:.2f} MB, {dpi} dpi, qualidade {q}" + ("" if coube else " - NÃO coube no teto"))
    sys.exit(0 if coube else 2)


if __name__ == "__main__":
    main()
