// Asks GitHub for the download counts, for everyone who opens /stats. Vercel keeps
// the answer for five minutes, and keeps showing it when GitHub refuses to answer.
const REPOS = { Windows: "tawfiqueabrar/Drivon", Linux: "tawfiqueabrar/DriVon_Linux" };

async function releases(repo) {
  const answer = await fetch(`https://api.github.com/repos/${repo}/releases?per_page=100`, {
    headers: { Accept: "application/vnd.github+json", "User-Agent": "drivon-website" },
    signal: AbortSignal.timeout(8000),
  });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
  return (await answer.json()).map(({ tag_name, assets }) => ({
    tag_name,
    assets: assets.map(({ name, download_count }) => ({ name, download_count })),
  }));
}

export async function GET() {
  try {
    const [Windows, Linux] = await Promise.all([releases(REPOS.Windows), releases(REPOS.Linux)]);
    return Response.json({ at: Date.now(), Windows, Linux }, {
      headers: { "Cache-Control": "public, max-age=0, s-maxage=300, stale-if-error=2592000" },
    });
  } catch (problem) {
    console.error(problem.message);
    return Response.json({ error: "GitHub did not answer." }, { status: 503, headers: { "Cache-Control": "no-store" } });
  }
}
