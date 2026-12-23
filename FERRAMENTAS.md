# Ferramentas instaladas neste Mac para desenvolver o app

Nada disto faz parte do Rato de Biblioteca nem é necessário para usá-lo. Quando o produto estiver pronto, inclusive a versão Windows (etapa 7), tudo pode sair.

Instalado em 22/12/2026, com autorização do dono do projeto.

| O quê | Para quê | Onde está |
|---|---|---|
| Node 26.7.0 | Testes e ferramenta do Tauri | Homebrew |
| rustup 1.29.0 e Rust 1.100.1 | Compilar o app | Homebrew e `~/.rustup` |
| Bibliotecas do Rust | Peças do Tauri | `~/.cargo` |
| GitHub CLI 2.98.0 | Enviar o código e acompanhar a versão Windows | Homebrew e `~/.config/gh` |
| Bibliotecas de apoio do Node | Dependências do próprio Node | Homebrew: ada-url, brotli, c-ares, fmt, hdrhistogram_c, libffi, libnghttp2, libnghttp3, libngtcp2, libuv, llhttp, merve, nbytes, simdjson, simdutf, uvwasi |
| PDFium 8179 | Desenha as páginas do PDF. Vai dentro do app | `src-tauri/pdfium`, nesta pasta |
| CMake 4.5.2 | Compilar o leitor de texto do OCR | Homebrew |
| Tesseract 5.5.6, Leptonica 1.87.0 e dez idiomas | Leitor de texto. Vai dentro do app | `src-tauri/tesseract`, nesta pasta |
| PP-OCRv5 (dois modelos, 13 MB) | Leitor de páginas difíceis. Vai dentro do app | `src-tauri/lupa`, nesta pasta |
| Arquivos de compilação | Gerados a cada montagem, alguns GB | `src-tauri/target` e `node_modules`, nesta pasta |

O Homebrew e as ferramentas da Apple (Command Line Tools) já existiam e devem ficar.
A pasta `~/.npm` também já existia.

O `rustup` do Homebrew não entra sozinho no caminho do terminal. Para compilar:
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`

## Como remover no fim

1. Sair da conta do GitHub neste Mac: `gh auth logout`
2. Remover os programas: `brew uninstall node rustup gh cmake`
3. Remover as bibliotecas que só o Node usava: `brew autoremove --dry-run` mostra a lista; conferir com a tabela acima e só então rodar `brew autoremove`
4. Apagar `~/.cargo`, `~/.rustup` e `~/.config/gh`
5. Apagar `src-tauri/target`, `src-tauri/pdfium`, `src-tauri/tesseract`, `src-tauri/lupa` e `node_modules` dentro desta pasta
   e, se existir, o arquivo `~/Library/Preferences/br.ratodebiblioteca.teste.plist`, da cópia de teste
6. No GitHub, em Actions, apagar os instaladores de teste e os caches da versão Windows
