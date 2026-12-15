<script>
  // Local raster mode: files stay behind opaque worker handles. The shared
  // runtime streams Rust-produced windows into a bounded preview and summary.
  import { onDestroy } from 'svelte';
  import { previewHistogram, previewPixels, previewReadout, rasterPreview } from '../lib/raster-preview.mjs';
  import T from '../lib/i18n/en.js';

  let { tool, compute, getInputs } = $props();
  const roles = $derived.by(() => {
    const raster = tool['x-raster'];
    if (raster.bandList) {
      return (getInputs()[raster.bandList] ?? []).map((row) => ({
        name: String(row.name ?? '').trim(),
        title: String(row.name ?? '').trim() || T.raster.unnamedBand,
      }));
    }
    return raster.bands.map((name) => ({ name, title: tool.inputs.properties[name].title }));
  });

  let sources = $state([]);
  let assignments = $state({});
  let loading = $state(false);
  let running = $state(false);
  let problem = $state('');
  let completed = $state(0);
  let total = $state(0);
  let outcome = $state.raw(null);
  let cursor = $state('');
  let resampling = $state({ method: 'nearest', target: 'left' });
  let exporting = $state(false);
  let exportCompleted = $state(0);
  let exportTotal = $state(0);
  let controller = null;
  let exportController = null;

  const selected = (role) => sources[assignments[role]?.source];
  const ready = $derived(
    sources.length > 0 && roles.every(({ name }) => {
      const source = selected(name);
      const band = assignments[name]?.band;
      return source && Number.isInteger(band) && band >= 0 && band < source.metadata.bands;
    }),
  );
  const canResample = $derived(
    !tool['x-raster'].bandList
      && roles.length === 2
      && outcome?.error?.code === 'GRID_MISMATCH'
      && outcome.error.details?.reason !== 'CRS'
      && outcome.error.details?.left?.transform
      && outcome.error.details?.right?.transform,
  );

  async function remove(handles = sources) {
    await Promise.all(handles.map((source) => compute.removeFile(tool.id, source.handle).catch(() => {})));
  }

  async function choose(list) {
    const files = [...(list ?? [])];
    if (!files.length) return;
    controller?.abort();
    exportController?.abort();
    problem = '';
    outcome = null;
    cursor = '';
    if (files.length > roles.length) {
      problem = T.raster.tooManyFiles(roles.length);
      return;
    }
    loading = true;
    await remove();
    sources = [];
    const opened = [];
    try {
      for (const file of files) {
        const handle = `raster-${crypto.randomUUID()}`;
        const supplied = await compute.openFile(tool.id, handle, file);
        if (!supplied?.ok) throw new Error(supplied?.error?.message ?? T.raster.notOpened);
        const inspected = await compute.inspectFile(tool.id, handle);
        if (!inspected?.ok) throw new Error(inspected?.error?.message ?? T.raster.notGeoTiff);
        opened.push({ file, handle, metadata: inspected.metadata });
      }
      sources = opened;
      assignments = Object.fromEntries(roles.map(({ name }, i) => {
        const source = files.length === 1 ? 0 : Math.min(i, files.length - 1);
        const band = files.length === 1 ? Math.min(i, opened[0].metadata.bands - 1) : 0;
        return [name, { source, band }];
      }));
    } catch (error) {
      await remove(opened);
      problem = error.message;
    } finally {
      loading = false;
    }
  }

  function setSource(role, value) {
    assignments[role] = { source: Number(value), band: 0 };
    outcome = null;
  }

  function setBand(role, value) {
    assignments[role] = { ...assignments[role], band: Number(value) };
    outcome = null;
  }

  async function start(resample = null) {
    if (!ready) return;
    const bandSources = roles.map((role) => ({
      handle: selected(role.name).handle,
      band: assignments[role.name].band,
    }));
    const target = resample?.target === 'right' ? selected(roles[1].name) : selected(roles[0].name);
    const preview = rasterPreview(target.metadata.width, target.metadata.height);
    controller = new AbortController();
    running = true;
    completed = 0;
    total = 0;
    problem = '';
    outcome = null;
    try {
      const out = await compute.processFileScene({
        tool: tool.id,
        sources: bandSources,
        dynamicBands: Boolean(tool['x-raster'].bandList),
        windowWidth: 512,
        windowHeight: 256,
        maxSamples: 4 * 1024 * 1024,
        parameters: getInputs(),
        resampling: resample,
        signal: controller.signal,
        accept: (window) => preview.add(window),
        onProgress: (progress) => {
          completed = progress.completed;
          total = progress.total;
        },
      });
      if (out) {
        const sampled = preview.value();
        outcome = out.ok ? {
          ...out,
          resampling: resample,
          preview: sampled,
          histogram: previewHistogram(sampled, out.summary.min, out.summary.max),
        } : out;
      }
    } catch (error) {
      problem = error.message;
    } finally {
      running = false;
    }
  }

  async function download() {
    if (!outcome?.ok || exporting) return;
    const bandSources = roles.map((role) => ({
      handle: selected(role.name).handle,
      band: assignments[role.name].band,
    }));
    let writable = null;
    let parts = null;
    let finished = false;
    exporting = true;
    exportCompleted = 0;
    exportTotal = 0;
    problem = '';
    exportController = new AbortController();
    try {
      if (typeof window.showSaveFilePicker === 'function') {
        const file = await window.showSaveFilePicker({
          suggestedName: `${tool.id}.tif`,
          types: [{ description: 'GeoTIFF', accept: { 'image/tiff': ['.tif', '.tiff'] } }],
        });
        writable = await file.createWritable();
      } else {
        parts = [];
      }
      const out = await compute.exportFileScene({
        tool: tool.id,
        sources: bandSources,
        dynamicBands: Boolean(tool['x-raster'].bandList),
        tileWidth: 512,
        tileHeight: 512,
        maxSamples: 4 * 1024 * 1024,
        parameters: getInputs(),
        resampling: outcome.resampling,
        signal: exportController.signal,
        accept: writable
          ? (chunk) => writable.write(chunk)
          : (chunk) => parts.push(chunk.slice()),
        onProgress: (progress) => {
          exportCompleted = progress.completed;
          exportTotal = progress.total;
        },
      });
      if (!out) return;
      if (!out.ok) {
        problem = out.error.message;
        return;
      }
      if (writable) {
        await writable.close();
      } else {
        const url = URL.createObjectURL(new Blob(parts, { type: 'image/tiff' }));
        const link = document.createElement('a');
        link.href = url;
        link.download = `${tool.id}.tif`;
        link.click();
        setTimeout(() => URL.revokeObjectURL(url), 0);
      }
      finished = true;
    } catch (error) {
      if (error?.name !== 'AbortError') problem = error.message;
    } finally {
      if (writable && !finished) {
        try { await writable.abort(); } catch { /* The incomplete file is already closed or unavailable. */ }
      }
      exporting = false;
    }
  }

  function paint(node, value) {
    const draw = ({ preview, min, max }) => {
      node.width = preview.width;
      node.height = preview.height;
      node.getContext('2d').putImageData(new ImageData(previewPixels(preview, min, max), preview.width, preview.height), 0, 0);
    };
    draw(value);
    return { update: draw };
  }

  const number = (value) => value?.toLocaleString('en-US', { maximumSignificantDigits: 7 }) ?? T.raster.noValidPixels;
  const grid = (value) => T.raster.size(value.width.toLocaleString('en-US'), value.height.toLocaleString('en-US'));

  function readPixel(event) {
    if (!outcome?.ok) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const x = Math.min(outcome.preview.width - 1, Math.floor(((event.clientX - rect.left) / rect.width) * outcome.preview.width));
    const y = Math.min(outcome.preview.height - 1, Math.floor(((event.clientY - rect.top) / rect.height) * outcome.preview.height));
    const read = previewReadout(outcome.preview, outcome.metadata, x, y);
    const where = read.x === undefined
      ? T.raster.columnRow(read.column + 1, read.row + 1)
      : `${number(read.x)}, ${number(read.y)}${read.epsg ? ` (EPSG:${read.epsg})` : ''}`;
    cursor = T.raster.at(read.value === null ? T.raster.noData : number(read.value), where);
  }

  onDestroy(() => {
    controller?.abort();
    exportController?.abort();
    remove();
  });
