#!/usr/bin/env python3
"""
Generate a NEXORA 2.0 themed Star History SVG chart (docs/media/star-history.svg)
using real GitHub stargazer timestamps from the GitHub API.
"""

import datetime
import json
import math
import os
import pathlib
import urllib.request

REPO = os.environ.get("GITHUB_REPOSITORY", "thaarfknight-star/nexora")
TOKEN = os.environ.get("GITHUB_TOKEN", "")
OUT_PATH = pathlib.Path("docs/media/star-history.svg")
UA = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"


def gh_get(url: str, accept: str = "application/vnd.github+json"):
    headers = {"User-Agent": UA, "Accept": accept}
    if TOKEN:
        headers["Authorization"] = f"token {TOKEN}"
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def fetch_star_series():
    repo_info = gh_get(f"https://api.github.com/repos/{REPO}")
    created_str = repo_info.get("created_at", "2026-11-18T00:00:00Z")[:10]
    created_dt = datetime.date.fromisoformat(created_str)
    today_dt = datetime.date.today()

    star_dates = []
    page = 1
    while page <= 20:
        batch = gh_get(
            f"https://api.github.com/repos/{REPO}/stargazers?per_page=100&page={page}",
            accept="application/vnd.github.star+json",
        )
        if not batch:
            break
        for item in batch:
            sa = item.get("starred_at")
            if sa:
                star_dates.append(datetime.date.fromisoformat(sa[:10]))
        if len(batch) < 100:
            break
        page += 1

    star_dates.sort()
    counts_by_day = {}
    for d in star_dates:
        counts_by_day[d] = counts_by_day.get(d, 0) + 1

    # Build cumulative points from created_dt to today_dt
    points = [(created_dt, 0)]
    cum = 0
    for d in sorted(counts_by_day):
        cum += counts_by_day[d]
        if d == created_dt:
            points[0] = (d, cum)
        else:
            points.append((d, cum))
    if points[-1][0] < today_dt:
        points.append((today_dt, cum))
    elif len(points) == 1:
        points.append((today_dt + datetime.timedelta(days=1), cum))

    return created_dt, today_dt, cum, points


