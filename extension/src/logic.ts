// Pure helpers (no `vscode` import) so they can be unit-tested with plain Node.

export interface Choice {
  id: string;
  label: string;
  detail: string;
}

/** Platform folders `crust create` can generate (iOS and web aren't supported yet). */
export const PLATFORMS: Choice[] = [
  { id: 'android', label: 'Android', detail: 'android/ — manifest, launcher icons, APK / App Bundle builds' },
  { id: 'windows', label: 'Windows', detail: 'windows/ — exe icon and version info' },
  { id: 'linux', label: 'Linux', detail: 'linux/ — .desktop entry and window icon' },
  { id: 'macos', label: 'macOS', detail: 'macos/ — Info.plist and .app bundle icon' },
];

export const SYNTAXES: Choice[] = [
  { id: 'flutter', label: 'Application (Flutter syntax)', detail: 'Scaffold(appBar: AppBar(...), body: Center(child: Text("Hi")))' },
  { id: 'swift', label: 'Application (SwiftUI syntax)', detail: 'VStack { Text("Hi").font(.title) }.padding()' },
  { id: 'rust', label: 'Application (Rust builders)', detail: 'Scaffold::new().body(Center::new(Text::new("Hi")))' },
];

const RUST_KEYWORDS = new Set([
  'as', 'async', 'await', 'break', 'const', 'continue', 'crate', 'dyn', 'else', 'enum', 'extern', 'false', 'fn',
  'for', 'if', 'impl', 'in', 'let', 'loop', 'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return', 'self', 'static',
  'struct', 'super', 'trait', 'true', 'type', 'unsafe', 'use', 'where', 'while', 'abstract', 'become', 'box', 'do',
  'final', 'macro', 'override', 'priv', 'typeof', 'unsized', 'virtual', 'yield', 'try', 'gen',
]);

/** Returns an error message, or undefined if `name` is a valid project name. */
export function validateProjectName(name: string): string | undefined {
  if (!name) {
    return 'Enter a project name.';
  }
  if (!/^[a-z][a-z0-9_]*$/.test(name)) {
    return 'Use lowercase letters, digits and underscores, starting with a letter (e.g. my_app).';
  }
  if (RUST_KEYWORDS.has(name)) {
    return `"${name}" is a Rust keyword.`;
  }
  if (['crust', 'crust_macros', 'test', 'build'].includes(name)) {
    return `"${name}" is reserved.`;
  }
  return undefined;
}

export function validateOrganization(org: string): string | undefined {
  if (!/^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z][a-zA-Z0-9_]*)+$/.test(org)) {
    return 'Use a reverse domain like com.example.';
  }
  return undefined;
}

export interface CreateOptions {
  name: string;
  syntax: string;
  platforms: string[];
  org: string;
  description?: string;
}

/** Arguments for `crust create`. */
export function createArgs(o: CreateOptions): string[] {
  const args = ['create', o.name, '--syntax', o.syntax, '--org', o.org];
  if (o.platforms.length > 0) {
    args.push('--platforms', o.platforms.join(','));
  }
  if (o.description) {
    args.push('--description', o.description);
  }
  return args;
}

export interface Device {
  id: string;
  name: string;
  platform: string;
  category: string;
  emulator: boolean;
}

/** Parses `crust devices --machine`. */
export function parseDevices(json: string): Device[] {
  const value = JSON.parse(json.trim() || '[]');
  if (!Array.isArray(value)) {
    return [];
  }
  return value.filter((d) => d && typeof d.id === 'string').map((d) => ({
    id: String(d.id),
    name: String(d.name ?? d.id),
    platform: String(d.platform ?? ''),
    category: String(d.category ?? ''),
    emulator: Boolean(d.emulator),
  }));
}

/** The device to preselect: the previous choice if still connected, else the desktop. */
export function pickDefaultDevice(devices: Device[], previous?: string): Device | undefined {
  return devices.find((d) => d.id === previous) ?? devices.find((d) => d.category === 'desktop') ?? devices[0];
}

const DESKTOP_DEVICES = ['desktop', 'windows', 'macos', 'linux'];

/** Whether a device id means "run on this computer". */
export function isDesktopDevice(id: string | undefined): boolean {
  return id === undefined || DESKTOP_DEVICES.includes(id);
}

