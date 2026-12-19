const vscode = require('vscode');

/**
 * Pemeriksa sintaks real-time untuk file Kantan (.tn) dan Kantan Viu (.viu.tn).
 * Menampilkan garis merah (squiggly line) langsung di baris kode yang error.
 */
function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection('kantan');
  context.subscriptions.push(diagnostics);

  const checkDoc = (doc) => {
    if (!doc || (doc.languageId !== 'kantan' && doc.languageId !== 'kantan-viu')) return;
    diagnostics.set(doc.uri, lintKantan(doc));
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

function lintKantan(doc) {
  const text = doc.getText();
  const issues = [];
  const isTemplate = doc.languageId === 'kantan-viu' || doc.fileName.endsWith('.viu.tn');

  const addError = (startOffset, endOffset, message) => {
    const start = doc.positionAt(Math.max(0, startOffset));
    const end = doc.positionAt(Math.max(startOffset + 1, endOffset));
    issues.push(
      new vscode.Diagnostic(new vscode.Range(start, end), message, vscode.DiagnosticSeverity.Error)
    );
  };

  if (isTemplate) {
    const stack = [];
    let i = 0;

    while (i < text.length) {
      if (text.startsWith('{{--', i)) {
        const end = text.indexOf('--}}', i + 4);
        if (end === -1) {
          addError(i, i + 4, "Tag komentar '{{--' tidak ditutup dengan '--}}'.");
          break;
        }
        i = end + 4;
        continue;
      }

      if (text.startsWith('{!!', i)) {
        const end = text.indexOf('!!}', i + 3);
        if (end === -1) {
          addError(i, i + 3, "Tag '{!!' tidak ditutup dengan '!!}'.");
          break;
        }
        i = end + 3;
        continue;
      }

      if (text.startsWith('{{', i)) {
        const end = text.indexOf('}}', i + 2);
        if (end === -1) {
          addError(i, i + 2, "Tag '{{' tidak ditutup dengan '}}'.");
          break;
        }
        i = end + 2;
        continue;
      }

      if (text.startsWith('}}', i)) {
        addError(i, i + 2, "Ditemukan penutup '}}' tanpa pembuka '{{' sebelumnya.");
        i += 2;
        continue;
      }

      if (text.startsWith('!!}', i)) {
        addError(i, i + 3, "Ditemukan penutup '!!}' tanpa pembuka '{!!' sebelumnya.");
        i += 3;
        continue;
      }

      if (text[i] === '@') {
        const m = text.slice(i + 1).match(/^(munlain|salaman|tuntung|kantan|ulang|ambil|lain|mun)(?![a-zA-Z0-9_.])/);
        if (m) {
          const kw = m[1];
          const endKw = i + 1 + kw.length;

          if (kw === 'kantan') {
            const closeIdx = text.indexOf('@tuntung', endKw);
            if (closeIdx === -1) {
              addError(i, endKw, "Blok '@kantan' belum ditutup dengan '@tuntung'.");
              break;
            }
            checkBraces(text.slice(endKw, closeIdx), endKw, addError);
            i = closeIdx + '@tuntung'.length;
            continue;
          }

          if (kw === 'mun' || kw === 'ulang' || kw === 'salaman') {
            if (!/^\s*\(/.test(text.slice(endKw))) {
              addError(i, endKw, `Directive '@${kw}' harus diikuti tanda kurung '(...)'.`);
            }
            stack.push({ kw, start: i, end: endKw });
          } else if (kw === 'ambil') {
            if (!/^\s*\(/.test(text.slice(endKw))) {
              addError(i, endKw, "Directive '@ambil' harus diikuti tanda kurung, contoh: @ambil(\"tampilan/komponen/navbar.viu.tn\").");
            }
          } else if (kw === 'munlain' || kw === 'lain') {
            if (stack.length === 0 || stack[stack.length - 1].kw !== 'mun') {
              addError(i, endKw, `Directive '@${kw}' tidak memiliki pasangan '@mun' sebelumnya.`);
            }
            if (kw === 'munlain' && !/^\s*\(/.test(text.slice(endKw))) {
              addError(i, endKw, "Directive '@munlain' harus diikuti tanda kurung '(...)'.");
            }
          } else if (kw === 'tuntung') {
            if (stack.length === 0) {
              addError(i, endKw, "Directive '@tuntung' berlebih (tidak ada blok pembuka sebelumnya).");
            } else {
              stack.pop();
            }
          }

          i = endKw;
          continue;
        }
      }

      i++;
    }

    for (const unclosed of stack) {
      addError(unclosed.start, unclosed.end, `Blok '@${unclosed.kw}' belum ditutup dengan '@tuntung'.`);
    }
  } else {
    checkBraces(text, 0, addError);
  }

  return issues;
}

function checkBraces(code, baseOffset, addError) {
  const stack = [];
  let inSingle = false;
  let inDouble = false;
  let inLineComment = false;
  let prevBs = false;

  for (let i = 0; i < code.length; i++) {
    const ch = code[i];
    if (inLineComment) {
      if (ch === '\n') inLineComment = false;
      continue;
    }
    if (!inSingle && !inDouble) {
      if (ch === '/' && code[i + 1] === '/') {
        inLineComment = true;
        i++;
        continue;
      }
      if (ch === '#') {
        inLineComment = true;
        continue;
      }
    }
    if (ch === '\'' && !inDouble && !prevBs) {
      inSingle = !inSingle;
    } else if (ch === '"' && !inSingle && !prevBs) {
      inDouble = !inDouble;
    } else if (!inSingle && !inDouble) {
      if (ch === '{') {
        stack.push(baseOffset + i);
      } else if (ch === '}') {
        if (stack.length === 0) {
          addError(baseOffset + i, baseOffset + i + 1, "Tanda '}' berlebih tanpa '{' pembuka sebelumnya.");
        } else {
          stack.pop();
        }
      }
    }
    prevBs = ch === '\\' && !prevBs;
  }

  for (const pos of stack) {
    addError(pos, pos + 1, "Tanda '{' belum ditutup dengan '}'.");
  }
}

function deactivate() {}

module.exports = { activate, deactivate };