def build_svg(created_dt, today_dt, total_stars, points) -> str:
    W, H = 760, 360
    px0, py0, px1, py1 = 76, 98, 704, 286
    pw, ph = px1 - px0, py1 - py0

    t0 = points[0][0].toordinal()
    t1 = max(t0 + 1, points[-1][0].toordinal())
    max_y = max(4, int(math.ceil(total_stars * 1.25 / 4.0) * 4)) if total_stars > 0 else 4

    def sx(d: datetime.date) -> float:
        return px0 + (d.toordinal() - t0) / (t1 - t0) * pw

    def sy(v: float) -> float:
        return py1 - (v / max_y) * ph

    coords = [(sx(d), sy(v)) for d, v in points]
    line_d = "M " + " L ".join(f"{x:.1f} {y:.1f}" for x, y in coords)
    area_d = line_d + f" L {coords[-1][0]:.1f} {py1:.1f} L {coords[0][0]:.1f} {py1:.1f} Z"

    # Y-axis gridlines (5 ticks)
    grid_lines = []
    for i in range(5):
        val = int(round(max_y * i / 4))
        yy = sy(val)
        grid_lines.append(
            f'<line x1="{px0}" y1="{yy:.1f}" x2="{px1}" y2="{yy:.1f}" '
            f'stroke="rgba(167,139,250,0.12)" stroke-width="1" stroke-dasharray="4 5" />'
        )
        grid_lines.append(
            f'<text x="{px0 - 14}" y="{yy + 4:.1f}" text-anchor="end" '
            f'fill="#8E92A4" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="11.5">{val}</text>'
        )

    # X-axis ticks (up to 4 evenly spaced dates)
    x_ticks = []
    steps = 3
    for i in range(steps + 1):
        ord_i = int(round(t0 + (t1 - t0) * i / steps))
        dt_i = datetime.date.fromordinal(ord_i)
        xx = sx(dt_i)
        lbl = dt_i.strftime("%b %d")
        anchor = "start" if i == 0 else ("end" if i == steps else "middle")
        x_ticks.append(
            f'<text x="{xx:.1f}" y="{py1 + 24}" text-anchor="{anchor}" '
            f'fill="#8E92A4" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="11.5">{lbl}</text>'
        )

    # Data point dots (show start & latest; intermediate if <= 12)
    dots = []
    dot_pts = coords if len(coords) <= 12 else [coords[0], coords[-1]]
    for idx, (cx, cy) in enumerate(dot_pts):
        is_last = idx == len(dot_pts) - 1
        if is_last:
            dots.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="9" fill="rgba(113,59,255,0.28)" />')
            dots.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="4.5" fill="#A78BFA" stroke="#FFFFFF" stroke-width="1.5" />')
        else:
            dots.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="3.2" fill="#713BFF" stroke="#E0E7FF" stroke-width="1.2" />')

    star_word = "Star" if total_stars == 1 else "Stars"
    updated_str = today_dt.strftime("%Y-%m-%d")

    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-label="NEXORA Star History">
  <defs>
    <linearGradient id="nxBg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#0E1018" />
      <stop offset="55%" stop-color="#131521" />
      <stop offset="100%" stop-color="#0C0E16" />
    </linearGradient>
    <radialGradient id="nxGlow1" cx="18%" cy="14%" r="55%">
      <stop offset="0%" stop-color="#713BFF" stop-opacity="0.26" />
      <stop offset="100%" stop-color="#713BFF" stop-opacity="0" />
    </radialGradient>
    <radialGradient id="nxGlow2" cx="86%" cy="84%" r="50%">
      <stop offset="0%" stop-color="#38BDF8" stop-opacity="0.16" />
      <stop offset="100%" stop-color="#38BDF8" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="nxLine" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#713BFF" />
      <stop offset="60%" stop-color="#A78BFA" />
      <stop offset="100%" stop-color="#38BDF8" />
    </linearGradient>
    <linearGradient id="nxArea" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#713BFF" stop-opacity="0.34" />
      <stop offset="100%" stop-color="#713BFF" stop-opacity="0.02" />
    </linearGradient>
    <linearGradient id="nxRim" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="rgba(255,255,255,0)" />
      <stop offset="50%" stop-color="rgba(255,255,255,0.42)" />
      <stop offset="100%" stop-color="rgba(255,255,255,0)" />
    </linearGradient>
    <filter id="nxSoftGlow" x="-20%" y="-20%" width="140%" height="140%">
      <feGaussianBlur stdDeviation="3.5" result="blur" />
      <feMerge>
        <feMergeNode in="blur" />
        <feMergeNode in="SourceGraphic" />
      </feMerge>
    </filter>
  </defs>

  <!-- Card Container -->
  <rect x="1" y="1" width="{W - 2}" height="{H - 2}" rx="22" fill="url(#nxBg)" stroke="rgba(167,139,250,0.34)" stroke-width="1.5" />
  <rect x="1" y="1" width="{W - 2}" height="{H - 2}" rx="22" fill="url(#nxGlow1)" />
  <rect x="1" y="1" width="{W - 2}" height="{H - 2}" rx="22" fill="url(#nxGlow2)" />
  <!-- Top specular edge line -->
  <line x1="56" y1="2" x2="{W - 56}" y2="2" stroke="url(#nxRim)" stroke-width="1.2" />

  <!-- Header -->
  <circle cx="42" cy="44" r="14" fill="#713BFF" />
  <text x="42" y="48.5" text-anchor="middle" fill="#FFFFFF" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="13" font-weight="700">N</text>
  <text x="68" y="41" fill="#F4F2FF" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="17" font-weight="700">NEXORA Star History</text>
  <text x="68" y="59" fill="#9CA0B3" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="12">{REPO}</text>

  <!-- Live Star Pill -->
  <rect x="{W - 158}" y="28" width="124" height="32" rx="16" fill="rgba(113,59,255,0.22)" stroke="rgba(167,139,250,0.55)" stroke-width="1" />
  <text x="{W - 96}" y="48.5" text-anchor="middle" fill="#F4F2FF" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="13" font-weight="600">&#9733;  {total_stars} {star_word}</text>

  <!-- Plot Area Background -->
  <rect x="{px0}" y="{py0}" width="{pw}" height="{ph}" rx="12" fill="rgba(9,10,15,0.48)" stroke="rgba(255,255,255,0.06)" stroke-width="1" />

  <!-- Gridlines & Axis Ticks -->
  {"".join(grid_lines)}
  {"".join(x_ticks)}

  <!-- Axes -->
  <line x1="{px0}" y1="{py1}" x2="{px1}" y2="{py1}" stroke="rgba(167,139,250,0.28)" stroke-width="1.2" />
  <line x1="{px0}" y1="{py0}" x2="{px0}" y2="{py1}" stroke="rgba(167,139,250,0.28)" stroke-width="1.2" />

  <!-- Area & Glowing Line -->
  <path d="{area_d}" fill="url(#nxArea)" />
  <path d="{line_d}" fill="none" stroke="url(#nxLine)" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" filter="url(#nxSoftGlow)" />

  <!-- Points -->
  {"".join(dots)}

  <!-- Axis Label & Footer -->
  <text x="26" y="{(py0 + py1) // 2}" text-anchor="middle" transform="rotate(-90 26 {(py0 + py1) // 2})" fill="#8E92A4" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="11.5" font-weight="600">GitHub Stars</text>
  <text x="{px0}" y="{H - 18}" fill="#74798C" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="11">NEXORA 2.0 Theme  &#8226;  Updated {updated_str}</text>
  <text x="{px1}" y="{H - 18}" text-anchor="end" fill="#A78BFA" font-family="Segoe UI, Inter, system-ui, sans-serif" font-size="11">github.com/{REPO}</text>
</svg>
'''


if __name__ == "__main__":
    created_dt, today_dt, total_stars, points = fetch_star_series()
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(build_svg(created_dt, today_dt, total_stars, points), encoding="utf-8")
    print(f"Generated {OUT_PATH} ({total_stars} stars, {len(points)} points)")
