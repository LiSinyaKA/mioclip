import { Picker, signal, Text, View, type ViewProps } from 'nsh';
import { Dialog, Input, Popover } from 'nsh/base';
import { Toolbar } from 'flyclip-native';
import { Choice } from './controls';
import { Icon } from './Icon';
import { english } from './i18n';

type Preview = {ticket:string; name:string; id:string; source?:string; version?:string; previous?:string; existing:boolean};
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
  const url=signal(''), message=signal(''), preview=signal<Preview|null>(null);
  async function prepare(kind:'file'|'url'|'update'|'drop',value:string|File){
    if(busy()||preview())return;
    menu.set(false);busy.set(true);message.set('');
    try {
      const data=typeof value==='string'?value:await encode(value);
      const result=await Toolbar.prepareInstall(kind,data);
      preview.set(JSON.parse(result));link.set(false);
    }catch(e){message.set(formatError(e));}finally{busy.set(false);}
  }
  function local(item:{file:File|null;name:string;size:number}){
    if(!item.file || item.size>maxSize || !/\.(flyclipextz|popclipextz|zip)$/i.test(item.name)){
      message.set(tr('请选择不超过 8 MB 的扩展压缩包。','Choose an extension archive up to 8 MB.'));return;
    }
    void prepare('file',item.file);
  }
  async function pick(){
    menu.set(false);message.set('');
    try{
      const [file]=await Picker.pickFiles({filters:[{name:'FlyClip / PopClip',extensions:['flyclipextz','popclipextz','zip']}],maxSize});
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
    trigger={<View role="button" accessible accessibilityLabel={tr('安装扩展','Install extension')} class="flex-row gap-1.5 h-8 items-center rounded-lg px-2.5 bg-card border border-border hover:bg-muted">
      <Icon name="plus" size={14} tone="primary"/><Text class="text-[13px] text-foreground">{tr('安装扩展','Install extension')}</Text><Icon name="chevronDown" size={12} tone="muted-foreground"/></View>}>
    <View class="gap-1"><Choice label={tr('从本地文件安装','Install from file')} icon="folder" selected={false} onPress={()=>void pick()}/>
      <Choice label={tr('从链接安装','Install from link')} icon="appWindow" selected={false} onPress={()=>{menu.set(false);url.set('');message.set('');link.set(true);}}/></View>
  </Popover>}
  function Status(){return <View>
    {(busy()||!!message()||hover())&&<Text class="text-[13px] text-foreground">{busy()?tr('正在处理扩展包…','Processing package…'):hover()?tr('松开以检查扩展包','Drop to inspect'):message()}</Text>}
  </View>}
  const version=(v?:string)=>v||tr('版本未知','Unknown version');
  function Confirm(){return <Dialog open={link()||!!preview()} onOpenChange={e=>{if(!e.open) void finish(false);}} class="w-full h-full items-center justify-center pointer-events-none" backdropClass="bg-black/30">
    <View class="pointer-events-auto w-[430px] p-5 gap-3 rounded-xl border border-border bg-popover shadow-xl">
      <Text class="font-semibold text-[16px] text-foreground">{preview()?.name||tr('从链接安装','Install from link')}</Text>
      {link()?<Input accessibilityLabel={tr('安装链接','Install link')} class="h-9 px-3 rounded-md border border-border text-foreground bg-background" placeholder="https://…/example.flyclipextz" value={url()} onChange={({value})=>url.set(value)} onSubmit={()=>void prepare('url',url())}/>:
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
  </Dialog>}
  return {Menu,Status,Confirm,drop,hover,prepare,update:(id:string)=>void prepare('update',id)};
}
