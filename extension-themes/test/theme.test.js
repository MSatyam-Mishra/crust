// The colour theme and the file icons: that VS Code will accept them, that the
// palette is the one the extension's icon is drawn in, that the base it was
// derived from is credited, and that every icon a Crust project shows is there.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const root = path.join(__dirname, '..');
const manifest = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));

const themeEntry = manifest.contributes.themes[0];
const iconEntry = manifest.contributes.iconThemes[0];
const theme = JSON.parse(fs.readFileSync(path.join(root, themeEntry.path), 'utf8'));
const iconThemeDir = path.dirname(path.join(root, iconEntry.path));
const icons = JSON.parse(fs.readFileSync(path.join(root, iconEntry.path), 'utf8'));

/** The extension's icon, deep to light. Everything orange comes from here. */
const RAMP = ['#DE5E28', '#EF7238', '#FF8C42', '#FFA45C', '#FFC478', '#FFDCA8', '#FFECD2'];
const HEX = /^#[0-9A-Fa-f]{3}$|^#[0-9A-Fa-f]{6}$|^#[0-9A-Fa-f]{8}$/;

function channels(hex) {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
}

test('the manifest points at a theme and an icon theme that are there', () => {
  assert.equal(manifest.contributes.themes.length, 1);
  assert.equal(themeEntry.uiTheme, 'vs-dark');
  assert.ok(fs.existsSync(path.join(root, themeEntry.path)), 'the colour theme file exists');
  assert.ok(fs.existsSync(path.join(root, iconEntry.path)), 'the icon theme file exists');
  assert.ok(manifest.categories.includes('Themes'), 'it is findable as a theme');
});

test('every colour in the theme is a colour VS Code can parse', () => {
  assert.equal(theme.type, 'dark');
  assert.equal(theme.semanticHighlighting, true);
  for (const [key, value] of Object.entries(theme.colors)) {
    assert.match(value, HEX, `${key} is a hex colour`);
  }
  for (const rule of theme.tokenColors) {
    assert.ok(rule.scope, `${rule.name} has a scope`);
    const settings = rule.settings;
    assert.ok(settings.foreground || settings.fontStyle, `${rule.name} changes something`);
    if (settings.foreground) {
      assert.match(settings.foreground, HEX, `${rule.name} has a hex foreground`);
    }
    if (settings.fontStyle) {
      for (const style of settings.fontStyle.split(' ')) {
        assert.ok(['italic', 'bold', 'underline', 'strikethrough', ''].includes(style),
          `${rule.name} uses a font style VS Code knows`);
      }
    }
  }
});

test('every surface is darker than the Sweet Dracula it came from', () => {
  // What the base painted them, before the derivation took them down.
  const before = {
    'editor.background': '#161925',
    'sideBar.background': '#161925',
    'activityBar.background': '#232634',
    'statusBar.background': '#11131C',
    'panel.background': '#161925',
    'terminal.background': '#161925',
  };
  for (const [key, was] of Object.entries(before)) {
    const now = channels(theme.colors[key]);
    const then = channels(was);
    assert.ok(now.every((c, i) => c <= then[i]), `${key} is no lighter than ${was}`);
    assert.ok(now.reduce((a, b) => a + b) < then.reduce((a, b) => a + b) - 8, `${key} is noticeably darker`);
  }
  // And the surfaces are still told apart.
  assert.notEqual(theme.colors['editor.background'], theme.colors['activityBar.background']);
  assert.notEqual(theme.colors['editor.background'], theme.colors['editorWidget.background']);
});

test('the purple is gone, and the orange is the icon’s own', () => {
  // Only what is painted counts; the note at the top of the theme says which
  // purple was replaced, and naming it there is the point.
  const painted = JSON.stringify({
    colors: theme.colors,
    tokenColors: theme.tokenColors,
    semanticTokenColors: theme.semanticTokenColors,
  }).toUpperCase();
  for (const purple of ['#BD93F9', '#A599E9', '#9580FF']) {
    assert.ok(!painted.includes(purple), `${purple} (Dracula's purple) is not painted anywhere`);
  }
  // Sweet Dracula's own orange joined the ramp too, so there is one family.
  assert.ok(!painted.includes('#FFB86C'), "the base's orange moved onto the ramp");
  for (const orange of RAMP) {
    assert.ok(painted.includes(orange), `${orange} of the ramp is used`);
  }
});

