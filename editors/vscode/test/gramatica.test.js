// Comprueba los colores con el mismo motor que usa VS Code.
"use strict";

const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const oniguruma = require("vscode-oniguruma");
const { INITIAL, Registry, parseRawGrammar } = require("vscode-textmate");

const root = path.join(__dirname, "../../..");
const file = path.join(__dirname, "../syntaxes/vampire.tmLanguage.json");

async function grammar() {
    const wasm = fs.readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
    await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
    const registry = new Registry({
        onigLib: Promise.resolve({
            createOnigScanner: (p) => new oniguruma.OnigScanner(p),
            createOnigString: (s) => new oniguruma.OnigString(s),
        }),
        loadGrammar: async () => parseRawGrammar(fs.readFileSync(file, "utf8"), file),
    });
    return registry.loadGrammar("source.vampire");
}
const ready = grammar();

/** Piezas de un código, con su color más específico. */
async function tokens(code) {
    const g = await ready;
    let stack = INITIAL;
    const out = [];
    for (const line of code.split("\n")) {
        const r = g.tokenizeLine(line, stack);
        stack = r.ruleStack;
        for (const t of r.tokens) {
            const text = line.slice(t.startIndex, t.endIndex);
            if (text.trim()) out.push({ text: text.trim(), scopes: t.scopes.join(" ") });
        }
    }
    return out;
}

async function has(code, text, scope) {
    const found = (await tokens(code)).filter((t) => t.text === text);
    assert.ok(found.some((t) => t.scopes.includes(scope)), `${text}: ${JSON.stringify(found)}`);
}

test("cada palabra del lenguaje tiene color", async () => {
    const lexer = fs.readFileSync(path.join(root, "src/lexer.rs"), "utf8");
    const words = (name) =>
        [...new RegExp(`words!\\(\\s*${name}:([^;]*?)\\);`).exec(lexer)[1].matchAll(/"(\w+)"/g)].map((m) => m[1]);
    assert.ok(words("keyword").length > 20);
    for (const w of words("keyword")) {
        const [t] = await tokens(w);
        assert.match(t.scopes, /keyword|storage|constant|variable\.language/, w);
    }
    for (const w of words("reserved")) await has(w, w, "invalid.illegal.reserved");
});

test("los textos y lo que llevan dentro", async () => {
    const code = 'let a = "hola {j.nombre(1)} \\n {"x {2}"}" + b // fin';
    await has(code, "hola", "string.quoted");
    await has(code, "nombre", "meta.embedded.interpolation");
    await has(code, "\\n", "constant.character.escape");
    await has(code, "2", "constant.numeric");
    const all = await tokens(code);
    // Después del texto, el color vuelve a la normalidad.
    assert.ok(!all.find((t) => t.text === "b").scopes.includes("string"));
    assert.ok(all.at(-1).scopes.includes("comment"));
    await has('let a = "http://x"', "http://x", "string.quoted");
});

test("un texto sin cerrar no pinta el resto del archivo", async () => {
    await has('print("hola {1\nlet x = 1', "let", "storage.type");
    const last = (await tokens('print("hola {1\nlet x = 1')).at(-1);
    assert.ok(!last.scopes.includes("string"));
});

test("nombres, tipos y funciones", async () => {
    await has("fn añadir(n: int) -> dict[text, int] {", "añadir", "entity.name.function");
    await has("fn f(n: int) {", "int", "support.type");
    await has("struct Jugador {", "Jugador", "entity.name.type");
    await has("let x: Casilla? = none", "Casilla", "entity.name.type");
    await has("print(x)", "print", "support.function");
    await has("fn f[T: order](x: T)", "T", "entity.name.type");
    await has("let f = (x) => x", "=>", "keyword.operator");
    await has("files.read(x)", "files", "support.function");
    await has("use files, args", "files, args", "entity.name.namespace");
    // Un nombre común no se pinta como tipo solo por parecerse.
    const text = (await tokens("let text = 1"))[1];
    assert.ok(!text.scopes.includes("support.type"), text.scopes);
    const field = (await tokens("a.list"))[2];
    assert.ok(!field.scopes.includes("support.type"), field.scopes);
});

test("los ejemplos no tienen nada marcado como inválido", async () => {
    for (const dir of ["examples", "tests/run"]) {
        for (const f of fs.readdirSync(path.join(root, dir)).filter((f) => f.endsWith(".vamp"))) {
            const all = await tokens(fs.readFileSync(path.join(root, dir, f), "utf8"));
            const bad = all.filter((t) => t.scopes.includes("invalid"));
            assert.deepEqual(bad, [], f);
        }
    }
});

test("una palabra son letras y números, no signos", () => {
    const config = JSON.parse(fs.readFileSync(path.join(__dirname, "../language-configuration.json"), "utf8"));
    const word = new RegExp(config.wordPattern.pattern, `g${config.wordPattern.flags}`);
    // Si `{` contara como palabra, VS Code la sugeriría y Enter no abriría una línea.
    assert.deepEqual("if año_2 > 0 { p }".match(word), ["if", "año_2", "p"]);
});
