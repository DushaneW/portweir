const el = id => document.getElementById(id);
const format = new Intl.NumberFormat("en", {maximumFractionDigits: 1});
const clock = t => new Date(t * 1000).toLocaleTimeString();

function chart(samples) {
  const peak = Math.max(1, ...samples.map(s => s.matched_pps));
  const start = samples[0].time;
  const end = samples.at(-1).time;
  for (const [id, key] of [["traffic", "matched_pps"], ["over", "excess_pps"]]) {
    const points = samples.map((s, i) => {
      if (s[key] == null) return "";
      const command = samples[i - 1]?.[key] == null ? "M" : "L";
      const x = 900 * (s.time - start) / Math.max(1, end - start);
      const y = 145 - 140 * s[key] / peak;
      return command + x + " " + y;
    });
    el(id).setAttribute("d", points.join(" "));
  }
  el("range").textContent = clock(start) + " – " + clock(end);
}

async function refresh() {
  try {
    const response = await fetch("/api/history", {signal: AbortSignal.timeout(4000)});
    if (!response.ok) throw Error("offline");
    const samples = await response.json();
    const latest = samples.at(-1);
    el("mode").textContent = latest.mode;
    el("stamp").textContent = clock(latest.time);
    for (const field of ["matched", "excess"]) {
      const rate = latest[field + "_pps"];
      el(field).textContent = rate == null ? "—" : format.format(rate);
    }
    el("dropped").textContent = format.format(latest.dropped);
    chart(samples);
    const body = document.querySelector("tbody");
    body.replaceChildren();
    for (const [name, row] of Object.entries(latest.services)) {
      const tr = body.insertRow();
      tr.insertCell().textContent = name.replace("_", " ");
      for (const field of ["matched", "excess", "dropped"]) {
        const td = tr.insertCell();
        td.textContent = format.format(row[field]);
        if (field === "excess" && row[field]) td.className = "alert";
      }
    }
  } catch {
    el("mode").textContent = "Offline";
    el("stamp").textContent = "Data unavailable";
    document.querySelector("tbody").replaceChildren();
    for (const id of ["matched", "excess", "dropped"]) el(id).textContent = "—";
    for (const id of ["traffic", "over"]) el(id).removeAttribute("d");
    el("range").textContent = "";
  }
  setTimeout(refresh, 5000);
}
refresh();
