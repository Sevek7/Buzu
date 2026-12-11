// Direction of a line of text from its first strong letter, so a title in
// Arabic (or Hebrew, Persian…) is laid out, cut off and scrolled from its own
// start. Neutral text (digits, symbols) counts as left-to-right.
const RTL = /[֐-ࣿיִ-﷿ﹰ-﻿]/;
const LTR = /[A-Za-zÀ-ɏͰ-ϿЀ-ӿऀ-෿぀-ヿ一-鿿가-힯]/;

export function textDirection(text: string): 'rtl' | 'ltr' {
  for (const char of text) {
    if (RTL.test(char)) return 'rtl';
    if (LTR.test(char)) return 'ltr';
  }
  return 'ltr';
}
