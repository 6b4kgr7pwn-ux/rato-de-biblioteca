# Rato de Biblioteca

App de computador, totalmente offline, para fazer OCR, compactar e renomear PDFs segundo a ABNT, com nomes compatíveis com o OneDrive. Primeiro alvo: macOS Sequoia em Apple Silicon (M4). Segundo alvo: Windows 10/11 x64, instalador `.exe`. Será distribuído ao público, de graça.

Leia `ESPECIFICACAO.md` inteiro antes de escrever código. O dono do projeto é jurista, não programador: explique cada passo em português simples, sem jargão, e diga exatamente o que ele precisa clicar ou colar.

## Regras que não mudam

1. **Nenhuma rede.** Sem telemetria, sem atualização automática, sem fonte ou script de CDN, sem download de modelo em tempo de uso. Nenhuma I.A. generativa, nenhum consumo de tokens.
2. **Nunca sobrescrever um original** no OCR ou na compactação. O resultado vai para a mesma pasta, com sufixo `(OCR)` ou `(compactado)`. Renomear muda o nome no lugar e sempre pode ser desfeito.
3. **Nunca alterar PDF com assinatura digital.** Detectar, avisar e pular. Renomear é permitido.
4. **Nenhum lixo escondido.** Todo temporário fica em `~/Rato de Biblioteca/Temporários`, é apagado ao fim de cada tarefa, inclusive quando ela falha ou é cancelada, e de novo na abertura do app.
5. **Nada de corte silencioso.** Se um nome for encurtado ou um arquivo não couber no teto de MB, a tela diz.
6. **Sugestão nunca se aplica sozinha.** Dados de nome do arquivo e de metadados aparecem como sugestão, e a pessoa decide.
7. **Licenças.** Só dependências permissivas (MIT, BSD, Apache, MPL). Não usar Ghostscript nem MuPDF, que são AGPL.

## O que já está pronto

- `src/abnt.js`: motor de nomes, definitivo e testado. Mudança de regra exige teste novo.
- `src/index.html`: protótipo aprovado como direção visual. É o ponto de partida da interface, não um rascunho a refazer. O renomeador já calcula de verdade; OCR, compactação e pastas estão encenados e devem ser ligados ao Rust.
- `referencia/ocr_compactar.py`: fluxo de OCR, DPI uniforme e teto em MB, testado. A versão em Rust deve dar resultado equivalente.

## Comandos

- `npm test`: testes do motor de nomes. Rode antes de cada commit.
- `npm run tauri dev` e `npm run tauri build`: depois da etapa 1.

## Estilo

Interface em português do Brasil, frases curtas, caixa de frase nos rótulos. Interface em HTML, CSS e JavaScript simples, sem framework. Comentários em português.
