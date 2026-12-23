// @ts-check
// How loud a clip is at each moment. It reads the file by itself and leaves the sound alone.

const EACH_S = 0.04;

/** The loudness of each short piece, from 0 to 1 for the loudest one. @param {Float32Array} samples @param {number} rate */
export function pieces(samples, rate) {
  const size = Math.max(1, Math.round(rate * EACH_S)), all = [];
  for (let from = 0; from < samples.length; from += size) {
    let sum = 0;
    const to = Math.min(samples.length, from + size);
    for (let i = from; i < to; i++) sum += samples[i] ** 2;
    all.push(Math.sqrt(sum / (to - from)));
  }
  const most = all.reduce((a, b) => Math.max(a, b), 0);
  return all.map((one) => (most ? one / most : 0));
}

/** Gives a way to know how loud it is at a time in seconds. @param {string} url */
export async function loudness(url) {
  const file = await (await fetch(url)).arrayBuffer();
  const clip = await new OfflineAudioContext(1, 1, 16000).decodeAudioData(file);
  const all = pieces(clip.getChannelData(0), clip.sampleRate);
  return (/** @type {number} */ seconds) => all[Math.floor(seconds / EACH_S)] ?? 0;
}
