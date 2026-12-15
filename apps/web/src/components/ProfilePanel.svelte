<script>
  // Equipment profiles on a tool that takes them (web/equipment-profiles):
  // save this tool's equipment inputs of one kind under a name, load them
  // back, and move a profile between browsers as a JSON file. Everything
  // stays in this browser.
  import { blank, examplesOf, fieldsFor, fileName, fromFile, KINDS, MAX_BYTES, MAX_NAME, MAX_PER_KIND, ofKind, put, remove, saveTool, toFile, valuesFor } from '../lib/profiles.mjs';
  import { saveBlob } from '../lib/canvas-export.mjs';
  import T from '../lib/i18n/en.js';

  let { tool, kind, getInputs, setInputs, onLoaded = () => {} } = $props();

  /** What a name of this kind looks like, for the empty field. */
  const PLACEHOLDER = {
    aircraft: T.profile.likeAircraft,
    drone: T.profile.likeDrone,
    camera: T.profile.likeCamera,
    lidar: T.profile.likeLidar,
    'gnss-receiver': T.profile.likeReceiver,
    radio: T.profile.likeRadio,
  };
  const noun = KINDS[kind].title.toLowerCase();

  // Saved profiles, with the shipped examples (read-only) beneath any of the same name.
  const listed = () => ({ ...examplesOf(kind), ...ofKind(kind) });
  let profiles = $state(listed());
  // The reader's own profiles come first; an example only when there are none.
  let chosen = $state(Object.keys(ofKind(kind))[0] ?? Object.keys(profiles)[0] ?? '');
  let name = $state(chosen);
  let status = $state('');
  const names = $derived(Object.keys(profiles).sort((a, b) => a.localeCompare(b)));
  const kept = fieldsFor(kind, tool.id).map((f) => tool.inputs.properties[f]?.title ?? f).join(', ');

  function refresh(select) {
    profiles = listed();
    chosen = select;
    name = select;
  }

  function save() {
    const n = name.trim();
    if (n === '') return (status = T.profile.nameFirst);
    if (profiles[n]?.example) return (status = T.profile.exampleReadOnly(n));
    const next = { ...saveTool(profiles[n] ?? blank(kind, n), tool.id, getInputs()), savedOn: new Date().toISOString().slice(0, 10) };
    const how = put(next);
    if (how === 'full') return (status = T.profile.full(MAX_PER_KIND, noun));
    refresh(n);
    status = how === 'saved' ? T.profile.saved(noun, n) : T.profile.savedForPage(n);
  }

  function load() {
    const p = profiles[chosen];
    if (!p) return;
    const v = valuesFor(p, tool.id);
    if (Object.keys(v).length === 0) return (status = T.profile.nothingSaved(chosen));
    setInputs(v);
    onLoaded(chosen, v);
    status = T.profile.loaded(chosen);
  }

  function exportFile() {
    const p = profiles[chosen];
    if (!p) return;
    saveBlob(new Blob([toFile(p)], { type: 'application/json' }), fileName(p));
    status = T.profile.downloaded(fileName(p));
  }

  async function importFile(e) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = '';
    if (!file) return;
    if (file.size > MAX_BYTES) return (status = T.profile.tooLarge);
    const r = fromFile(await file.text());
    if (!r.ok) return (status = r.message);
    if (r.profile.kind !== kind) return (status = T.profile.wrongKind(KINDS[r.profile.kind].title.toLowerCase()));
    const replaced = Object.hasOwn(profiles, r.profile.name);
    if (put(r.profile) === 'full') return (status = T.profile.full(MAX_PER_KIND, noun));
    refresh(r.profile.name);
    const left = r.dropped.length ? T.profile.leftOut(noun, r.dropped.join(', ')) : '';
    status = T.profile.imported(replaced ? T.profile.replaced : T.profile.added, r.profile.name, left);
  }

  function drop() {
    if (profiles[chosen]?.example) return (status = T.profile.exampleKept(chosen));
    if (!chosen || !confirm(T.profile.confirmDelete(chosen))) return;
    const gone = chosen;
    remove(kind, gone);
    refresh(Object.keys(ofKind(kind))[0] ?? Object.keys(listed())[0] ?? '');
    status = T.profile.deleted(gone);
  }
</script>

<div class="profiles">
  <p class="help">{T.profile.help(noun, kept)}</p>
  {#if names.length}
    <label>
      <span>{T.profile.savedProfiles}</span>
      <select bind:value={chosen} onchange={() => (name = chosen)}>
        {#each names as n (n)}<option value={n}>{n}{profiles[n].example ? T.profile.example : profiles[n].savedOn ? T.profile.savedOn(profiles[n].savedOn) : ''}</option>{/each}
      </select>
    </label>
    <div class="row">
      <button type="button" class="quiet" onclick={load}>{T.profile.load}</button>
      <button type="button" class="quiet" onclick={exportFile}>{T.profile.export}</button>
      {#if !profiles[chosen]?.example}<button type="button" class="quiet" onclick={drop}>{T.profile.delete}</button>{/if}
    </div>
  {/if}
  <label>
    <span>{T.profile.name}</span>
    <input type="text" bind:value={name} maxlength={MAX_NAME} placeholder={PLACEHOLDER[kind]} autocomplete="off" />
  </label>
  <div class="row">
    <button type="button" class="quiet" onclick={save}>{T.profile.save(noun)}</button>
    <label class="import-button">
      <input type="file" class="sr-only" accept=".json,application/json" onchange={importFile} />
      {T.profile.import}
    </label>
  </div>
  <p class="help" role="status" aria-live="polite">{status}</p>
</div>

<style>
  .profiles { display: grid; gap: 0.5rem; }
  .row { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  label:not(.import-button) { display: grid; gap: 0.25rem; }
</style>
