const vscode = require('vscode');

/**
 * Pemeriksa sintaks real-time untuk file Waja (.wj).
 * Menampilkan garis merah (squiggly line) langsung di baris kode yang error.
 */
function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection('waja');
  context.subscriptions.push(diagnostics);

  const checkDoc = (doc) => {
    if (!doc || doc.languageId !== 'waja') return;
    diagnostics.set(doc.uri, lintWaja(doc));
  };

  if (vscode.window.activeTextEditor) {
    checkDoc(vscode.window.activeTextEditor.document);
  }

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument(checkDoc),
    vscode.workspace.onDidChangeTextDocument((e) => checkDoc(e.document)),
    vscode.workspace.onDidSaveTextDocument(checkDoc),
    vscode.workspace.onDidCloseTextDocument((doc) => diagnostics.delete(doc.uri))
  );
}

function lintWaja(doc) {
  const text = doc.getText();
  const issues = [];
  const isTemplate = /\{[%#{]|<[a-zA-Z!]/.test(text);

  const addError = (startOffset, endOffset, message) => {
    const start = doc.positionAt(Math.max(0, startOffset));
    const end = doc.positionAt(Math.max(startOffset + 1, endOffset));
    issues.push(new vscode.Diagnostic(new vscode.Range(start, end), message, vscode.DiagnosticSeverity.Error));
  };

  const wajaSegments = [];

  if (isTemplate) {
    let i = 0;
    while (i < text.length) {
      // Tag komentar {# ... #}
      if (text.startsWith('{#', i)) {
        const end = text.indexOf('#}', i + 2);
        if (end === -1) {
          addError(i, i + 2, "Tag komentar '{#' tidak ditutup dengan '#}'.");
          break;
        }
        i = end + 2;
        continue;
      }

      // Tag raw {{{ ... }}}
      if (text.startsWith('{{{', i)) {
        const end = text.indexOf('}}}', i + 3);
        if (end === -1) {
          addError(i, i + 3, "Tag '{{{' tidak ditutup dengan '}}}'.");
          break;
        }
        i = end + 3;
        continue;
      }

      // Tag ekspresi {{ ... }}
      if (text.startsWith('{{', i)) {
        const end = text.indexOf('}}', i + 2);
        if (end === -1) {
          addError(i, i + 2, "Tag '{{' tidak ditutup dengan '}}'.");
          break;
        }
        i = end + 2;
        continue;
      }

      // Tag logika {% ... %}
      if (text.startsWith('{%', i)) {
        const end = text.indexOf('%}', i + 2);
        if (end === -1) {
          addError(i, i + 2, "Tag '{%' tidak ditutup dengan '%}'.");
          break;
        }
        wajaSegments.push({ code: text.slice(i + 2, end), offset: i + 2 });
        i = end + 2;
        continue;
      }

      // Deteksi penutup '%}' tanpa pembuka '{%'
      if (text.startsWith('%}', i)) {
        const lineStart = text.lastIndexOf('\n', i) + 1;
        addError(lineStart, i + 2, "Ditemukan penutup '%}' tanpa pembuka '{%' sebelumnya. Lupa menulis '{%'?");
        i += 2;
        continue;
      }

      // Deteksi penutup '}}' tanpa pembuka '{{'
      if (text.startsWith('}}', i)) {
        const lineStart = text.lastIndexOf('\n', i) + 1;
        addError(lineStart, i + 2, "Ditemukan penutup '}}' tanpa pembuka '{{' sebelumnya. Lupa menulis '{{'?");
        i += 2;
        continue;
      }

      i++;
    }
  } else {
    wajaSegments.push({ code: text, offset: 0 });
  }

  // Periksa struktur blok Waja (mun / ulang / salaman / gawi ... tuntung)
  const blockStack = [];

  for (const seg of wajaSegments) {
    const lines = seg.code.split('\n');
    let relOffset = 0;

    for (const rawLine of lines) {
      const noComment = rawLine.replace(/#.*$/, '');
      const trimmed = noComment.trim();
      const leading = rawLine.length - rawLine.trimStart().length;
      const absStart = seg.offset + relOffset + leading;
      const absEnd = absStart + Math.max(1, trimmed.length);

      if (trimmed.length > 0) {
        if (/^(mun|ulang|salaman|gawi)\b/.test(trimmed)) {
          const kw = trimmed.match(/^(mun|ulang|salaman|gawi)\b/)[1];
          if (!trimmed.endsWith(':')) {
            addError(absStart, absEnd, `Baris '${kw}' harus diakhiri dengan tanda titik dua ':'.`);
          }
          blockStack.push({ kw, start: absStart, end: absEnd });
        } else if (/^munlain\b/.test(trimmed)) {
          if (blockStack.length === 0 || blockStack[blockStack.length - 1].kw !== 'mun') {
            addError(absStart, absEnd, "Kata kunci 'munlain' tidak memiliki pasangan 'mun' sebelumnya.");
          }
          if (!trimmed.endsWith(':')) {
            addError(absStart, absEnd, "Baris 'munlain' harus diakhiri dengan tanda titik dua ':'.");
          }
        } else if (/^lain\b/.test(trimmed)) {
          if (blockStack.length === 0 || blockStack[blockStack.length - 1].kw !== 'mun') {
            addError(absStart, absEnd, "Kata kunci 'lain' tidak memiliki pasangan 'mun' sebelumnya.");
          }
          if (!trimmed.endsWith(':')) {
            addError(absStart, absEnd, "Kata kunci 'lain' harus diikuti tanda titik dua ':' (tulis 'lain:').");
          }
        } else if (/^tuntung\b/.test(trimmed)) {
          if (blockStack.length === 0) {
            addError(absStart, absEnd, "Kata kunci 'tuntung' berlebih (tidak ada blok pembuka sebelumnya).");
          } else {
            blockStack.pop();
          }
        }
      }

      relOffset += rawLine.length + 1;
    }
  }

  for (const unclosed of blockStack) {
    addError(unclosed.start, unclosed.end, `Blok '${unclosed.kw}' belum ditutup dengan 'tuntung'.`);
  }

  return issues;
}

function deactivate() {}

module.exports = { activate, deactivate };
