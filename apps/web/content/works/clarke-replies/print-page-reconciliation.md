# Clarke Replies — 1717 print-page reconciliation

**Purpose.** Preserve the source-page audit, record the restoration of missing openings in Replies 1–4, and identify the remaining OCR and scope questions. This is a transcription-integrity record, not a claim of complete diplomatic collation of every printed page.

## Baseline audit (pre-restoration)

The initial audit examined `apps/web/content/works/clarke-replies/text.en.md` at blob `00a44bee349a091a00cb60a05c6131a9f41b2641` (110,164 characters; 760 lines). At that snapshot, Replies 2–4 began several printed pages after their chapter starts:

| Reply | 1717 printed start page | First identifiable text in baseline snapshot | Baseline finding |
|---|---:|---|---|
| First | 9 | Opening paragraph present | Start alignment appeared consistent |
| Second | 37 | Text aligned at p.41 | Opening material for pp.37–40 absent |
| Third | 73 | “Immensity or Omnipresence…” aligned at p.79 | Opening material for pp.73–77 absent |
| Fourth | 121 | “exhausted Receiver…” aligned at p.127 | Opening material for pp.121–125 absent |
| Fifth | 281 | OCR opening rendered “8 Multitudes” | Start aligned; OCR reading required page-image verification |

## Restoration on current main

PR [#41 — Restore missing openings of Clarke's Replies 1–4](https://github.com/Mega-Therion/4Leibniz/pull/41) was merged on 2026-12-07 as merge commit `bd068bdb32cd52346f04f43dd0c3658cf7a5b0c1`. It restored the missing openings verbatim from the Newton Project's normalized transcriptions of the same 1717 edition, which the project identifies as checked/corrected against the print:

- Reply 1: THEM00227, sections 1–2.
- Reply 2: THEM00229, sections 1–2.
- Reply 3: THEM00231, sections 1–3.
- Reply 4: THEM00233, sections 1–7.

I independently read back current main at blob `245368089fd4725392cbe3bc4aa90a2b5dc0a980` (119,615 characters; 780 lines) and confirmed the restored section openings are present before the previously surviving text:

| Reply | Current main heading line | Restored opening now present | Status |
|---|---:|---|---|
| First | 1 | Paragraphs 1–2 | Restored |
| Second | 35 | Paragraphs 1–2; prior p.41 passage follows | Restored |
| Third | 159 | Paragraphs 1–3; prior p.79 passage follows | Restored |
| Fourth | 359 | Paragraphs 1–7; prior p.127 passage follows | Restored |
| Fifth | 463 | Opening still OCRed as `8 Multitudes` | Open page-image query |

The PR changed only the four opening spans; its description records that all text after each splice point and all of Reply 5 were byte-identical to the pre-restoration main snapshot. The current main read-back confirms the new opening text is present. This does not mean every footnote has been restored: PR #41 explicitly left the footnote apparatus untouched.

## Appendix boundary

The Newton Project identifies the Appendix as beginning on printed p.375, following Clarke's Fifth Reply. The current `clarke-replies/text.en.md` ends with the N.B. that Leibniz was prevented by death from answering the last paper; it does **not** include the Appendix. Whether to include the Appendix is a separate corpus-scope decision.

## Witness and page-anchor references

The Newton Project transcriptions identify their source as Samuel Clarke (ed.), *A Collection of Papers …* (London, 1717), and preserve printed-page markers:

1. [Clarke, First Reply — page 9 (THEM00227)](https://newtonproject.ox.ac.uk/view/texts/diplomatic/THEM00227)
2. [Clarke, Second Reply — page 37 (THEM00229)](https://newtonproject.ox.ac.uk/view/texts/normalized/THEM00229)
3. [Clarke, Third Reply — page 73 (THEM00231)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00231)
4. [Clarke, Fourth Reply — page 121 (THEM00233)](https://www.newtonproject.ox.ac.uk/view/texts/diplomatic/THEM00233)
5. [Clarke, Fifth Reply — page 281 (THEM00235)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00235)
6. [Appendix — page 375 (THEM00236)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00236)

The electronic transcription is useful for page mapping and restoration. For a final diplomatic collation, the original 1717 print remains the controlling witness.

## Remaining work

- Verify the Fifth Reply's opening OCR `8 Multitudes` against the printed p.281 image before changing it.
- Decide separately whether the Appendix belongs in this corpus; do not imply that the current five-reply file contains it.
- Continue a page-image collation where the task requires diplomatic accuracy. Do not infer uncertain readings from normalized text alone.
