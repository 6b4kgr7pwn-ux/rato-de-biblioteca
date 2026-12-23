# Especificação do Rato de Biblioteca

Versão 1, 22 de dezembro de 2026. "Rato de Biblioteca" é nome provisório.

## 1. O que o app faz

| Aba | Função |
|---|---|
| Renomear | Forma o nome do arquivo segundo a lógica da ABNT NBR 6023, a partir de uma ficha preenchida pela pessoa, com a página do PDF ao lado |
| OCR | Transforma PDF escaneado em PDF pesquisável, em dez idiomas |
| Compactar | Reduz o tamanho em três níveis ou até um teto em MB, e deixa todas as páginas no mesmo DPI |
| Info | Mostra o que o app guarda no computador, onde está e como apagar |
| Ajustes | Assistente, regras do nome, sobrenomes compostos e pasta de trabalho |

Fora da primeira versão, por decisão do dono do projeto: exportar para Word ou TXT (o `.md` entrou depois, ver item 6), fazer OCR de fotos, dividir e juntar PDFs, importar do Zotero.

## 2. Decisões já tomadas

| Assunto | Decisão |
|---|---|
| Público | Aberto, de graça |
| Modelo do nome | Enxuto, Médio ou Completo, escolhido a cada lote. Médio é o padrão |
| Sugestões | Do nome atual e dos metadados, sempre para conferir. O texto do PDF não é interpretado |
| Tipos | Livro, capítulo, artigo, tese/dissertação/TCC, legislação, jurisprudência, peça ou contrato, outro documento |
| Idiomas do OCR | Português, francês, inglês, espanhol, italiano, latim, alemão, francês antigo, grego antigo, grego moderno |
| Original após OCR ou compactação | Mantido, com o novo ao lado |
| Assistente | Ratinho de biblioteca (padrão), traça de biblioteca, Maître Gallus (da Legálica), disquete falante ou nenhum. Desenhos originais. Cada um tem as próprias frases |
| Tela | Enxuta: tudo cabe na janela de 1000 x 700, sem rolar a página. Só a lista de arquivos rola. Decisão do dono depois do teste da etapa 1 |
| Arquivos fictícios | Nunca dentro do app. Servem só para testes e imagens de divulgação (`scripts/pdfs-ficticios.mjs`) |

## 3. Arquitetura

- **Casca:** Tauri 2, versão estável (não usar a 3, ainda em alfa em dezembro de 2026). Interface em HTML/CSS/JS sem framework, a partir de `src/`.
- **Páginas:** PDFium, pela crate `pdfium-render`, com a biblioteca dinâmica do PDFium dentro do pacote. Desenha páginas, lê texto existente e metadados.
- **OCR:** Tesseract 5 e Leptonica. Preferir ligação estática à API C. Se isso atrasar, usar o executável como *sidecar*, com todas as bibliotecas dentro do pacote. O app não pode depender de Homebrew na máquina de quem usa.
- **Páginas difíceis:** PP-OCRv5 `mobile`, do PaddleOCR (Apache 2.0): um modelo acha as linhas (4,8 MB), outro lê letras latinas (7,9 MB). Rodam com a crate `rten` (MIT/Apache), toda em Rust. Vêm prontos por `scripts/lupa.mjs`, com impressão digital fixa. No Mac, soma-se o leitor de texto do próprio macOS (Vision), pela crate `objc2-vision` (MIT/Apache); ele já vem no sistema e não aumenta o app.
- **Modelos de idioma:** `tessdata_fast`, dentro do pacote. Tamanhos medidos: por 2,0 MB; fra 1,1; eng 4,1; spa 2,3; ita 2,7; lat 3,2; deu 1,5; frm 2,0; grc 2,2; ell 1,4. Total de cerca de 23 MB. Não incluir `osd` (10,6 MB) sem necessidade comprovada.
- **Montagem do PDF:** qpdf ou `lopdf`. Escolher o que preservar melhor marcadores, links e metadados.
- **Fontes:** Pixelify Sans e Archivo, ambas sob licença OFL, em `.woff2` dentro do app. Retirar do `index.html` o link do Google Fonts.
- **Permissões:** nenhuma permissão de rede no `capabilities`. CSP `default-src 'self'`, sem origem externa. Acesso a arquivos só pelo que a pessoa escolheu ou arrastou.

