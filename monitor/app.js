"use strict";

const el = id => document.getElementById(id);
const fmt = new Intl.NumberFormat("en", {maximumFractionDigits: 1});
const format = value => value == null ? "—" : fmt.format(value);
const clock = seconds => new Date(seconds * 1000).toISOString().slice(11, 19);
const ns = "http://www.w3.org/2000/svg";

let samples = [];
let series = [];
let minutes = 15;
let protocol = "all";
let selection = null;
let paused = false;
let timer;
const bandwidth = () => el("units").value === "bits";
const mbit = new Intl.NumberFormat("en", {maximumFractionDigits: 3});
const rateLabel = n => !bandwidth() || n == null ? format(n) : mbit.format(n);

function nameOf(key) {
  if (!key) return "All services";
  if (key === "ingress_local") return "Address lists";
  if (key === "echo_all") return "ICMP echo";
  const [kind, port] = key.split("_");
  return kind.toUpperCase() + " " + (port === "all" ? "fallback" : port);
}

function span(value) {
  const node = document.createElement("span");
  node.textContent = value;
  return node;
}

function percent(row) {
  return row.matched ? (100 * row.excess / row.matched).toFixed(2) + "%" : "—";
}

function reasons(rows) {
  const totals = new Map();
  for (const row of rows) {
    for (const [label, count] of Object.entries(row.reasons || {})) {
      const key = label.replace(/_ip6?$/, "");
      const name = {
        pressure: "Adaptive", connections: "Connections", ip: "Per address",
        ip6: "Per address", total: "Service rate", blocked: "Blocklist", bandwidth: "Byte rate",
        source_bytes: "Bytes per IP"
      }[key] || key;
      totals.set(name, (totals.get(name) || 0) + count);
    }
  }
  return [...totals].sort((a, b) => b[1] - a[1]);
}

function breakdown(latest) {
  const row = selection ? latest.services[selection] : latest;
  const rows = selection ? [row] : Object.values(latest.services);
  el("count").textContent = format(row.excess);
  el("share").textContent = row.matched ? percent(row) + " of matched" : "";
  el("dropped").textContent = format(row.dropped);
  const list = el("reasons");
  list.replaceChildren();
  const totals = reasons(rows);
  if (!totals.length) list.textContent = "No recorded limit hits";
  for (const [label, count] of totals) {
    const item = document.createElement("div");
    item.className = "reason";
    const bar = document.createElementNS(ns, "svg");
    const rect = document.createElementNS(ns, "rect");
    rect.setAttribute("height", "100%");
    rect.setAttribute("width", (100 * count / totals[0][1]) + "%");
    bar.append(rect);
    item.append(span(label), bar, span(format(count)));
    list.append(item);
  }
}

// Counters reset on apply. Keep gaps instead of connecting different tables.
function rates(data, key, bits = false) {
  if (!key && !bits) return data;
  return data.map((sample, index) => {
    const prev = data[index - 1];
    const a = key ? prev?.services[key] : prev;
    const b = key ? sample.services[key] : sample;
    const point = {time: sample.time, matched_pps: null, excess_pps: null};
    if (!a || !b || sample.matched_pps == null || prev.generation !== sample.generation) return point;
    const dt = sample.time - prev.time;
    if (dt <= 0 || dt > 20) return point;
    const matched = bits ? "matched_bytes" : "matched";
    const excess = bits ? "excess_bytes" : "excess";
    if (!(b[matched] >= a[matched] && b[excess] >= a[excess])) return point;
    const scale = (bits ? 8 / 1e6 : 1) / dt;
    point.matched_pps = (b[matched] - a[matched]) * scale;
    point.excess_pps = (b[excess] - a[excess]) * scale;
    return point;
  });
}

function readPoint(point, inspect = false) {
  const within = point.matched_pps == null || point.excess_pps == null
    ? null : Math.max(0, point.matched_pps - point.excess_pps);
  el("matched").textContent = rateLabel(within);
  el("excess").textContent = rateLabel(point.excess_pps);
  el("readout").textContent = inspect ? clock(point.time) + " UTC" : bandwidth() ? "Mbit / s" : "packets / s";
  el("cursor").setAttribute("d", inspect ? "M" + point.x + ",0v220" : "");
}

