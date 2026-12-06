import {retimeActionAge,actionBeatDelay,type ActionBeatTiming} from './actionTiming';
import {isExpressionAction,type AnimationName,type BehaviorName,type EarFoldTarget,type PlayOptions} from '../character/characterTypes';
export const behaviors: Record<BehaviorName, { duration: number; priority: number; label: string }> = {
  blowKiss:{duration:4.2,priority:2,label:'Flying kiss'},magicWish:{duration:5.6,priority:2,label:'Little magician'},sneeze:{duration:4,priority:2,label:'Achoo!'},
  courtesyBow:{duration:4.8,priority:2,label:'Take a bow'},victoryHop:{duration:4.6,priority:2,label:'Victory!'},balanceWobble:{duration:5.2,priority:2,label:'Whoa… steady'},moonwalk:{duration:5.8,priority:2,label:'Moonwalk'},
  bashful:{duration:3.2,priority:2,label:'Bashful'},amazed:{duration:2.8,priority:2,label:'Amazed'},confused:{duration:3.4,priority:2,label:'Confused'},
  determined:{duration:2.9,priority:2,label:'Determined'},relieved:{duration:3.6,priority:2,label:'Relieved'},sneaky:{duration:3.3,priority:2,label:'Sneaky'},
  dizzy:{duration:3.6,priority:2,label:'Dizzy'},impatient:{duration:3.5,priority:2,label:'Impatient'},grateful:{duration:3.6,priority:2,label:'Grateful'},
  love:{duration:2.8,priority:2,label:'Love'},sadPout:{duration:3.1,priority:2,label:'Sad Pout'},grumpy:{duration:2.7,priority:2,label:'Grumpy'},
  worried:{duration:2.8,priority:2,label:'Worried'},bored:{duration:3.2,priority:2,label:'Bored'},proud:{duration:2.8,priority:2,label:'Proud'},
  happy:{duration:1.45,priority:2,label:'Happy'},curious:{duration:1.7,priority:2,label:'Curious'},sleepy:{duration:2.35,priority:2,label:'Sleepy'},
  restHappy:{duration:4.2,priority:2,label:'Paw giggle'},restCurious:{duration:4.8,priority:2,label:'Little detective'},restSleepy:{duration:5.8,priority:2,label:'Paw pillow'},
  walk: { duration: 8.4, priority: 1, label: 'Walk' },
  wave: { duration: 3, priority: 2, label: 'Wave' },
  dance: { duration: 4.4, priority: 2, label: 'Dance' },
  stretch: { duration: 3.4, priority: 1, label: 'Stretch' },
  playfulKick: { duration: 2.4, priority: 2, label: 'Playful kick' },
  happyBounce: { duration: 1.8, priority: 2, label: 'Happy bounce' },
  excitedFlutter: { duration: 3.2, priority: 3, label: 'Excited flutter' },
  curiousTilt: { duration: 2.8, priority: 1, label: 'Curious tilt' },
  shyHide: { duration: 3.2, priority: 2, label: 'Shy hide' },
  sleepyYawn: { duration: 4.2, priority: 1, label: 'Sleepy yawn' },
  surprisedPop: { duration: 1.65, priority: 4, label: 'Surprised pop' },
  curiousEar: { duration: 1.15, priority: 1, label: 'Curious ear' },
  happyEarWiggle: { duration: 1.6, priority: 2, label: 'Happy ear wiggle' },
  shyEarFold: { duration: 1.85, priority: 2, label: 'Shy ear fold' },
  softEarCurl: { duration: 1.65, priority: 2, label: 'Soft ear curl' },
  littleClap:{duration:1.85,priority:2,label:'Little clap'},peekaboo:{duration:2.5,priority:2,label:'Peekaboo'},tinyReach:{duration:1.6,priority:1,label:'Tiny reach'},
  tiptoe:{duration:1.65,priority:1,label:'Tiptoe'},footTap:{duration:1.6,priority:1,label:'Foot tap'},sideShuffle:{duration:2.6,priority:2,label:'Side shuffle'},
};
export class AnimationStateMachine {
  current: AnimationName = 'idle'; elapsed = 0; queued: BehaviorName | null = null;
  private beatTiming:ActionBeatTiming|null=null;
  setBeatTiming(timing:ActionBeatTiming|null){this.beatTiming=timing;}
  side: EarFoldTarget = 'left'; private queuedSide: EarFoldTarget = 'left';
  play(name: BehaviorName, options?: PlayOptions): boolean {
    if (!(name in behaviors)) return false;
    if (this.current === name) return false;
    if (this.current === 'idle' || behaviors[name].priority > behaviors[this.current].priority || (isExpressionAction(name)&&isExpressionAction(this.current))) {
      this.current = name; this.side = options?.side === 'right' ? 'right' : name==='softEarCurl'&&options?.side==='both'?'both':'left';
      this.beatTiming=null;this.elapsed = 0; this.queued = null; this.queuedSide = 'left'; return true;
    }
    // One bounded pending request. Newest equal/higher priority request wins.
    if (!this.queued || behaviors[name].priority >= behaviors[this.queued].priority) {
      this.queued = name; this.queuedSide = options?.side === 'right' ? 'right' : name==='softEarCurl'&&options?.side==='both'?'both':'left';
    }
    return false;
  }
  update(dt: number): void {
    if (this.current === 'idle') return;
    this.elapsed += dt;
    if (this.elapsed >= behaviors[this.current].duration+actionBeatDelay(behaviors[this.current].duration,this.beatTiming)) {
      const next = this.queued, side = this.queuedSide; this.reset(); if (next) this.play(next, { side });
    }
  }
  get progress(): number { return this.current === 'idle' ? 0 : Math.min(1, retimeActionAge(this.elapsed,behaviors[this.current].duration,this.beatTiming) / behaviors[this.current].duration); }
  reset(): void { this.beatTiming=null;this.current = 'idle'; this.elapsed = 0; this.queued = null; this.side = this.queuedSide = 'left'; }
}
