import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const WEB_ROOT = path.resolve(process.cwd());

function readRel(relPath: string): string {
  return fs.readFileSync(path.join(WEB_ROOT, relPath), 'utf8');
}

function walkFiles(dir: string, exts: Set<string>, out: string[] = []): string[] {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === '.next') continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkFiles(full, exts, out);
    } else if (exts.has(path.extname(entry.name))) {
      out.push(full);
    }
  }
  return out;
}

type RGB = [number, number, number];

function hexToRgb(hex: string): RGB {
  const clean = hex.trim().replace(/^#/, '');
  assert.match(clean, /^[0-9a-fA-F]{6}$/, `Expected 6-digit hex color, got ${hex}`);
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function blendRgba(rgba: string, bg: RGB): RGB {
  const m = rgba.match(/rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)/);
  assert.ok(m, `Expected rgba(...) value, got ${rgba}`);
  const fg: RGB = [Number(m[1]), Number(m[2]), Number(m[3])];
  const a = Number(m[4]);
  return [
    Math.round(fg[0] * a + bg[0] * (1 - a)),
    Math.round(fg[1] * a + bg[1] * (1 - a)),
    Math.round(fg[2] * a + bg[2] * (1 - a)),
  ];
}

function relLuminance([r, g, b]: RGB): number {
  const chan = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b);
}

function contrastRatio(a: RGB, b: RGB): number {
  const l1 = Math.max(relLuminance(a), relLuminance(b));
  const l2 = Math.min(relLuminance(a), relLuminance(b));
  return (l1 + 0.05) / (l2 + 0.05);
}

function extractCssVar(css: string, name: string): string {
  const m = css.match(new RegExp(`--${name}:\\s*([^;]+);`));
  assert.ok(m, `Missing CSS variable --${name} in styles/globals.css`);
  return m[1].trim();
}

let checks = 0;
function check(label: string, fn: () => void) {
  fn();
  checks += 1;
  console.log(`  ok  ${label}`);
}

console.log('Running 4Leibniz accessibility & production-identity regression checks...');

const layout = readRel('app/layout.tsx');
const globals = readRel('styles/globals.css');
const header = readRel('components/SiteHeader.tsx');
const config = readRel('lib/config.ts');

