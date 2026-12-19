"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const { compareAnnotations } = require("./annotation-benchmark.js");

const options = { earliestSeconds: 0, latestSeconds: 0.2, pitchToleranceCents: 50 };
const note = (onset_seconds, pitch_hz, certainty = "certain", end_seconds = null) => ({ onset_seconds, pitch_hz, certainty, end_seconds });
const start = (sample, pitch_hz) => ({ sample, pitch_hz, phase: "start" });

test("matches notes one-to-one and reports duplicate and wrong-pitch starts", () => {
  const result = compareAnnotations([note(1, 100), note(2, 200)], [start(1100, 100), start(1150, 100), start(2100, 220)], 1000, options);
  assert.equal(result.matches.length, 1);
  assert.deepEqual(result.missedNotes, [1]);
  assert.deepEqual(result.unmatchedDetections, [1, 2]);
  assert.equal(result.precision, 1 / 3);
  assert.equal(result.recall, 1 / 2);
  assert.ok(Math.abs(result.matches[0].delaySeconds - 0.1) < 1e-10);
});

test("reassigns ambiguous detections to maximize the number of matches", () => {
  const result = compareAnnotations([note(1, 100), note(1.1, 100)], [start(1110, 100), start(1020, 100)], 1000, options);
  assert.equal(result.matches.length, 2);
  assert.deepEqual(result.missedNotes, []);
  assert.deepEqual(result.unmatchedDetections, []);
});

test("excludes uncertain regions without hiding a certain match", () => {
  const result = compareAnnotations([note(1, 100, "uncertain", 1.5), note(1.1, 200)], [start(1150, 200), start(1300, 300), start(1800, 300)], 1000, options);
  assert.equal(result.matches.length, 1);
  assert.deepEqual(result.ignoredDetections, [1]);
  assert.deepEqual(result.unmatchedDetections, [2]);
  assert.equal(result.uncertainNotes, 1);
});

test("handles empty inputs and validates thresholds", () => {
  const result = compareAnnotations([], [{ sample: 0, pitch_hz: 100, phase: "end" }], 1000, options);
  assert.equal(result.precision, null);
  assert.equal(result.recall, null);
  assert.throws(() => compareAnnotations([], [], 1000, { ...options, earliestSeconds: 1 }), /Invalid/);
});

test("uses only starts and includes configured time and pitch boundaries", () => {
  const result = compareAnnotations([note(1, 100)], [
    { sample: 1000, pitch_hz: 100, phase: "sustain" },
    start(1000, 100 * 2 ** (50 / 1200)),
    { sample: 1100, pitch_hz: 100, phase: "end" },
  ], 1000, options);
  assert.equal(result.matches.length, 1);
  assert.equal(result.matches[0].eventIndex, 1);
  assert.ok(Math.abs(result.matches[0].centsError - 50) < 1e-9);
  assert.equal(result.precision, 1);
  assert.equal(result.recall, 1);
  const outside = compareAnnotations([note(1, 100)], [start(1000, 100 * 2 ** (50.001 / 1200))], 1000, options);
  assert.equal(outside.matches.length, 0);
});

test("reports undefined precision without starts and undefined recall without labels", () => {
  const missing = compareAnnotations([note(1, 100)], [], 1000, options);
  assert.equal(missing.precision, null);
  assert.equal(missing.recall, 0);
  const unlabelled = compareAnnotations([], [start(1000, 100)], 1000, options);
  assert.equal(unlabelled.precision, 0);
  assert.equal(unlabelled.recall, null);
});