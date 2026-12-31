// Prueba la extensión con la herramienta `vampire` real y un VS Code simulado.
// Usa la de `target/`, así que antes hay que correr `cargo build`.
"use strict";

const assert = require("node:assert");
const fs = require("node:fs");
const Module = require("node:module");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");

const root = path.join(__dirname, "../../..");
const exe = path.join(root, "target/debug", process.platform === "win32" ? "vampire.exe" : "vampire");

const shown = new Map();
const events = {};
const warnings = [];
const providers = {};
const tasks = [];
const docs = [];
let tool = exe;

class Uri {
    constructor(scheme, p) {
        Object.assign(this, { scheme, path: p, fsPath: p });
    }
    toString() {
        return `${this.scheme}://${this.path}`;
    }
    static file(p) {
        return new Uri("file", p);
    }
    static parse(s) {
        return new Uri(...s.split("://"));
    }
}
class Range {
    constructor(a, b, c, d) {
        this.start = { line: a, character: b };
        this.end = { line: c, character: d };
    }
    union(o) {
        const end = [this.end, o.end].sort((a, b) => b.line - a.line || b.character - a.character)[0];
        return new Range(this.start.line, 0, end.line, end.character);
    }
}
const disposable = { dispose() {} };
const on = (name) => (f) => ((events[name] = f), disposable);
const vscode = {
    Uri,
    Range,
    Diagnostic: class {
        constructor(range, message, severity) {
            Object.assign(this, { range, message, severity });
        }
    },
    DiagnosticSeverity: { Error: 0, Warning: 1 },
    SymbolKind: { Function: "fn", Struct: "struct", Enum: "enum", Event: "molly", Method: "method" },
    CodeLens: class {
        constructor(range, command) {
            Object.assign(this, { range, command });
        }
    },
    DocumentSymbol: class {
        constructor(name, detail, kind, range) {
            Object.assign(this, { name, kind, range, children: [] });
        }
    },
    ProcessExecution: class {
        constructor(process, args, options) {
            Object.assign(this, { process, args, options });
        }
    },
    Task: class {
        constructor(definition, scope, name, source, execution) {
            Object.assign(this, { definition, name, execution });
        }
    },
    TaskScope: { Global: 1 },
    CompletionItem: class {
        constructor(label, kind) {
            Object.assign(this, { label, kind });
        }
    },
    Hover: class {
        constructor(contents) {
            this.contents = contents;
        }
    },
    MarkdownString: class {
        constructor(value) {
            this.value = value;
        }
    },
    Location: class {
        constructor(uri, range) {
            Object.assign(this, { uri, range });
        }
    },
    SignatureHelp: class {},
    SignatureInformation: class {
        constructor(label) {
            this.label = label;
        }
    },
    ParameterInformation: class {
        constructor(label) {
            this.label = label;
        }
    },
    TextEdit: { replace: (range, text) => ({ range, text }) },
    languages: {
        createDiagnosticCollection: () => ({ set: (u, l) => shown.set(u.toString(), l), dispose() {} }),
        registerCodeLensProvider: (_, p) => ((providers.lenses = p), disposable),
        registerDocumentSymbolProvider: (_, p) => ((providers.symbols = p), disposable),
        registerCompletionItemProvider: (_, p) => ((providers.complete = p), disposable),
        registerHoverProvider: (_, p) => ((providers.hover = p), disposable),
        registerDefinitionProvider: (_, p) => ((providers.definition = p), disposable),
        registerSignatureHelpProvider: (_, p) => ((providers.signature = p), disposable),
        registerDocumentFormattingEditProvider: (_, p) => ((providers.format = p), disposable),
    },
    window: {
        createOutputChannel: () => ({ appendLine() {}, dispose() {} }),
        showWarningMessage: async (m) => void warnings.push(m),
        showInformationMessage: async (m) => void warnings.push(m),
    },
    workspace: {
        textDocuments: docs,
        getConfiguration: () => ({ get: () => tool }),
        getWorkspaceFolder: () => undefined,
        openTextDocument: async (u) => docs.find((d) => d.uri.toString() === u.toString()),
        onDidOpenTextDocument: on("open"),
        onDidChangeTextDocument: on("change"),
        onDidSaveTextDocument: on("save"),
        onDidCloseTextDocument: on("close"),
        onDidChangeConfiguration: on("config"),
    },
    DebugAdapterExecutable: class {
        constructor(command, args) {
            Object.assign(this, { command, args });
        }
    },
    debug: {
        startDebugging: async (_, c) => void (events.debugged = c),
        registerDebugAdapterDescriptorFactory: (_, f) => ((providers.adapter = f), disposable),
        registerDebugConfigurationProvider: (_, p) => ((providers.settings = p), disposable),
    },
    tasks: { executeTask: async (t) => void tasks.push(t) },
    commands: { registerCommand: (n, f) => ((events[n] = f), disposable) },
};
const load = Module._load;
Module._load = (name, ...rest) => (name === "vscode" ? vscode : load(name, ...rest));

