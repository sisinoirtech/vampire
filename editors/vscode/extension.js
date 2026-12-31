// Extensión de Vampire para VS Code. Todo el trabajo lo hace la herramienta
// `vampire`; aquí solo se le pasa el texto y se muestra lo que responde.
"use strict";

const { spawn } = require("node:child_process");
const os = require("node:os");
const path = require("node:path");
const vscode = require("vscode");

const REPO = "https://github.com/sisinoirtech/vampire#instalar";
/** Pausa después de la última tecla antes de revisar, en milisegundos. */
const DELAY = 100;

const isVampire = (doc) => doc.languageId === "vampire" && (doc.uri.scheme === "file" || doc.isUntitled);
const tool = () => vscode.workspace.getConfiguration("vampire").get("path") || "vampire";

// ---- Errores mientras se escribe ----

class Checker {
    constructor() {
        this.shown = vscode.languages.createDiagnosticCollection("vampire");
        this.log = vscode.window.createOutputChannel("Vampire");
        /** Revisiones en espera o en curso, por documento. */
        this.jobs = new Map();
        /** Lo que encontró cada documento abierto, separado por archivo. */
        this.found = new Map();
        this.warned = false;
    }

    /** Revisa `doc` cuando pasen `delay` milisegundos sin cambios. */
    schedule(doc, delay = DELAY) {
        if (!isVampire(doc)) return;
        this.cancel(doc);
        const job = { timer: setTimeout(() => this.check(doc, job), delay), process: null };
        this.jobs.set(doc.uri.toString(), job);
    }

    cancel(doc) {
        const key = doc.uri.toString();
        const job = this.jobs.get(key);
        this.jobs.delete(key);
        if (job) {
            clearTimeout(job.timer);
            job.process?.kill();
        }
    }

    forget(doc) {
        this.cancel(doc);
        const before = this.found.get(doc.uri.toString());
        this.found.delete(doc.uri.toString());
        for (const file of before?.keys() ?? []) this.show(file);
    }

    check(doc, job) {
        const key = doc.uri.toString();
        const text = doc.getText();
        const file = doc.isUntitled ? path.join(os.homedir(), "sin-guardar.vamp") : doc.fileName;
        // No se abre en la carpeta del proyecto: en Windows, un `vampire.exe`
        // que viniera con el código tendría prioridad sobre el instalado.
        const child = spawn(tool(), ["check", "--json", "--stdin", file], {
            cwd: os.homedir(),
            windowsHide: true,
        });
        job.process = child;
        let out = "";
        let err = "";
        child.stdout.setEncoding("utf8").on("data", (s) => (out += s));
        child.stderr.setEncoding("utf8").on("data", (s) => (err += s));
        // Si se cancela, el proceso puede cerrarse antes de recibir el texto.
        child.stdin.on("error", () => {});
        child.stdin.end(text);
        child.on("error", (e) => this.jobs.get(key) === job && this.missing(e));
        child.on("close", (code) => {
            // Mientras tanto pudo empezar otra revisión, más nueva.
            if (this.jobs.get(key) !== job) return;
            this.jobs.delete(key);
            const messages = parse(out);
            if (code !== 0 && messages.length === 0) {
                if (err) this.failed(err);
                return;
            }
            this.store(doc, file, text, messages);
        });
    }

    store(doc, main, text, messages) {
        const key = doc.uri.toString();
        const files = new Map([[key, []]]);
        const lines = text.split("\n");
        for (const m of messages) {
            const own = m.file === main;
            const uri = own ? key : vscode.Uri.file(m.file).toString();
            if (!files.has(uri)) files.set(uri, []);
            files.get(uri).push(diagnostic(m, own ? lines : null));
        }
        const before = this.found.get(key);
        this.found.set(key, files);
        for (const file of new Set([...(before?.keys() ?? []), ...files.keys()])) this.show(file);
    }

    /** Un archivo abierto se revisa solo; de los demás, sirve lo que vio otro. */
    show(file) {
        let list = this.found.get(file)?.get(file);
        if (!list) {
            for (const files of this.found.values()) list ??= files.get(file);
        }
        this.shown.set(vscode.Uri.parse(file), list ?? []);
    }

    async missing(error) {
        this.log.appendLine(String(error));
        if (this.warned) return;
        this.warned = true;
        const install = "Cómo instalarlo";
        const settings = "Indicar dónde está";
        const pick = await vscode.window.showWarningMessage(
            `No se encontró \`${tool()}\`. Sin él hay colores, pero no se revisan ni ejecutan programas.`,
            install,
            settings,
        );
        if (pick === install) vscode.env.openExternal(vscode.Uri.parse(REPO));
        if (pick === settings) vscode.commands.executeCommand("workbench.action.openSettings", "vampire.path");
    }