O Tesseract atual, o PP-OCRv5 e o leitor do macOS reconhecem letras com pequenas redes neurais que rodam no próprio computador. Elas não geram texto nem acessam a internet. O dono do projeto foi informado.

## 4. Renomear

### 4.1 Regras do nome

Estão em `src/abnt.js` e nos testes. Em resumo:

- Sobrenome em maiúsculas. Compostos da lista em Ajustes ficam inteiros ("BODIN DE MORAES, Maria Celina"). "Filho", "Neto" e "Júnior" acompanham o sobrenome.
- Autores separados por ponto e vírgula. Até três, todos. Acima disso, o primeiro e "et al.". O número é ajustável.
- "Título: subtítulo" vira "Título - subtítulo", e "In:" vira "In".
- Caracteres recusados pelo OneDrive (`" * : < > ? / \ |`) nunca chegam ao nome. Também são barrados os nomes reservados (`CON`, `NUL`, `desktop.ini`, `.lock`, `_vti_`, início com `~$`), os espaços nas pontas e o ponto final.
- Acentos sempre em NFC, porque o macOS às vezes entrega a forma decomposta.

Modelos para livro:

| Modelo | Resultado |
|---|---|
| Enxuto | `ROEDOR, Ulpiano. Queijo e obrigação natural, 1995.pdf` |
| Médio | `ROEDOR, Ulpiano. Queijo e obrigação natural - ensaio sobre o adimplemento. Rio de Janeiro, 1995.pdf` |
| Completo | `ROEDOR, Ulpiano. Queijo e obrigação natural - ensaio sobre o adimplemento. 2. ed. Rio de Janeiro. Sótão, 1995.pdf` |

### 4.2 Limites

O OneDrive aceita 400 caracteres no caminho inteiro e 255 por nome. No Windows, o Explorador costuma parar em 260 no caminho completo. O app mede três coisas ao mesmo tempo: nome (padrão 180, ajustável), caminho no Windows e caminho no OneDrive. Também limita o nome a 255 bytes em UTF-8, o que importa para o grego.

O prefixo do caminho na nuvem e no Windows não é conhecido a partir do Mac. O motor usa reservas estimadas de 60 e 40 caracteres. São estimativas, não valores oficiais, e devem continuar ajustáveis no código.

Se o nome não couber, o app corta nesta ordem e informa cada corte: subtítulo do livro, publicação, subtítulo, faculdade, editora, tema, curso, coautores, fim do título com reticências. Autor principal, ano e páginas não são cortados.

### 4.3 Comportamento

- Entrada por arrastar arquivos ou pasta, ou pelo botão. Só PDFs. Subpastas apenas se a pessoa confirmar.
- Lista com arquivo, tipo e situação. A prévia mostra a página de verdade, com avanço e recuo. Selecionar um trecho oferece levá-lo a um campo; exige que o PDF tenha camada de texto. Sem texto, a tela sugere passar pelo OCR antes.
- Autores, cidade, ano, organizadores e livro podem ser copiados para outras fichas do lote, útil para capítulos da mesma obra.
- Nenhum campo é obrigatório. Dado que falta fica fora do nome, sem deixar sobra, e a tela diz qual falta ("Sem ano. Se você não souber, pode renomear assim mesmo."). O botão só fica inativo com a ficha vazia ou quando o nome não cabe. Decisão do dono depois do teste da etapa 2.
- Ano incerto segue a NBR 6023: `[ca. 1995]`, `[199-]`. Como `?` é proibido em nome de arquivo, `[1995?]` vira `[ca. 1995]`.
- Nome repetido na pasta recebe `(2)`, `(3)`. A comparação ignora maiúsculas.
- Cada renomeação é gravada em `historico.json` antes de acontecer. Desfazer funciona mesmo depois de fechar o app. Se o arquivo mudou de lugar, o app avisa e não tenta adivinhar.
- Renomear usa a operação atômica do sistema e nunca substitui um arquivo existente.

