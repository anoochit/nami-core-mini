#!/usr/bin/env node
// Rank blog posts on https://blog.redlinesoft.net against a query.
// Zero external dependencies (Node 18+, built-in fetch & node:* APIs).
//
// Usage:
//   node .skills/search-blog-post/scripts/rank.mjs "<query>" [--top N] [--md] [--json] [--refresh]
//
// Flags:
//   --top N, -n N   number of results to print (default 5)
//   --md            fetch and print raw Markdown source of top hit
//   --json          print machine-readable JSON output
//   --refresh       bypass local disk cache and fetch fresh index from site
//   --no-cache      disable local caching completely
//   --urls          print only URLs for matched posts
//
// Exit codes:
//   0 = results found
//   2 = no matching posts
//   3 = network / index error

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const SITE = 'https://blog.redlinesoft.net';
const INDEX_URL = `${SITE}/search.json`;
const LLMS_URL = `${SITE}/llms.txt`;
const CACHE_FILE = path.join(os.tmpdir(), 'redlinesoft-blog-search.json');
const CACHE_TTL_MS = 24 * 60 * 60 * 1000; // 24 hours

const args = process.argv.slice(2);
const flags = {
  top: 5,
  md: false,
  json: false,
  refresh: false,
  noCache: false,
  urls: false,
};
const queryParts = [];

for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (a === '--top' || a === '-n') {
    const n = Number(args[++i]);
    if (!Number.isInteger(n) || n < 1) {
      console.error('--top requires a positive integer');
      process.exit(1);
    }
    flags.top = n;
  } else if (a === '--md') {
    flags.md = true;
  } else if (a === '--json') {
    flags.json = true;
  } else if (a === '--refresh') {
    flags.refresh = true;
  } else if (a === '--no-cache') {
    flags.noCache = true;
  } else if (a === '--urls') {
    flags.urls = true;
  } else if (a.startsWith('--')) {
    console.error(`Unknown flag: ${a}`);
    process.exit(1);
  } else {
    queryParts.push(a);
  }
}

const query = queryParts.join(' ').trim();
if (!query) {
  console.error('Usage: node rank.mjs "<query>" [--top N] [--md] [--json] [--refresh]');
  process.exit(1);
}

