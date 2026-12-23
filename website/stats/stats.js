// Shows how often the installer was downloaded, from GitHub's own public count.
const RELEASES = "https://api.github.com/repos/tawfiqueabrar/Drivon/releases?per_page=100";
// Our own test downloads before the launch, left out of the count.
const TESTS = { "v0.3.0": 3 };

const $ = (id) => document.getElementById(id);
const say = (n) => n.toLocaleString("en");

// What this browser saw last time. Read once, so "Count again" keeps comparing with it.
let last = null;
try { last = JSON.parse(localStorage.getItem("drivon-downloads")); } catch {}

async function count() {
  $("again").disabled = true;
  try {
    const answer = await fetch(RELEASES, { cache: "no-store" });
    if (answer.status === 404) throw new Error("GitHub shows the count once the repository is public.");
    if (answer.status === 403 || answer.status === 429) throw new Error("GitHub allows only so many looks an hour. Try again later.");
    if (!answer.ok) throw new Error("GitHub did not answer. Try again in a minute.");
    const versions = (await answer.json()).map((release) => {
      const all = release.assets.filter((file) => file.name.endsWith(".msi")).reduce((sum, file) => sum + file.download_count, 0);
      return { name: release.tag_name, downloads: Math.max(0, all - (TESTS[release.tag_name] || 0)) };
    });
    const total = versions.reduce((sum, version) => sum + version.downloads, 0);

    $("total").textContent = say(total);
    $("since").textContent = last ? `${say(Math.max(0, total - last.total))} new since ${new Date(last.at).toLocaleString("en", { dateStyle: "medium", timeStyle: "short" })}` : "";
    $("versions").replaceChildren(...versions.map((version) => {
      const row = document.createElement("li");
      const name = document.createElement("span");
      const downloads = document.createElement("span");
      name.textContent = version.name;
      downloads.textContent = say(version.downloads);
      row.append(name, downloads);
      return row;
    }));
    const tests = Object.values(TESTS).reduce((sum, n) => sum + n, 0);
    $("left-out").textContent = `${tests} test downloads from before the launch are left out.`;
    try { localStorage.setItem("drivon-downloads", JSON.stringify({ total, at: Date.now() })); } catch {}
  } catch (problem) {
    $("total").textContent = "–";
    $("since").textContent = problem instanceof TypeError ? "No connection to GitHub. Try again in a minute." : problem.message;
  }
  $("again").disabled = false;
}

$("again").addEventListener("click", count);
count();