## 5. OCR

1. Verificar assinatura digital. Se houver, pular o arquivo e explicar que alterar invalidaria a assinatura.
2. Por página: se já houver texto e a opção estiver ligada, copiar a página intacta. Senão, desenhar a 300 dpi, endireitar se pedido e passar ao Tesseract.
3. O Tesseract diz quais são as palavras e onde estão. O app escreve só a camada de texto invisível, acrescentada ao fim de uma cópia exata do original: nenhuma imagem é recomprimida, e o original inteiro continua dentro da cópia. PDF com senha, com índice danificado ou com OCR antigo a substituir é regravado pelo PDFium, também sem recomprimir.
4. Gravar em Temporários e, ao final, mover para o lado do original como `nome (OCR).pdf`.

Página com menos de 400 letras sobre uma imagem que ocupa metade da folha ou mais (carimbo de tribunal, por exemplo) conta como página sem texto, e o OCR não escreve por cima do que já existe. Página com links ou grifos não é endireitada, porque eles sairiam do lugar. Se não houver nada a ler, nenhuma cópia é criada. O texto antigo só é trocado quando a pessoa desmarca "Pular as que já têm texto" e se for camada de OCR; texto de verdade nunca sai.

**Página difícil.** Foto de documento, fundo estampado, papel manchado. Quando a primeira leitura sai insegura, fica de lado ou deixa letra para trás, o app procura a posição em que a página fica em pé e a lê de novo com um segundo leitor, a "lupa" (PP-OCRv5). Em cada lugar fica a palavra lida com mais segurança, e o que tiver menos de 60 em 100 sai. Página boa não passa por isso e sai igual. A lupa não conhece grego nem o "ſ" longo: com grego ou francês antigo marcados, o app lê mais três vezes com o próprio Tesseract, com outras cores e outro modo de separar letra e fundo.

Medido em dezembro de 2026, em palavras certas e erradas, com o app no Mac e só o português marcado:

| Página | Só Tesseract | Tesseract insistindo | Com a lupa |
|---|---|---|---|
| Carteira de identidade antiga (137 palavras) | 34 e 19 | 64 e 20 | 93 e 20 |
| Carteira inventada (86 palavras) | 41 e 11 | 60 e 3 | 80 e 5 |
| Página de livro manchada, em português | 549 e 66 | 557 e 23 | 674 e 4 |
| Página de livro manchada, em francês | 6 e 5 | 427 e 56 | 696 e 2 |
| Página de livro manchada, em latim | 0 e 9 | 198 e 39 | 529 e 5 |

A lupa custa cerca de 1,3 segundo por página difícil no M4. Limite conhecido: quando o verso da folha aparece forte por trás, ela às vezes lê as letras espelhadas.

**O leitor do macOS (Vision), só no Mac.** Por decisão do dono, em 23/12/2026, ele é o terceiro leitor das páginas difíceis e trabalha ao mesmo tempo que a lupa. A palavra que dois leitores leem igual ganha peso; sozinho, ele pesa menos do que os outros, porque se declara seguro de quase tudo. Só entra junto com a lupa e com pelo menos um idioma que conheça: português, inglês, francês, espanhol, italiano ou alemão. Se faltar ou falhar, a tarefa segue com os outros dois. Medido em 17 páginas difíceis, em palavras certas e erradas, só com o português marcado:

| Páginas | Dois leitores | Três leitores |
|---|---|---|
| Carteira real, nas quatro posições (548 palavras) | 383 e 77 | 394 e 91 |
| Carteira inventada, nas quatro posições (344 palavras) | 316 e 26 | 321 e 22 |
| Nove páginas de livro manchadas | 6.022 e 36 | 6.043 e 35 |