const extension = require("../extension.js");
const context = { subscriptions: [] };
extension.activate(context);

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "vampire-ext-"));
test.after(() => {
    context.subscriptions.forEach((s) => s.dispose());
    fs.rmSync(dir, { recursive: true });
});

function open(name, code) {
    const file = path.join(dir, name);
    fs.writeFileSync(file, code);
    const doc = {
        code,
        fileName: file,
        uri: Uri.file(file),
        languageId: "vampire",
        isUntitled: false,
        getText: () => doc.code,
        save: async () => true,
        get lineCount() {
            return doc.code.split("\n").length;
        },
        lineAt: (i) => {
            const text = doc.code.split("\n")[i];
            return { text, range: new Range(i, 0, i, text.length) };
        },
    };
    docs.push(doc);
    events.open(doc);
    return doc;
}
function edit(doc, code) {
    doc.code = code;
    events.change({ document: doc, contentChanges: [1] });
}
/** Espera a que lo mostrado para `file` cumpla la condición. */
async function until(file, ok) {
    const key = Uri.file(file).toString();
    for (let i = 0; i < 200; i++) {
        if (shown.has(key) && ok(shown.get(key))) return shown.get(key);
        await new Promise((r) => setTimeout(r, 10));
    }
    assert.fail(`no llegó lo esperado: ${JSON.stringify(shown.get(key))}`);
}

test("muestra y borra errores sin guardar", async () => {
    const doc = open("a.vamp", 'molly {\n    print("🦇🦇", x)\n}\n');
    const [d] = await until(doc.fileName, (l) => l.some((d) => d.message.includes("`x`")))
        .then((l) => l.filter((d) => d.message.includes("`x`")));
    // El emoji ocupa dos lugares en VS Code y uno en Vampire.
    assert.deepEqual([d.range.start, d.range.end], [{ line: 1, character: 18 }, { line: 1, character: 19 }]);
    edit(doc, "molly {\n    print(1)\n}\n");
    await until(doc.fileName, (l) => l.length === 0);
    edit(doc, "molly {\n    let n = 1\n    n = 2\n}\n");
    const [e] = await until(doc.fileName, (l) => l.length === 1);
    assert.match(e.message, /no puede cambiar\nAyuda: .*`var n`/);
});

