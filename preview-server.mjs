import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT_DIR = path.dirname(fileURLToPath(import.meta.url));
const RUST_SRC_DIR = path.join(ROOT_DIR, 'rust', 'src');
const PORT = Number.parseInt(process.env.PORT || '3000', 10) || 3000;

const STATIC_ASSETS = new Map([
  [
    '/assets/logo_horizontal.png',
    {
      filePath: path.join(ROOT_DIR, 'rust', 'assets', 'logo_horizontal.png'),
      contentType: 'image/png',
    },
  ],
  [
    '/assets/workspacen.jpeg',
    {
      filePath: path.join(ROOT_DIR, 'public', 'assets', 'aistudio', 'workspacen_24280248.jpeg'),
      contentType: 'image/jpeg',
    },
  ],
]);

function escapeHtml(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function listRustSources(dir, prefix = '') {
  if (!fs.existsSync(dir)) return [];
  const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  const files = [];
  for (const entry of entries) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...listRustSources(full, rel));
    } else if (entry.isFile() && entry.name.endsWith('.rs')) {
      files.push(`rust/src/${rel}`);
    }
  }
  return files;
}

function renderHtml() {
  const modules = listRustSources(RUST_SRC_DIR);
  const coreModules = modules.filter((m) => !m.startsWith('rust/src/ui/'));
  const uiModules = modules.filter((m) => m.startsWith('rust/src/ui/'));

  const renderList = (items) =>
    items.map((item) => `<li><code>${escapeHtml(item)}</code></li>`).join('');

  return `<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>EscenaDMX — Consola Rust + egui</title>
  <meta name="description" content="Consola DMX Art-Net nativa desarrollada en Rust + egui." />
  <style>
    :root {
      --void: #0d1117;
      --screen: #12171f;
      --panel: #19202b;
      --key: #212936;
      --border: #2d3748;
      --border-strong: #414f65;
      --text: #eef2f7;
      --muted: #94a3b8;
      --dim: #617086;
      --yellow: #f5b727;
      --cyan: #2ac4f5;
      --green: #2bd56f;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      background: var(--screen);
      color: var(--text);
      font-family: ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
      line-height: 1.5;
    }
    .topbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      padding: 12px 24px;
      background: #171d27;
      border-bottom: 2px solid transparent;
      border-image: linear-gradient(90deg, #ff5a00, #ff2e54, #ff0099, #2ac4f5) 1;
    }
    .topbar img {
      height: 30px;
      width: auto;
      display: block;
    }
    .tag {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 12px;
      color: var(--yellow);
      background: rgba(245, 183, 39, 0.12);
      border: 1px solid rgba(245, 183, 39, 0.4);
      padding: 4px 10px;
      border-radius: 5px;
      white-space: nowrap;
    }
    main {
      max-width: 1120px;
      margin: 0 auto;
      padding: 28px 20px 44px;
      display: grid;
      gap: 18px;
    }
    .card {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 20px 22px;
    }
    h1 {
      margin: 0 0 8px;
      font-size: 22px;
      letter-spacing: -0.01em;
    }
    h2 {
      margin: 0 0 12px;
      font-size: 13px;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--yellow);
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    }
    p {
      margin: 0;
      color: var(--muted);
      font-size: 14px;
    }
    .grid-2 {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
      gap: 18px;
    }
    .cmd-list {
      display: grid;
      gap: 10px;
      margin-top: 12px;
    }
    .cmd-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      background: var(--void);
      border: 1px solid var(--border);
      border-radius: 6px;
      padding: 10px 12px;
    }
    .cmd-row code {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 13px;
      color: var(--cyan);
      overflow-x: auto;
    }
    .copy-btn {
      background: var(--key);
      color: var(--text);
      border: 1px solid var(--border-strong);
      border-radius: 5px;
      padding: 4px 10px;
      font-size: 12px;
      cursor: pointer;
      white-space: nowrap;
    }
    .copy-btn:hover {
      border-color: var(--yellow);
      color: var(--yellow);
    }
    .modules-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
      gap: 14px;
    }
    ul {
      margin: 8px 0 0;
      padding-left: 18px;
      color: var(--muted);
      font-size: 13px;
    }
    li { margin-bottom: 4px; }
    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 12.5px;
      color: var(--text);
    }
    .preview-img {
      width: 100%;
      border-radius: 8px;
      border: 1px solid var(--border);
      display: block;
      margin-top: 10px;
    }
    .note {
      margin-top: 10px;
      font-size: 12.5px;
      color: var(--dim);
    }
  </style>
</head>
<body>
  <header class="topbar">
    <img src="/assets/logo_horizontal.png" alt="DESKONTROLLED STAGES" />
    <span class="tag">SOLO RUST + EGUI</span>
  </header>
  <main>
    <section class="card">
      <h1>EscenaDMX — Consola de Escritorio Nativa</h1>
      <p>
        La aplicación web de Node/React fue retirada según lo solicitado; todo el proyecto reside exclusivamente en
        <code>rust/</code> (<strong>eframe / egui 0.31</strong> + Tokio/Axum). Este servidor ligero solo mantiene activo
        el puerto <code>${PORT}</code> en la vista previa porque este entorno no dispone de <code>cargo</code> ni <code>rustc</code>.
      </p>
    </section>

    <div class="grid-2">
      <section class="card">
        <h2>Compilar y ejecutar en tu equipo</h2>
        <p>Requiere Rust instalado desde <code>rustup.rs</code>. En Windows también puedes abrir <code>iniciar-escenadmx-rust.bat</code>.</p>
        <div class="cmd-list">
          <div class="cmd-row">
            <code>cd rust &amp;&amp; cargo test</code>
            <button class="copy-btn" type="button" data-copy="cd rust && cargo test">Copiar</button>
          </div>
          <div class="cmd-row">
            <code>cd rust &amp;&amp; cargo build --release</code>
            <button class="copy-btn" type="button" data-copy="cd rust && cargo build --release">Copiar</button>
          </div>
          <div class="cmd-row">
            <code>cd rust &amp;&amp; cargo run --release</code>
            <button class="copy-btn" type="button" data-copy="cd rust && cargo run --release">Copiar</button>
          </div>
        </div>
      </section>

      <section class="card">
        <h2>Estructura del código Rust (${modules.length} archivos)</h2>
        <div class="modules-grid">
          <div>
            <strong style="font-size:12px;color:var(--green);">Motor y backend</strong>
            <ul>${renderList(coreModules)}</ul>
          </div>
          <div>
            <strong style="font-size:12px;color:var(--cyan);">Interfaz egui</strong>
            <ul>${renderList(uiModules)}</ul>
          </div>
        </div>
      </section>
    </div>

    <section class="card">
      <h2>Referencia de diseño del Workspace</h2>
      <p>Distribución objetivo con barra inferior de faders fija a ancho completo (minimizable) y módulos compactos en cuadrícula grandMA3.</p>
      <img class="preview-img" src="/assets/workspacen.jpeg" alt="Referencia visual del Workspace EscenaDMX" />
      <p class="note">No se muestra un binario en ejecución aquí porque la compilación Rust requiere un entorno local con Cargo.</p>
    </section>
  </main>
  <script>
    for (const btn of document.querySelectorAll('.copy-btn')) {
      btn.addEventListener('click', async () => {
        const text = btn.getAttribute('data-copy') || '';
        try {
          await navigator.clipboard.writeText(text);
          const prev = btn.textContent;
          btn.textContent = 'Copiado';
          setTimeout(() => { btn.textContent = prev; }, 1400);
        } catch {
          btn.textContent = 'Error';
        }
      });
    }
  </script>
</body>
</html>`;
}

