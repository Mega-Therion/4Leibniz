# 4Leibniz — License & Attribution Inventory

> **Status:** Read-only inventory added under BLK-4242 (PR-B). No license file, package metadata, or copyright label in this repository was modified or relabeled. Any license reconciliation (such as adding a `license` field to `apps/web/package.json`) remains reserved for the repository owner (Ryan).

## 1. Repository Code & Package Metadata

| Scope | Source File | Declared License / Terms | Notes |
| --- | --- | --- | --- |
| Repository root (code & docs) | `LICENSE` | MIT License (Copyright © 2026 The 4Leibniz Project Contributors) | Covers repository code outside `corpus/`. |
| Web application package | `apps/web/package.json` | `"private": true`, no `"license"` field declared | Inherits root `LICENSE` by convention; explicit `license` field omitted (owner call). |
| Proof engine / Lean formalization | `lean-toolchain`, `lakefile.*` | Lean 4 / Mathlib (Apache-2.0 upstream); repo proofs under root `LICENSE` (MIT) | `apps/web` consumes the compiled formal-claims JSON snapshot read-only. |

## 2. Corpus, Editions & Rights Notes

| Scope | Source File | Declared License / Terms | Notes |
| --- | --- | --- | --- |
| Gerhardt vol. 7 witness images (`corpus/latin/witness/`) | `CORPUS_LICENSE.md` | Public Domain | Pages from C. I. Gerhardt, *Die mathematischen Schriften*, vol. 7 (Berlin: A. Asher, 1863), via Internet Archive (`archive.org/details/leibnizensmathe07leibgoog`). |
| Project transcriptions & translations (`corpus/latin/*_normalized.md`, `*_emended.md`, `corpus/translations/*`) | `CORPUS_LICENSE.md` | CC0 1.0 Universal (Public Domain Dedication) | Sits outside root MIT grant per `CORPUS_LICENSE.md`. |
| *De progressione dyadica* (LH XXXV, 3, 2) | `CORPUS_LICENSE.md` | **Not transcribed** | Rights analysis recorded in `corpus/manuscripts/rights/de-progressione-dyadica-rights-2026-09.md`; catalog records locator and reason only. |
| Web archive works (`apps/web/content/works/*`) | `apps/web/components/SiteFooter.tsx`, per-work `meta.json` | Public-domain editions, cited per work | Editorial dossier (`biography`, `timeline`, `concepts`, `correspondents`, `themes`) authored for 4Leibniz. |

## 3. Fonts & Visual Assets (`apps/web`)

| Asset | Source / Loader | License | Notes |
| --- | --- | --- | --- |
| `Instrument Serif` | `next/font/google` in `apps/web/app/layout.tsx` | SIL Open Font License 1.1 (OFL-1.1) | Downloaded and self-hosted by Next.js at build time; zero runtime requests to Google Fonts. |
| `Inter` | `next/font/google` in `apps/web/app/layout.tsx` | SIL Open Font License 1.1 (OFL-1.1) | Downloaded and self-hosted by Next.js at build time; zero runtime requests to Google Fonts. |
| `apps/web/app/icon.svg`, `apps/web/app/favicon.ico`, `apps/web/app/opengraph-image.tsx` | Repository-authored | Root `LICENSE` (MIT) | Generated/authored in-repo. |
| `apps/web/public/visuals/scholarly-retrieval-flow.svg` | Repository-authored | Root `LICENSE` (MIT) | Static SVG diagram. |

## 4. Direct Web Runtime Dependencies (`apps/web/package.json`)

Verified directly from installed `apps/web/node_modules/*/package.json`:

- `@ai-sdk/openai`: 4.0.89 (Apache-2.0)
- `@ai-sdk/react`: 4.0.136 (Apache-2.0)
- `ai`: 7.0.133 (Apache-2.0)
- `clsx`: 2.1.1 (MIT)
- `drizzle-orm`: 0.45.3 (Apache-2.0)
- `next`: 15.5.29 (MIT)
- `postgres`: 3.4.9 (Unlicense)
- `react`: 19.3.0 (MIT)
- `react-dom`: 19.3.0 (MIT)
- `zod`: 4.6.7 (MIT)

## 5. External Services & APIs

| Service / API | Where Referenced | Terms / Cost Posture | Notes |
| --- | --- | --- | --- |
| Vercel Hosting | `4leibniz-web` (live Next.js production); `four-leibniz` (paused Flask sibling) | Vercel platform terms | Static & SSR build runs at `$0` locally; production deployment/unpause/alias changes are reserved for Ryan. |
| Vercel AI Gateway / OpenAI-compatible API | `apps/web/lib/ai/providers.ts`, `apps/web/app/api/chat/route.ts`, `apps/web/lib/retrieval/embed.ts` | Provider API terms (requires configured env key) | Optional at build/static-reading time; live `/api/chat` and `/api/search` embeddings incur usage under the configured provider account when called. |
| PostgreSQL + `pgvector` | `apps/web/lib/db/client.ts`, `apps/web/lib/retrieval/retrieve.ts` | Database provider terms (PostgreSQL License for engine) | Used only when `DATABASE_URL` is configured for retrieval/guide queries; static archive, dossier, and proof catalog render without database calls. |
