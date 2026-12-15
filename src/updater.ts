import { signal } from 'nsh';
import * as updater from 'nsh/updater';
import type { AppUpdate, UpdateProgress } from 'nsh/updater';
import { english } from './ui/i18n';

const manifest = 'https://github.com/flyclip-app/flyclip/releases/latest/download/latest.json';
export type Priority = 'mirror' | 'official';
const routes = ['https://gh-proxy.com/', 'https://gh-proxy.org/', ''].map(prefix => ({
  url: prefix + manifest, name: prefix ? prefix.split('/')[2] : 'GitHub',
}));
export type Driver = Pick<typeof updater, 'shellInfo'|'checkForUpdate'|'downloadUpdate'|'installAndRestart'>;
export type Phase = 'development'|'idle'|'checking'|'current'|'available'|'downloading'|'ready'|'installing'|'failed';
export function createUpdater(driver: Driver = updater, now = Date.now, priority:()=>Priority=()=> 'mirror') {
  const info = driver.shellInfo();
  const phase = signal<Phase>(info.version ? 'idle' : 'development');
  const available = signal<AppUpdate|null>(null);
  const progress = signal<UpdateProgress>({received:0});
  const source = signal('');
  const lastCheck = signal<number|null>(null);
  const error = signal('');
  let bound: typeof routes[number] | undefined;
  let controller: AbortController | undefined;
  let disposed = false;
  const ordered = () => priority()==='official' ? [routes[2],routes[0],routes[1]] : routes;
  const probe = (feed:typeof routes[number]) => driver.checkForUpdate({url:feed.url, locale:english()?'en':'zh-CN'});
  async function check(manual=false) {
    if (disposed || !info.version || !['idle','failed','current','available'].includes(phase())) return;
    const last=lastCheck();
    if (!manual && last!==null && now()>=last && now()-last<3600000) return;
    bound=undefined;
    phase.set('checking');
    error.set('');
    const feeds=ordered();
    for (const [i,feed] of feeds.entries()) {
      source.set(feed.name);
      try {
        const found=await probe(feed);
        if(disposed)return;
        bound=found?feed:undefined;
        available.set(found);
        lastCheck.set(now());
        phase.set(found?'available':'current');
        return;
      } catch(e) {
        if(disposed)return;
        if(i===feeds.length-1) error.set(String(e));
      }
    }
    lastCheck.set(now());
    phase.set('failed');
  }
  async function download() {
    const update=available();
    if (disposed || !update?.canInstall || phase()!=='available') return;
    const abort = new AbortController();
    controller=abort;
    error.set('');
    phase.set('downloading');
    try {
      const feeds=ordered();
      for(const [i,feed] of feeds.entries()) {
        source.set(feed.name);
        progress.set({received:0});
        try {
          // NSH downloads from its last successful check. Recheck on failover or retry.
          if(feed!==bound) {
            const candidate=await probe(feed);
            if(abort.signal.aborted)break;
            if(!candidate?.canInstall || candidate.version!==update.version) throw Error('Release changed');
          }
          bound=undefined;
          await driver.downloadUpdate(p=>{if(!abort.signal.aborted)progress.set(p);},{signal:abort.signal});
          if(abort.signal.aborted)break;
          phase.set('ready');
          return;
        } catch(e) {
          bound=undefined;
          if(abort.signal.aborted)break;
          if(i===feeds.length-1)error.set(String(e));
        }
      }
      if(!disposed) phase.set('available');
    } finally {controller=undefined;}
  }
  async function install() {
    if(disposed || phase()!=='ready')return;
    error.set('');
    phase.set('installing');
    try {await driver.installAndRestart();}
    catch(e) {error.set(String(e));phase.set('ready');}
  }
  return {info,phase,available,progress,source,lastCheck,error,check,download,install,
    cancel:()=>controller?.abort(),dispose:()=>{disposed=true;controller?.abort();}};
}
export type Updates=ReturnType<typeof createUpdater>;
