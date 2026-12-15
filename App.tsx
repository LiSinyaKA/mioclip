import {createUpdater} from './src/updater';
import {UpdateCard} from './src/ui/UpdateCard';
import {Appearance,applyAppearance,systemControls,type Preferences} from './src/ui/Preferences';
import {t,english} from './src/ui/i18n';
import { Rules } from "./src/ui/Rules";
import { openUrl, mount, signal, cleanup, Scroll, Text, View, Image, token } from 'nsh';
import { Window, isAvailable, titleBar } from 'nsh/desktop';
import { Button, Input } from 'nsh/base';
import { ButtonTooltip } from './src/ui/ButtonTooltip';
import github from './assets/icons/github.svg';
import globe from './assets/icons/globe.svg';
import { Choice, Setting, AppleSelect, IconButton } from './src/ui/controls';
import { ActionButton, barWidth, type Action } from './src/ui/ActionButton';
import { installer } from './src/ui/Installer';
import { ExtensionList, type Extension } from './src/ui/ExtensionList';
import { Toolbar } from 'flyclip-native';

type State = Preferences & {
  updatePriority: 'mirror'|'official';
  auto: boolean; hold: boolean; fallback: boolean; delay: number;
  extensions: Extension[];
  apps: { pattern: string; mode: string }[];
  sites: string[];
};
type ActionBar = {x: number; y: number; rev: number; labels: Action[]};
import { Sidebar, pages } from './src/ui/Sidebar';
import { Icon } from './src/ui/Icon';
import { AppleCard, material, cardSurfaceClass, UiPageTransition } from './src/ui/Surface';

const field = 'flex-1 min-w-0 h-9 rounded-md border border-border bg-card px-3 text-[13px] text-foreground';
const panel = () => `rounded-[14px] ${cardSurfaceClass()}`;
const heading = 'font-semibold text-[15px] text-foreground';
const caption = 'text-[13px] text-muted-foreground';

