import Link from 'next/link';
import type { FormalClaim } from '@/lib/formal-claims';
import { statusLabel } from '@/lib/formal-claims';

/**
 * Plain geometric fallback seal placeholder.
 *
 * No real רωy seal asset exists in Mega-Therion/4Leibniz (verified across
 * assets/ and apps/web/public/). Per BLK-4248 seal rule, render an explicit
 * plain geometric placeholder clearly marked in code and DOM attributes —
 * never a faked or redrawn seal presented as real.
 */
export function SealPlaceholder() {
  return (
    <span
      className="hero03-seal-placeholder"
      data-seal-placeholder="true"
      title="Geometric seal placeholder (no real seal asset in repo)"
      aria-hidden="true"
    >
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none">
        <polygon
          points="7.5,2 16.5,2 22,7.5 22,16.5 16.5,22 7.5,22 2,16.5 2,7.5"
          stroke="currentColor"
          strokeWidth="1.25"
        />
        <circle cx="12" cy="12" r="3.2" stroke="currentColor" strokeWidth="1.1" />
        <line x1="12" y1="5.5" x2="12" y2="8.8" stroke="currentColor" strokeWidth="1" />
        <line x1="12" y1="15.2" x2="12" y2="18.5" stroke="currentColor" strokeWidth="1" />
        <line x1="5.5" y1="12" x2="8.8" y2="12" stroke="currentColor" strokeWidth="1" />
        <line x1="15.2" y1="12" x2="18.5" y2="12" stroke="currentColor" strokeWidth="1" />
      </svg>
    </span>
  );
}

interface HeroFormalPlateProps {
  primaryClaim: FormalClaim;
  visVivaClaim: FormalClaim;
  conditionalClaim: FormalClaim;
  catalogCommit: string;
}