function drawChart(data) {
  const end = data.at(-1).time;
  const start = end - minutes * 60;
  const x = t => (t - start) * 1000 / (end - start);
  el("chart").setAttribute("aria-label", bandwidth() ? "Matched and excess Mbit per second" : "Matched and excess packets per second");
  series = rates(data, selection, bandwidth()).filter(s => s.time >= start).map(s => ({...s, x: x(s.time)}));
  const peak = Math.max(bandwidth() ? 0.004 : 4, ...series.map(s => s.matched_pps));
  const step = 10 ** Math.floor(Math.log10(peak)) / 2;
  const top = step * Math.ceil(peak / step);
  const ticks = [0, 1, 2, 3, 4];
  el("scale").replaceChildren(...ticks.map(i => span(rateLabel((4 - i) * top / 4))));
  el("times").replaceChildren(...ticks.map(i => span(clock(start + (end - start) * i / 4))));
  const width = 1000 * 5 / (end - start) * 0.84;
  for (const [id, key] of [["traffic", "matched_pps"], ["over", "excess_pps"]]) {
    const bars = series.map(s => {
      if (!s[key]) return "";
      const h = s[key] * 220 / top;
      return "M" + (s.x - width) + ",220v-" + h + "h" + width + "v" + h + "Z";
    });
    el(id).setAttribute("d", bars.join(""));
  }
  readPoint(series.at(-1));
}

function spark(data, key) {
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 180 28");
  svg.setAttribute("preserveAspectRatio", "none");
  const path = document.createElementNS(ns, "path");
  const points = rates(data, key, bandwidth());
  const max = Math.max(0.000001, ...points.map(p => p.matched_pps));
  const start = points.at(-1).time - minutes * 60;
  let command = "M";
  let d = "";
  for (const p of points) {
    if (p.time < start) continue;
    if (p.matched_pps == null) {
      command = "M";
      continue;
    }
    const x = 180 * (p.time - start) / (minutes * 60);
    d += command + x + "," + (26 - 24 * p.matched_pps / max);
    command = "L";
  }
  path.setAttribute("d", d);
  svg.append(path);
  return svg;
}

function inspect(key) {
  selection = selection === key ? null : key;
  update();
}

let order = "matched";
let descending = true;
for (const button of document.querySelectorAll("button[data-sort]")) {
  button.onclick = () => {
    descending = button.dataset.sort !== order || !descending;
    order = button.dataset.sort;
    document.querySelector("th[aria-sort]")?.removeAttribute("aria-sort");
    button.parentElement.setAttribute("aria-sort", descending ? "descending" : "ascending");
    update();
  };
}

function drawServices(data) {
  const body = document.querySelector("tbody");
  const focused = document.activeElement?.dataset.service;
  const query = el("search").value.trim().toLowerCase();
  const score = row => order === "ratio" ? row.excess / (row.matched || 1) : row[order];
  const rows = Object.entries(data.at(-1).services).sort(([a, x], [b, y]) =>
    (descending ? -1 : 1) * (score(x) - score(y)) || a.localeCompare(b)
  );
  body.replaceChildren();
  for (const [key, row] of rows) {
    if (protocol !== "all" && !key.startsWith(protocol + "_")) continue;
    if (!nameOf(key).toLowerCase().includes(query)) continue;
    const tr = body.insertRow();
    const button = document.createElement("button");
    button.dataset.service = key;
    button.setAttribute("aria-pressed", String(key === selection));
    const [kind, port] = nameOf(key).split(" ");
    button.append(span(kind), port);
    if (key === "ingress_local") button.textContent = nameOf(key);
    tr.insertCell().append(button);
    if (focused === key) button.focus({preventScroll: true});
    tr.classList.toggle("selected", key === selection);
    tr.addEventListener("click", () => inspect(key));
    tr.insertCell().append(spark(data, key));
    tr.insertCell().textContent = format(row.matched);
    tr.insertCell().textContent = format(row.excess);
    tr.insertCell().textContent = percent(row);
    tr.insertCell().textContent = reasons([row])[0]?.[0] || "—";
  }
  el("empty").hidden = body.rows.length > 0;
}

let visibleEvents = [];
el("eventView").onchange = () => { if (samples.length) drawEvents(); };

