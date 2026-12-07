# Clarke Replies — 1717 print-page reconciliation

**Purpose.** Record the source-anchored page boundaries for the current five-reply extraction and identify where the repository text starts later than the source. This is an audit map, not a claim that the missing openings have been restored.

**Repository snapshot audited:** `apps/web/content/works/clarke-replies/text.en.md`, blob `00a44bee349a091a00cb60a05c6131a9f41b2641` (110,164 characters; 760 lines).

**Witness used.** The Newton Project transcriptions identify their source as Samuel Clarke (ed.), *A Collection of Papers …* (London, 1717). Their revision histories state that the transcriptions were checked/corrected against the 1717 edition. They preserve printed-page markers such as `<9>`, `<37>`, etc. The electronic text is useful for page mapping; the original print remains the controlling witness for a final diplomatic collation.

## Reply boundary map

| Reply | 1717 printed start page | Repository heading line in audited snapshot | First identifiable repository text | Assessment |
|---|---:|---:|---|---|
| First | 9 | 1 | Opening paragraph begins at the first reply's start | Start alignment appears consistent |
| Second | 37 | 33 | Remaining text aligns at p. 41 (the extracted line begins mid-sentence/paragraph) | Opening material for pp. 37–40 is absent from the current extraction |
| Third | 73 | 151 | “Immensity or Omnipresence…” aligns at p. 79 | Opening material for pp. 73–77 is absent from the current extraction |
| Fourth | 121 | 345 | “exhausted Receiver…” aligns at p. 127 | Opening material for pp. 121–125 is absent from the current extraction |
| Fifth | 281 | 443 | “As Multitudes of Words…” begins at p. 281 | Start alignment appears consistent; repository OCR renders the opening as `8 Multitudes`, so preserve as an OCR query pending a page-image check |

The page markers are source-page anchors, not the repository's line numbers. The line numbers above refer only to the audited blob SHA and will change if the text is edited.

## Appendix boundary

The Newton Project identifies the Appendix as beginning on printed p. 375, following Clarke's Fifth Reply. The current `clarke-replies/text.en.md` ends with the N.B. that Leibniz was prevented by death from answering the last paper; it does **not** include the Appendix. The Appendix should remain a separate scope decision rather than being silently folded into the five-reply extraction.

## Primary page-anchor references

1. [Clarke, First Reply — page 9 (THEM00227)](https://newtonproject.ox.ac.uk/view/texts/diplomatic/THEM00227)
2. [Clarke, Second Reply — page 37 (THEM00229)](https://newtonproject.ox.ac.uk/view/texts/normalized/THEM00229)
3. [Clarke, Third Reply — page 73 (THEM00231)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00231)
4. [Clarke, Fourth Reply — page 121 (THEM00233)](https://newtonproject.ox.ac.uk/view/texts/diplomatic/THEM00233)
5. [Clarke, Fifth Reply — page 281 (THEM00235)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00235)
6. [Appendix — page 375 (THEM00236)](https://www.newtonproject.ox.ac.uk/view/texts/normalized/THEM00236)

## Remaining work

- Restore or account for the missing opening material of Replies 2–4 using a direct collation against the 1717 printed pages (or a verified public-domain scan/OCR).
- Verify the OCR reading `8 Multitudes` against the printed page image before changing it.
- Decide separately whether the Appendix belongs in this corpus. Do not imply that the current five-reply file contains it.
- Add page anchors only at verified locations; do not infer page positions from midpoint estimates or raw character offsets.