check('RootLayout renders skip link to #main and focusable <main id="main">', () => {
  assert.match(layout, /href="#main"/, 'Missing skip link href="#main"');
  assert.match(layout, /className="skip-link"/, 'Missing .skip-link class on skip link');
  assert.match(layout, /<main\s+id="main"[^>]*tabIndex=\{-1\}/, 'Missing focusable <main id="main" tabIndex={-1}>');
  assert.match(globals, /\.skip-link\s*\{/, 'Missing .skip-link CSS rule');
  assert.match(globals, /\.skip-link:focus/, 'Missing .skip-link:focus visibility rule');
});

check('Every page route renders exactly one <h1>', () => {
  const appDir = path.join(WEB_ROOT, 'app');
  const pageFiles = walkFiles(appDir, new Set(['.tsx'])).filter((f) => {
    const base = path.basename(f);
    return base === 'page.tsx' || base === 'not-found.tsx';
  });
  assert.ok(pageFiles.length >= 10, `Expected >=10 page files, found ${pageFiles.length}`);

  for (const file of pageFiles) {
    const rel = path.relative(WEB_ROOT, file);
    const src = fs.readFileSync(file, 'utf8');
    const directH1 = (src.match(/<h1\b/g) ?? []).length;
    const frameH1 = (src.match(/headingAs="h1"/g) ?? []).length;
    const heroH1 = (src.match(/<HeroObservatory\b/g) ?? []).length;
    const total = directH1 + frameH1 + heroH1;
    assert.equal(total, 1, `Route ${rel} must render exactly 1 <h1>, found ${total}`);
  }
});

check('WCAG 2.1 AA contrast (>=4.5:1) for --gold-2, --text-3, and .btn-gold across dark surfaces', () => {
  const bg0 = hexToRgb(extractCssVar(globals, 'bg-0'));
  const bg1 = hexToRgb(extractCssVar(globals, 'bg-1'));
  const bg2 = hexToRgb(extractCssVar(globals, 'bg-2'));
  const surf1 = blendRgba(extractCssVar(globals, 'surface-1'), bg0);
  const surf2 = blendRgba(extractCssVar(globals, 'surface-2'), bg0);
  const gold1 = hexToRgb(extractCssVar(globals, 'gold-1'));
  const gold2 = hexToRgb(extractCssVar(globals, 'gold-2'));
  const text3 = hexToRgb(extractCssVar(globals, 'text-3'));
  const btnDark = hexToRgb('#0b0c10');

  const surfaces: [string, RGB][] = [
    ['bg-0', bg0],
    ['bg-1', bg1],
    ['bg-2', bg2],
    ['surface-1', surf1],
    ['surface-2', surf2],
  ];

  for (const [name, bg] of surfaces) {
    const g2 = contrastRatio(gold2, bg);
    assert.ok(g2 >= 4.5, `--gold-2 on ${name} contrast is ${g2.toFixed(2)}:1 (< 4.5:1)`);
    const t3 = contrastRatio(text3, bg);
    assert.ok(t3 >= 4.5, `--text-3 on ${name} contrast is ${t3.toFixed(2)}:1 (< 4.5:1)`);
  }

  const btnGold1 = contrastRatio(btnDark, gold1);
  const btnGold2 = contrastRatio(btnDark, gold2);
  assert.ok(btnGold1 >= 4.5, `.btn-gold dark text on --gold-1 is ${btnGold1.toFixed(2)}:1 (< 4.5:1)`);
  assert.ok(btnGold2 >= 4.5, `.btn-gold dark text on --gold-2 is ${btnGold2.toFixed(2)}:1 (< 4.5:1)`);
});

check('SiteHeader mobile menu closes on Escape, restores focus, and preserves ARIA attributes', () => {
  assert.match(header, /event\.key === 'Escape'/, 'Missing Escape key handler in SiteHeader');
  assert.match(header, /toggleRef\.current\?\.focus\(\)/, 'Missing focus restoration to toggleRef');
  assert.match(header, /aria-expanded=\{open\}/, 'Missing aria-expanded on mobile toggle');
  assert.match(header, /aria-controls="mobile-nav"/, 'Missing aria-controls="mobile-nav"');
  const ariaCurrentCount = (header.match(/aria-current=\{/g) ?? []).length;
  assert.ok(ariaCurrentCount >= 2, `Expected aria-current on both desktop and mobile nav, found ${ariaCurrentCount}`);
});

check('Global CSS enforces :focus-visible outlines and prefers-reduced-motion: reduce', () => {
  assert.match(globals, /:focus-visible\s*\{[^}]*outline:/s, 'Missing :focus-visible outline rule');
  assert.match(globals, /@media\s*\(prefers-reduced-motion:\s*reduce\)/, 'Missing prefers-reduced-motion media query');
  assert.match(globals, /animation-name:\s*none\s*!important/, 'Missing animation-name: none under reduced motion');
});

check('No interactive form controls strip focus outline via focus:outline-none', () => {
  const compFiles = walkFiles(path.join(WEB_ROOT, 'components'), new Set(['.tsx']));
  for (const file of compFiles) {
    const src = fs.readFileSync(file, 'utf8');
    assert.doesNotMatch(
      src,
      /focus:outline-none/,
      `Found focus:outline-none in ${path.relative(WEB_ROOT, file)}`,
    );
  }
});

check('Canonical siteUrl is https://4leibniz-web.vercel.app and zero dead-host references exist', () => {
  assert.match(config, /https:\/\/4leibniz-web\.vercel\.app/, 'Missing canonical siteUrl in lib/config.ts');
  const scanDirs = ['app', 'components', 'lib', 'styles'].map((d) => path.join(WEB_ROOT, d));
  for (const dir of scanDirs) {
    for (const file of walkFiles(dir, new Set(['.ts', '.tsx', '.css']))) {
      const src = fs.readFileSync(file, 'utf8');
      assert.doesNotMatch(
        src,
        /https?:\/\/4leibniz\.vercel\.app\b/,
        `Dead-host reference found in ${path.relative(WEB_ROOT, file)}`,
      );
    }
  }
});

console.log(`\naccessibility-regression: ${checks} checks passed`);
