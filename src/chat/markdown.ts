/**
 * Chat replies as formatted text: markdown (headings, bold, lists, tables,
 * code with a Copy button, web links) and math with KaTeX ($…$, $$…$$, \(…\),
 * \[…\]). Raw HTML from a model is never rendered: markdown-it escapes it,
 * links are http(s)/mailto only, and the result goes through DOMPurify.
 * Unfinished markdown while a reply streams renders as plain text until it
 * completes.
 */
import MarkdownIt from 'markdown-it';
import type StateInline from 'markdown-it/lib/rules_inline/state_inline.mjs';
import type StateBlock from 'markdown-it/lib/rules_block/state_block.mjs';
import katex from 'katex';
import DOMPurify from 'dompurify';
import 'katex/dist/katex.min.css';

function tex(source: string, display: boolean): string {
  try {
    return katex.renderToString(source, {displayMode: display, throwOnError: false, output: 'htmlAndMathml', trust: false, strict: 'ignore', maxSize: 20, maxExpand: 200});
  } catch {
    return `<code>${md.utils.escapeHtml(source)}</code>`;
  }
}

/** `$…$` and `\(…\)`. A `$` for money ("$5 and $10") is not math. */
function inlineMath(state: StateInline, silent: boolean): boolean {
  const src = state.src, start = state.pos;
  let open = '', close = '';
  if (src.startsWith('\\(', start)) { open = '\\('; close = '\\)'; }
  else if (src[start] === '$' && src[start + 1] !== '$') { open = '$'; close = '$'; }
  else return false;
  const from = start + open.length;
  let end = src.indexOf(close, from);
  if (open === '$') {
    while (end > 0 && src[end - 1] === '\\') end = src.indexOf(close, end + 1);
    if (end < 0) return false;
    const body = src.slice(from, end);
    if (!body || /^\s|\s$/.test(body) || /^\d/.test(src.slice(end + 1, end + 2))) return false;
  }
  if (end < 0 || end === from) return false;
  if (!silent) {
    const token = state.push('math_inline', 'math', 0);
    token.content = src.slice(from, end);
  }
  state.pos = end + close.length;
  return true;
}

/** `$$…$$` and `\[…\]` on their own lines (one line or several). */
function blockMath(state: StateBlock, startLine: number, endLine: number, silent: boolean): boolean {
  const lineText = (line: number) => state.src.slice(state.bMarks[line]! + state.tShift[line]!, state.eMarks[line]);
  const first = lineText(startLine).trim();
  const pair = first.startsWith('$$') ? ['$$', '$$'] : first.startsWith('\\[') ? ['\\[', '\\]'] : null;
  if (!pair) return false;
  const [open, close] = pair as [string, string];
  let body = first.slice(open.length);
  let line = startLine;
  let found = body.trimEnd().endsWith(close) && body.trim().length >= close.length;
  if (found) body = body.trimEnd().slice(0, -close.length);
  while (!found && ++line < endLine) {
    const text = lineText(line);
    const at = text.indexOf(close);
    if (at >= 0) { body += '\n' + text.slice(0, at); found = true; }
    else body += '\n' + text;
  }
  if (!found) return false;
  if (silent) return true;
  const token = state.push('math_block', 'math', 0);
  token.block = true;
  token.content = body.trim();
  token.map = [startLine, line + 1];
  state.line = line + 1;
  return true;
}

const md: MarkdownIt = new MarkdownIt({html: false, linkify: true, breaks: true, typographer: false});
md.validateLink = url => /^(https?:\/\/|mailto:)/i.test(url.trim());
md.inline.ruler.before('escape', 'math_inline', inlineMath);
md.block.ruler.before('fence', 'math_block', blockMath, {alt: ['paragraph', 'reference', 'blockquote', 'list']});
md.renderer.rules.math_inline = (tokens, i) => tex(tokens[i]!.content, false);
md.renderer.rules.math_block = (tokens, i) => `<div class="md-math">${tex(tokens[i]!.content, true)}</div>`;
md.renderer.rules.fence = (tokens, i) => {
  const token = tokens[i]!;
  const language = token.info.trim().split(/\s+/)[0] ?? '';
  const label = language ? `<span class="md-code-lang">${md.utils.escapeHtml(language)}</span>` : '';
  return `<div class="md-code"><div class="md-code-bar">${label}<button type="button" class="md-copy" data-copy>Copy</button></div><pre><code>${md.utils.escapeHtml(token.content)}</code></pre></div>`;
};
md.renderer.rules.code_block = md.renderer.rules.fence;
md.renderer.rules.table_open = () => '<div class="md-table"><table>';
md.renderer.rules.table_close = () => '</table></div>';

const cache = new Map<string, string>();
/** Sanitized HTML for one chat message. */
export function renderMarkdown(text: string): string {
  const hit = cache.get(text);
  if (hit !== undefined) return hit;
  const html = DOMPurify.sanitize(md.render(text), {
    USE_PROFILES: {html: true, mathMl: true, svg: true},
    ADD_TAGS: ['semantics', 'annotation'],
    ADD_ATTR: ['data-copy', 'encoding'],
    FORBID_TAGS: ['style', 'form', 'input', 'img', 'iframe'],
  });
  if (cache.size > 300) cache.delete(cache.keys().next().value!);
  cache.set(text, html);
  return html;
}

/**
 * Clicks inside a rendered message: Copy buttons copy their code block, and
 * links open in the browser (through `open`), never inside Buzu.
 */
export function handleMarkdownClick(event: MouseEvent, open: (url: string) => void): void {
  const target = event.target as HTMLElement | null;
  const copy = target?.closest<HTMLButtonElement>('button[data-copy]');
  if (copy) {
    event.preventDefault();
    const code = copy.closest('.md-code')?.querySelector('code')?.textContent ?? '';
    void navigator.clipboard.writeText(code).then(() => {
      copy.textContent = 'Copied';
      setTimeout(() => { copy.textContent = 'Copy'; }, 1500);
    }, () => { copy.textContent = 'Copy failed'; });
    return;
  }
  const link = target?.closest<HTMLAnchorElement>('a[href]');
  if (link) {
    event.preventDefault();
    const href = link.getAttribute('href') ?? '';
    if (/^https?:\/\//i.test(href)) open(href);
  }
}
