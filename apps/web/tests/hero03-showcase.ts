/**
 * HERO03 (4Leibniz) showcase verification test.
 * Verifies real formal-claims grounding, epistemic honesty, accessibility
 * landmarks/SVG metadata, seal placeholder honesty, reduced-motion path,
 * and zero dead-host references.
 */
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { getClaim, isFormallyVerified, listClaims, statusLabel } from '@/lib/formal-claims';
import { catalogStats } from '@/lib/formal-claims/presentation';

const WEB_ROOT = path.resolve(process.cwd());
const readRel = (rel: string) => fs.readFileSync(path.join(WEB_ROOT, rel), 'utf8');

let passed = 0;
function check(label: string, fn: () => void) {
  fn();
  passed += 1;
  console.log(`  ok  ${label}`);
}

console.log('Running HERO03 (4Leibniz) showcase verification...');

const heroObs = readRel('components/HeroObservatory.tsx');
const heroPlate = readRel('components/HeroFormalPlate.tsx');
const globals = readRel('styles/globals.css');

check('Featured hero claims exist in packaged catalog with honest epistemic statuses', () => {
  const wilson = getClaim('Leibniz.Holonomia.wilson_loop_gauge_invariant');
  assert.ok(wilson, 'Missing Leibniz.Holonomia.wilson_loop_gauge_invariant in catalog');
  assert.equal(wilson.status, 'proved');
  assert.equal(isFormallyVerified(wilson.claim_id), true);
  assert.equal(statusLabel(wilson.status), 'Formally verified (Lean)');

  const visViva = getClaim('Leibniz.VisViva.chiral_dominance_eq_floor_iff');
  assert.ok(visViva, 'Missing Leibniz.VisViva.chiral_dominance_eq_floor_iff in catalog');
  assert.equal(visViva.status, 'proved');

  const cond = getClaim('Leibniz.SpatiumRelativum.exponential_map_exists');
  assert.ok(cond, 'Missing Leibniz.SpatiumRelativum.exponential_map_exists in catalog');
  assert.equal(cond.status, 'conditional');
  assert.equal(isFormallyVerified(cond.claim_id), false);
  assert.equal(statusLabel(cond.status), 'Conditional on recorded assumptions');

  const stats = catalogStats(listClaims());
  assert.ok(stats.proved > 0 && stats.conditional > 0, 'Catalog must contain both proved and conditional claims');
});

check('HeroObservatory renders exactly one <h1> and consumes live catalog stats', () => {
  assert.equal((heroObs.match(/<h1\b/g) ?? []).length, 1);
  assert.match(heroObs, /catalogStats\(/);
  assert.match(heroObs, /<HeroFormalPlate\b/);
});

check('HeroFormalPlate SVG carries accessible role="img", <title>, and <desc>', () => {
  assert.match(heroPlate, /role="img"/);
  assert.match(heroPlate, /<title id="hero03-svg-title">/);
  assert.match(heroPlate, /<desc id="hero03-svg-desc">/);
});

check('Seal placeholder is explicitly marked and does not fake a רωy seal', () => {
  assert.match(heroPlate, /data-seal-placeholder="true"/);
  assert.match(heroPlate, /Plain geometric fallback seal placeholder/);
  assert.doesNotMatch(heroPlate, /<text[^>]*>.*רωy.*<\/text>/);
});

check('Reduced-motion rule disables hero03-orbit-ring animation and zero dead-host refs exist', () => {
  assert.match(globals, /\.hero03-orbit-ring\s*\{[\s\S]*?animation:\s*none\s*!important/);
  for (const src of [heroObs, heroPlate, globals]) {
    assert.doesNotMatch(src, /https?:\/\/4leibniz\.vercel\.app\b/);
  }
});

console.log(`\nhero03-showcase: ${passed} checks passed`);