</script>

<div class="raster-panel">
  <p class="help">{T.raster.help}</p>
  <label class="import-button">
    <input type="file" class="sr-only" accept=".tif,.tiff,image/tiff" multiple onchange={(event) => choose(event.currentTarget.files)} />
    {T.raster.choose}
  </label>
  {#if loading}<p class="import-note" role="status">{T.raster.reading}</p>{/if}
  {#if problem}<p class="import-note bad" role="status">{problem}</p>{/if}

  {#if sources.length}
    <ul class="raster-files">
      {#each sources as source}
        <li><strong>{source.file.name}</strong>: {T.raster.size(source.metadata.width.toLocaleString('en-US'), source.metadata.height.toLocaleString('en-US'))}, {source.metadata.bands} {source.metadata.bands === 1 ? T.raster.band : T.raster.bands}{source.metadata.epsg ? `, EPSG:${source.metadata.epsg}` : ''}</li>
      {/each}
    </ul>
    <div class="table-scroll" tabindex="0" role="region" aria-label={T.raster.mappingLabel}>
      <table class="raster-map">
        <thead><tr><th scope="col">{T.raster.inputBand}</th><th scope="col">{T.raster.file}</th><th scope="col">{T.raster.bandNumber}</th></tr></thead>
        <tbody>
          {#each roles as role}
            <tr>
              <th scope="row">{role.title}</th>
              <td>
                <select aria-label={T.raster.fileFor(role.title)} value={assignments[role.name]?.source} onchange={(event) => setSource(role.name, event.currentTarget.value)}>
                  {#each sources as source, i}<option value={i}>{source.file.name}</option>{/each}
                </select>
              </td>
              <td>
                <select aria-label={T.raster.bandNumberFor(role.title)} value={assignments[role.name]?.band} onchange={(event) => setBand(role.name, event.currentTarget.value)}>
                  {#each Array(selected(role.name)?.metadata.bands ?? 0) as _, i}<option value={i}>{i + 1}</option>{/each}
                </select>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="actions">
      {#if running}
        <button type="button" class="quiet" onclick={() => controller?.abort()}>{T.raster.cancel}</button>
      {:else}
        <button type="button" class="primary" disabled={!ready || exporting} onclick={() => start()}>{T.raster.process}</button>
      {/if}
    </div>
    {#if running || total}
      <progress class="batch-progress" max={total || 1} value={completed} aria-label={T.raster.windowsDone}>{T.raster.progress(completed, total)}</progress>
    {/if}
  {/if}

  {#if outcome && !outcome.ok}
    <p class="import-note bad" role="status">{outcome.error.message}</p>
    {#if outcome.error.code === 'GRID_MISMATCH'}
      {#if roles.length === 2}
        <dl class="raster-grids">
          <div><dt>{roles[0].title}</dt><dd>{grid(outcome.error.details.left)}</dd></div>
          <div><dt>{roles[1].title}</dt><dd>{grid(outcome.error.details.right)}</dd></div>
        </dl>
      {/if}
      {#if canResample}
        <fieldset class="raster-resample">
          <legend>{T.raster.align}</legend>
          <label>{T.raster.method}
            <select value={resampling.method} onchange={(event) => (resampling.method = event.currentTarget.value)}>
              <option value="nearest">{T.raster.nearest}</option>
              <option value="bilinear">{T.raster.bilinear}</option>
            </select>
          </label>
          <label>{T.raster.outputGrid}
            <select value={resampling.target} onchange={(event) => (resampling.target = event.currentTarget.value)}>
              <option value="left">{selected(roles[0].name).file.name} — {grid(outcome.error.details.left)}</option>
              <option value="right">{selected(roles[1].name).file.name} — {grid(outcome.error.details.right)}</option>
            </select>
          </label>
          <button type="button" class="primary" onclick={() => start({ ...resampling })}>{T.raster.resample}</button>
        </fieldset>
      {:else}
        <p class="help">{roles.length > 2 ? T.raster.mustMatch : T.raster.cannotAlign}</p>
      {/if}
    {/if}
  {:else if outcome?.ok}
    {#if outcome.resampling}<p class="import-note" role="status">{T.raster.processedWith(outcome.resampling.method === 'nearest' ? T.raster.nearestNeighbor : T.raster.bilinearLower, outcome.resampling.target === 'left' ? roles[0].title : roles[1].title)}</p>{/if}
    <figure class="raster-preview">
      <canvas
        use:paint={{ preview: outcome.preview, min: outcome.summary.min, max: outcome.summary.max }}
        onpointermove={readPixel}
        onpointerleave={() => (cursor = '')}
        role="img"
        aria-label={T.raster.previewLabel(tool['x-raster'].output, number(outcome.summary.min), number(outcome.summary.max))}
      ></canvas>
      <figcaption>
        <span>{number(outcome.summary.min)}</span>
        <span>{number(outcome.summary.min === null ? null : outcome.summary.min < 0 && outcome.summary.max > 0 ? 0 : (outcome.summary.min + outcome.summary.max) / 2)}</span>
        <span>{number(outcome.summary.max)}</span>
      </figcaption>
    </figure>
    <figure class="raster-histogram">
      <figcaption>{T.raster.distribution(outcome.histogram.sampledPixels.toLocaleString('en-US'))}</figcaption>
      <div class="histogram-bars" role="img" aria-label={T.raster.histogramLabel(number(outcome.summary.min), number(outcome.summary.max), outcome.histogram.counts.length)}>
        {#each outcome.histogram.counts as count}<span style={`--bar: ${outcome.histogram.maxCount ? count / outcome.histogram.maxCount : 0}`} aria-hidden="true"></span>{/each}
      </div>
      <p class="sr-only">{T.raster.histogramValues}</p>
      <dl class="sr-only">
        {#each outcome.histogram.counts as count, i}
          <dt>{T.raster.range(number(outcome.histogram.edges[i]), number(outcome.histogram.edges[i + 1]))}</dt><dd>{T.raster.sampledPixels(count.toLocaleString('en-US'))}</dd>
        {/each}
      </dl>
    </figure>
    <dl class="raster-summary">
      <div><dt>{T.raster.mean}</dt><dd>{number(outcome.summary.mean)}</dd></div>
      <div><dt>{T.raster.validPixels}</dt><dd>{outcome.summary.validPixels.toLocaleString('en-US')}</dd></div>
      <div><dt>{T.raster.noDataPixels}</dt><dd>{outcome.summary.noDataPixels.toLocaleString('en-US')}</dd></div>
    </dl>
    <p class="cursor-readout" aria-live="polite">{cursor || T.raster.pointAt}</p>
    <div class="actions">
      {#if exporting}
        <button type="button" class="quiet" onclick={() => exportController?.abort()}>{T.raster.cancelDownload}</button>
      {:else}
        <button type="button" class="primary" onclick={download}>{T.raster.download}</button>
      {/if}
    </div>
    {#if exporting}
      <progress class="batch-progress" max={exportTotal || 1} value={exportCompleted} aria-label={T.raster.tilesWritten}>{T.raster.progress(exportCompleted, exportTotal)}</progress>
    {/if}
    <p class="help">{T.raster.limits}</p>
  {/if}
</div>
