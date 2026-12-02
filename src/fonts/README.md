# Fonts

Served from the site itself; no font service is contacted at runtime.

| File | Family | Axes / weights | Licence |
| --- | --- | --- | --- |
| `newsreader.woff2` | Newsreader | `opsz` 6–72, `wght` 200–800 | [OFL-Newsreader.txt](OFL-Newsreader.txt) |
| `newsreader-italic.woff2` | Newsreader Italic | `opsz` 6–72, `wght` 200–800 | [OFL-Newsreader.txt](OFL-Newsreader.txt) |
| `public-sans.woff2` | Public Sans | `wght` 100–900 | [OFL-PublicSans.txt](OFL-PublicSans.txt) |
| `ibm-plex-mono-400.woff2` | IBM Plex Mono | 400 | [OFL-IBMPlexMono.txt](OFL-IBMPlexMono.txt) |
| `ibm-plex-mono-500.woff2` | IBM Plex Mono | 500 | [OFL-IBMPlexMono.txt](OFL-IBMPlexMono.txt) |

All are the Latin subsets distributed by Google Fonts (`unicode-range` in
`src/styles/fonts.css` matches them). Characters outside the subset, such as `→` and
`ψ`, fall back to a system font, as they do in the design.
