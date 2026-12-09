import {describe,it,expect,vi} from 'vitest';
import {InterfaceSounds} from '../desktop/interfaceSounds';
function fixture(){
 const audio={src:'',currentTime:0,volume:1,ended:false,onended:null as HTMLAudioElement['onended'],play:vi.fn(()=>Promise.resolve()),pause:vi.fn(),load:vi.fn(),removeAttribute:vi.fn()};
 const create=vi.fn(()=>audio);return{audio,create,sounds:new InterfaceSounds(create)};
}
describe('explicit Peek interface earcons',()=>{
 it('allocates no player for disabled, muted or invalid-volume cues',()=>{
  const f=fixture();f.sounds.play('open',false,1);f.sounds.play('close',true,0);f.sounds.play('open',true,NaN);expect(f.create).not.toHaveBeenCalled();
 });
 it('reuses one channel and replaces a previous cue without a queue',()=>{
  const f=fixture();f.sounds.play('close',true,.5);expect(f.audio.src).toContain('peek_close.wav');expect(f.audio.volume).toBe(.15);
  f.sounds.play('open',true,1);expect(f.create).toHaveBeenCalledTimes(1);expect(f.audio.src).toContain('peek_open.wav');expect(f.audio.play).toHaveBeenCalledTimes(2);expect(f.audio.pause).toHaveBeenCalledTimes(2);
 });
 it('does not let an old rejected play stop a newer cue',async()=>{
  const f=fixture();let reject!:(reason:Error)=>void;f.audio.play.mockImplementationOnce(()=>new Promise((_,no)=>{reject=no;}));
  f.sounds.play('open',true,1);f.sounds.play('close',true,1);reject(Error('interrupted'));await Promise.resolve();await Promise.resolve();expect(f.audio.removeAttribute).not.toHaveBeenCalled();
 });
 it('handles playback rejection without leaving a source active',async()=>{
  const f=fixture();f.audio.play.mockRejectedValueOnce(Error('autoplay blocked'));f.sounds.play('open',true,1);await Promise.resolve();await Promise.resolve();expect(f.audio.removeAttribute).toHaveBeenCalledWith('src');
 });
 it('ignores queued end events for a replaced source and releases on real end/destroy',()=>{
  const f=fixture();f.sounds.play('close',true,1);f.audio.onended?.call(f.audio as unknown as GlobalEventHandlers,new Event('ended'));expect(f.audio.removeAttribute).not.toHaveBeenCalled();
  f.audio.ended=true;f.audio.onended?.call(f.audio as unknown as GlobalEventHandlers,new Event('ended'));expect(f.audio.removeAttribute).toHaveBeenCalled();
  f.sounds.destroy();expect(f.audio.onended).toBeNull();const count=f.audio.play.mock.calls.length;f.sounds.play('open',true,1);expect(f.audio.play).toHaveBeenCalledTimes(count);
 });
 it('plays the wake chime on its own preloaded player, louder than Peek cues',()=>{
  const players:ReturnType<typeof fixture>['audio'][]=[];
  const sounds=new InterfaceSounds(()=>{const f=fixture();players.push(f.audio);return f.audio;});
  sounds.prepareReady();expect(players).toHaveLength(1);expect(players[0]!.src).toContain('wake_ready.wav');expect(players[0]!.play).not.toHaveBeenCalled();
  sounds.play('ready',true,1);expect(players).toHaveLength(1);expect(players[0]!.play).toHaveBeenCalledTimes(1);expect(players[0]!.volume).toBeCloseTo(.45);
  sounds.play('open',true,1);expect(players).toHaveLength(2);expect(players[0]!.src).toContain('wake_ready.wav');
  sounds.play('ready',false,1);sounds.play('ready',true,0);expect(players[0]!.play).toHaveBeenCalledTimes(1);
  sounds.destroy();sounds.play('ready',true,1);expect(players[0]!.play).toHaveBeenCalledTimes(1);
 });
});
