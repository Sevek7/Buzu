import changelog from '../../CHANGELOG.md?raw';
import pkg from '../../package.json';
import {describe,expect,it} from 'vitest';
import {noteSegments,noteSummary,notesFor,parseChangelog,plainNote,validVersion,whatsNewDecision} from '../desktop/whatsNew';
import {ONBOARDING_VERSION} from '../desktop/onboarding';

const sample=`# Release notes

## Unreleased

- Not shipped yet.

## Buzu 0.3.0 · Windows preview

- **Bold start:** then text
  that wraps onto a second line.
- Second item.

Trailing paragraph is not a bullet.

## Buzu 0.2.0 · Windows preview

* Older item.
`;
describe('what’s new',()=>{
 it('parses released sections and skips Unreleased',()=>{
  const notes=parseChangelog(sample);
  expect(notes.map(n=>n.version)).toEqual(['0.3.0','0.2.0']);
  expect(notes[0]!.bullets).toEqual(['**Bold start:** then text that wraps onto a second line.','Second item.']);
  expect(notes[0]!.title).toBe('Buzu 0.3.0 · Windows preview');
  expect(notesFor(notes,'v0.2.0')?.bullets).toEqual(['Older item.']);
  expect(notesFor(notes,'9.9.9')).toBeNull();
 });
 it('finds this version in the real changelog',()=>{
  const notes=notesFor(parseChangelog(changelog),pkg.version);
  expect(notes?.bullets.length).toBeGreaterThan(0);
 });
 it('renders plain text with bold segments only',()=>{
  expect(noteSegments('**Hey** <b>x</b> **Buzu**')).toEqual([{text:'Hey',strong:true},{text:' <b>x</b> ',strong:false},{text:'Buzu',strong:true}]);
  expect(plainNote('**A:** b')).toBe('A: b');
 });
 it('collapses long bullets',()=>{
  expect(noteSummary('Short.')).toEqual({short:'Short.',long:false});
  const long='This is the first sentence of a long bullet that explains things. '+'More words follow here. '.repeat(20);
  expect(noteSummary(long)).toEqual({short:'This is the first sentence of a long bullet that explains things.',long:true});
  const noStop='word '.repeat(100);
  const s=noteSummary(noStop);expect(s.long).toBe(true);expect(s.short.endsWith('…')).toBe(true);expect(s.short.length).toBeLessThanOrEqual(181);
 });
 it('shows once after an update and skips fresh installs and the first-run tour',()=>{
  const done=ONBOARDING_VERSION;
  expect(whatsNewDecision({seen:'',current:'0.2.0',onboardingVersion:done})).toBe('record');
  expect(whatsNewDecision({seen:'0.1.1',current:'0.2.0',onboardingVersion:0})).toBe('record');
  expect(whatsNewDecision({seen:'0.1.1',current:'0.2.0',onboardingVersion:done})).toBe('show');
  expect(whatsNewDecision({seen:'0.2.0',current:'0.2.0',onboardingVersion:done})).toBe('none');
  expect(whatsNewDecision({seen:'0.3.0',current:'0.2.0',onboardingVersion:done})).toBe('record');
  expect(whatsNewDecision({seen:'garbage<>',current:'0.2.0',onboardingVersion:done})).toBe('record');
  expect(whatsNewDecision({seen:'0.1.0',current:'nope',onboardingVersion:done})).toBe('none');
  expect(validVersion('1.2.3-beta.1')).toBe(true);expect(validVersion('1.2')).toBe(false);
 });
});
