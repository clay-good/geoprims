// Navigation hand-offs (web/app-shell, "Tool chaining"), loaded only for a
// navigation tool's result.

/**
 * A predicted tide handed to the datum tool (navigation/tides, "Tide results
 * feed other tools"): the window's highest predicted height, with the datum
 * it is above and the station's datum sheet, so the datum tool opens ready to
 * convert it. `input` is what produced `result`. Returns { id, title, note,
 * state } or null; nothing without a datum sheet to convert with.
 */
export function tideHandoff(fromId, result, input) {
  if (fromId !== 'navigation.tide.predict' || !result?.ok || !input?.datum_sheet) return null;
  const h = result.result.high;
  if (!h || !Number.isFinite(h.value)) return null;
  const i = { sheet: String(input.datum_sheet), height: `${h.value} ${h.unit}`, from: result.result.datum_used, ...(input.units ? { sheet_units: input.units } : {}) };
  return { id: 'navigation.tide.datums', title: 'Convert the high tide to another datum', note: `The datum tool opens with this height above ${i.from} and the station's sheet.`, state: { i, c: fromId } };
}

/**
 * A predicted tide handed to under-keel clearance (navigation/tides, "Send to
 * clearance"): the window's lowest predicted height, the one a passage plan
 * keeps clear of, with the datum it is above, which the charted depth must
 * share. A window that covers only the transit, like 0.05 days from the
 * arrival time, sends the low water of the transit.
 * Nothing without a datum sheet: a height above MSL is not on chart datum.
 */
export function clearanceHandoff(fromId, result, input) {
  if (fromId !== 'navigation.tide.predict' || !result?.ok || !input?.datum_sheet) return null;
  const { low, low_time: at, datum_used: datum } = result.result;
  if (!low || !Number.isFinite(low.value)) return null;
  const i = { tide: `${low.value} ${low.unit}`, datum };
  return { id: 'navigation.vessel.under-keel-clearance', title: 'Check under-keel clearance at this low water', note: `The clearance tool opens with ${low.value} ${low.unit} above ${datum} at ${at}; give the charted depth on ${datum} too.`, state: { i, c: fromId } };
}

/** The hand-offs a navigation result offers: a list, or null. */
export function handoff(fromId, result, input) {
  const list = [tideHandoff(fromId, result, input), clearanceHandoff(fromId, result, input)].filter(Boolean);
  return list.length ? list : null;
}
