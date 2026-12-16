import {expect,test} from 'nsh/test';
import {createUpdater,type Driver} from '../src/updater';
const direct='https://github.com/flyclip-app/flyclip/releases/latest/download/latest.json';
const mirrors=['https://gh-proxy.com/'+direct,'https://gh-proxy.org/'+direct,direct];
const release={version:'0.2.0',canInstall:true,shell:false,url:'https://example.org/update.zip'};
function mock(overrides:Partial<Driver>):Driver {
  return {shellInfo:()=>({version:'0.1.0',nshVersion:'0.9.0',packages:false}),checkForUpdate:async()=>release,
    downloadUpdate:async()=>{},installAndRestart:async()=>{},...overrides};
}
test('startup, foreground cooldown and manual bypass',async()=>{
  let time=0, calls=0;
  const u=createUpdater(mock({checkForUpdate:async()=>{calls++;return null;}}),()=>time);
  await Promise.all([u.check(),u.check()]);
  time=3599999;await u.check();expect(calls).toBe(1);
  time++;await u.check();expect(calls).toBe(2);
  await u.check(true);expect(calls).toBe(3);expect(u.phase()).toBe('current');
});
test('mirror priority, direct fallback and failures retain the notice',async()=>{
  const urls:string[]=[];
  const u=createUpdater(mock({checkForUpdate:async o=>{urls.push(o!.url!);if(urls.length!==3)throw Error('offline');return release;}}));
  await u.check();expect(urls.join()).toBe(mirrors.join());expect(u.phase()).toBe('available');
  await u.check(true);expect(u.phase()).toBe('failed');expect(u.available()?.version).toBe(release.version);
});
test('recheck version on download fallback and restart only on confirmation',async()=>{
  let attempts=0,restarts=0;
  const u=createUpdater(mock({checkForUpdate:async o=>o!.url===mirrors[1]?{...release,version:'0.3.0'}:release,
    downloadUpdate:async report=>{if(++attempts===1)throw Error('mirror offline');report?.({received:50,total:100});},
    installAndRestart:async()=>{restarts++;}}));
  await u.check();await u.install();await u.download();expect(u.source()).toBe('GitHub');expect(attempts).toBe(2);
  expect(u.progress().received).toBe(50);expect(u.phase()).toBe('ready');expect(restarts).toBe(0);
  await u.install();expect(restarts).toBe(1);
});
test('cancel stops failover',async()=>{
  let attempts=0;
  const u=createUpdater(mock({downloadUpdate:async()=>{attempts++;u.cancel();throw Error('aborted');}}));
  await u.check();await u.download();expect(attempts).toBe(1);expect(u.phase()).toBe('available');
});

test('changing priority between check and download rebinds the signed feed',async()=>{
  let official=false;
  const requests:string[]=[];
  const u=createUpdater(mock({checkForUpdate:async o=>{requests.push(o!.url!);return release;}}),Date.now,()=>official?'official':'mirror');
  await u.check();official=true;await u.download();
  expect(requests.join()).toBe([mirrors[0],direct].join());expect(u.phase()).toBe('ready');
});
test('direct first falls back to both mirrors',async()=>{
  const requests:string[]=[];
  const u=createUpdater(mock({checkForUpdate:async o=>{requests.push(o!.url!);throw Error('offline');}}),Date.now,()=> 'official');
  await u.check();expect(requests.join()).toBe([direct,mirrors[0],mirrors[1]].join());expect(u.phase()).toBe('failed');
});
