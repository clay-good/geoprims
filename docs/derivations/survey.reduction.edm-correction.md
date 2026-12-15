<!-- Derivation note (trust/correctness-program layer A). -->
# EDM atmospheric and prism corrections (`survey.reduction.edm-correction`)

## Method

An EDM measures distance by timing light, and the speed of light depends on the air. The instrument assumes a reference atmosphere, so a distance measured in other air needs a first velocity correction, stated in parts per million (ppm). The tool takes that ppm directly, or works it out from temperature and pressure in one of two ways. The custom way uses the IAG 1999 closed formula for the refractivity of the air, with the instrument's carrier wavelength and reference refractivity from its manual. The preset way uses the pressure-and-temperature equation and the J and N constants that the Trimble Access Calculations Reference Guide publishes for three Trimble instrument families. The prism constant is added as its own correction.

## Equations

- Group refractivity: N_G = 287.6155 + 4.88660 ÷ λ² + 0.06800 ÷ λ⁴, with λ in micrometers.
- Refractivity of the air: N_L = (273.15 ÷ 1013.25) × N_G × p ÷ T − 11.27 × e ÷ T, with T = 273.15 + t.
- Vapor pressure from relative humidity h: e = (h ÷ 100) × 6.1094 × exp(17.625 × t ÷ (t + 243.04)) hPa; e = 0 when no humidity is given.
- Custom ppm = N_ref − N_L.
- Trimble Access preset ppm = J − N × p ÷ (273.16 + t), with (J, N) = (274.41, 79.39) for the 5600, (278.77, 80.653) for the 3300 and 3600, and (270.0, 79.167) for the TTS300 and TTS500.
- Atmospheric correction = ppm × 10⁻⁶ × D.
- Corrected distance = D + atmospheric correction + prism constant.

## Symbols and units

D measured distance in meters (any length unit is converted). t air temperature in °C, p station pressure in hPa, h relative humidity in percent, e vapor pressure in hPa. λ carrier wavelength in µm. N_G, N_L, and N_ref are refractivities in ppm. The prism constant is a length, entered like −30 mm. A positive ppm lengthens the distance.

## Domain

The measured distance must be above zero. The prism constant may not exceed 1 m in size. Give either the ppm alone (−1,000 to 1,000) or both temperature and pressure, never a mix and never neither. Temperature must be −40 to 60 °C and pressure 500 to 1,100 hPa. The custom formula needs a wavelength (0.3 to 2.0 µm) and a reference refractivity (200 to 400 ppm); humidity (0 to 100%) is optional, and leaving it out raises `DRY_AIR_ASSUMED`. A Trimble Access preset refuses a wavelength, reference refractivity, or humidity. A ppm entered directly refuses an instrument formula and the formula inputs.

## Approximations

The IAG 1999 closed formula stands in for the full Ciddor and Hill procedure. The saturation vapor pressure uses the Magnus form with the Alduchov and Eskridge coefficients. Temperature and pressure are taken at one spot, while the air along the line may differ. The Trimble Access equation does not use humidity. Slope reduction, elevation factor, and grid scale factor are not applied.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/instrument-reductions, requirement "EDM atmospheric correction"; the outputs are the core's own result for the tool's primary example, and they agree with the scenario's hand arithmetic 1,000.000 + 0.012 − 0.030 = 999.982 m
- independent: no
- inputs: measured distance 1,000 m, ppm +12, prism constant −30 mm
- outputs: corrected 999.982 m; atmospheric correction 0.012 m; prism correction −0.030 m; ppm 12
- tolerance: 1e-9 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_edm.py`: evaluates the same equations in Python. It writes the spec scenario (v001), two more direct-ppm cases (v002, v003), three IAG 1999 cases at 28 °C, −5 °C, and 35 °C with and without humidity at 0.658 and 0.870 µm (v004 to v006), three refusals (v007 to v009), the three Trimble Access presets at four conditions each from the guide's published equation and constants (v010 to v021), and four preset refusals (v022 to v025).
- `core/vectors/survey.reduction.edm-correction.jsonl`: those 25 vectors.

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `edm_trimble_access_presets_match_the_published_formula_and_constants`: each preset's ppm equals J − N × 1013.25 ÷ 293.16 at 20 °C and 1013.25 hPa, and the atmospheric correction on 1,000 m is that ppm times 0.001 m.
- `core/crates/gp-survey/tests/survey.rs` `edm_instrument_formula_does_not_silently_mix_with_other_methods`: a preset with a direct ppm, humidity, or wavelength is refused at the instrument formula, and a direct ppm with humidity is refused at the ppm.
- `core/crates/gp-survey/src/edm.rs` `reference_refractivity_of_a_red_laser`: a 0.658 µm laser at 12 °C, 1013.25 hPa, and 60% humidity gives a refractivity within 0.01 of 286.34, and warmer, thinner air gives a positive correction.
