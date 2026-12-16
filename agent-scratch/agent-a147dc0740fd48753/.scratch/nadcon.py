import json


def sub(p, a, b):
    s = open(p).read()
    assert s.count(a) == 1, (p, a)
    open(p, 'w').write(s.replace(a, b))


p = 'core/crates/gp-geodesy/src/datum.rs'
sub(p, '''const NADCON5_REF: Reference = Reference {
    title: "NADCON5: a new transformation tool for converting between the North American Datums, NOAA Technical Memorandum NOS NGS 84",
    issuer: "Smith, D. A., Pearson, C., and others, National Geodetic Survey",
    year: 2017,
    edition: "NOAA TM NOS NGS 84; grids release 20160901",
    locator: "Grid transformations and biquadratic interpolation",
    url: "https://geodesy.noaa.gov/library/pdfs/NOAA_TM_NOS_NGS_0084.pdf",
};''', '''const NADCON5_REF: Reference = Reference {
    title: "NADCON 5.0: Geometric Transformation Tool for Points in the National Spatial Reference System, NOAA Technical Report NOS NGS 63",
    issuer: "Smith, D. A., and Bilich, A. L., National Geodetic Survey",
    year: 2017,
    edition: "NOAA TR NOS NGS 63 (revised August 31, 2020); grids release 20160901",
    locator: "The transformation grids by region and how they are applied",
    url: "https://geodesy.noaa.gov/library/pdfs/NOAA_TR_NOS_NGS_0063.pdf",
};
/// The interpolation NADCON5 applies between grid nodes (NGS's `qterp`).
const BIQUADRATIC_REF: Reference = Reference {
    title: "Biquadratic Interpolation, NOAA Technical Memorandum NOS NGS 84",
    issuer: "Smith, D. A., National Geodetic Survey",
    year: 2022,
    edition: "NOAA TM NOS NGS 84 (January 25, 2022)",
    locator: "Section 2: quadratic interpolation over the nearest 3 × 3 grid nodes",
    url: "https://geodesy.noaa.gov/library/pdfs/NOAA_TM_NOS_NGS_0084.pdf",
};''')
sub(p, '    references: &[NADCON5_REF],', '    references: &[NADCON5_REF, BIQUADRATIC_REF],')
sub('core/crates/gp-geo/src/nadcon5.rs',
    '//! NADCON5 horizontal grid shifts (NGS, NOAA TM NOS NGS 84) with the\n//! biquadratic interpolation NADCON5 specifies,',
    '//! NADCON5 horizontal grid shifts (NGS, NOAA TR NOS NGS 63) with the\n//! biquadratic interpolation NADCON5 specifies (NOAA TM NOS NGS 84),')
p = 'data/sources-ledger.json'
sub(p, '''      "currentEdition": "NOAA TM NOS NGS 84; grids release 20160901",''',
    '''      "currentEdition": "NOAA TR NOS NGS 63 (revised August 31, 2020); grids release 20160901",''')
sub(p, '''      "lastVerified": "2026-09-19",
      "verificationNote": "Checked at the issuer on 2026-09-19: NOAA TM NOS NGS 84 is served by geodesy.noaa.gov; the CONUS NAD 27 grid is the 20160901 release, via PROJ-data.",''',
    '''      "lastVerified": "2026-09-23",
      "verificationNote": "Checked at the issuer on 2026-09-23: the NADCON 5.0 report is NOAA Technical Report NOS NGS 63 (Smith and Bilich, 2017, revised August 31, 2020), served by geodesy.noaa.gov as NOAA_TR_NOS_NGS_0063.pdf. The biquadratic interpolation it applies is documented separately in NOAA TM NOS NGS 84 (its own row).",''')
