"use strict";

// An event is a continuous run of samples with new excess packets on one rule.
function limitEvents(samples, start) {
  const events = [];
  let active = new Map();
  for (let i = 1; i < samples.length; i++) {
    const a = samples[i - 1];
    const b = samples[i];
    const dt = b.time - a.time;
    const next = new Map();
    if (a.time >= start && dt > 0 && dt <= 20 && b.excess_pps != null &&
        a.generation === b.generation && a.mode === b.mode) {
      for (const [service, row] of Object.entries(b.services)) {
        const prev = a.services[service];
        if (!prev || row.excess <= prev.excess || row.dropped < prev.dropped) continue;
        const delta = row.excess - prev.excess;
        let event = active.get(service);
        if (!event) {
          event = {service, mode: b.mode, start: a.time, peak: 0, excess: 0, dropped: 0};
          events.push(event);
        }
        event.end = b.time;
        event.peak = Math.max(event.peak, delta / dt);
        event.excess += delta;
        event.dropped += row.dropped - prev.dropped;
        next.set(service, event);
      }
    }
    active = next;
  }
  return events.sort((a, b) => b.end - a.end || b.excess - a.excess);
}

function eventsCsv(events) {
  const iso = time => new Date(time * 1000).toISOString();
  const rows = ["start_utc,end_utc,service,mode,excess_packets,dropped_packets,peak_excess_pps"];
  for (const e of events) {
    if (!/^[a-z][a-z0-9_]*$/.test(e.service) || !["observe", "enforce"].includes(e.mode)) continue;
    rows.push([iso(e.start), iso(e.end), e.service, e.mode, e.excess, e.dropped, e.peak.toFixed(2)].join(","));
  }
  return rows.join("\r\n") + "\r\n";
}

if (typeof module !== "undefined") module.exports = {limitEvents, eventsCsv};
