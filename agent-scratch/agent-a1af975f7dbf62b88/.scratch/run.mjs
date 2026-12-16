const { nodeHost } = await import('../packages/runtime/src/node.mjs');
const h = nodeHost('./dist/wasm');
const [id, input, opts] = process.argv.slice(2);
const r = JSON.parse(await h.invoke(id, input, ...(opts ? [opts] : [])));
console.log(JSON.stringify(r, null, 1).slice(0, 6000));
