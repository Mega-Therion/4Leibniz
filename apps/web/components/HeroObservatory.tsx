import Link from 'next/link';
import { HeroFormalPlate, SealPlaceholder } from '@/components/HeroFormalPlate';
import { catalog, getClaim, listClaims } from '@/lib/formal-claims';
import { catalogStats } from '@/lib/formal-claims/presentation';

const PRIMARY_CLAIM_ID = 'Leibniz.Holonomia.wilson_loop_gauge_invariant';
const VIS_VIVA_CLAIM_ID = 'Leibniz.VisViva.chiral_dominance_eq_floor_iff';
const CONDITIONAL_CLAIM_ID = 'Leibniz.SpatiumRelativum.exponential_map_exists';

export function HeroObservatory({
  workCount,
  sectionCount,
}: {
  workCount: number;
  sectionCount: number;
}) {
  const claims = listClaims();
  const stats = catalogStats(claims);
  const primaryClaim = getClaim(PRIMARY_CLAIM_ID) ?? claims[0];
  const visVivaClaim = getClaim(VIS_VIVA_CLAIM_ID) ?? claims[0];
  const conditionalClaim =
    getClaim(CONDITIONAL_CLAIM_ID) ??
    claims.find((c) => c.status === 'conditional') ??
    claims[0];

  return (
    <section className="hero03-section" aria-label="4Leibniz formal archive showcase">
      <div className="hero03-container">
        <div className="hero03-grid">
          {/* Left column: calm editorial authority */}
          <div className="hero03-copy">
            <p className="hero03-eyebrow">
              <SealPlaceholder />
              <span>4Leibniz · Formal Archive · {catalog.source.commit.slice(0, 8)}</span>
            </p>

            <h1 className="serif-heading hero03-title">
              A living archive of{' '}
              <span className="hero03-gold-italic">Leibniz</span>, proved in Lean.
            </h1>

            <p className="hero03-lead">
              Transcribed editions, a source-grounded reading guide, and a Lean 4
              formal kernel — every theorem tied to its proof, every recorded
              assumption named.
            </p>

            <div className="hero03-actions">
              <Link href="/works" className="btn-gold">
                Enter the archive
              </Link>
              <Link href="/catalog" className="btn-ghost">
                Inspect formal proofs
              </Link>
              <Link href="/guide" className="hero03-text-link">
                Ask the guide <span aria-hidden="true">→</span>
              </Link>
            </div>

            <dl className="hero03-stats" aria-label="Archive and formal catalog counts">
              <div>
                <dt className="label">Archive works</dt>
                <dd className="serif-heading hero03-stat-val">{workCount}</dd>
              </div>
              <div>
                <dt className="label">Anchored sections</dt>
                <dd className="serif-heading hero03-stat-val">{sectionCount}</dd>
              </div>
              <div>
                <dt className="label">Lean verified</dt>
                <dd className="serif-heading hero03-stat-val">{stats.proved}</dd>
              </div>
              <div>
                <dt className="label">Conditional</dt>
                <dd className="serif-heading hero03-stat-val">{stats.conditional}</dd>
              </div>
            </dl>
          </div>

          {/* Right column: formal identity as art (equation + geometry plate) */}
          <HeroFormalPlate
            primaryClaim={primaryClaim}
            visVivaClaim={visVivaClaim}
            conditionalClaim={conditionalClaim}
            catalogCommit={catalog.source.commit}
          />
        </div>
      </div>
    </section>
  );
}