    failed(text) {
        this.log.appendLine(text);
        if (this.warned) return;
        this.warned = true;
        vscode.window.showWarningMessage(
            "Vampire no pudo revisar el archivo. Puede que tu versión de `vampire` sea antigua; el detalle está en Salida > Vampire.",
        );
    }

    dispose() {
        for (const job of this.jobs.values()) {
            clearTimeout(job.timer);
            job.process?.kill();
        }
        this.jobs.clear();
        this.shown.dispose();
        this.log.dispose();
    }
}

/** Un mensaje por línea; lo que no sea JSON se ignora. */
function parse(out) {
    const messages = [];
    for (const line of out.split("\n")) {
        if (!line.startsWith("{")) continue;
        try {
            messages.push(JSON.parse(line));
        } catch {
            // La salida quedó cortada porque el proceso se cerró.
        }
    }
    return messages;
}

/**
 * Vampire cuenta letras y VS Code cuenta unidades UTF-16: difieren después de
 * un emoji. Sin el texto de la línea se usa la columna tal cual.
 */
function column(lines, line, col) {
    if (!lines) return col - 1;
    return [...(lines[line - 1] ?? "")].slice(0, col - 1).join("").length;
}

function diagnostic(m, lines) {
    const range = new vscode.Range(
        m.line - 1,
        column(lines, m.line, m.column),
        m.end_line - 1,
        column(lines, m.end_line, m.end_column),
    );
    const kind = m.kind === "error" ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning;
    const d = new vscode.Diagnostic(range, m.help ? `${m.message}\nAyuda: ${m.help}` : m.message, kind);
    d.source = "vampire";
    return d;
}

// ---- Sugerencias, tipos y saltos ----

/** Conversa con `vampire lsp`, que contesta las preguntas del editor. */
class Server {
    constructor(log) {
        this.log = log;
        this.process = null;
        this.count = 0;
        this.waiting = new Map();
        /** El texto que el servidor conoce de cada documento. */
        this.known = new Map();
        this.data = Buffer.alloc(0);
        this.failures = 0;
    }

    start() {
        if (this.process || this.failures > 3) return this.process !== null;
        const child = spawn(tool(), ["lsp"], { cwd: os.homedir(), windowsHide: true });
        this.process = child;
        const end = () => {
            if (this.process !== child) return;
            this.process = null;
            this.failures++;
            this.known.clear();
            this.data = Buffer.alloc(0);
            for (const done of this.waiting.values()) done(null);
            this.waiting.clear();
        };
        child.on("error", end);
        child.on("close", end);
        child.stdin.on("error", () => {});
        child.stderr.on("data", (d) => this.log?.append(String(d)));
        child.stdout.on("data", (d) => this.read(d));
        this.send("initialize", { initializationOptions: { diagnostics: false } }, () => {});
        return true;
    }

    /** Los mensajes vienen con su largo adelante, y pueden llegar en pedazos. */
    read(chunk) {
        this.data = Buffer.concat([this.data, chunk]);
        for (;;) {
            const head = this.data.indexOf("\r\n\r\n");
            if (head < 0) return;
            const size = Number(/content-length: *(\d+)/i.exec(this.data.toString("latin1", 0, head))?.[1] ?? 0);
            const start = head + 4;
            if (this.data.length < start + size) return;
            const message = JSON.parse(this.data.toString("utf8", start, start + size));
            this.data = this.data.subarray(start + size);
            this.failures = 0;
            this.waiting.get(message.id)?.(message.result ?? null);
            this.waiting.delete(message.id);
        }
    }

    send(method, params, done) {
        const message = { jsonrpc: "2.0", method, params };
        if (done) {
            message.id = ++this.count;
            this.waiting.set(message.id, done);
        }
        const body = Buffer.from(JSON.stringify(message));
        this.process.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
        this.process.stdin.write(body);
    }

    /** Pregunta algo de un documento, con su texto al día. */
    ask(method, doc, extra) {
        if (!this.start()) return Promise.resolve(null);
        const uri = (doc.isUntitled ? vscode.Uri.file(path.join(os.homedir(), "sin-guardar.vamp")) : doc.uri).toString();
        const text = doc.getText();
        if (this.known.get(uri) !== text) {
            this.known.set(uri, text);
            this.send("textDocument/didOpen", { textDocument: { uri, languageId: "vampire", version: 1, text } });
        }
        return new Promise((done) => this.send(method, { textDocument: { uri }, ...extra }, done));
    }

