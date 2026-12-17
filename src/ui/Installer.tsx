import { Picker, Scroll, signal, Text, View, type ViewProps } from 'nsh';
import { Dialog, Input, Popover } from 'nsh/base';
import { Toolbar } from 'mioclip-native';
import { Choice, toolbarButtonClass } from './controls';
import { ButtonTooltip } from './ButtonTooltip';
import { Icon } from './Icon';
import { english } from './i18n';

type Preview = {ticket:string; name:string; id:string; source?:string; version?:string; previous?:string; existing:boolean};
type BatchUpdateItem = { id: string; name: string; previous?: string; version?: string; source: string };
type BatchFailedItem = { id: string; name: string; error: string };
type BatchPreview = { ticket: string; checked: number; upToDate: number; updates: BatchUpdateItem[]; failed: BatchFailedItem[] };
const tr = (cn:string,en:string) => english()?en:cn;
function formatError(error:unknown) {
  const text=String(error).replace(/^Error: /,'');
  const parts=text.split(' / ');
  return parts.length===2?parts[english()?1:0]:text;
}
const maxSize = 8*1024*1024;
async function encode(file:File) {
  const data = new Uint8Array(await file.arrayBuffer());
  const chunks:string[]=[];
  for(let i=0;i<data.length;i+=12288) chunks.push(btoa(String.fromCharCode(...data.subarray(i,i+12288))));
  return chunks.join('');
}
export function installer(onInstalled:()=>void) {
  const menu=signal(false), link=signal(false), busy=signal(false), hover=signal(false);
  const url=signal(''), message=signal(''), busyLabel=signal(''), preview=signal<Preview|null>(null), batch=signal<BatchPreview|null>(null);
  async function prepare(kind:'file'|'url'|'update'|'drop',value:string|File){
    if(busy()||preview()||batch())return;
    menu.set(false);busy.set(true);busyLabel.set(tr('正在处理扩展包…','Processing package…'));message.set('');
    try {
      const data=typeof value==='string'?value:await encode(value);
      const result=await Toolbar.prepareInstall(kind,data);
      preview.set(JSON.parse(result));link.set(false);
    }catch(e){message.set(formatError(e));}finally{busy.set(false);busyLabel.set('');}
  }
  async function updateAll(){
    if(busy()||preview()||batch())return;
    menu.set(false);busy.set(true);busyLabel.set(tr('正在检查所有云端扩展更新…','Checking all cloud extensions for updates…'));message.set('');
    try {
      const res:BatchPreview=JSON.parse(await Toolbar.prepareUpdateAll());
      if(res.checked===0){
        message.set(tr('暂无可在线更新的云端扩展。','No cloud extensions to update.'));
      }else if(res.updates.length===0){
        message.set(res.failed.length>0
          ? tr(`${res.failed.length} 个云端扩展检查失败：${formatError(res.failed[0].error)}`,`Failed to check ${res.failed.length} extension(s): ${formatError(res.failed[0].error)}`)
          : tr(`全部 ${res.checked} 个云端扩展已是最新版本。`,`All ${res.checked} cloud extension(s) are up to date.`));
      }else{
        batch.set(res);
      }
    }catch(e){message.set(formatError(e));}
    finally{busy.set(false);busyLabel.set('');}
  }
  async function finishBatch(confirm:boolean){
    if(busy())return;
    const item=batch();
    if(!item)return;
    busy.set(true);busyLabel.set(confirm?tr('正在更新扩展…','Updating extensions…'):'');
    try {
      const res:{updated:number;failed:BatchFailedItem[]}=JSON.parse(await Toolbar.finishUpdateAll(item.ticket,confirm));
      if(confirm){
        if(res.updated>0)onInstalled();
        if(res.failed.length>0){
          message.set(tr(`已更新 ${res.updated} 个扩展，${res.failed.length} 个失败`,`Updated ${res.updated} extension(s), ${res.failed.length} failed`));
        }else{
          message.set(tr(`已更新 ${res.updated} 个扩展`,`Updated ${res.updated} extension(s)`));
        }
      }
    }catch(e){message.set(formatError(e));}
    finally{batch.set(null);busy.set(false);busyLabel.set('');}
  }
  function local(item:{file:File|null;name:string;size:number}){
    if(!item.file || item.size>maxSize || !/\.(mioclipextz|popclipextz|zip)$/i.test(item.name)){
      message.set(tr('请选择不超过 8 MB 的扩展压缩包。','Choose an extension archive up to 8 MB.'));return;
    }
    void prepare('file',item.file);
  }
  async function pick(){
    menu.set(false);message.set('');
    try{
      const [file]=await Picker.pickFiles({filters:[{name:'MioClip / PopClip',extensions:['mioclipextz','popclipextz','zip']}],maxSize});
      if(file)local(file);
    }catch(e){message.set(formatError(e));}
  }
  const drop:NonNullable<ViewProps['onFileDrop']> = e=>{
    hover.set(false);
    if(e.files.length+e.links.length+e.uris.length!==1){message.set(tr('请一次拖入一个扩展包。','Drop one extension at a time.'));return;}
    if(e.uris.length) void prepare('drop', e.uris[0]);
    else if(e.files.length)local(e.files[0]);else void prepare('url',e.links[0]);
  };
  async function finish(confirm:boolean){
    if(busy())return;
    const item=preview();
    if(!item){link.set(false);message.set('');return;}
    busy.set(true);
    try{await Toolbar.finishInstall(item.ticket,confirm);if(confirm)onInstalled();message.set(confirm?tr('已安装 ','Installed ')+item.name:'');}
    catch(e){message.set(formatError(e));}
    finally{preview.set(null);busy.set(false);}
  }
  function Menu(){return <Popover open={menu()} onOpenChange={e=>menu.set(e.open)} placement="bottom" align="start" offset={5} popupClass="bg-popover rounded-lg p-1 border border-border shadow-lg"
    trigger={
      <View
        role="button"
        accessible
        accessibilityLabel={tr('安装扩展','Install extension')}
        tooltip={<ButtonTooltip label={tr('安装扩展','Install extension')}/>}
        class={`flex-row gap-0.5 px-2 ${toolbarButtonClass}`}
      >
        <Icon name="plus" size={15} strokeWidth={2} tone="foreground"/>
        <Icon name="chevronDown" size={11} tone="muted-foreground"/>
      </View>
    }>
    <View class="gap-1"><Choice label={tr('从本地文件安装','Install from file')} icon="folder" selected={false} onPress={()=>void pick()}/>
      <Choice label={tr('从链接安装','Install from link')} icon="appWindow" selected={false} onPress={()=>{menu.set(false);url.set('');message.set('');link.set(true);}}/></View>
  </Popover>}
  function Status(){return <View>
    {(busy()||!!message()||hover())&&<Text class="text-[13px] text-foreground">{busy()?(busyLabel()||tr('正在处理扩展包…','Processing package…')):hover()?tr('松开以检查扩展包','Drop to inspect'):message()}</Text>}
  </View>}
  const version=(v?:string)=>v||tr('版本未知','Unknown version');
  function Confirm(){return <><Dialog open={link()||!!preview()} onOpenChange={e=>{if(!e.open) void finish(false);}} class="w-full h-full items-center justify-center pointer-events-none" backdropClass="bg-black/30">
    <View class="pointer-events-auto w-[430px] p-5 gap-3 rounded-xl border border-border bg-popover shadow-xl">
      <Text class="font-semibold text-[16px] text-foreground">{preview()?.name||tr('从链接安装','Install from link')}</Text>
      {link()?<Input accessibilityLabel={tr('安装链接','Install link')} class="h-9 px-3 rounded-md border border-border text-foreground bg-background" placeholder="https://…/example.mioclipextz" value={url()} onChange={({value})=>url.set(value)} onSubmit={()=>void prepare('url',url())}/>:
        <View class="gap-2"><Text class="text-[13px] text-foreground">{preview()?.id}</Text>
          <Text class="text-[13px] text-foreground">{preview()?.existing?version(preview()?.previous)+' → ':''}{version(preview()?.version)}</Text>
          <Text class="text-[12px] text-muted-foreground">{preview()?.source||tr('本地文件','Local file')}</Text>
          <Text class="text-[13px] text-foreground">{tr('扩展可以运行脚本和访问网络。请只安装信任的扩展。','Extensions can run scripts and access the network. Only install trusted packages.')}</Text>
        </View>}
      {busy()&&<Text class="text-[12px] text-muted-foreground">{tr('正在处理…','Working…')}</Text>}
      {!!message()&&<Text class="text-destructive text-[12px]">{message()}</Text>}
      <View class="flex-row justify-end gap-2"><Choice label={tr('取消','Cancel')} selected={false} onPress={()=>void finish(false)}/>
        <Choice label={link()?tr('检查扩展','Inspect package'):preview()?.existing?tr('确认替换','Replace'):tr('确认安装','Install')} selected onPress={()=>link()?void prepare('url',url()):void finish(true)}/></View>
    </View>
  </Dialog>
  <Dialog open={!!batch()} onOpenChange={e=>{if(!e.open) void finishBatch(false);}} class="w-full h-full items-center justify-center pointer-events-none" backdropClass="bg-black/35">
    {batch() && (()=>{
      const b=batch()!;
      const formatVer=(v?:string)=>v?`v${v.replace(/^v/i,'')}`:tr('未知','?');
      return <View class="pointer-events-auto w-[460px] max-w-[92%] rounded-[16px] border border-black/[0.10] dark:border-white/[0.14] bg-popover shadow-[0_24px_60px_rgba(0,0,0,0.22)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.58)] overflow-hidden">
        <View class="px-5 pt-4 pb-3 border-b border-black/[0.06] dark:border-white/[0.08] gap-0.5">
          <Text class="text-[15px] font-semibold text-foreground">{tr(`发现 ${b.updates.length} 个云端扩展更新`,`${b.updates.length} cloud extension update(s) available`)}</Text>
          <Text class="text-[12px] text-muted-foreground">{tr(`共检查 ${b.checked} 个云端扩展，${b.upToDate} 个已是最新`,`Checked ${b.checked} cloud extension(s), ${b.upToDate} up to date`)}</Text>
        </View>
        <View class="px-5 py-3.5 gap-2.5">
          <Scroll class="max-h-[240px]">
            <View class="gap-2 pr-1">
              {b.updates.map(item=>(
                <View class="flex-row items-center justify-between gap-2 px-3 py-2 rounded-[10px] bg-black/[0.03] dark:bg-white/[0.05] border border-black/[0.05] dark:border-white/[0.07]">
                  <View class="flex-1 min-w-0 gap-0.5">
                    <Text class="text-[13px] font-semibold text-foreground truncate">{item.name}</Text>
                    <Text class="text-[11px] text-muted-foreground truncate">{item.id}</Text>
                  </View>
                  <View class="px-2 py-0.5 rounded-full bg-primary/10 shrink-0">
                    <Text class="text-[11px] font-medium text-primary">{`${formatVer(item.previous)} → ${formatVer(item.version)}`}</Text>
                  </View>
                </View>
              ))}
            </View>
          </Scroll>
          {b.failed.length>0 && (
            <View class="px-3 py-2 rounded-[9px] bg-destructive/10 border border-destructive/25 gap-1">
              {b.failed.map(f=>(
                <Text class="text-[11.5px] text-destructive truncate">{`${f.name||f.id}: ${formatError(f.error)}`}</Text>
              ))}
            </View>
          )}
        </View>
        <View class="px-5 py-3.5 border-t border-black/[0.06] dark:border-white/[0.08] flex-row justify-end gap-2 bg-black/[0.015] dark:bg-white/[0.02]">
          <Choice label={tr('取消','Cancel')} selected={false} onPress={()=>void finishBatch(false)}/>
          <Choice label={tr(`全部更新 (${b.updates.length})`,`Update all (${b.updates.length})`)} selected onPress={()=>void finishBatch(true)}/>
        </View>
      </View>;
    })()}
  </Dialog></>}
  return {Menu,Status,Confirm,drop,hover,prepare,busy,updateAll,update:(id:string)=>void prepare('update',id)};
}
