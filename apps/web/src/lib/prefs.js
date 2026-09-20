// Tool display choices live in each view and travel in its permalink. This
// module supplies their labels and the local-data erase action.

export const PROFILES = [
  ['', 'Each tool’s own units'],
  ['aviation', 'Aviation (NM, kt, ft, inHg)'],
  ['aviation-hpa', 'Aviation with hPa'],
  ['us-customary', 'US customary (mi, mph, ft, °F)'],
  ['si', 'SI (m, m/s, °C)'],
  ['survey-us', 'US survey (US survey feet)'],
  ['survey-metric', 'Survey metric (m)'],
];
export const NUMBER_FORMATS = [
  ['decimal-point', '1,234.5'],
  ['decimal-comma', '1.234,5'],
];

/** Erases every geoprims choice and offline copy on this device, then reloads. */
export async function eraseLocalData() {
  if (!confirm('Erase display choices and offline copies saved on this device?')) return;
  try {
    for (const k of Object.keys(localStorage)) if (k.startsWith('gp-')) localStorage.removeItem(k);
  } catch {
    /* storage blocked: nothing saved */
  }
  for (const k of (await globalThis.caches?.keys()) ?? []) if (k.startsWith('gp-')) await caches.delete(k);
  for (const r of (await navigator.serviceWorker?.getRegistrations()) ?? []) await r.unregister();
  location.reload();
}