Custa cerca de um décimo a mais de tempo num documento de uma página, e de um terço a metade a mais num livro todo manchado, porque lê uma página por vez. Com mais peso, acertaria um pouco mais na carteira, mas pioraria os livros. Como o leitor é do sistema, o resultado pode variar com a versão do macOS e com o modelo do computador, e o mesmo PDF pode sair um pouco diferente no Windows. Ao ler, o macOS cria uma pasta escondida com cálculos (`com.apple.metal`, cerca de 130 KB, sem nada do documento); o app a apaga ao fim da tarefa, na abertura e ao fechar. Funciona com a rede bloqueada.

**Página boa com uma linha ruim.** Título em versalete, letra enfeitada ou trecho à mão numa página bem lida. Se metade das letras de uma linha saiu insegura, ou com maiúsculas e minúsculas misturadas ("UniversiDaDE"), os outros leitores também são chamados, mas só olham o que ficou em dúvida ou para trás: as linhas já certas são apagadas da imagem que eles recebem. O que o Tesseract leu bem não muda, salvo se os outros dois lerem juntos outra coisa. Em linha com versalete, quem leu tudo em maiúsculas vale mais. Pedido do dono, com um diploma em que o título saiu errado e o resto certo. Medido em 23/12/2026, em palavras certas e erradas:

| Página | Antes | Agora no Mac | Agora sem o leitor do macOS, como no Windows |
|---|---|---|---|
| Diploma real, frente e verso (286 palavras) | 251 e 32 | 276 e 9 | 260 e 10 |
| Cinco diplomas inventados (488 palavras) | 467 e 63 | 479 e 15 | 478 e 13 |

As carteiras, os livros manchados e os documentos bons não mudaram. Página boa sem linha duvidosa não demora mais; num livro com rabisco em um terço das páginas, 24 páginas passaram de 6 para 13 segundos. Letra à mão continua sendo lida só em parte.

**A chave de leitores.** Pedido do dono, em 23/12/2026. Um seletor pequeno na aba OCR, embaixo de "Páginas": Auto (o padrão), Tesseract OCR com a versão, PaddleOCR (PP-OCRv5) e, só no Mac, Vision Text Recognition - Fast e - Accurate. A lista e a versão vêm do Rust (`equipe.rs`), a escolha fica nos ajustes, e uma escolha que não existe naquele computador volta para Auto. Com um leitor só, nenhuma palavra vem dos outros: o Tesseract apenas mede a inclinação e ajuda a achar a posição em que a página fica em pé. Nada do que ele leu é descartado por dúvida. Se o leitor não conhece um dos idiomas marcados, a tela diz; se não conhece nenhum, o OCR não começa.

Medido em 23/12/2026, só com páginas inventadas, no M4, com português e francês marcados. "Certas / erradas", em palavras:

| Leitor | Carteira (344 palavras) | Livro gasto | Livro limpo | 10 páginas limpas |
|---|---|---|---|---|
| Auto | 322 / 24 | 3.948 / 9 | 5.347 / 4 | 1,9 s |
| Tesseract | 235 / 31 | 2.631 / 247 | 5.347 / 4 | 1,8 s |
| PaddleOCR | 318 / 24 | 3.944 / 13 | 5.351 / 0 | 17,3 s |
| Vision - Fast | 63 / 32 | 1.683 / 1.241 | 4.861 / 451 | 3,7 s |
| Vision - Accurate | 314 / 32 | 3.859 / 76 | 5.351 / 0 | 11,1 s |

O Auto acerta tanto quanto o melhor de cada coluna, ou quase, e só chama os lentos onde precisa. O modo Fast perde em tudo e nem é o mais rápido; está na lista porque o dono pediu a comparação. O macOS lê uma página por vez, mesmo que se peçam várias.

**Vão entre as palavras.** Os leitores às vezes entregam palavras encostadas, e há programa que só vê espaço quando existe um vão. O app agora afasta as que se tocam (`fusao::separar`). Lendo só pelos vãos, o livro limpo no Auto passou de 75 para 4 palavras erradas.

