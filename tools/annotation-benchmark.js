"use strict";

/** Compare manual notes to detector starts using maximum-cardinality one-to-one matching. AI_CODE */
function compareAnnotations(notes, events, sampleRate, options) {
  const { earliestSeconds, latestSeconds, pitchToleranceCents } = options;
  if (!Number.isFinite(sampleRate) || sampleRate <= 0 || !Number.isFinite(earliestSeconds) || !Number.isFinite(latestSeconds) || earliestSeconds > latestSeconds || !Number.isFinite(pitchToleranceCents) || pitchToleranceCents < 0) {
    throw new Error("Invalid comparison thresholds or sample rate.");
  }
  const certain = notes.map((note, index) => ({ note, index })).filter(item => item.note.certainty === "certain");
  const uncertain = notes.filter(note => note.certainty === "uncertain");
  const starts = events.map((event, index) => ({ event, index, time: event.sample / sampleRate })).filter(item => item.event.phase === "start");
  const candidates = certain.map(({ note }) => starts.map((start, index) => {
    const delay = start.time - note.onset_seconds;
    const cents = 1200 * Math.log2(start.event.pitch_hz / note.pitch_hz);
    return { index, delay, cents };
  }).filter(candidate => Number.isFinite(candidate.cents) && candidate.delay >= earliestSeconds - 1e-9 && candidate.delay <= latestSeconds + 1e-9 && Math.abs(candidate.cents) <= pitchToleranceCents + 1e-9)
    .sort((left, right) => Math.abs(left.delay) - Math.abs(right.delay) || Math.abs(left.cents) - Math.abs(right.cents) || left.index - right.index));
  const owner = Array(starts.length).fill(-1);

  /** Reassign earlier matches as needed to maximize the number of matched notes. AI_CODE */
  function assign(noteIndex, visited) {
    for (const candidate of candidates[noteIndex]) {
      if (visited[candidate.index]) continue;
      visited[candidate.index] = true;
      if (owner[candidate.index] === -1 || assign(owner[candidate.index], visited)) {
        owner[candidate.index] = noteIndex;
        return true;
      }
    }
    return false;
  }
  for (let index = 0; index < certain.length; index++) assign(index, Array(starts.length).fill(false));

  const matches = [], unmatchedDetections = [], ignoredDetections = [];
  const matchedNotes = new Set();
  owner.forEach((noteIndex, startIndex) => {
    const start = starts[startIndex];
    if (noteIndex !== -1) {
      const { note, index } = certain[noteIndex];
      matchedNotes.add(index);
      matches.push({ noteIndex: index, eventIndex: start.index, delaySeconds: start.time - note.onset_seconds, centsError: 1200 * Math.log2(start.event.pitch_hz / note.pitch_hz) });
    } else if (uncertain.some(note => start.time >= note.onset_seconds + earliestSeconds && start.time <= (note.end_seconds ?? note.onset_seconds) + latestSeconds)) {
      ignoredDetections.push(start.index);
    } else {
      unmatchedDetections.push(start.index);
    }
  });
  const missedNotes = certain.filter(item => !matchedNotes.has(item.index)).map(item => item.index);
  const precision = matches.length + unmatchedDetections.length ? matches.length / (matches.length + unmatchedDetections.length) : null;
  const recall = certain.length ? matches.length / certain.length : null;
  return { matches, missedNotes, unmatchedDetections, ignoredDetections, uncertainNotes: uncertain.length, precision, recall };
}

if (typeof module !== "undefined") module.exports = { compareAnnotations };