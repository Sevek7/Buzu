import {voiceGroup,recordedPerformanceEnd,type RecordedVoiceCue} from '../audio/recordedVoices';
import {flameExpressions,type FlameExpression} from './flameDesign';
export type RecordedFlameExpression=Exclude<FlameExpression,'neutral'>;
export function flameVoiceCue(name:FlameExpression):RecordedVoiceCue|null{return voiceGroup(name)[0]??null;}
export const recordedFlameExpressions=flameExpressions.filter(name=>name!=='neutral'&&!!flameVoiceCue(name)) as RecordedFlameExpression[];
export function voicePerformanceEnd(name:FlameExpression,cue=flameVoiceCue(name)){return cue?recordedPerformanceEnd(cue):0;}