**O leitor do Windows, medido e deixado de fora.** `Windows.Media.Ocr` depende dos idiomas instalados em cada computador; medido só com o inglês instalado, acertou 33 das 86 palavras da carteira inventada e, em latim, 404 com 95 erradas. O leitor novo do Windows só funciona em computador Copilot+.

Processar página a página, sem carregar o documento inteiro. Usar no máximo o número de núcleos menos dois. Meta de memória: abaixo de 1 GB num livro de 500 páginas. Mostrar página atual, total e botão de cancelar. O cancelamento deve responder em até dois segundos.

"Francês antigo" é o modelo `frm`, treinado para impressos de cerca de 1400 a 1600. Em edições do século XVIII, com "ſ" longo, combinar `frm+fra` e testar com páginas reais antes de prometer qualidade. No ensaio com página inventada, em dezembro de 2026, o "ſ" saiu muitas vezes como "f" em qualquer combinação: é o limite do modelo.

## 6. Compactar

**Níveis.** Leve: imagens até 300 dpi, qualidade JPEG 80. Recomendada: 200 dpi, 60. Extrema: 120 dpi, 40. Conferidos em 23/12/2026 com páginas inventadas, uma delas com aspecto de livro gasto: Recomendada continua bem nítida e deixa o arquivo com cerca de 25% a 40% do tamanho; Extrema é mais suave, legível, e fica entre 10% e 20%. Falta conferir com escaneamentos reais.

**Texto nativo não vira imagem.** Só as imagens são refeitas, e a estrutura é reescrita sem peças repetidas ou sem uso. Uma imagem só é trocada se ficar ao menos 10% menor. Se o resultado não ficar menor que o original, não nasce cópia, e a tela avisa. Exceção: quando a pessoa pede DPI igual, achatar ou outra cor, a cópia é entregue mesmo maior, e a tela diz que cresceu.

**DPI uniforme.** Por padrão, cada página fica na resolução que tem ou baixa para a do nível, porque aumentar só engorda o arquivo. Duas opções mudam isso:
- *Todas no mesmo DPI*: as páginas escaneadas saem todas na resolução escolhida (150, 200, 300 ou 400). Páginas de texto nativo continuam como texto, e figuras no meio delas só diminuem.
- *Achatar*: cada página vira imagem na resolução escolhida, com a camada de texto preservada, inclusive o que foi preenchido em formulário. Links continuam funcionando. É o comportamento de uma impressora e o que alguns sistemas de protocolo aceitam melhor.

Aumentar DPI não recupera nitidez. Se a origem tiver resolução menor que a pedida, a tela diz isso.

**Cor.** Como no original, tons de cinza ou preto e branco (CCITT G4). Avisar que preto e branco prejudica fotografia e carimbo claro, e que, sem achatar, letras e traços nativos ficam como estão.

**Teto em MB.** Tentar uma escada de qualidade (75, 60, 45, 32) e, depois, de DPI (200, 150, 120), e parar na primeira combinação que couber. Se já couber sem mexer em nada, não criar cópia. Se nenhuma couber, entregar a menor, dizer que não coube e sugerir o próximo passo. Contar 1 MB como 1.000.000 bytes, a leitura mais segura para limite de tribunal.

**Previsão.** "Depois, estimado" sai de verdade: o app refaz algumas imagens do começo, do meio e do fim e calcula o resto. Nos PDFs de prova, errou cerca de 2% em páginas escaneadas e até 11% ao achatar.

**Conferência.** Antes de entregar, o app abre a cópia e compara com o original o número de páginas, o tamanho delas, o aspecto e a quantidade de letras. Se algo destoar, descarta a cópia e avisa.

**Perfis de protocolo.** Salvos pela pessoa, com nome livre. Não embutir limites de tribunais: variam por órgão e por sistema, e mudam. Exemplo da variação: um ato normativo do TJRJ de 2013 falava em 200 dpi, preto e branco e 6 MB; a Portaria TSE 886/2017 fixou 10 MB para PDF. Nenhum dos dois deve ser tratado como vigente sem conferência.