const normalize = (s) => (s || '').toLowerCase().trim();
// Unicode-aware tokenization supporting Thai, European accents, and symbols (+, #, -, .)
const tokenize = (s) =>
  normalize(s)
    .split(/[^\p{L}\p{M}\p{N}+#.-]+/u)
    .filter(Boolean);

async function fetchText(url) {
  const res = await fetch(url, {
    headers: {
      accept: '*/*',
      'user-agent': 'NamiAgent-SearchBlogPost/1.0',
    },
  });
  if (!res.ok) throw new Error(`${url} -> HTTP ${res.status}`);
  return res.text();
}

async function loadIndex() {
  // Check disk cache first unless --refresh or --no-cache is set
  if (!flags.refresh && !flags.noCache && fs.existsSync(CACHE_FILE)) {
    try {
      const stat = fs.statSync(CACHE_FILE);
      const isFresh = Date.now() - stat.mtimeMs < CACHE_TTL_MS;
      if (isFresh) {
        const raw = fs.readFileSync(CACHE_FILE, 'utf8');
        const posts = JSON.parse(raw);
        if (Array.isArray(posts) && posts.length > 0) {
          return { posts, fromCache: true };
        }
      }
    } catch {
      // Cache read error; fallback to network
    }
  }

  // Fetch from live search.json
  try {
    const raw = await fetchText(INDEX_URL);
    const posts = JSON.parse(raw);
    if (Array.isArray(posts) && posts.length > 0) {
      if (!flags.noCache) {
        try {
          fs.writeFileSync(CACHE_FILE, raw, 'utf8');
        } catch {
          // Non-critical cache write error
        }
      }
      return { posts, fromCache: false };
    }
  } catch (err) {
    // If live fetch fails, try reading cached copy even if expired
    if (fs.existsSync(CACHE_FILE)) {
      try {
        const raw = fs.readFileSync(CACHE_FILE, 'utf8');
        const posts = JSON.parse(raw);
        if (Array.isArray(posts) && posts.length > 0) {
          if (!flags.json) {
            console.error(`Warning: live fetch failed (${err.message}). Using cached index.`);
          }
          return { posts, fromCache: true, stale: true };
        }
      } catch {
        // Fallback failed
      }
    }

    // Secondary fallback: parse llms.txt
    try {
      if (!flags.json) {
        console.error(`Warning: search.json failed (${err.message}). Falling back to llms.txt...`);
      }
      const llmsRaw = await fetchText(LLMS_URL);
      const posts = parseLlmsTxt(llmsRaw);
      if (posts.length > 0) {
        return { posts, fromCache: false, fallback: 'llms.txt' };
      }
    } catch (llmsErr) {
      throw new Error(`Failed to load index from search.json (${err.message}) and llms.txt (${llmsErr.message})`);
    }
  }

  throw new Error('Index returned no valid posts.');
}

function parseLlmsTxt(raw) {
  const posts = [];
  const lines = raw.split('\n');
  for (const line of lines) {
    const match = line.match(/^\[(.*?)\]\((https:\/\/blog\.redlinesoft\.net\/posts\/(.*?))\)\s*—\s*\[Markdown source\]\((.*?)\)/);
    if (match) {
      posts.push({
        title: match[1].trim(),
        html: match[2].trim(),
        slug: match[3].trim(),
        markdown: match[4].trim(),
        description: '',
        tags: [],
      });
    }
  }
  return posts;
}

async function main() {
  let indexResult;
  try {
    indexResult = await loadIndex();
  } catch (err) {
    console.error(`Index Error: ${err.message}`);
    process.exitCode = 3;
    return;
  }

  const { posts, fromCache, fallback } = indexResult;
  const qTokens = tokenize(query);
  const qNorm = normalize(query);
  const qHyphen = qNorm.replace(/\s+/g, '-');
  const hasPhrase = query.length >= 3;

  const scored = posts.map((post) => {
    const title = normalize(post.title);
    const desc = normalize(post.description);
    const slug = normalize(post.slug);
    const tags = (post.tags || []).map(normalize);
    const tagStr = tags.join(' ');
    let score = 0;
    let matchedTokenCount = 0;

    // Exact title match bonus
    if (title === qNorm) {
      score += 100;
    } else if (title.startsWith(qNorm)) {
      score += 25;
    } else if (hasPhrase && title.includes(qNorm)) {
      score += 50;
    }

    // Slug match bonus
    if (slug === qHyphen) {
      score += 60;
    } else if (hasPhrase && slug.includes(qHyphen)) {
      score += 30;
    }

    // Description full phrase match
    if (hasPhrase && desc.includes(qNorm)) {
      score += 15;
    }

    // Substring / raw query matching for unsegmented text (e.g. Thai)
    if (qTokens.length <= 1 && hasPhrase) {
      if (title.includes(qNorm)) score += 20;
      if (tagStr.includes(qNorm)) score += 15;
      if (desc.includes(qNorm)) score += 10;
    }

    // Token-level scoring
    for (const t of qTokens) {
      let tokenMatched = false;

      // Title tokens (weight: 12)
      if (title.includes(t)) {
        score += 12;
        tokenMatched = true;
      }

      // Slug tokens (weight: 8)
      if (slug.includes(t)) {
        score += 8;
        tokenMatched = true;
      }

      // Tags exact or partial
      if (tags.includes(t)) {
        score += 15;
        tokenMatched = true;
      } else if (tagStr.includes(t)) {
        score += 6;
        tokenMatched = true;
      }

      // Description tokens (weight: 3)
      if (desc.includes(t)) {
        score += 3;
        tokenMatched = true;
      }

      if (tokenMatched) {
        matchedTokenCount++;
      }
    }

    // All tokens matched bonus
    if (qTokens.length > 1 && matchedTokenCount === qTokens.length) {
      score += 15;
    }

    return {
      score,
      title: post.title,
      slug: post.slug,
      tags: post.tags || [],
      description: post.description || '',
      html: post.html || `${SITE}/posts/${post.slug}`,
      markdown: post.markdown || `${SITE}/posts/${post.slug}.md`,
    };
  });

  const results = scored
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, flags.top);

  if (results.length === 0) {
    if (flags.json) {
      console.log(JSON.stringify({ query, fromCache, fallback, results: [] }, null, 2));
    } else {
      console.error(`No posts matched "${query}". Try fewer keywords, or browse ${SITE}/tags`);
    }
    process.exitCode = 2;
    return;
  }

  let topMarkdown = null;
  if (flags.md && results.length > 0) {
    try {
      topMarkdown = await fetchText(results[0].markdown);
    } catch (err) {
      console.error(`Could not fetch markdown for top hit: ${err.message}`);
    }
  }

  if (flags.urls) {
    for (const r of results) {
      console.log(`${r.html} | ${r.markdown}`);
    }
    return;
  }

  if (flags.json) {
    console.log(JSON.stringify({ query, fromCache, fallback, results, topMarkdown }, null, 2));
    return;
  }

  console.log(`Query: "${query}" — ${results.length} result(s) (source: ${fromCache ? 'cache' : fallback ? fallback : 'live'})\n`);
  results.forEach((r, i) => {
    console.log(`${i + 1}. [score: ${r.score}] ${r.title}`);
    console.log(`   slug:  ${r.slug}`);
    console.log(`   tags:  ${r.tags.join(', ') || '-'}`);
    console.log(`   html:  ${r.html}`);
    console.log(`   md:    ${r.markdown}`);
    if (r.description) {
      console.log(`   desc:  ${r.description}`);
    }
    console.log('');
  });

  if (flags.md) {
    if (topMarkdown) {
      console.log('--- TOP HIT RAW MARKDOWN ---\n');
      console.log(topMarkdown);
    } else {
      console.log('--- TOP HIT RAW MARKDOWN UNAVAILABLE ---');
    }
  }
}

main().catch((err) => {
  console.error(`Unexpected error: ${err.message}`);
  process.exitCode = 3;
});