    at(method, doc, p) {
        return this.ask(method, doc, { position: { line: p.line, character: p.character } });
    }

    dispose() {
        const child = this.process;
        this.process = null;
        child?.kill();
    }
}

const range = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);

/** Lo que VS Code pide, contestado por `server`. */
function providers(server) {
    const all = [
        vscode.languages.registerCompletionItemProvider(
            "vampire",
            {
                async provideCompletionItems(doc, p) {
                    const found = (await server.at("textDocument/completion", doc, p)) ?? [];
                    return found.map((i) => {
                        // VS Code numera las clases desde 0; el protocolo, desde 1.
                        const item = new vscode.CompletionItem(i.label, i.kind - 1);
                        item.detail = i.detail;
                        item.documentation = i.documentation;
                        item.sortText = i.sortText;
                        return item;
                    });
                },
            },
            ".",
        ),
        vscode.languages.registerHoverProvider("vampire", {
            async provideHover(doc, p) {
                const h = await server.at("textDocument/hover", doc, p);
                return h && new vscode.Hover(new vscode.MarkdownString(h.contents.value));
            },
        }),
        vscode.languages.registerDefinitionProvider("vampire", {
            async provideDefinition(doc, p) {
                const d = await server.at("textDocument/definition", doc, p);
                return d && new vscode.Location(vscode.Uri.parse(d.uri), range(d.range));
            },
        }),
        vscode.languages.registerSignatureHelpProvider(
            "vampire",
            {
                async provideSignatureHelp(doc, p) {
                    const h = await server.at("textDocument/signatureHelp", doc, p);
                    if (!h) return null;
                    const help = new vscode.SignatureHelp();
                    help.signatures = h.signatures.map((s) => {
                        const one = new vscode.SignatureInformation(s.label, s.documentation);
                        one.parameters = s.parameters.map((q) => new vscode.ParameterInformation(q.label));
                        return one;
                    });
                    help.activeSignature = 0;
                    help.activeParameter = h.activeParameter;
                    return help;
                },
            },
            "(",
            ",",
        ),
        vscode.languages.registerDocumentFormattingEditProvider("vampire", {
            async provideDocumentFormattingEdits(doc) {
                const edits = (await server.ask("textDocument/formatting", doc, {})) ?? [];
                return edits.map((e) => vscode.TextEdit.replace(range(e.range), e.newText));
            },
        }),
    ];
    return all;
}

// ---- Ejecutar ----

async function execute(command, title, uri) {
    const doc = uri
        ? await vscode.workspace.openTextDocument(uri)
        : vscode.window.activeTextEditor?.document;
    if (!doc || !isVampire(doc)) {
        vscode.window.showInformationMessage("Abre un archivo .vamp para usar este comando.");
        return;
    }
    if (doc.isUntitled || !(await doc.save())) {
        if (doc.isUntitled) vscode.window.showInformationMessage("Guarda el archivo antes de ejecutarlo.");
        return;
    }
    const folder = vscode.workspace.getWorkspaceFolder(doc.uri) ?? vscode.TaskScope.Global;
    const run = new vscode.ProcessExecution(tool(), [command, doc.fileName], { cwd: path.dirname(doc.fileName) });
    const name = `${title} ${path.basename(doc.fileName)}`;
    const task = new vscode.Task({ type: "vampire", command }, folder, name, "Vampire", run);
    // Con el foco en la terminal se puede responder a `input()`.
    task.presentationOptions = { clear: true, focus: command === "run", showReuseMessage: false };
    await vscode.tasks.executeTask(task);
}

// ---- Depurar ----

/** `vampire debug --dap` habla el idioma de los depuradores de VS Code. */
const debugAdapter = {
    createDebugAdapterDescriptor: () => new vscode.DebugAdapterExecutable(tool(), ["debug", "--dap"], { cwd: os.homedir() }),
};
const debugSettings = {
    /** Sin configuración, depura el archivo abierto. */
    resolveDebugConfiguration(_folder, config) {
        if (config.program) return config;
        const doc = vscode.window.activeTextEditor?.document;
        if (!doc || !isVampire(doc)) return undefined;
        return { type: "vampire", request: "launch", name: "Depurar", program: doc.fileName, args: [] };
    },
};
async function debug(uri) {
    const doc = uri ? await vscode.workspace.openTextDocument(uri) : vscode.window.activeTextEditor?.document;
    if (!doc || !isVampire(doc) || doc.isUntitled || !(await doc.save())) return;
    const config = { type: "vampire", request: "launch", name: "Depurar", program: doc.fileName, args: [] };
    await vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(doc.uri), config);
}

// ---- Botones y esquema ----