export interface LaunchOptions {
  deviceId?: string;
  release?: boolean;
  split?: boolean;
  args?: string[];
}

/** Arguments for `crust run` from a launch configuration. */
export function launchArgs(o: LaunchOptions): string[] {
  const args = ['run', '-d', o.deviceId ?? 'desktop'];
  if (o.release) {
    args.push('--release');
  }
  if (o.split && !isDesktopDevice(o.deviceId)) {
    args.push('--split');
  }
  if (o.args && o.args.length > 0) {
    args.push('--', ...o.args);
  }
  return args;
}

export interface AnalyzerDiagnostic {
  severity: string;
  message: string;
  file: string;
  line: number;
  column: number;
  end_line: number;
  end_column: number;
  code?: string | null;
  source: string;
}

/** Parses `crust analyze --machine`. */
export function parseDiagnostics(json: string): AnalyzerDiagnostic[] {
  const start = json.indexOf('[');
  if (start < 0) {
    return [];
  }
  const value = JSON.parse(json.slice(start));
  return Array.isArray(value) ? value : [];
}

/** Applies the `crust.analyzer.rustDiagnostics` setting. */
export function filterDiagnostics(
  diagnostics: AnalyzerDiagnostic[],
  mode: string,
  rustAnalyzerInstalled: boolean,
): AnalyzerDiagnostic[] {
  const includeRust = mode === 'always' || (mode === 'auto' && !rustAnalyzerInstalled);
  return diagnostics.filter((d) => includeRust || (d.source !== 'rustc' && d.source !== 'clippy'));
}

/** Whether a pubspec.yaml belongs to a Crust project (depends on the crust SDK or has a `crust:` section). */
export function isCrustPubspec(text: string): boolean {
  return /^crust:\s*$/m.test(text) || /^\s+crust:\s*\n\s+sdk:\s*crust\b/m.test(text);
}

export interface PubspecDependency {
  name: string;
  dev: boolean;
}

/** Top-level entries of `dependencies:` and `dev_dependencies:`. */
export function pubspecDependencies(text: string): PubspecDependency[] {
  const out: PubspecDependency[] = [];
  let section: 'dependencies' | 'dev_dependencies' | undefined;
  for (const line of text.split(/\r?\n/)) {
    const top = /^([A-Za-z_][\w-]*):/.exec(line);
    if (top) {
      section = top[1] === 'dependencies' || top[1] === 'dev_dependencies' ? top[1] : undefined;
      continue;
    }
    const dep = /^ {2}([A-Za-z_][\w-]*):/.exec(line);
    if (section && dep) {
      out.push({ name: dep[1], dev: section === 'dev_dependencies' });
    }
  }
  return out;
}

/** Zero-based line of `#[crust::main]` in a source file, if any. */
export function findMainAttribute(text: string): number | undefined {
  const lines = text.split(/\r?\n/);
  const i = lines.findIndex((l) => /^\s*#\[\s*crust::main\s*\]/.test(l));
  return i >= 0 ? i : undefined;
}

export interface BuildTarget {
  label: string;
  detail: string;
  args: string[];
}

/** Build targets offered by "Crust: Build...", for the given host OS (`process.platform`). */
export function buildTargets(hostPlatform: string): BuildTarget[] {
  const desktop: Record<string, BuildTarget> = {
    win32: { label: 'Windows', detail: 'build/windows/<name>.exe', args: ['build', 'windows'] },
    darwin: { label: 'macOS', detail: 'build/macos/<name>.app', args: ['build', 'macos'] },
    linux: { label: 'Linux', detail: 'build/linux/<name>', args: ['build', 'linux'] },
  };
  const targets: BuildTarget[] = [];
  if (desktop[hostPlatform]) {
    targets.push(desktop[hostPlatform]);
  }
  targets.push(
    { label: 'Android APK', detail: 'One APK for arm64, arm and x86_64', args: ['build', 'apk'] },
    { label: 'Android APK (split per ABI)', detail: 'One APK per architecture', args: ['build', 'apk', '--split-per-abi'] },
    { label: 'Android App Bundle', detail: '.aab for Google Play', args: ['build', 'appbundle'] },
    { label: 'Android split APKs', detail: '.apks set (base + config splits)', args: ['build', 'apks'] },
  );
  return targets;
}