test('it says where it comes from, and carries the licence that asks it to', () => {
  const notice = theme['//'].join(' ');
  assert.match(notice, /Sweet Dracula/, 'the base is named');
  assert.match(notice, /PROxZIMA/, 'and its author');
  assert.match(notice, /MIT/, 'and the licence');
  const licence = path.join(root, 'themes', 'LICENSE-sweet-dracula');
  assert.ok(fs.existsSync(licence), 'the licence travels with the theme');
  assert.match(fs.readFileSync(licence, 'utf8'), /MIT License/);

  // And anyone reading the listing is told before anything else.
  const readme = fs.readFileSync(path.join(root, 'README.md'), 'utf8');
  const opening = readme.split('##')[0];
  assert.match(opening, /https:\/\/github\.com\/PROxZIMA\/sweet-dracula/,
    'the README links Sweet Dracula above the first heading');
  assert.match(opening, /PROxZIMA/, 'and names its author there');
  assert.match(readme, /## Licence[\s\S]*PROxZIMA/, 'and again where the licence is');
  assert.match(manifest.description, /Sweet Dracula/, 'as does the line the Marketplace lists it by');
});

test('nested brackets walk the ramp, which is as close to a gradient as a theme gets', () => {
  const brackets = [1, 2, 3, 4, 5].map((n) => theme.colors[`editorBracketHighlight.foreground${n}`]);
  const wanted = ['#DE5E28', '#FF8C42', '#FFC478', '#FFDCA8', '#FFECD2'];
  assert.deepEqual(brackets, wanted);
  // Each step is lighter than the one before it.
  const brightness = brackets.map((hex) => channels(hex).reduce((a, b) => a + b));
  for (let i = 1; i < brightness.length; i++) {
    assert.ok(brightness[i] > brightness[i - 1], 'the ramp only gets lighter');
  }
});

test('markdown headings walk the same ramp', () => {
  const heads = [1, 2, 3, 4, 5, 6].map((n) => {
    const rule = theme.tokenColors.find((r) => [].concat(r.scope).includes(`markup.heading.${n}`));
    assert.ok(rule, `heading ${n} has a colour`);
    return rule.settings.foreground;
  });
  assert.deepEqual(heads, RAMP.slice(0, 6));
});

test('the languages a Crust project holds are all coloured', () => {
  const scopes = new Set();
  for (const rule of theme.tokenColors) {
    for (const scope of [].concat(rule.scope)) scopes.add(scope);
  }
  const wanted = [
    'storage.modifier.lifetime.rust',          // Rust
    'storage.type.annotation.dart',            // Flutter
    'keyword.other.declaration-specifier.swift', // Swift
    'storage.type.annotation.kotlin',          // Kotlin
    'entity.name.tag.jsx',                     // JavaScript
    'entity.name.type.ts',                     // TypeScript
    'entity.other.attribute-name.html',        // HTML
    'support.type.property-name.css',          // CSS
    'entity.name.tag.yaml',                    // pubspec.yaml
    'keyword.key.toml',                        // Cargo.toml
  ];
  for (const scope of wanted) {
    assert.ok(scopes.has(scope), `${scope} has a rule`);
  }
});

test('rust-analyzer’s own tokens are coloured too', () => {
  const semantic = theme.semanticTokenColors;
  for (const token of ['macro', 'lifetime', 'selfKeyword', 'enumMember', 'struct', 'method', 'parameter']) {
    assert.ok(semantic[token], `${token} has a colour`);
  }
  const lifetime = semantic.lifetime;
  assert.equal(lifetime.foreground, '#EF7238');
  assert.equal(lifetime.italic, true);
});

test('every icon the theme names is a file, and every file is named', () => {
  const defined = Object.keys(icons.iconDefinitions);
  const onDisk = fs.readdirSync(path.join(iconThemeDir, 'icons')).filter((f) => f.endsWith('.svg'));
  for (const [key, definition] of Object.entries(icons.iconDefinitions)) {
    const file = path.join(iconThemeDir, definition.iconPath);
    assert.ok(fs.existsSync(file), `${key} points at ${definition.iconPath}, which exists`);
    const svg = fs.readFileSync(file, 'utf8');
    assert.match(svg, /^<svg /, `${key} is an SVG`);
    assert.match(svg, /viewBox="0 0 16 16"/, `${key} is drawn on the 16-pixel grid`);
  }
  assert.equal(defined.length, onDisk.length, 'no icon file is left unused');

  const used = new Set([icons.file, icons.folder, icons.folderExpanded, icons.rootFolder, icons.rootFolderExpanded]);
  for (const group of ['fileExtensions', 'fileNames', 'languageIds', 'folderNames', 'folderNamesExpanded']) {
    for (const [key, value] of Object.entries(icons[group])) {
      assert.ok(icons.iconDefinitions[value], `${group}.${key} uses a defined icon (${value})`);
      used.add(value);
    }
  }
  for (const key of defined) {
    assert.ok(used.has(key), `${key} is used by something`);
  }
});

test('a Crust project’s own files get their own icons', () => {
  assert.equal(icons.fileNames['pubspec.yaml'], '_crust');
  assert.equal(icons.fileNames['cargo.toml'], '_cargo');
  assert.equal(icons.fileExtensions.rs, '_rust');
  for (const [extension, icon] of Object.entries({
    dart: '_dart', swift: '_swift', kt: '_kotlin', js: '_javascript',
    ts: '_typescript', html: '_html', css: '_css', json: '_json', yaml: '_yaml',
  })) {
    assert.equal(icons.fileExtensions[extension], icon, `.${extension} has its own icon`);
  }
  for (const folder of ['lib', 'test', 'assets', 'android', 'ios', 'web', 'build']) {
    assert.ok(icons.folderNames[folder], `${folder}/ is recognised`);
    assert.ok(icons.folderNamesExpanded[folder], `${folder}/ has an open icon too`);
  }
});