const LENSES = /^\s*(?:(molly)\s*\{|test\s*")/;

const lenses = {
    provideCodeLenses(doc) {
        const out = [];
        for (let i = 0; i < doc.lineCount; i++) {
            const m = LENSES.exec(doc.lineAt(i).text);
            if (!m) continue;
            const [title, command] = m[1] ? ["▶ Ejecutar", "vampire.run"] : ["▶ Correr pruebas", "vampire.test"];
            const range = doc.lineAt(i).range;
            out.push(new vscode.CodeLens(range, { title, command, arguments: [doc.uri] }));
        }
        return out;
    },
};

const NAME = "[\\p{L}_][\\p{L}\\p{N}_]*";
const SYMBOL = new RegExp(`^(\\s*)(?:pub\\s+)?(?:(fn|struct|enum)\\s+(${NAME})|(molly)(?=\\s*\\{)|(test)\\s*"([^"]*)")`, "u");

const symbols = {
    provideDocumentSymbols(doc) {
        const kinds = {
            fn: vscode.SymbolKind.Function,
            struct: vscode.SymbolKind.Struct,
            enum: vscode.SymbolKind.Enum,
            molly: vscode.SymbolKind.Event,
            test: vscode.SymbolKind.Method,
        };
        const out = [];
        let parent = null;
        for (let i = 0; i < doc.lineCount; i++) {
            const line = doc.lineAt(i);
            const m = SYMBOL.exec(line.text);
            if (!m) continue;
            const kind = m[2] ?? m[4] ?? m[5];
            const name = m[3] ?? m[4] ?? m[6];
            const inside = m[1].length > 0 && parent;
            const range = new vscode.Range(i, 0, blockEnd(doc, i, m[1]), 0);
            const s = new vscode.DocumentSymbol(name || "test", kind === "test" ? "prueba" : "", kinds[kind], range, line.range);
            // El rango elegido tiene que quedar dentro del completo.
            s.range = range.union(line.range);
            if (inside) {
                s.kind = vscode.SymbolKind.Method;
                parent.children.push(s);
            } else {
                out.push(s);
                parent = kind === "struct" ? s : null;
            }
        }
        return out;
    },
};

/** Línea que sigue a la llave de cierre, según la sangría. */
function blockEnd(doc, start, indent) {
    const first = doc.lineAt(start).text.replace(/\/\/.*$/, "").trimEnd();
    if (!first.endsWith("{")) return start;
    for (let i = start + 1; i < doc.lineCount; i++) {
        if (doc.lineAt(i).text.startsWith(`${indent}}`)) return i + 1 < doc.lineCount ? i + 1 : i;
    }
    return start;
}

// ---- Inicio ----

function activate(context) {
    const checker = new Checker();
    const server = new Server(checker.log);
    const all = (delay) => vscode.workspace.textDocuments.forEach((d) => checker.schedule(d, delay));
    context.subscriptions.push(
        checker,
        server,
        ...providers(server),
        vscode.workspace.onDidOpenTextDocument((d) => checker.schedule(d, 0)),
        vscode.workspace.onDidChangeTextDocument((e) => e.contentChanges.length && checker.schedule(e.document)),
        // Al guardar un archivo cambian los que lo importan.
        vscode.workspace.onDidSaveTextDocument((d) => isVampire(d) && all(0)),
        vscode.workspace.onDidCloseTextDocument((d) => checker.forget(d)),
        vscode.workspace.onDidChangeConfiguration((e) => {
            if (!e.affectsConfiguration("vampire")) return;
            checker.warned = false;
            // Puede haber cambiado dónde está la herramienta.
            server.dispose();
            server.failures = 0;
            server.known.clear();
            all(0);
        }),
        vscode.languages.registerCodeLensProvider("vampire", lenses),
        vscode.languages.registerDocumentSymbolProvider("vampire", symbols),
    );
    const commands = [
        ["run", "Ejecutar"],
        ["test", "Probar"],
        ["build", "Crear"],
    ];
    for (const [command, title] of commands) {
        const action = (uri) => execute(command, title, uri instanceof vscode.Uri ? uri : undefined);
        context.subscriptions.push(vscode.commands.registerCommand(`vampire.${command}`, action));
    }
    context.subscriptions.push(
        vscode.commands.registerCommand("vampire.debug", (uri) => debug(uri instanceof vscode.Uri ? uri : undefined)),
        vscode.debug.registerDebugAdapterDescriptorFactory("vampire", debugAdapter),
        vscode.debug.registerDebugConfigurationProvider("vampire", debugSettings),
    );
    all(0);
}

module.exports = { activate, column, parse };