test("sugiere, muestra tipos, salta y ordena", async () => {
    const code = "// Un gato.\nstruct Gato {\n    vidas: int = 7\n    // Hace miau.\n    fn miau(self, veces: int) -> text { return \"ñ\" }\n}\nmolly {\n    let g = Gato()\n    g.\n}\n";
    const doc = open("sugiere.vamp", code);
    const items = await providers.complete.provideCompletionItems(doc, { line: 8, character: 6 });
    assert.deepEqual(items.map((i) => i.label).sort(), ["miau", "vidas"]);
    assert.equal(items.find((i) => i.label === "miau").documentation, "Hace miau.");

    doc.code = code.replace("g.\n", "print( g.miau(2) )\n");
    const hover = await providers.hover.provideHover(doc, { line: 8, character: 15 });
    assert.match(hover.contents.value, /fn miau\(veces: int\) -> text[^]*Hace miau\./);
    const jump = await providers.definition.provideDefinition(doc, { line: 8, character: 15 });
    assert.deepEqual([jump.uri.fsPath, jump.range.start], [doc.fileName, { line: 4, character: 7 }]);
    const help = await providers.signature.provideSignatureHelp(doc, { line: 8, character: 18 });
    assert.deepEqual(help.signatures[0].parameters.map((p) => p.label), ["veces: int"]);
    const [edit] = await providers.format.provideDocumentFormattingEdits(doc);
    assert.ok(edit.text.includes("    print(g.miau(2))\n"));
});

test("depura el archivo abierto", async () => {
    const doc = open("depura.vamp", "molly { }\n");
    await events["vampire.debug"](doc.uri);
    assert.equal(events.debugged.program, doc.fileName);
    const adapter = providers.adapter.createDebugAdapterDescriptor();
    assert.deepEqual([adapter.command, adapter.args], [tool, ["debug", "--dap"]]);
    assert.equal(providers.settings.resolveDebugConfiguration(null, { program: "x" }).program, "x");
});

test("escribir rápido deja solo el último resultado", async () => {
    const doc = open("b.vamp", "molly { }\n");
    for (let i = 0; i < 30; i++) {
        edit(doc, `molly { print(x${i}) }\n`);
        if (i % 7 === 0) await new Promise((r) => setTimeout(r, 105));
    }
    await until(doc.fileName, (l) => l[0]?.message.includes("`x29`"));
    await new Promise((r) => setTimeout(r, 150));
    assert.match(shown.get(doc.uri.toString())[0].message, /`x29`/);
});

test("los errores de un archivo importado van en ese archivo, sin repetirse", async () => {
    const lib = path.join(dir, "lib.vamp");
    fs.writeFileSync(lib, "pub fn f() -> int { return nada }\n");
    const doc = open("c.vamp", "---\nimport lib\n---\nmolly { print(lib.f()) }\n");
    await until(lib, (l) => l.length === 1);
    assert.deepEqual(shown.get(doc.uri.toString()), []);
    const other = open("lib.vamp", "pub fn f() -> int { return nada }\n");
    await until(lib, (l) => l.length === 1);
    edit(other, "pub fn f() -> int { return 1 }\n");
    await until(lib, (l) => l.length === 0);
});

test("ejecuta el archivo del botón", async () => {
    const doc = docs[0];
    doc.code = 'molly {\n}\ntest "a" {\n}\n// molly {\n';
    const lenses = providers.lenses.provideCodeLenses(doc);
    assert.deepEqual(lenses.map((l) => l.command.command), ["vampire.run", "vampire.test"]);
    await events["vampire.run"](doc.uri);
    const { process: program, args, options } = tasks.at(-1).execution;
    assert.deepEqual([program, args, options.cwd], [exe, ["run", doc.fileName], dir]);
});

test("arma el esquema del archivo", () => {
    const doc = docs[0];
    doc.code = 'struct A {\n    x: int\n    fn f(self) -> int {\n        return 1\n    }\n}\n\npub fn año() { }\ntest "suma" {\n}\nmolly {\n}';
    const tree = providers.symbols.provideDocumentSymbols(doc).map((s) => [s.name, s.children.map((c) => c.name)]);
    assert.deepEqual(tree, [["A", ["f"]], ["año", []], ["suma", []], ["molly", []]]);
});

test("avisa una sola vez si falta la herramienta", async () => {
    tool = "vampire-que-no-existe";
    const before = warnings.length;
    events.config({ affectsConfiguration: () => true });
    for (let i = 0; i < 100 && warnings.length === before; i++) await new Promise((r) => setTimeout(r, 10));
    await new Promise((r) => setTimeout(r, 100));
    assert.equal(warnings.length, before + 1);
    assert.match(warnings.at(-1), /No se encontró/);
});
