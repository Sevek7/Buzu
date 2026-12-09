import {describe,expect,it} from 'vitest';
import {appChoices,reactionText,toggleApp,type NotifyConfig} from '../desktop/notificationReactions';

const config:NotifyConfig={enabled:true,allApps:false,apps:[{id:'WA',name:'WhatsApp'}],showText:true};
describe('notification reactions',()=>{
 it('writes a short bubble',()=>{
  expect(reactionText({app:'WhatsApp',title:'Ahmed',body:'Hi',count:1})).toBe('WhatsApp · Ahmed: Hi');
  expect(reactionText({app:'WhatsApp',title:'',body:'',count:1})).toBe('New notification from WhatsApp');
  expect(reactionText({app:'Teams',title:'x',body:'',count:3})).toBe('3 new notifications · Teams');
 });
 it('lists chosen apps first and toggles them',()=>{
  const choices=appChoices(config,[{id:'wa',name:'WhatsApp'},{id:'T',name:'Teams'}]);
  expect(choices.map(c=>[c.name,c.chosen])).toEqual([['WhatsApp',true],['Teams',false]]);
  expect(toggleApp(config,{id:'T',name:'Teams'},true).apps).toHaveLength(2);
  expect(toggleApp(config,{id:'wa',name:'WhatsApp'},false).apps).toHaveLength(0);
 });
});
