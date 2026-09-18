// Tokenizes Crust code with the injection grammars, using VS Code's own Rust
// grammar as the host when it can be found (else a minimal stand-in).
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const vsctm = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');

const root = path.join(__dirname, '..');

function findVsCodeRustGrammar() {
  const bases = [
    process.env.VSCODE_APP_ROOT,
    path.join(os.homedir(), 'AppData', 'Local', 'Programs', 'Microsoft VS Code'),
    'C:\\Program Files\\Microsoft VS Code',
    '/usr/share/code',
    '/Applications/Visual Studio Code.app/Contents',
  ].filter(Boolean);
  for (const base of bases) {
    const candidates = [path.join(base, 'resources', 'app')];
    try {
      // Newer Windows installs keep the app in a versioned folder.
      for (const entry of fs.readdirSync(base)) {
        candidates.push(path.join(base, entry, 'resources', 'app'));
      }
    } catch {
      // not installed here
    }
    for (const app of candidates) {
      const file = path.join(app, 'extensions', 'rust', 'syntaxes', 'rust.tmLanguage.json');
      if (fs.existsSync(file)) {
        return file;
      }
    }
  }
  return undefined;
}

const MINIMAL_RUST = {
  scopeName: 'source.rust',
  patterns: [
    { name: 'comment.line.double-slash.rust', match: '//.*$' },
    { name: 'string.quoted.double.rust', begin: '"', end: '"' },
    { name: 'keyword.other.rust', match: '\\b(fn|impl|for|struct|let)\\b' },
    { begin: '\\{', end: '\\}', patterns: [{ include: '$self' }] },
  ],
};

const rustGrammarFile = findVsCodeRustGrammar();

async function loadRegistry() {
  const wasm = fs.readFileSync(path.join(root, 'node_modules', 'vscode-oniguruma', 'release', 'onig.wasm')).buffer;
  await oniguruma.loadWASM(wasm);
  const onigLib = Promise.resolve({
    createOnigScanner: (sources) => new oniguruma.OnigScanner(sources),
    createOnigString: (s) => new oniguruma.OnigString(s),
  });
  const files = {
    'source.rust.crust-flutter': path.join(root, 'syntaxes', 'crust-flutter.injection.tmLanguage.json'),
    'source.rust.crust-swift': path.join(root, 'syntaxes', 'crust-swift.injection.tmLanguage.json'),
  };
  return new vsctm.Registry({
    onigLib,
    loadGrammar: async (scope) => {
      if (scope === 'source.rust') {
        return rustGrammarFile
          ? vsctm.parseRawGrammar(fs.readFileSync(rustGrammarFile, 'utf8'), rustGrammarFile)
          : vsctm.parseRawGrammar(JSON.stringify(MINIMAL_RUST), 'rust.json');
      }
      if (files[scope]) {
        return vsctm.parseRawGrammar(fs.readFileSync(files[scope], 'utf8'), files[scope]);
      }
      return null;
    },
    getInjections: (scope) => (scope === 'source.rust' ? Object.keys(files) : undefined),
  });
}

/** Returns [text, scopes][] for every token of `code`. */
async function tokenize(code) {
  const registry = await loadRegistry();
  const grammar = await registry.loadGrammar('source.rust');
  let stack = vsctm.INITIAL;
  const tokens = [];
  for (const line of code.split('\n')) {
    const r = grammar.tokenizeLine(line, stack);
    for (const t of r.tokens) {
      tokens.push([line.substring(t.startIndex, t.endIndex), t.scopes]);
    }
    stack = r.ruleStack;
  }
  return tokens;
}

function scopesOf(tokens, text, nth = 0) {
  const found = tokens.filter(([t]) => t.trim() === text);
  assert.ok(found.length > nth, `token "${text}" not found in ${JSON.stringify(tokens.map(([t]) => t))}`);
  return found[nth][1];
}

function hasScope(tokens, text, scope, nth = 0) {
  const scopes = scopesOf(tokens, text, nth);
  assert.ok(scopes.some((s) => s.startsWith(scope)), `"${text}" has ${scopes.join(' ')}, expected ${scope}`);
}

