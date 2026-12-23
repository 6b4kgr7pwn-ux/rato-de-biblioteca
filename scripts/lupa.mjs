// Traz a "lupa": o segundo leitor de texto, só para páginas difíceis. São dois modelos do PP-OCRv5, da equipe do
// PaddleOCR, com licença Apache 2.0: um acha as linhas na página, o outro lê as letras de cada linha.
// Só na hora de montar o app: quem usa já recebe tudo dentro do pacote.
// Endereços e impressões digitais fixos; se não baterem, para. Uso: node scripts/lupa.mjs
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ARQUIVOS = {
  'achar.onnx': ['https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/inference.onnx', 'a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d'],
  // A conversão do RapidOCR. A do PaddleOCR, mais nova, acertou menos nas páginas de ensaio (dezembro de 2026).
  'ler.onnx': ['https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.10.0/onnx/PP-OCRv5/rec/latin_PP-OCRv5_rec_mobile.onnx', 'b20bd37c168a570f583afbc8cd7925603890efbcdc000a59e22c269d160b5f5a'],
  'LICENCA-PADDLEOCR.txt': ['https://raw.githubusercontent.com/PaddlePaddle/PaddleOCR/v3.3.0/LICENSE', '3840c5c0c61c294264d2dd77b8777be6ddd90121ef4e0e64abcd22edea581d6e']
};
const destino = fileURLToPath(new URL('../src-tauri/lupa/', import.meta.url)), marca = join(destino, 'versao.txt');
const receita = createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');
if (existsSync(marca) && readFileSync(marca, 'utf8') === receita) { console.log('A lupa já está aqui'); process.exit(0); }

rmSync(destino, { recursive: true, force: true }); mkdirSync(join(destino, 'modelos'), { recursive: true });
await Promise.all(Object.entries(ARQUIVOS).map(async ([nome, [url, soma]]) => {
  const r = await fetch(url); if (!r.ok) throw new Error(`${nome}: o servidor respondeu ${r.status}`);
  const dados = Buffer.from(await r.arrayBuffer()), achada = createHash('sha256').update(dados).digest('hex');
  if (achada !== soma) throw new Error(`Impressão digital diferente da esperada em ${nome}: ${achada}`);
  writeFileSync(join(destino, nome.endsWith('.onnx') ? 'modelos' : '', nome), dados);
}));
writeFileSync(marca, receita);
console.log('Lupa pronta');