export function HeroFormalPlate({
  primaryClaim,
  visVivaClaim,
  conditionalClaim,
  catalogCommit,
}: HeroFormalPlateProps) {
  const primaryLine = primaryClaim.source_refs[0]?.line;
  const toolchain = primaryClaim.verification?.toolchain ?? 'lean4';
  const sorries = primaryClaim.verification?.sorries ?? 0;

  return (
    <aside
      className="hero03-plate"
      aria-label="Formal mathematical identity plate: Holonomia Wilson loop"
    >
      {/* Plate header: live-grounded status and Lean source anchor */}
      <div className="hero03-plate-head">
        <span className="hero03-badge hero03-badge-proved">
          <span className="hero03-dot hero03-dot-gold" aria-hidden="true" />
          {statusLabel(primaryClaim.status)}
        </span>
        <span className="hero03-anchor">
          {primaryClaim.proof_source.path}
          {primaryLine ? `:L${primaryLine}` : ''} · {catalogCommit.slice(0, 8)}
        </span>
      </div>

      {/* Geometric construction: discrete lattice gauge holonomy & closed Wilson loop */}
      <figure className="hero03-figure">
        <svg
          viewBox="0 0 460 280"
          role="img"
          aria-labelledby="hero03-svg-title hero03-svg-desc"
          className="hero03-svg"
        >
          <title id="hero03-svg-title">
            Closed lattice Wilson loop from Leibniz.Holonomia
          </title>
          <desc id="hero03-svg-desc">
            Four lattice sites i0, i1, i2, and i3 connected by oriented parallel
            transporters U around a closed plaquette. Gauge factors g at each
            vertex conjugate adjacent links and cancel around the closed loop,
            leaving the trace of the holonomy invariant.
          </desc>

          <defs>
            <marker
              id="hero03-arrow"
              viewBox="0 0 10 10"
              refX="7"
              refY="5"
              markerWidth="6"
              markerHeight="6"
              orient="auto-start-reverse"
            >
              <path d="M 1 1.5 L 8.5 5 L 1 8.5 z" fill="#d4a94a" />
            </marker>
            <radialGradient id="hero03-glow" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="rgba(212, 169, 74, 0.14)" />
              <stop offset="62%" stopColor="rgba(124, 114, 255, 0.05)" />
              <stop offset="100%" stopColor="rgba(8, 9, 13, 0)" />
            </radialGradient>
          </defs>

          {/* Calm ambient observatory field */}
          <circle cx="230" cy="140" r="126" fill="url(#hero03-glow)" />

          {/* Coordinate hairlines */}
          <line x1="48" y1="140" x2="412" y2="140" stroke="rgba(212,169,74,0.12)" strokeWidth="0.75" />
          <line x1="230" y1="18" x2="230" y2="262" stroke="rgba(212,169,74,0.12)" strokeWidth="0.75" />

          {/* Outer slow-rotating astrolabe ring (paused under prefers-reduced-motion) */}
          <g className="hero03-orbit-ring" style={{ transformOrigin: '230px 140px' }}>
            <circle
              cx="230"
              cy="140"
              r="118"
              fill="none"
              stroke="rgba(212,169,74,0.22)"
              strokeWidth="0.8"
              strokeDasharray="3 7"
            />
            <circle cx="348" cy="140" r="2.5" fill="#d4a94a" />
            <circle cx="112" cy="140" r="2" fill="#a59eff" />
          </g>

          {/* Inner invariant horizon */}
          <circle
            cx="230"
            cy="140"
            r="68"
            fill="none"
            stroke="rgba(124,114,255,0.24)"
            strokeWidth="0.8"
          />

          {/* Inscribed closed holonomy plaquette: i0 -> i1 -> i2 -> i3 -> i0 */}
          <polygon
            points="230,44 338,140 230,236 122,140"
            fill="rgba(19, 24, 38, 0.42)"
            stroke="rgba(212,169,74,0.2)"
            strokeWidth="0.75"
          />

          {/* Oriented parallel-transport links U(i_k, i_{k+1}) */}
          <line
            x1="238"
            y1="51"
            x2="328"
            y2="131"
            stroke="#d4a94a"
            strokeWidth="1.65"
            markerEnd="url(#hero03-arrow)"
          />
          <line
            x1="330"
            y1="147"
            x2="240"
            y2="227"
            stroke="#d4a94a"
            strokeWidth="1.65"
            markerEnd="url(#hero03-arrow)"
          />
          <line
            x1="222"
            y1="229"
            x2="132"
            y2="149"
            stroke="#d4a94a"
            strokeWidth="1.65"
            markerEnd="url(#hero03-arrow)"
          />
          <line
            x1="130"
            y1="133"
            x2="220"
            y2="53"
            stroke="#d4a94a"
            strokeWidth="1.65"
            markerEnd="url(#hero03-arrow)"
          />

          {/* Vertex gauge conjugation halos g(i_k) */}
          <circle cx="230" cy="44" r="14" fill="none" stroke="rgba(165,158,255,0.52)" strokeWidth="1" strokeDasharray="3 3" />
          <circle cx="338" cy="140" r="14" fill="none" stroke="rgba(165,158,255,0.52)" strokeWidth="1" strokeDasharray="3 3" />
          <circle cx="230" cy="236" r="14" fill="none" stroke="rgba(165,158,255,0.52)" strokeWidth="1" strokeDasharray="3 3" />
          <circle cx="122" cy="140" r="14" fill="none" stroke="rgba(165,158,255,0.52)" strokeWidth="1" strokeDasharray="3 3" />

          {/* Lattice site nodes */}
          <circle cx="230" cy="44" r="5" fill="#d4a94a" stroke="#08090d" strokeWidth="1.5" />
          <circle cx="338" cy="140" r="4.5" fill="#f3efe3" stroke="#d4a94a" strokeWidth="1.5" />
          <circle cx="230" cy="236" r="4.5" fill="#f3efe3" stroke="#d4a94a" strokeWidth="1.5" />
          <circle cx="122" cy="140" r="4.5" fill="#f3efe3" stroke="#d4a94a" strokeWidth="1.5" />

          {/* Site labels */}
          <text x="230" y="23" textAnchor="middle" fill="#f3efe3" fontSize="13" fontStyle="italic" fontFamily="Georgia, serif">
            i₀ · g(i₀)
          </text>
          <text x="360" y="144" textAnchor="start" fill="#f3efe3" fontSize="13" fontStyle="italic" fontFamily="Georgia, serif">
            i₁
          </text>
          <text x="230" y="268" textAnchor="middle" fill="#f3efe3" fontSize="13" fontStyle="italic" fontFamily="Georgia, serif">
            i₂ · g(i₂)
          </text>
          <text x="100" y="144" textAnchor="end" fill="#f3efe3" fontSize="13" fontStyle="italic" fontFamily="Georgia, serif">
            i₃
          </text>

          {/* Parallel transporter link labels */}
          <text x="300" y="81" textAnchor="start" fill="#d4a94a" fontSize="11.5" fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace">
            U(i₀,i₁)
          </text>
          <text x="300" y="205" textAnchor="start" fill="#d4a94a" fontSize="11.5" fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace">
            U(i₁,i₂)
          </text>
          <text x="160" y="205" textAnchor="end" fill="#d4a94a" fontSize="11.5" fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace">
            U(i₂,i₃)
          </text>
          <text x="160" y="81" textAnchor="end" fill="#d4a94a" fontSize="11.5" fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace">
            U(i₃,i₀)
          </text>

          {/* Center invariant readout */}
          <text x="230" y="135" textAnchor="middle" fill="#f3efe3" fontSize="14" fontStyle="italic" fontFamily="Georgia, serif">
            Tr(hol)
          </text>
          <text x="230" y="153" textAnchor="middle" fill="#c9c2b0" fontSize="10.5" letterSpacing="1.2" fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace">
            CLOSED LOOP
          </text>
        </svg>

        <figcaption className="hero03-equation-block">
          <div className="hero03-equation-kicker">
            <span>{primaryClaim.module}</span>
            <span aria-hidden="true">·</span>
            <span>{primaryClaim.title}</span>
          </div>

          {/* Readable math at desktop (1440px) and mobile (390px) */}
          <p className="hero03-math" aria-label="Trace of holonomy of gauge-transformed U equals trace of holonomy of U">
            <span className="hero03-math-op">Tr</span>
            <span>(</span>
            <span className="hero03-math-fn">hol</span>
            <span>(</span>
            <var>U</var>
            <sup>g</sup>
            <span>, </span>
            <var>i</var>
            <sub>0</sub>
            <span>, </span>
            <var>γ</var>
            <span>))</span>
            <span className="hero03-math-eq">=</span>
            <span className="hero03-math-op">Tr</span>
            <span>(</span>
            <span className="hero03-math-fn">hol</span>
            <span>(</span>
            <var>U</var>
            <span>, </span>
            <var>i</var>
            <sub>0</sub>
            <span>, </span>
            <var>γ</var>
            <span>))</span>
          </p>

          <p className="hero03-math-cond">
            for closed path <code>endOf i₀ γ = i₀</code> ·{' '}
            <span>{sorries} sorry</span> · <span>{toolchain}</span>
          </p>
        </figcaption>
      </figure>

      {/* Companion epistemic contrast: proved vs. conditional, both verbatim from catalog */}
      <div className="hero03-ledger" aria-label="Companion formal claims from catalog">
        <div className="hero03-ledger-row">
          <div className="hero03-ledger-meta">
            <span className="hero03-ledger-mod">{visVivaClaim.module}</span>
            <span className="hero03-badge hero03-badge-proved">
              {statusLabel(visVivaClaim.status)}
            </span>
          </div>
          <p className="hero03-ledger-eq">
            <span className="hero03-math-fn">dominatioChiralis</span>(
            <var>v</var>
            <sub>1</sub>, <var>v</var>
            <sub>2</sub>) = 1/√2 <span aria-hidden="true">↔</span> |<var>v</var>
            <sub>1</sub>| = |<var>v</var>
            <sub>2</sub>|
          </p>
        </div>

        <div className="hero03-ledger-row">
          <div className="hero03-ledger-meta">
            <span className="hero03-ledger-mod">{conditionalClaim.module}</span>
            <span className="hero03-badge hero03-badge-conditional">
              {statusLabel(conditionalClaim.status)}
            </span>
          </div>
          <p className="hero03-ledger-eq">
            ∃ <var>γ</var> : ℝ → <span className="hero03-math-fn">Stiefel</span>(
            <var>m</var>, <var>N</var>), <var>γ</var>(0) = <var>X</var> ∧{' '}
            <var>γ</var>&apos;(0) = <var>V</var>
          </p>
        </div>
      </div>

      <div className="hero03-plate-foot">
        <Link href="/catalog" className="hero03-plate-link">
          Inspect full formal-claims catalog <span aria-hidden="true">→</span>
        </Link>
      </div>
    </aside>
  );
}