test(`flutter! widget code (host grammar: ${rustGrammarFile ? 'VS Code rust' : 'minimal'})`, async () => {
  const code = [
    'fn build(&self, context: &mut BuildContext) -> Widget {',
    '    flutter! {',
    '        Scaffold(',
    '            appBar: AppBar(title: const Text("Hi ${self.count} $name")),',
    '            body: Column(',
    '                mainAxisAlignment: MainAxisAlignment.center,',
    '                children: <Widget>[',
    '                    // a comment',
    '                    Image.asset("assets/logo.png", width: 96),',
    '                    Container(color: Colors.blue, padding: EdgeInsets::all(8.0)),',
    '                ],',
    '            ),',
    '            floatingActionButton: FloatingActionButton(onPressed: () { setState(() { self.count++; }); }),',
    '        )',
    '    }',
    '}',
    'fn after() { let x = Foo { a: 1 }; }',
  ].join('\n');
  const tokens = await tokenize(code);
  hasScope(tokens, 'flutter', 'entity.name.function.macro');
  hasScope(tokens, 'Scaffold', 'entity.name.type.class.widget.crust');
  hasScope(tokens, 'appBar', 'variable.parameter.named-argument.crust');
  hasScope(tokens, 'mainAxisAlignment', 'variable.parameter.named-argument.crust');
  hasScope(tokens, 'MainAxisAlignment', 'entity.name.type.crust');
  hasScope(tokens, 'center', 'variable.other.enummember.crust');
  hasScope(tokens, 'Widget', 'entity.name.type.crust', 1);
  hasScope(tokens, 'const', 'keyword.control.crust');
  hasScope(tokens, 'self', 'variable.language.self.crust', 1);
  hasScope(tokens, '${', 'punctuation.definition.template-expression.begin.crust');
  hasScope(tokens, 'name', 'variable.other.readwrite.crust');
  hasScope(tokens, '// a comment', 'comment.line');
  hasScope(tokens, '96', 'constant.numeric');
  hasScope(tokens, 'setState', 'entity.name.function.crust');
  hasScope(tokens, 'Container', 'entity.name.type.class.widget.crust');
  // Code after the macro is no longer inside the embedded scope.
  const after = scopesOf(tokens, 'after');
  assert.ok(!after.some((s) => s.includes('crust-flutter')), `leaked: ${after.join(' ')}`);
  // Strings keep their string scope (so themes color them).
  hasScope(tokens, 'assets/logo.png', 'string.quoted.double');
});

test('swift! view code', async () => {
  const code = [
    'fn build(&self) -> Widget {',
    '    swift! {',
    '        NavigationStack {',
    '            VStack(spacing: 12) {',
    '                TextField("Your name", text: $self.name)',
    '                Text("Hello, {self.name}!").font(.title)',
    '                ForEach(self.items) { item in',
    '                    Text(item).foregroundColor(.orange)',
    '                }',
    '            }',
    '            .padding()',
    '            .navigationTitle("Settings")',
    '        }',
    '    }',
    '}',
  ].join('\n');
  const tokens = await tokenize(code);
  hasScope(tokens, 'swift', 'entity.name.function.macro');
  hasScope(tokens, 'NavigationStack', 'entity.name.type.class.widget.crust');
  hasScope(tokens, 'VStack', 'entity.name.type.class.widget.crust');
  hasScope(tokens, 'spacing', 'variable.parameter.named-argument.crust');
  hasScope(tokens, '$', 'keyword.operator.binding.crust');
  hasScope(tokens, 'title', 'variable.other.enummember.crust');
  hasScope(tokens, 'orange', 'variable.other.enummember.crust');
  hasScope(tokens, 'font', 'support.function.modifier.crust');
  hasScope(tokens, 'padding', 'support.function.modifier.crust');
  hasScope(tokens, 'navigationTitle', 'support.function.modifier.crust');
  hasScope(tokens, 'item', 'variable.parameter.crust');
  hasScope(tokens, 'in', 'keyword.control.in.crust');
  // {self.name} inside a string is an interpolation.
  const brace = tokens.find(([t, s]) => t === '{' && s.some((x) => x.startsWith('punctuation.definition.template-expression')));
  assert.ok(brace, 'string interpolation brace not scoped');
});

test('plain Rust outside the macros is untouched', async () => {
  const tokens = await tokenize('fn main() { let s = "flutter! { Text() }"; }');
  for (const [t, scopes] of tokens.filter(([t]) => t.includes('Text') || t.includes('flutter'))) {
    assert.ok(!scopes.some((s) => s.includes('crust')), `"${t}" inside a string was highlighted: ${scopes.join(' ')}`);
  }
});