function drawEvents() {
  const query = el("search").value.trim().toLowerCase();
  const start = samples.at(-1).time - minutes * 60;
  visibleEvents = limitEvents(samples, start).filter(({service}) =>
    (!selection || service === selection) &&
    (protocol === "all" || service.startsWith(protocol + "_")) &&
    nameOf(service).toLowerCase().includes(query)
  );
  if (el("eventView").value === "dropped") visibleEvents = visibleEvents.filter(e => e.dropped > 0);
  if (el("eventView").value === "peak") visibleEvents.sort((a,b) => b.peak - a.peak);
  const body = el("historyRows");
  body.replaceChildren();
  for (const e of visibleEvents) {
    const row = body.insertRow();
    const cells = [clock(e.start) + " – " + clock(e.end), nameOf(e.service), e.mode,
      format(e.excess), format(e.dropped), format(e.peak)];
    for (const value of cells) row.insertCell().textContent = value;
  }
  el("eventCount").textContent = visibleEvents.length + " / " + minutes + " min";
  el("export").disabled = !visibleEvents.length;
  el("noEvents").hidden = visibleEvents.length > 0;
  el("noEvents").textContent = samples.length < 2 ? "Waiting for samples" : "No recorded excess in this view";
}

el("export").onclick = () => {
  const blob = new Blob([eventsCsv(visibleEvents)], {type: "text/csv;charset=utf-8"});
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  const prefix = location.protocol === "file:" ? "sample" : "portweir";
  link.download = prefix + "-limits-" + samples.at(-1).time + ".csv";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
};

function update() {
  if (!samples.length) return;
  const latest = samples.at(-1);
  if (!latest.services[selection]) selection = null;
  el("scope").textContent = nameOf(selection);
  el("reset").hidden = !selection;
  el("mode").textContent = paused ? "Paused" : latest.mode === "enforce" ? "Enforcing" : "Observing";
  el("mode").dataset.state = latest.mode;
  el("stamp").textContent = clock(latest.time) + " UTC";
  el("window").textContent = "Last " + minutes + " min";
  const data = samples.filter(s => s.time >= latest.time - minutes * 60 - 20);
  drawChart(data);
  breakdown(latest);
  drawServices(data);
  drawEvents();
}

function controls(id, onChange) {
  const buttons = el(id).querySelectorAll("button");
  for (const button of buttons) {
    button.addEventListener("click", () => {
      for (const b of buttons) b.setAttribute("aria-pressed", String(b === button));
      onChange(button.dataset.value);
      update();
    });
  }
}

controls("period", value => { minutes = Number(value); });
controls("protocol", value => { protocol = value; selection = null; });
el("reset").onclick = () => inspect(null);
el("units").onchange = update;
el("search").oninput = () => { selection = null; update(); };
el("chart").onpointermove = event => {
  if (!series.length) return;
  const rect = event.currentTarget.getBoundingClientRect();
  const x = (event.clientX - rect.left) * 1000 / rect.width;
  const nearest = series.reduce((a,b) => Math.abs(a.x - x) < Math.abs(b.x - x) ? a : b);
  if (Math.abs(nearest.x - x) < 12) readPoint(nearest, true);
  else readPoint(series.at(-1));
};
el("chart").onpointerleave = () => { if (series.length) readPoint(series.at(-1)); };

let request;
async function refresh() {
  request = new AbortController();
  const controller = request;
  const timeout = setTimeout(() => controller.abort(), 4000);
  try {
    const response = await fetch("/api/history", {signal: controller.signal});
    if (!response.ok) throw Error("offline");
    const data = await response.json();
    if (controller !== request || paused) return;
    samples = data;
    update();
  } catch {
    if (controller !== request || paused) return;
    samples = [];
    series = [];
    el("mode").textContent = "Offline";
    visibleEvents = [];
    el("export").disabled = true;
    el("historyRows").replaceChildren();
    el("eventCount").textContent = "";
    el("noEvents").hidden = false;
    el("noEvents").textContent = "History unavailable";
    el("mode").dataset.state = "offline";
    el("stamp").textContent = "";
    document.querySelector("tbody").replaceChildren();
    for (const id of ["matched", "excess", "count", "dropped"]) el(id).textContent = "—";
    for (const id of ["traffic","over","cursor"]) el(id).removeAttribute("d");
    for (const id of ["scale","times","share","reasons"]) el(id).replaceChildren();
    el("readout").textContent = "No data";
  } finally {
    clearTimeout(timeout);
    if (!paused && controller === request) timer = setTimeout(refresh, 5000);
  }
}

el("pause").onclick = () => {
  paused = !paused;
  el("pause").setAttribute("aria-pressed", String(paused));
  el("pause").textContent = paused ? "Resume" : "Pause";
  clearTimeout(timer);
  request?.abort();
  update();
  if (!paused) refresh();
};

if (location.protocol === "file:") {
  el("demo").hidden = false;
  el("pause").hidden = true;
  document.querySelector("nav").hidden = true;
  const script = document.createElement("script");
  script.src = "sample.js";
  document.head.append(script);
} else {
  refresh();
}
