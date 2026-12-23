// Desenha as imagens dos instaladores, com as letras, as cores e o rato do próprio app. Uso: swift scripts/fundo-instalador.swift
// Grava em src-tauri/instalador: fundo.tiff (janela do Mac, nas duas nitidezes de tela), topo.bmp e lado.bmp (Windows).
import AppKit
import WebKit

let raiz = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
func dado(_ n: String) -> String { try! Data(contentsOf: raiz.appendingPathComponent(n)).base64EncodedString() }
let estilo = """
<style>
@font-face{font-family:P;src:url(data:font/woff2;base64,\(dado("src/fontes/pixelify-sans-latin-wght-normal.woff2")));font-weight:400 700}
*{margin:0;box-sizing:border-box}
body{background:#0a7c7a repeating-conic-gradient(#086b69 0 25%,#0a7c7a 0 50%) 0 0/4px 4px;color:#14161c;text-align:center;font:600 25px/1 P}
main{position:relative;width:100%;height:100%;background:#cdd0d5;border:1px solid #14161c;box-shadow:inset 2px 2px 0 #f7f8fa,inset -2px -2px 0 #80858f}
</style>
"""
let rato = "<img src='data:image/png;base64,\(dado("src-tauri/icons/icon.png"))' style='image-rendering:pixelated;"

struct Imagem { let nome: String, largura: Double, altura: Double, corpo: String }
let imagens = [
  // O Finder escreve o nome dos ícones em preto: por isso o fundo é claro.
  Imagem(nome: "fundo.tiff", largura: 640, altura: 400, corpo: """
<body style="padding:14px"><main><h1 style="font:inherit;padding-top:18px">Arraste o rato para Aplicativos</h1>
<svg style="position:absolute;left:254px;top:93px" width="104" height="64" viewBox="0 0 26 16" shape-rendering="crispEdges"><path fill="#14161c" d="M1 5h14V1h3v2h2v2h2v2h2v2h-2v2h-2v2h-2v2h-3v-4H1z"/><path fill="#ffc83d" d="M2 6h14V3h1v2h2v2h2v2h-2v2h-2v2h-1v-3H2z"/></svg></main>
"""),
  // As duas do Windows ficam ao lado de áreas brancas do instalador.
  Imagem(nome: "topo.bmp", largura: 150, altura: 57, corpo: "<body style='background:#fff;text-align:right;padding:4px 6px'>\(rato)width:49px'>"),
  Imagem(nome: "lado.bmp", largura: 164, altura: 314, corpo: "<body style='padding-top:58px'>\(rato)width:132px'><p style='color:#fff;padding-top:14px;line-height:1.15'>Rato de<br>Biblioteca</p>"),
]

final class Foto: NSObject, WKNavigationDelegate {
    var n = 0, vista = WKWebView()
    func proxima() {
        if n == imagens.count { exit(0) }
        let i = imagens[n]
        vista = WKWebView(frame: NSRect(x: 0, y: 0, width: i.largura, height: i.altura)); vista.navigationDelegate = self
        vista.loadHTMLString("<!doctype html><html style='height:100%'>" + estilo + i.corpo, baseURL: nil)
    }
    func webView(_ v: WKWebView, didFinish _: WKNavigation!) {
        let i = imagens[n]
        v.callAsyncJavaScript("document.body.style.height = '100%'; await document.fonts.ready; await new Promise(r => setTimeout(r, 300))", in: nil, in: .page) { _ in
            v.takeSnapshot(with: nil) { imagem, erro in
                guard let imagem else { fatalError("\(String(describing: erro))") }
                let mac = i.nome.hasSuffix("tiff")
                let partes = (mac ? [1.0, 2.0] : [1.0]).map { vezes -> NSBitmapImageRep in
                    let r = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(i.largura * vezes), pixelsHigh: Int(i.altura * vezes), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
                    r.size = NSSize(width: i.largura, height: i.altura)
                    NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: r)
                    NSGraphicsContext.current!.imageInterpolation = .high
                    imagem.draw(in: NSRect(x: 0, y: 0, width: i.largura, height: i.altura)); NSGraphicsContext.restoreGraphicsState()
                    return r
                }
                let dados = mac ? NSBitmapImageRep.representationOfImageReps(in: partes, using: .tiff, properties: [.compressionMethod: NSBitmapImageRep.TIFFCompression.lzw.rawValue])! : bmp(partes[0])
                try! dados.write(to: raiz.appendingPathComponent("src-tauri/instalador/" + i.nome))
                self.n += 1; self.proxima()
            }
        }
    }
}
/// O instalador do Windows só aceita o BMP mais simples: 24 bits, sem transparência, de baixo para cima.
func bmp(_ r: NSBitmapImageRep) -> Data {
    let l = r.pixelsWide, a = r.pixelsHigh, passo = (l * 3 + 3) & ~3; var d = Data()
    func n4(_ v: Int) { withUnsafeBytes(of: UInt32(v).littleEndian) { d.append(contentsOf: $0) } }
    d.append(contentsOf: [0x42, 0x4d]); n4(54 + passo * a); n4(0); n4(54); n4(40); n4(l); n4(a); n4(1 | 24 << 16); n4(0); n4(passo * a); n4(2835); n4(2835); n4(0); n4(0)
    for y in stride(from: a - 1, through: 0, by: -1) {
        var linha = [UInt8](repeating: 0, count: passo)
        for x in 0..<l { var p = [Int](repeating: 0, count: 4); r.getPixel(&p, atX: x, y: y); linha[x * 3] = UInt8(p[2]); linha[x * 3 + 1] = UInt8(p[1]); linha[x * 3 + 2] = UInt8(p[0]) }
        d.append(contentsOf: linha)
    }
    return d
}
let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
let foto = Foto(); foto.proxima()
app.run()
