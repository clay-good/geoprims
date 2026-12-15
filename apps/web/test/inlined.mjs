// A Svelte component's source as the build compiles it: with the message
// catalog's words written back where the keys stand (scripts/inline-messages.mjs).
// Tests that check a component's words read this rather than the raw file.
import { readFileSync } from 'node:fs';
import { preprocess } from 'svelte/compiler';
import { inlineMessages } from '../scripts/inline-messages.mjs';

export async function inlined(path) {
  const file = path instanceof URL ? path.pathname : path;
  return (await preprocess(readFileSync(file, 'utf8'), [inlineMessages()], { filename: file })).code;
}