**Exportar em .md.** Pedido do dono em 23/12/2026: um botão "Exportar em .md" no canto da tela de Compactar. Grava o texto do PDF num arquivo Markdown ao lado do original, com o mesmo nome, sem substituir nada. As linhas voltam a ser parágrafos, a palavra partida por hífen se junta, e cada página é marcada como *[página 12]*, para dar para citar. Título só é reconhecido em texto nativo, pelo tamanho da letra. Serve também para PDF assinado, porque só lê. Se houver página sem texto, dizer quais são e oferecer o OCR.

## 7. Arquivos no computador

Tudo em `~/Rato de Biblioteca/` (no Windows, `C:\Users\<usuário>\Rato de Biblioteca\`): `Temporários/`, `ajustes.json` e `historico.json`. Essa pasta fica fora de Documentos e da Mesa de propósito, porque ambos costumam ser sincronizados com iCloud ou OneDrive, e os temporários subiriam para a nuvem.

**O que o sistema cria fora dessa pasta.** Medido na etapa 5, com o app em uso e comparando o disco antes e depois:

| Sistema | O quê | Destino |
|---|---|---|
| Mac | `~/Library/Preferences/br.ratodebiblioteca.plist`, que o macOS grava quando a janela de escolher arquivos é aberta (tamanho dela e última pasta) | O app apaga ao fechar e ao abrir |
| Mac | `br.ratodebiblioteca`, na pasta de cálculos do sistema (`getconf DARWIN_USER_CACHE_DIR`), criada pela tela e pelo leitor da Apple | O app apaga ao fim de cada tarefa, ao fechar e ao abrir |
| Windows | Os arquivos da janela (WebView2), que nasceriam escondidos em `%LOCALAPPDATA%\br.ratodebiblioteca` | Trazidos para `Temporários\janela-<número>`; o app apaga ao fechar e, se não der tempo, na abertura seguinte |
| Windows | Chave do registro com o lugar da instalação | O desinstalador apaga (`instalador/windows.nsh`) |
| Windows 10 | Cópia do ícone do app, feita pela busca do menu Iniciar em `%LOCALAPPDATA%\Packages` | O desinstalador apaga, só a do Rato |

Com a opção `incognito` da janela, nada apareceu em `~/Library/WebKit`, `~/Library/Caches`, `HTTPStorages` nem em `Saved Application State`. A aba Info vigia esses lugares e os relatórios de queda do sistema, e mostra o caminho exato se algo existir.

Uma exceção conhecida, no Mac: se a pessoa fechar o app nos dez segundos seguintes ao uso da janela de escolher arquivos, o macOS pode gravar o arquivo de preferências depois que o app já saiu. A abertura seguinte o apaga, e o passo a passo da aba Info traz o caminho para conferir. O sistema também guarda, em listas próprias, que não levam o nome do app no arquivo, as permissões de pasta e os itens recentes.

A aba Info traz: quantidade e tamanho dos temporários, botões "Abrir a pasta" e "Esvaziar agora", tabela de tudo o que existe no disco, passo a passo para apagar à mão em cada sistema e licenças. Se a exclusão falhar, a aba diz qual arquivo ficou e por quê. "Esvaziar agora" não funciona enquanto uma tarefa usa os temporários, nem no Windows com duas janelas do app abertas, porque os temporários podem ser da outra.

Histórico limitado às últimas 1.000 renomeações.

## 8. Casos difíceis

| Caso | Comportamento |
|---|---|
| PDF assinado | Não altera; renomear continua possível |
| PDF com senha | Pede a senha, usa só na memória, nunca grava. Não remove proteção |
| Arquivo só na nuvem (OneDrive ou iCloud) | Detecta e avisa que abrir vai baixá-lo; a pessoa decide |
| PDF corrompido | Informa e segue com os demais |
| Pouco espaço em disco | Verifica antes de começar e recusa com explicação |
| Queda no meio da tarefa | Original intacto; sobra em Temporários aparece na próxima abertura |
| PDF/A | Avisa que o resultado pode deixar de ser PDF/A |

## 9. Visual

Seguir `src/index.html`. O primeiro protótipo, com as telas encenadas de OCR e compactação, está em `referencia/prototipo-original.html` e serve de guia para as etapas 3 e 4. Fundo verde-azulado reticulado, plástico prateado, barra azul, amarelo-queijo só para a ação principal, bordas em relevo sem cantos redondos. Pixelify Sans em títulos e abas; Archivo no resto. Na versão de verdade, a janela do sistema é a própria janela do app: sem barra nativa duplicada, com os controles de fechar, minimizar e ampliar funcionando segundo o costume de cada sistema.

O assistente fala uma frase por vez, não interrompe e não abre janela. Respeitar "reduzir movimento". Tudo deve funcionar pelo teclado, com foco visível, e ter texto para leitor de tela.

Não usar logotipo, ícones, sons nem personagens da Microsoft.

## 10. Distribuição

**macOS.** Desde o Sequoia, um app sem notarização não abre mais com Control-clique: a pessoa precisa ir a Ajustes do Sistema, Privacidade e Segurança, e autorizar. Para o público, o certo é assinar com Developer ID e notarizar, o que exige inscrição no Apple Developer Program (paga, anual). Para uso próprio e testes, basta assinatura local (*ad hoc*). Deixar o projeto pronto para os dois caminhos; a inscrição é decisão do dono.

Feito na etapa 6: `npm run dmg` monta o app e o `.dmg` (28,6 MB), e `node scripts/conferir-dmg.mjs` o confere como se fosse em outro computador, sem Homebrew e sem acesso à pasta pessoal de quem montou.

- *Sem certificado (hoje):* assinatura local, com a proteção do macOS (*hardened runtime*) ligada. Uma única exceção, em `assinatura-local.plist`, deixa o app carregar o PDFium que vai dentro dele. O instalador leva o arquivo "Se o Mac bloquear", com o passo a passo da autorização e os nomes exatos dos botões em português.
- *Com certificado:* preencher `APPLE_SIGNING_IDENTITY` e a chave da Apple nas variáveis do Tauri. A exceção e o arquivo de explicação saem sozinhos. Este caminho está escrito, mas não foi testado, porque depende da inscrição.
- O app não leva caminhos nem nome de quem o montou (`scripts/tauri.mjs`). Só para Mac com chip Apple, macOS 13 ou mais novo.

**Windows.** Gerar em GitHub Actions com máquina Windows. A documentação do Tauri trata a compilação cruzada a partir do Mac como último recurso. Instalador NSIS com WebView2 *offline*, que acrescenta cerca de 127 MB, para que nem a instalação precise de internet. Oferecer também a versão sem esse componente, para quem já o tem. Sem certificado de assinatura, o SmartScreen pode exibir aviso.

Feito na etapa 7: `scripts/instaladores-windows.mjs` monta os dois, e o GitHub Actions os prova em duas máquinas.

- *Completo* (leva o WebView2): instala sem internet. Tem 329 MB, e não os cerca de 160 previstos, porque o WebView2 da Microsoft cresceu para 295 MB. *Leve* (30 MB): para quem já o tem, o que inclui todo Windows 11; se faltar, avisa e não instala nada. É o que o guia recomenda primeiro.
- Os textos (`instalador/portugues.nsh`) e as imagens são nossos. O desinstalador só apaga os ajustes e o histórico se a pessoa marcar a caixa, e nunca apaga um arquivo que ela tenha posto na mesma pasta.
- *Mesmos nomes do Mac:* `tests/nomes-iguais.json` guarda 264 fichas e o nome de cada uma. As conferências dos dois sistemas refazem todos dentro da janela do app e comparam letra por letra, além dos 20 arquivos renomeados no disco. Mudou uma regra de propósito? Rodar `node scripts/nomes-iguais.mjs`.
- *Sem internet:* `scripts/sem-internet-windows.ps1`, no Windows Server 2022 (da família do Windows 10), remove o WebView2, corta a rede, instala e usa o app inteiro.
- *Primeira abertura:* na máquina de teste, o Windows levou de 6 a 12 segundos para preparar a tela na primeira vez, e menos de 1 nas seguintes. Por isso a janela já nasce na cor do app, e não branca.
- A janela encolhe até 840 x 500, para caber em notebook de 1366 x 768 com o Windows em 125%.

O passo a passo para o público, dos dois sistemas, está em `COMO-INSTALAR.md`.

Os instaladores para o público ficam em dois repositórios à parte, `rato-de-biblioteca-mac` e `rato-de-biblioteca-windows`, na área Releases. Os nomes dos arquivos não levam a versão, para os links do site (`releases/latest/download/...`) valerem sempre. `node scripts/reunir-licencas.mjs mac|windows saida.md` junta as licenças que os acompanham.

**Código.** Licença MIT, com `LICENCAS.md` reunindo os textos de todas as dependências. Confirmar cada licença na versão usada.

**Sobre o Rato de Biblioteca.** Pedido do dono em 23/12/2026, para os ajustes finais. Fica na aba Info, com este texto:

> Desenvolvido por **Bernardo Accioli**. A leitura foi ajustada e testada com documentos brasileiros, como diplomas, carteiras de identidade e livros antigos. O Rato de Biblioteca é gratuito, de código aberto (licença MIT) e funciona sem internet. Utiliza componentes de código aberto, incluindo Tesseract OCR, Leptonica, PaddleOCR (PP-OCRv5), PDFium e Tauri, além das letras Archivo e Pixelify Sans, distribuídos sob suas respectivas licenças. **Ver licenças**

O nome abre um e-mail para o dono; confirmar com ele o endereço antes de gravar, porque ficará público. "Ver licenças" abre `LICENCAS.md` completo, com o texto de cada uma, dentro do app. Fechar a lista só no fim, com todas as peças definidas (a etapa 4 acrescentou lopdf, jpeg-encoder, zune-jpeg, fax e memmap2). A licença do Independent JPEG Group exige a frase "this software is based in part on the work of the Independent JPEG Group" na documentação; em português, ela já está na aba Info.

## 11. Etapas

Ao fim de cada etapa, abrir o app no Mac, mostrar ao dono e só então seguir.

1. **Base.** Projeto Tauri com a interface atual, fontes locais, CSP fechada, sem rede. *Aceite:* abre no M4 com o Wi-Fi desligado, sem erro no console.
2. **Renomear.** Lista real, prévia real, sugestões, renomear, desfazer. *Aceite:* 20 PDFs de teste renomeados e desfeitos; `npm test` passa; nenhum arquivo sobrescrito.
3. **OCR.** *Aceite:* `referencia/ocr_compactar.py` e o app dão texto equivalente nos mesmos arquivos; livro de 500 páginas termina dentro da meta de memória; cancelar limpa os temporários.
4. **Compactar.** Níveis, teto, DPI uniforme, perfis. *Aceite:* arquivo de origem mista sai com todas as imagens no DPI pedido; teto respeitado ou recusado com aviso; PDF assinado intacto, byte a byte; botão "Exportar em .md" grava o texto ao lado do original.
5. **Info e limpeza.** *Aceite:* depois de usar, fechar e seguir o passo a passo da aba, uma busca no disco pelo nome e pelo identificador do app não encontra nada.
6. **Pacote macOS.** `.dmg` assinado. *Aceite:* instala e abre numa conta de usuário nova do Mac, sem Homebrew.
7. **Windows.** `.exe` pelo GitHub Actions. *Aceite:* instala sem internet; nomes gerados são idênticos aos do Mac para as mesmas fichas.

## 12. O que foi e o que não foi testado

Testado em 22/12/2026, em Linux: o motor de nomes (17 testes) e o fluxo de referência, com um PDF sintético de três páginas em 150, 300 e 600 dpi. A saída ficou toda em 300 dpi, pesquisável em português, francês, latim e grego politônico, e respeitou um teto de 0,8 MB.

Não testado: qualquer parte em macOS ou Windows, escaneamentos reais, páginas tortas, impressos antigos, livros longos e a ligação do Tesseract e do PDFium com o Rust.
