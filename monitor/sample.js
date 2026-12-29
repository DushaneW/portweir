// A deterministic, offline-only fixture. The installer omits this file.
let seed = 126;
function noise() {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return seed / 4294967296;
}

const counters = {};
let total = 0;
let excess = 0;
for (let i = 0; i <= 180; i++) {
  const pulse = (a, b) => i >= a && i < b ? 0.65 + noise() * 0.35 : 0;
  const game = pulse(54, 68) * 4100 + pulse(68, 87) * 2250 + pulse(91, 94) * 1100;
  const web = pulse(128, 132) * 1800 + pulse(135, 144) * 2400;
  let matchedRate = 0;
  let excessRate = 0;
  let matchedBytes = 0;
  let excessBytes = 0;
  function add(name, rate, hits) {
    const row = counters[name] ??= {matched: 0, dropped: 0, excess: 0, reasons: {}};
    const packets = Math.round(rate) * 5;
    const size = name.startsWith("udp") ? 680 : 64;
    row.matched_bytes = (row.matched_bytes || 0) + packets * size;
    matchedBytes += row.matched_bytes;
    row.excess_bytes ??= 0;
    matchedRate += packets / 5;
    row.matched += packets;
    total += packets;
    for (const [label, value] of Object.entries(hits)) {
      const count = Math.round(value * 5);
      if (!count) continue;
      row.reasons[label] = (row.reasons[label] || 0) + count;
      row.excess += count;
      row.excess_bytes += count * size;
      row.dropped += count;
      excess += count;
      excessRate += count / 5;
    }
    excessBytes += row.excess_bytes;
  }
  add("udp_27015", 510 + noise()*242 + game, {bandwidth: game*0.46, pressure_ip: game*0.13});
  add("tcp_443", 310 + noise()*165 + web, {ip: web*0.37, connections_ip: web*0.06});
  add("udp_30120", 270 + noise()*72 + Math.sin(i/9)*110, {ip6: noise()*3});
  add("tcp_25565", 45 + noise()*23 + pulse(20,39)*180, {connections_ip: noise()*0.8});
  add("tcp_80", 16 + noise()*13 + pulse(130,135)*45, {});
  add("echo_all", 2 + noise()*4, {});
  samples.push({time: 50400 + i * 5, mode: "enforce", generation: 1,
    matched_bytes: matchedBytes, excess_bytes: excessBytes,
    matched: total, matched_pps: matchedRate, excess_pps: excessRate,
    dropped: excess, excess, services: structuredClone(counters)});
}
update();
