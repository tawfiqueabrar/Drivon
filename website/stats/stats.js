// Shows how often the installer was downloaded, from GitHub's own public count.
const SYSTEMS = [
  { name: "Windows", repo: "tawfiqueabrar/Drivon", files: /\.msi$/ },
  { name: "Linux", repo: "tawfiqueabrar/DriVon_Linux", files: /\.(deb|tar\.gz)$/ },
];
// Our own test downloads before the Windows launch, left out of the count.
const TESTS = { "Windows v0.3.0": 3 };

const $ = (id) => document.getElementById(id);
const say = (n) => n.toLocaleString("en");
const when = (at) => new Date(at).toLocaleString("en", { dateStyle: "medium", timeStyle: "short" });

function saved() {
  try { return JSON.parse(localStorage.getItem("drivon-downloads")); } catch { return null; }
}

// What this browser saw last time. Read once, so "Count again" keeps comparing with it.
const last = saved();

async function json(address) {
  const answer = await fetch(address, { cache: "no-store" });
  if (!answer.ok) throw new Error(`${address} answered ${answer.status}`);
  return answer.json();
}

// The site's own copy of the count (api/downloads.mjs). GitHub allows each visitor only a few
// looks an hour, so it is asked directly only when the copy can't be had.
async function releases() {
  try {
    return await json("/api/downloads");
  } catch {
    const [Windows, Linux] = await Promise.all(SYSTEMS.map(({ repo }) => json(`https://api.github.com/repos/${repo}/releases?per_page=100`)));
    return { at: Date.now(), Windows, Linux };
  }
}

function tally(found) {
  const versions = SYSTEMS.flatMap(({ name, files }) => found[name].map((release) => {
    const version = `${name} ${release.tag_name}`;
    const all = release.assets.filter((file) => files.test(file.name)).reduce((sum, file) => sum + file.download_count, 0);
    return { name: version, downloads: Math.max(0, all - (TESTS[version] || 0)) };
  }));
  return { at: found.at, versions, total: versions.reduce((sum, version) => sum + version.downloads, 0) };
}

function show({ at, versions = [], total }) {
  $("total").textContent = say(total);
  $("counted").textContent = `Counted ${when(at)}.`;
  $("versions").replaceChildren(...versions.map((version) => {
    const row = document.createElement("li");
    const name = document.createElement("span");
    const downloads = document.createElement("span");
    name.textContent = version.name;
    downloads.textContent = say(version.downloads);
    row.append(name, downloads);
    return row;
  }));
}

async function count() {
  $("again").disabled = true;
  try {
    const now = tally(await releases());
    show(now);
    $("since").textContent = last ? `${say(Math.max(0, now.total - last.total))} new since ${when(last.at)}` : "";
    try { localStorage.setItem("drivon-downloads", JSON.stringify(now)); } catch {}
  } catch {
    const before = saved();
    if (before) show(before);
    else $("total").textContent = "–";
    $("since").textContent = before ? "GitHub is not answering now. This is the last count." : "GitHub is not answering now. Try again later.";
  }
  $("again").disabled = false;
}

const tests = Object.values(TESTS).reduce((sum, n) => sum + n, 0);
$("left-out").textContent = `${tests} test downloads from before the Windows launch are left out.`;
$("again").addEventListener("click", count);
count();
