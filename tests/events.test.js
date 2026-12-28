const test = require("node:test");
const assert = require("node:assert/strict");
const {limitEvents, eventsCsv} = require("../monitor/events.js");

function sample(time, excess, overrides = {}) {
  return {
    time, generation: 1, mode: "observe", excess_pps: 0,
    services: {tcp_443: {excess, dropped: 0}},
    ...overrides
  };
}

test("groups adjacent intervals and computes peak using elapsed seconds", () => {
  const items = [sample(0, 3), sample(5, 13), sample(15, 23), sample(20, 23), sample(25, 30)];
  const events = limitEvents(items, 0);
  assert.equal(events.length, 2);
  assert.deepEqual(events[1], {
    service: "tcp_443", mode: "observe", start: 0, end: 15, peak: 2, excess: 20, dropped: 0
  });
  assert.equal(limitEvents(items, 16).length, 1);
});

test("does not count resets, missing data or mode changes", () => {
  for (const second of [sample(5, 1), sample(5, 50, {generation: 2}),
    sample(5, 50, {excess_pps: null}), sample(5, 50, {mode: "enforce"}), sample(21, 100)]) {
    assert.deepEqual(limitEvents([sample(0, 5), second], 0), []);
  }
});

test("keeps services independent and exports UTC timestamps", () => {
  const data = [0, 5].map(time => sample(time, 0, {
    mode: "enforce", services: {
      udp_27015: {excess: time, dropped: time},
      tcp_443: {excess: time * 2, dropped: time * 2}
    }
  }));
  const events = limitEvents(data, 0);
  assert.equal(events.length, 2);
  const csv = eventsCsv(events).trim().split("\r\n");
  assert.equal(csv[1], "1970-01-01T00:00:00.000Z,1970-01-01T00:00:05.000Z,tcp_443,enforce,10,10,2.00");
});
