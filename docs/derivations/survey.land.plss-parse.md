<!-- Derivation note (trust/correctness-program layer A). -->
# PLSS legal description reader (`survey.land.plss-parse`)

## Method

A Public Land Survey System description names aliquot parts, a section, a township, a range, and a principal meridian. The tool reads those pieces from the text, writes them out in words, and gives the nominal area of the aliquot part in an ideal 640-acre section. It is a reader: it does not locate the parcel.

## Equations

The parser applies these rules:

- Commas become spaces and a space follows each ¼ and ½; the text then splits on spaces.
- Aliquot tokens: NE¼, NW¼, SE¼, SW¼ (a quarter, 0.25) and N½, S½, E½, W½ (a half, 0.5). 1/4 and 1/2 are read as ¼ and ½, and trailing punctuation is ignored.
- Lot n: the number after "Lot".
- Section: the number after Sec, Sec., Section, or S.
- Township: one token T followed by a number and N or S, like T3N. Range: one token R followed by a number and E or W, like R4W.
- Meridian: a whole-word, case-insensitive match against names and abbreviations for 36 BLM principal meridians, each with its BLM CadNSDI code (like 6th PM for the Sixth Principal Meridian, code 06).
- In words, the parts are written in the order given, joined by "of", then the section, township, range, and meridian.
- Nominal area = 640 × the product of the aliquot fractions, in US survey acres. No area is given for a lot.

## Symbols and units

Areas in US survey acres. Section 1 to 36. Township and range as a number and a direction letter.

## Domain

Up to 300 characters. The input is refused if it has no section, a section outside 1 to 36, no township, no range, a township or range number of 0 or above 200, or no recognized principal meridian (township numbers repeat under each meridian).

## Approximations

The area is nominal: real sections often differ from 640 acres, and lots and fractional sections do not follow the nominal split, so a lot gets no area and every area raises `NOMINAL_VALUE_USED`. Aliquot parts written out in words, townships and ranges written with spaces (like T 3 N), and descriptions spanning several sections are not read; a later section number replaces an earlier one. It does not map the parcel or find its corners.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-practitioner-essentials specification
- sourceEdition: 2026
- sourceLocator: survey/land-descriptions, requirement "PLSS legal descriptions"; the outputs are the core's own result for the tool's primary example, and they agree with the scenario's reading and nominal 40 acres
- independent: no
- inputs: NE¼ SW¼ Sec 12, T3N R4W, 6th PM
- outputs: "the northeast quarter of the southwest quarter of section 12, township 3 north, range 4 west, Sixth Principal Meridian"; nominal area 40 US survey acres; meridian code 06
- tolerance: 1e-9 ac
- verifiedBy: golden vector v001 and the `aliquot_parse` integration test
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the plss function writes five descriptions with nominal areas worked by hand from the BLM 640-acre section: a quarter-quarter (40 ac), a half of a quarter written with 1/2 and 1/4 (80 ac), a quarter (160 ac), a quarter-quarter-quarter (10 ac), and a half section (320 ac), under the Sixth, Willamette, Mount Diablo, and Salt Lake meridians.
- `core/vectors/survey.land.plss-parse.jsonl`: those five vectors (v001 to v005).

## Invariants

- `core/crates/gp-survey/tests/land.rs` `aliquot_parse`: the primary example reads in words exactly as above with 40 acres and the nominal warning, and N1/2 NE1/4 Section 5 T12S R3E Willamette Meridian gives 80 acres.
- `core/crates/gp-survey/tests/land.rs` `meridian_required`: a description with no meridian is refused with a message naming the meridian.
