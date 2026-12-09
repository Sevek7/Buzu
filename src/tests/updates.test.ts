import {describe,expect,it} from 'vitest';
import {compareVersions,lastChecked,newer,progressText,type UpdateStatus} from '../desktop/updateState';

const status=(current:string,available:string|null):UpdateStatus=>({currentVersion:current,checking:false,installing:false,verifying:false,downloaded:0,total:null,lastCheckMs:null,result:null,available:available?{version:available,notes:'',date:null,installable:true}:null});
describe('update state',()=>{
 it('compares versions numerically',()=>{
  expect(compareVersions('0.1.10','0.1.9')).toBe(1);expect(compareVersions('v0.2.0','0.2')).toBe(0);
  expect(compareVersions('1.0.0','1.0.1')).toBe(-1);expect(compareVersions('0.2.0-beta','0.2.0')).toBe(0);
 });
 it('offers only newer versions',()=>{
  expect(newer(status('0.1.1','0.1.2'))).toBe(true);expect(newer(status('0.1.1','0.1.1'))).toBe(false);expect(newer(status('0.1.1',null))).toBe(false);
 });
 it('describes the last check, download progress and verification',()=>{
  expect(lastChecked(null,0)).toBe('Never checked');expect(lastChecked(0,30_000)).toBe('Checked just now');
  expect(lastChecked(0,60_000)).toBe('Checked 1 minute ago');expect(lastChecked(0,3*3_600_000)).toBe('Checked 3 hours ago');expect(lastChecked(0,49*3_600_000)).toBe('Checked 2 days ago');
  expect(progressText({downloaded:2*1024*1024,total:null})).toBe('Downloading… 2.0 MB');
  expect(progressText({downloaded:27*1024*1024,total:54*1024*1024})).toBe('Downloading… 50% of 54.0 MB');
  expect(progressText({downloaded:1,total:1,verifying:true})).toBe('Checking the download…');
 });
});
