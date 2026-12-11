// @vitest-environment jsdom
import {describe,expect,it} from 'vitest';
import {renderMarkdown} from '../chat/markdown';

describe('chat reply formatting',()=>{
 it('renders the step-by-step answer the user saw as raw symbols',()=>{
  const html=renderMarkdown('### ✅ Final Answer: **72**\n\n**Step 2: Multiplication**\n* $6 \\times 6 = 36$\n\n$$ 36 + 36 = 72 $$');
  expect(html).toContain('<h3>');
  expect(html).toContain('<strong>72</strong>');
  expect(html).toContain('<li>');
  expect(html).toContain('class="katex"');
  expect(html).toContain('class="md-math"');
  expect(html).not.toContain('$$');
  // The TeX source stays only inside the MathML annotation (for screen readers).
  expect(html.replace(/<annotation[\s\S]*?<\/annotation>/g,'')).not.toContain('\\times');
 });
 it('supports \\( \\) and \\[ \\] math, tables and code with a copy button',()=>{
  const html=renderMarkdown('Area \\(\\pi r^2\\)\n\n\\[\n\\frac{1}{2}\n\\]\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```js\nconst x = 1 < 2;\n```');
  expect((html.match(/class="katex"/g)??[]).length).toBe(2);
  expect(html).toContain('<div class="md-table"><table>');
  expect(html).toContain('data-copy');
  expect(html).toContain('const x = 1 &lt; 2;');
 });
 it('never renders raw HTML, scripts or unsafe links',()=>{
  const html=renderMarkdown('<img src=x onerror=alert(1)> <script>alert(1)</script> [a](javascript:alert(1)) [b](https://example.com)');
  expect(html).not.toMatch(/<img|<script|href="javascript/i);
  expect(html).toContain('&lt;script&gt;');
  expect(html).toContain('href="https://example.com"');
 });
 it('keeps money and unfinished streaming text readable',()=>{
  expect(renderMarkdown('It costs $5 and $10.')).not.toContain('katex');
  const partial=renderMarkdown('**Step 1** and $$ 3 +');
  expect(partial).toContain('<strong>Step 1</strong>');
  expect(partial).toContain('$$ 3 +');
  expect(renderMarkdown('```py\nprint(1)')).toContain('print(1)');
 });
});
