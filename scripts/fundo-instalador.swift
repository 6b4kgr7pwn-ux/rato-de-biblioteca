// Desenha o fundo da janela de instalação do Mac, com as letras e o rato do próprio app.
// Uso: swift scripts/fundo-instalador.swift     (grava src-tauri/instalador/fundo.tiff, nas duas nitidezes de tela)
import AppKit
import WebKit

let raiz = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
func letra(_ n: String) -> String { try! Data(contentsOf: raiz.appendingPathComponent("src/fontes/" + n)).base64EncodedString() }
let largura = 640.0, altura = 400.0
// O Finder escreve o nome dos ícones em preto: por isso o fundo é claro.
let pagina = """
<style>
@font-face{font-family:P;src:url(data:font/woff2;base64,\(letra("pixelify-sans-latin-wght-normal.woff2")));font-weight:400 700}
@font-face{font-family:A;src:url(data:font/woff2;base64,\(letra("archivo-latin-wght-normal.woff2")));font-weight:100 900}
*{margin:0;box-sizing:border-box}
body{width:\(largura)px;height:\(altura)px;background:#0a7c7a repeating-conic-gradient(#086b69 0 25%,#0a7c7a 0 50%) 0 0/4px 4px;padding:14px}
main{position:relative;width:100%;height:100%;background:#cdd0d5;border:1px solid #14161c;box-shadow:inset 2px 2px 0 #f7f8fa,inset -2px -2px 0 #80858f;color:#14161c;text-align:center}
h1{font:600 25px/1 P;padding-top:18px}
svg{position:absolute;left:254px;top:93px}
</style>
<main><h1>Arraste o rato para Aplicativos</h1>
<svg width="104" height="64" viewBox="0 0 26 16" shape-rendering="crispEdges"><path fill="#14161c" d="M1 5h14V1h3v2h2v2h2v2h2v2h-2v2h-2v2h-2v2h-3v-4H1z"/><path fill="#ffc83d" d="M2 6h14V3h1v2h2v2h2v2h-2v2h-2v2h-1v-3H2z"/></svg>
</main>
"""

final class Foto: NSObject, WKNavigationDelegate {
    let vista = WKWebView(frame: NSRect(x: 0, y: 0, width: largura, height: altura))
    func webView(_ v: WKWebView, didFinish n: WKNavigation!) {
        v.callAsyncJavaScript("await document.fonts.ready; await new Promise(r => setTimeout(r, 300))", in: nil, in: .page) { _ in
            v.takeSnapshot(with: nil) { imagem, erro in
                guard let imagem else { fatalError("\(String(describing: erro))") }
                let partes = [1.0, 2.0].map { vezes -> NSBitmapImageRep in
                    let r = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(largura * vezes), pixelsHigh: Int(altura * vezes), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
                    r.size = NSSize(width: largura, height: altura)
                    NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: r)
                    imagem.draw(in: NSRect(x: 0, y: 0, width: largura, height: altura)); NSGraphicsContext.restoreGraphicsState()
                    return r
                }
                let destino = raiz.appendingPathComponent("src-tauri/instalador/fundo.tiff")
                try! NSBitmapImageRep.representationOfImageReps(in: partes, using: .tiff, properties: [.compressionMethod: NSBitmapImageRep.TIFFCompression.lzw.rawValue])!.write(to: destino)
                exit(0)
            }
        }
    }
}
let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
let foto = Foto(); foto.vista.navigationDelegate = foto; foto.vista.loadHTMLString(pagina, baseURL: nil)
app.run()