function FlyClip() {
  const state = signal<State>(JSON.parse(Toolbar.snapshot()));
  applyAppearance(state());
  const tab = signal(0);
  const updates=createUpdater(undefined,Date.now,()=>state().updatePriority);
  void updates.check();

  const query = signal('');


  const error = signal('');
  const actions = signal<ActionBar>({ x: 0, y: 0, rev: 0, labels: [] });
  let timer: ReturnType<typeof setInterval> | undefined;
  function close() { Window.get('selection')?.close(); }
  function poll() {
    const event = Toolbar.poll();
    if (!event) return;
    if (event === 'hide') { close(); return; }
    const next: ActionBar = JSON.parse(event);
    next.labels = next.labels.map(action=>({...action,title:t(action.title)}));
    actions.set(next);
    const width = barWidth(next.labels);
    const size = {width, height: 44};
    const origin = {x: next.x - width / 2, y: next.y};
    const existing = Window.get('selection');
    if (existing) existing.setBounds({origin, size});
    else Window.open(() => (
      <View class="flex-1 flex-row items-center justify-center bg-popover rounded-lg border border-border p-1">
        {actions().labels.map((action,index) => <ActionButton action={action} onPress={()=>{
          if (!Toolbar.run(actions().rev,index)) close();
        }} />)}
      </View>
    ), {id:'selection', title:'FlyClip Actions',kind:'overlay', focusable:false, pointerEvents:'auto', defaultPosition:origin,defaultSize:size});
  }
  function change(key:string,value:string,enabled:boolean) {
    const issue = Toolbar.change(key,value,enabled);
    error.set(issue);
    if (issue) return false;
    close();
    state.set(JSON.parse(Toolbar.snapshot()));
    if (['language','appearance','accent','material'].includes(key)) applyAppearance(state());
    syncPolling();
    return true;
  }
  function syncPolling(){
    clearInterval(timer);
    if (state().auto || state().shortcutEnabled) timer=setInterval(poll,32);
  }
  const system=systemControls(state,change,()=>{if(!Toolbar.trigger())error.set(t('快捷键尚未启用'));});
  const SystemPanel=system.Panel;
  syncPolling();
  cleanup(()=>{updates.dispose();clearInterval(timer);system.dispose();Toolbar.dismiss();close();});
  const install = installer(()=>{query.set('');state.set(JSON.parse(Toolbar.snapshot()));});
  const InstallMenu=install.Menu, InstallStatus=install.Status, InstallConfirm=install.Confirm;
  async function openExternal(url: string) {
    error.set('');
    try { if ((await openUrl(url)).opened) return; } catch {}
    error.set((english()?'Open in your browser: ':'请在浏览器中打开 ')+url);
  }
  function triggers() {
    return <View class={panel()}>
      <Setting label={t('选中文字后显示工具条')} detail={english()?'Show matching actions next to selected text.':'在选区旁显示适用的扩展动作。'} checked={state().auto} onChange={v=>change('auto','',v)} />
      <View class="mx-4 h-px bg-border"/>
      <Setting label={t('长按输入区')} detail={`${t('按住鼠标')} ${state().delay} ${t('毫秒后显示粘贴动作。')}`} checked={state().hold} onChange={v=>change('hold','',v)} />
    </View>;
  }
  const active = () => state().extensions.filter(e=>e.enabled && !e.separator && !e.error);
  const rules = () => state().apps.length + state().sites.length;
  return <Window id="main" onFocusChange={({focused})=>{if(focused)void updates.check();}} title="FlyClip" titleBar={{style:'hidden',height:42}} defaultSize={{width:960,height:650}} minSize={{width:780,height:510}} defaultPosition="center" backdrop={material()}>
    <View class={`flex-1 flex-row min-w-0 min-h-0 ${material()==='none'?'bg-background':material()==='hud'?'bg-[#F4F5F7]/[0.48] dark:bg-[#1A1A1E]/[0.48]':'bg-transparent'}`}>
      <Sidebar hasUpdate={!!updates.available()} tab={tab()} enabled={state().auto} counts={[0,active().length,rules()]} onSelect={i=>{tab.set(i);error.set('');}}/>
      <View class="flex-1 min-w-0 min-h-0">
        <View desktop={{windowDrag:true}} class="shrink-0 flex-row items-center" style={{height:isAvailable?Math.max(titleBar().height||0,44):44,paddingLeft:16,paddingRight:isAvailable?Math.max(titleBar().right+14,152):16}}>
          <View class="flex-1"/><Text class="text-[14px] font-semibold text-foreground">{t(pages[tab()])}</Text>
          <View class="flex-1 items-end"><View class="flex-row items-center gap-1.5 px-2.5 py-1 rounded-full bg-black/[0.05] dark:bg-white/[0.09]"><View class={`w-1.5 h-1.5 rounded-full ${state().auto?'bg-success':'bg-muted-foreground'}`}/><Text class="text-[11.5px] text-foreground">{state().auto?t('监听中'):t('已暂停')}</Text></View></View>
        </View>
        <UiPageTransition keyId={()=>pages[tab()]}>
        <Scroll class="flex-1 min-h-0" contentClass="p-3.5 flex-col gap-3 pb-6">
          {!!error() && <Text class="text-destructive text-[13px]">{error()}</Text>}
          {tab()===0 && <View class="gap-3">
            <View class="flex-row gap-3.5">
              <AppleCard class="flex-1" title={t('扩展')} icon="layers" right={<Text class="text-success text-[14px] font-semibold">{active().length} {english()?'active':'已启用'}</Text>}>
                <Text class="text-[12px] text-muted-foreground">{t('内置')} {active().filter(e=>e.builtin).length}  ·  {t('本地')} {active().filter(e=>!e.builtin).length}</Text>
              </AppleCard>
              <AppleCard class="flex-1" title={t('划词规则')} icon="filter" right={<Text class="text-[#B76100] dark:text-[#FF9F0A] text-[14px] font-semibold">{rules()}{english()?'':' 条'}</Text>}>
                <Text class="text-[12px] text-muted-foreground">{english()?'Apps':'应用'} {state().apps.length}  ·  {english()?'Sites':'网址'} {state().sites.length}{english()?'':' 条'}</Text>
              </AppleCard>
            </View>
            <AppleCard title={t('划词与长按')} icon="sliders" bodyClass="gap-1">
              <Setting label={t('选中文字后显示工具条')} detail={english()?'Show matching actions next to selected text.':'在选区旁显示适用的扩展动作。'} checked={state().auto} onChange={v=>change('auto','',v)}/>
              <View class="h-px bg-border"/>
              <Setting label={t('长按输入区')} detail={`${t('按住鼠标')} ${state().delay} ${t('毫秒后显示粘贴动作。')}`} checked={state().hold} onChange={v=>change('hold','',v)}/>
            </AppleCard>
            <AppleCard title={t('工具条动作')} icon="appWindow" subtitle={t('点击动作可前往对应扩展。实际显示的动作随选区变化。')} bodyClass="gap-1">
              {active().map(e=><View role="button" accessible accessibilityLabel={t(e.name)} onPress={()=>{query.set(t(e.name));tab.set(1);}} class="h-[34px] flex-row items-center gap-2 rounded-md px-2 hover:bg-muted">
                <Icon name={e.builtin?'layers':'code'} size={14} tone="muted-foreground"/><Text class="flex-1 text-foreground text-[13px]">{t(e.name)}</Text><Text class="text-[11px] text-muted-foreground">{e.builtin?t('内置'):t('本地')}</Text><Icon name="chevronRight" size={12} tone="muted-foreground"/>
              </View>)}
              {!active().length && <Choice label={t('选择要启用的扩展')} selected={false} onPress={()=>tab.set(1)}/>}
            </AppleCard>
          </View>}
          {tab()===1 && <View testID="extension-drop" class={`gap-3 min-h-[410px] ${install.hover()?'bg-muted rounded-xl':''}`} onFileDragEnter={()=>install.hover.set(true)} onFileDragLeave={()=>install.hover.set(false)} onFileDrop={install.drop}>
            <View class="flex-row items-center gap-2 flex-wrap">
              <InstallMenu/>
              <Choice icon="plus" label={english()?'Add divider':'添加分隔线'} selected={false} onPress={()=>{if(change('separator','',true)) query.set('');}}/>
              <Choice icon="folder" label={english()?'Open folder':'打开扩展目录'} selected={false} onPress={()=>{if(!Toolbar.openFolder())error.set(english()?'Could not open folder':'无法打开扩展目录');}}/>
              <IconButton icon="rotateCcw" label={english()?'Refresh':'刷新'} onPress={()=>change('refresh','',true)}/>
              <View class="flex-1"/>
              <View role="button" accessible accessibilityLabel={english()?'Extension marketplace':'打开扩展市场'} onPress={()=>void openExternal(english()?'https://flyclip-app.github.io/extensions/':'https://flyclip-app.github.io/zh/extensions/')} class="flex-row items-center gap-1.5 h-8 px-3 rounded-lg bg-primary hover:opacity-90 active:opacity-80">
                <Icon name="layers" size={14} tone="primary-foreground"/><Text class="font-semibold text-[13px] text-primary-foreground">{english()?'Extension marketplace':'打开扩展市场'}</Text>
              </View>
            </View>
            <View class="flex-row"><Input class={field} value={query()} placeholder={t('搜索名称或扩展 ID')} onChange={({value})=>query.set(value)}/></View>
            <InstallStatus/>
            <ExtensionList update={install.update} items={state().extensions} query={query()} change={change}/>
          </View>}
          {tab()===2 && <Rules apps={state().apps} sites={state().sites} change={change}/>}
          {tab()===3 && <View class="gap-3">
            <Appearance prefs={state()} change={change}/>
            <Text class={heading}>{t('触发与位置')}</Text>
            {triggers()}
            <View class={panel()}><Setting label={t('剪贴板取词回退')} detail={t('当 UI 自动化读取失败时，临时借用剪贴板取词。')} checked={state().fallback} onChange={v=>change('fallback','',v)}/></View>
            <View class={`px-4 ${panel()}`}>
              <View class="flex-row justify-between items-center py-3"><Text class="text-[13px] text-foreground">{t('长按时长')}</Text>
                <AppleSelect class="w-[120px]" accessibilityLabel={t('长按时长')} value={String(state().delay)} items={Array.from(new Set([400,500,600,800,1000,state().delay])).sort((a,b)=>a-b).map(ms=>({title:`${ms} ms`,value:String(ms)}))} onChange={value=>change('delay',value,true)}/>
              </View>
              <View class="h-px bg-border"/>
              <View class="flex-row items-center gap-2 py-3"><Text class="flex-1 text-[13px] text-foreground">{t('工具条偏移')}</Text>
                <Text class="text-[13px] text-foreground">{state().offset} px</Text>
                <Choice label="−" selected={false} onPress={()=>change('offset',String(Math.max(-200,state().offset-1)),true)}/>
                <Choice label="+" selected={false} onPress={()=>change('offset',String(Math.min(200,state().offset+1)),true)}/>
                <Choice label={t('重置')} selected={false} onPress={()=>change('offset','0',true)}/>
              </View>
            </View>
            <SystemPanel/>
          </View>}
          {tab()===4 && <View class="gap-3">
            <View class={`p-6 flex-row items-center gap-2 ${panel()}`}>
              <View class="flex-1 gap-1">
                <Text class="font-semibold text-[22px] text-foreground">FlyClip</Text>
                <Text class={caption}>v{updates.info.version??"0.1.0"} · Windows</Text>
              </View>
              {[
                {label: english()?'GitHub repository':'GitHub 仓库', icon:github, url:'https://github.com/flyclip-app/flyclip'},
                {label: english()?'FlyClip website':'FlyClip 官网', icon:globe, url:english()?'https://flyclip-app.github.io/':'https://flyclip-app.github.io/zh/'},
              ].map(link => <Button accessibilityLabel={link.label} tooltip={<ButtonTooltip label={link.label}/>}
                class="w-9 h-9 items-center justify-center rounded-full bg-muted hover:bg-sidebar-accent active:opacity-70 focus-visible:border focus-visible:border-primary"
                onPress={()=>void openExternal(link.url)}>
                <Image src={link.icon} style={{tintColor:token('foreground')}} class="w-5 h-5"/>
              </Button>)}
            </View>
            <UpdateCard updates={updates} priority={state().updatePriority} onPriority={value=>change('updatePriority',value,true)}/>
          </View>}
        </Scroll></UiPageTransition><InstallConfirm/>
      </View>
    </View>
  </Window>;
}
mount(FlyClip);