const server = http.createServer((req, res) => {
  const urlPath = new URL(req.url || '/', `http://localhost:${PORT}`).pathname;

  if (urlPath === '/health') {
    res.writeHead(200, {
      'Content-Type': 'application/json; charset=utf-8',
      'X-Content-Type-Options': 'nosniff',
    });
    res.end(JSON.stringify({ ok: true, mode: 'rust-egui-preview' }));
    return;
  }

  const asset = STATIC_ASSETS.get(urlPath);
  if (asset) {
    fs.readFile(asset.filePath, (err, data) => {
      if (err) {
        res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
        res.end('Not found');
        return;
      }
      res.writeHead(200, {
        'Content-Type': asset.contentType,
        'X-Content-Type-Options': 'nosniff',
        'Cache-Control': 'public, max-age=300',
      });
      res.end(data);
    });
    return;
  }

  if (urlPath === '/' || urlPath === '/index.html') {
    const html = renderHtml();
    res.writeHead(200, {
      'Content-Type': 'text/html; charset=utf-8',
      'X-Content-Type-Options': 'nosniff',
    });
    res.end(html);
    return;
  }

  res.writeHead(404, {
    'Content-Type': 'text/plain; charset=utf-8',
    'X-Content-Type-Options': 'nosniff',
  });
  res.end('Not found');
});

server.listen(PORT, '0.0.0.0', () => {
  console.log(`EscenaDMX preview server listening on http://localhost:${PORT} (Rust + egui workspace)`);
});
