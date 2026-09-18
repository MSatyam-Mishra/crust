const test = require('node:test');
const assert = require('node:assert/strict');

const logic = require('../out/logic.js');

test('validateProjectName', () => {
  assert.equal(logic.validateProjectName('my_app'), undefined);
  assert.equal(logic.validateProjectName('app2'), undefined);
  assert.match(logic.validateProjectName(''), /Enter/);
  assert.match(logic.validateProjectName('MyApp'), /lowercase/);
  assert.match(logic.validateProjectName('my-app'), /lowercase/);
  assert.match(logic.validateProjectName('2app'), /lowercase/);
  assert.match(logic.validateProjectName('match'), /keyword/);
  assert.match(logic.validateProjectName('crust'), /reserved/);
});

test('validateOrganization', () => {
  assert.equal(logic.validateOrganization('com.example'), undefined);
  assert.equal(logic.validateOrganization('io.github.me_2'), undefined);
  assert.ok(logic.validateOrganization('example'));
  assert.ok(logic.validateOrganization('com.'));
  assert.ok(logic.validateOrganization('com.1abc'));
});

test('createArgs passes selected platforms', () => {
  assert.deepEqual(logic.createArgs({ name: 'app', syntax: 'swift', platforms: ['android', 'linux'], org: 'com.acme' }), [
    'create', 'app', '--syntax', 'swift', '--org', 'com.acme', '--platforms', 'android,linux',
  ]);
  assert.deepEqual(logic.createArgs({ name: 'app', syntax: 'rust', platforms: [], org: 'com.acme', description: 'Hi there' }), [
    'create', 'app', '--syntax', 'rust', '--org', 'com.acme', '--description', 'Hi there',
  ]);
});

test('platform and syntax choices match the CLI', () => {
  assert.deepEqual(logic.PLATFORMS.map((p) => p.id), ['android', 'windows', 'linux', 'macos']);
  assert.deepEqual(logic.SYNTAXES.map((s) => s.id), ['flutter', 'swift', 'rust']);
});

test('parseDevices and pickDefaultDevice', () => {
  const json = JSON.stringify([
    { id: 'windows', name: 'Windows (desktop)', platform: 'windows-x64', category: 'desktop', emulator: false },
    { id: 'emulator-5554', name: 'sdk gphone64 x86 64', platform: 'android-x64', category: 'mobile', emulator: true },
    { bogus: true },
  ]);
  const devices = logic.parseDevices(json);
  assert.equal(devices.length, 2);
  assert.equal(devices[1].emulator, true);
  assert.equal(logic.pickDefaultDevice(devices, 'emulator-5554').id, 'emulator-5554');
  assert.equal(logic.pickDefaultDevice(devices, 'gone').id, 'windows');
  assert.equal(logic.pickDefaultDevice([], 'x'), undefined);
  assert.deepEqual(logic.parseDevices(''), []);
});

test('parseDiagnostics skips cargo noise before the JSON', () => {
  const d = { severity: 'error', message: 'm', file: 'lib/main.rs', line: 3, column: 1, end_line: 3, end_column: 4, code: 'E0425', source: 'rustc' };
  assert.deepEqual(logic.parseDiagnostics('   Compiling foo\n' + JSON.stringify([d])), [d]);
  assert.deepEqual(logic.parseDiagnostics(''), []);
});

test('filterDiagnostics follows crust.analyzer.rustDiagnostics', () => {
  const all = [{ source: 'crust' }, { source: 'rustc' }, { source: 'clippy' }];
  assert.equal(logic.filterDiagnostics(all, 'auto', false).length, 3);
  assert.deepEqual(logic.filterDiagnostics(all, 'auto', true).map((d) => d.source), ['crust']);
  assert.equal(logic.filterDiagnostics(all, 'always', true).length, 3);
  assert.deepEqual(logic.filterDiagnostics(all, 'never', false).map((d) => d.source), ['crust']);
});

test('isCrustPubspec', () => {
  assert.ok(logic.isCrustPubspec('name: a\ndependencies:\n  crust:\n    sdk: crust\n'));
  assert.ok(logic.isCrustPubspec('name: a\ncrust:\n  assets:\n'));
  assert.ok(!logic.isCrustPubspec('name: a\ndependencies:\n  flutter:\n    sdk: flutter\n'));
});

test('pubspecDependencies', () => {
  const text = [
    'name: a',
    'dependencies:',
    '  crust:',
    '    sdk: crust',
    '  serde: ^1.0.0',
    '  # comment',
    'dev_dependencies:',
    '  pretty_assertions: any',
    'crust:',
    '  assets:',
  ].join('\r\n');
  assert.deepEqual(logic.pubspecDependencies(text), [
    { name: 'crust', dev: false },
    { name: 'serde', dev: false },
    { name: 'pretty_assertions', dev: true },
  ]);
});

test('findMainAttribute', () => {
  assert.equal(logic.findMainAttribute('use x;\n\n#[crust::main]\nfn main() {}'), 2);
  assert.equal(logic.findMainAttribute('fn main() {}'), undefined);
});

test('launchArgs builds crust run arguments', () => {
  assert.deepEqual(logic.launchArgs({}), ['run', '-d', 'desktop']);
  assert.deepEqual(logic.launchArgs({ deviceId: 'android', release: true, split: true }), [
    'run', '-d', 'android', '--release', '--split',
  ]);
  // --split only applies to Android.
  assert.deepEqual(logic.launchArgs({ deviceId: 'windows', split: true, args: ['a b'] }), ['run', '-d', 'windows', '--', 'a b']);
  assert.ok(logic.isDesktopDevice(undefined));
  assert.ok(logic.isDesktopDevice('linux'));
  assert.ok(!logic.isDesktopDevice('emulator-5554'));
});

test('buildTargets offers the host desktop plus Android', () => {
  const labels = (p) => logic.buildTargets(p).map((t) => t.args.join(' '));
  assert.deepEqual(labels('win32').slice(0, 2), ['build windows', 'build apk']);
  assert.equal(labels('darwin')[0], 'build macos');
  assert.equal(labels('linux')[0], 'build linux');
  assert.ok(labels('win32').includes('build appbundle'));
  assert.ok(labels('win32').includes('build apk --split-per-abi'));
});
