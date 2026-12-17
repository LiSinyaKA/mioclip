import {createUpdater} from './src/updater';
import {UpdateCard} from './src/ui/UpdateCard';
import {Appearance,applyAppearance,ClickFeedback,systemControls,type Preferences} from './src/ui/Preferences';
import {t,english} from './src/ui/i18n';
import { Rules } from "./src/ui/Rules";
import { Statistics } from "./src/ui/Statistics";
import { ruleSubscriptionController, type RuleSubscriptionView } from "./src/ui/RuleSubscriptions";
import { openUrl, mount, signal, effect, cleanup, reduceMotion, Scroll, Text, View } from 'nsh';
import { Application, Tray, Window, isAvailable, titleBar } from 'nsh/desktop';
import { Button, Input } from 'nsh/base';
import { ButtonTooltip } from './src/ui/ButtonTooltip';
import logo from './icon.png';
import { showStartupHud } from './src/ui/StartupHud';
import { Choice, Setting, AppleSelect, IconButton, ToolbarIconButton } from './src/ui/controls';
import { ActionToolbar, BAR_HEIGHT, BAR_PAD_BOTTOM, BAR_PAD_TOP, BAR_PAD_X, barWidth, CONFIRM_PILL_MIN_WIDTH, confirmLabelFor, createSelectionBarController, SelectionBarOverlay, type Action, type ActionBarPayload } from './src/ui/ActionButton';
import { installer } from './src/ui/Installer';
import { ExtensionGlyph, ExtensionList, type Extension } from './src/ui/ExtensionList';
import { Toolbar } from 'mioclip-native';

type State = Preferences & {
  updatePriority: 'mirror'|'official';
  auto: boolean; hold: boolean; fallback: boolean; delay: number;
  extensions: Extension[];
  preview?: Action[];
  todayStats?: { popups: number; runs: number; extensions: Record<string, number> };
  apps: { pattern: string; mode: string }[];
  sites: string[];
  subscriptions: RuleSubscriptionView[];
  activeRuleCount: number;
};
type ActionBar = ActionBarPayload;
import { Sidebar, pages } from './src/ui/Sidebar';
import { Icon, type IconName } from './src/ui/Icon';
import { AppleCard, material, cardSurfaceClass, UiPageTransition } from './src/ui/Surface';

const field = 'flex-1 min-w-0 h-9 rounded-md border border-border bg-card px-3 text-[13px] text-foreground';
const panel = () => `rounded-[14px] ${cardSurfaceClass()}`;
const heading = 'font-semibold text-[15px] text-foreground';
const caption = 'text-[13px] text-muted-foreground';

function MioClip() {
  const state = signal<State>(JSON.parse(Toolbar.snapshot()));
  const statsRev = signal(0);
  const trayAuto = signal(!!state().auto);
  const trayHold = signal(!!state().hold);
  let mainOpenRef = false;
  const refreshState = () => {
    try {
      const next: State = JSON.parse(Toolbar.snapshot());
      state.set(next);
      trayAuto.set(!!next.auto);
      trayHold.set(!!next.hold);
      statsRev.update(n => n + 1);
    } catch {}
  };
  applyAppearance(state());
  const tab = signal(0);
  const updates=createUpdater(undefined,Date.now,()=>state().updatePriority);
  const startupUpdateCheck = updates.check();

  const query = signal('');
  const clickFeedback = () => state().clickFeedback ?? ClickFeedback.Capsule;
  const hasOnlineExtensions = () => state().extensions.some(e => !e.builtin && !e.separator && e.online);


  const error = signal('');
  const actions = signal<ActionBar>({ x: 0, y: 0, rev: 0, place: 'below', labels: [] });
  const barController = createSelectionBarController();
  let disposed = false;
  let activeBarTimer: ReturnType<typeof setInterval> | undefined;
  let hwndSyncTimers: ReturnType<typeof setTimeout>[] = [];
  let pendingActionExitRev: number | null = null;
  let trimTimer: ReturnType<typeof setTimeout> | undefined;
  const clearTrimTimer = () => {
    if (trimTimer !== undefined) {
      clearTimeout(trimTimer);
      trimTimer = undefined;
    }
  };
  const scheduleTrim = (delayMs = 500) => {
    if (!isAvailable || typeof Toolbar.trimMemory !== 'function') return;
    clearTrimTimer();
    trimTimer = setTimeout(() => {
      trimTimer = undefined;
      if (!disposed && !mainOpenRef) Toolbar.trimMemory();
    }, delayMs);
  };
  const clearHwndSyncTimers = () => {
    for (const timer of hwndSyncTimers) clearTimeout(timer);
    hwndSyncTimers = [];
  };
  const scheduleHwndSync = () => {
    clearHwndSyncTimers();
    for (const delay of [16, 50]) {
      hwndSyncTimers.push(setTimeout(() => {
        if (disposed || !Window.get('selection')) return;
        const ev = Toolbar.poll();
        if (ev) handleToolbarEvent(ev);
      }, delay));
    }
  };
  const stopActiveBarGuard = () => {
    clearHwndSyncTimers();
    if (activeBarTimer !== undefined) {
      clearInterval(activeBarTimer);
      activeBarTimer = undefined;
    }
  };
  const startActiveBarGuard = () => {
    if (activeBarTimer !== undefined) return;
    activeBarTimer = setInterval(() => {
      const event = Toolbar.poll();
      if (event) handleToolbarEvent(event);
    }, 100);
  };
  function closeImmediate() {
    barController.cancelExit();
    pendingActionExitRev = null;
    stopActiveBarGuard();
    Window.get('selection')?.close();
  }
  function close() {
    closeImmediate();
  }
  function handleToolbarEvent(event: string) {
    if (!event) return;
    if (event === 'hide') {
      if (pendingActionExitRev !== null && pendingActionExitRev === actions().rev) {
        return;
      }
      if (!Window.get('selection')) {
        closeImmediate();
        return;
      }
      barController.playExit({
        variant: 'dismiss',
        place: actions().place ?? 'below',
        onDone: closeImmediate,
      });
      return;
    }
    const next: ActionBar = JSON.parse(event);
    next.labels = next.labels.map(action=>({...action,title:t(action.title)}));
    barController.cancelExit();
    pendingActionExitRev = null;
    actions.set(next);
    const pillWidth = barWidth(next.labels);
    const overlayWidth = Math.max(pillWidth, CONFIRM_PILL_MIN_WIDTH) + BAR_PAD_X * 2;
    const size = {width: overlayWidth, height: BAR_HEIGHT + BAR_PAD_TOP + BAR_PAD_BOTTOM};
    const origin = {x: next.x - overlayWidth / 2, y: next.y - BAR_PAD_TOP};
    const existing = Window.get('selection');
    if (existing) {
      existing.setBounds({origin, size});
      barController.playEnter(next.place ?? 'below');
    } else {
      Window.open(() => (
        <SelectionBarOverlay
          actions={actions}
          controller={barController}
          clickFeedback={clickFeedback}
          onAction={index => {
            const bar = actions();
            const outcome = Toolbar.run(bar.rev, index);
            if (outcome === 'done') {
              if (clickFeedback() === ClickFeedback.Off) {
                closeImmediate();
                if (mainOpenRef) refreshState();
              } else {
                pendingActionExitRev = bar.rev;
                barController.playExit({
                  delayMs: reduceMotion() ? 240 : 360,
                  variant: 'confirm',
                  place: bar.place ?? 'below',
                  confirmText: confirmLabelFor(bar.labels[index]),
                  onDone: () => {
                    if (pendingActionExitRev === bar.rev) pendingActionExitRev = null;
                    closeImmediate();
                    if (mainOpenRef) refreshState();
                  },
                });
              }
            } else if (outcome === 'stay') {
              if (mainOpenRef) refreshState();
            } else {
              closeImmediate();
            }
          }}
        />
      ), {
        id:'selection',
        title:'MioClip Actions',
        kind:'overlay',
        transparent:true,
        shadow:false,
        focusable:false,
        activate:false,
        taskbar:false,
        pointerEvents:'box-none',
        defaultPosition:origin,
        defaultSize:size,
      });
    }
    scheduleHwndSync();
    startActiveBarGuard();
    if (mainOpenRef) refreshState();
  }
  function change(key:string,value:string,enabled:boolean) {
    const issue = Toolbar.change(key,value,enabled);
    error.set(issue);
    if (issue) return false;
    close();
    refreshState();
    if (['language','appearance','accent','material'].includes(key)) applyAppearance(state());
    return true;
  }
  const system=systemControls(state,change,()=>{if(!Toolbar.trigger())error.set(t('快捷键尚未启用'));});
  const SystemPanel=system.Panel;
  if (typeof Toolbar.waitEvent === 'function') {
    void (async () => {
      while (!disposed) {
        try {
          const event = await Toolbar.waitEvent();
          if (disposed) break;
          if (event) handleToolbarEvent(event);
        } catch {
          break;
        }
      }
    })();
  }
  const install = installer(()=>{query.set('');state.set(JSON.parse(Toolbar.snapshot()));});
  const InstallMenu=install.Menu, InstallStatus=install.Status, InstallConfirm=install.Confirm;
  async function openExternal(url: string) {
    error.set('');
    try { if ((await openUrl(url)).opened) return; } catch {}
    error.set((english()?'Open in your browser: ':'请在浏览器中打开 ')+url);
  }
  const ruleSubs = ruleSubscriptionController(
    refreshState,
    () => { tab.set(5); void updates.check(true); },
    openExternal,
  );
  const RuleSubDialogs = ruleSubs.Dialogs;
  function handleIncomingArgs(rawArgs: string[]) {
    for (const raw of rawArgs) {
      const arg = raw.trim().replace(/^"|"$/g, '');
      if (!arg) continue;
      showMain();
      if (arg.startsWith('mioclip://')) {
        const body = arg.slice('mioclip://'.length);
        const [actionPart, queryPart = ''] = body.split('?', 2);
        const action = actionPart.replace(/^\/+|\/+$/g, '');
        if (action === 'subscribe-rules' || action === 'rules') {
          tab.set(2);
          void ruleSubs.probeSource('url', arg);
        } else if (action === 'install-extension' || action === 'install') {
          const params = queryPart.split('&');
          let extUrl = '';
          for (const pair of params) {
            const idx = pair.indexOf('=');
            if (idx > 0 && pair.slice(0, idx) === 'url') {
              extUrl = decodeURIComponent(pair.slice(idx + 1).replace(/\+/g, ' '));
            }
          }
          if (extUrl) {
            tab.set(1);
            void install.prepare('url', extUrl);
          }
        }
      } else if (/\.json$/i.test(arg)) {
        tab.set(2);
        void ruleSubs.probeSource('drop', arg);
      } else if (/\.(mioclipextz|popclipextz)$/i.test(arg)) {
        tab.set(1);
        void install.prepare('drop', `file:///${arg.replace(/\\/g, '/')}`);
      }
    }
  }
  let initialArgs: string[] = [];
  try {
    initialArgs = JSON.parse(Toolbar.takeLaunchArgs());
  } catch {}
  const startSilently = isAvailable && !!state().silentStart && !initialArgs.some(a => a.trim().length > 0);
  const mainOpen = signal(!startSilently);
  mainOpenRef = !startSilently;
  let disposeHud: (() => void) | undefined;
  function showMain() {
    clearTrimTimer();
    disposeHud?.();
    const existing = Window.get('main');
    if (existing) {
      existing.focus();
      return;
    }
    mainOpenRef = true;
    mainOpen.set(true);
    refreshState();
    queueMicrotask(() => Window.get('main')?.focus());
  }
  const offSecondInstance = isAvailable
    ? Application.on('secondInstance', ({ args }) => handleIncomingArgs(args))
    : undefined;
  const offReopen = Application.on('reopen', () => showMain());
  if (isAvailable) {
    Application.setQuitMode('explicit');
    effect(() => {
      Tray.set({
        icon: logo,
        tooltip: 'MioClip',
        onClick: () => showMain(),
        menu: [
          { label: t('显示主界面'), onSelect: () => showMain() },
          { label: t('打开扩展中心'), onSelect: () => { tab.set(1); error.set(''); showMain(); } },
          { type: 'separator' },
          { label: t('划词弹出'), checked: trayAuto(), onSelect: () => change('auto', '', !trayAuto()) },
          { label: t('长按粘贴'), checked: trayHold(), onSelect: () => change('hold', '', !trayHold()) },
          { type: 'separator' },
          { label: t('退出'), onSelect: () => Application.quit() },
        ],
      });
    });
    if (startSilently) {
      disposeHud = showStartupHud({
        subtitle: () =>
          state().shortcutEnabled && state().hotkey
            ? `${t('划词即刻弹出，或按')} ${state().hotkey}`
            : state().auto
              ? t('选中文本即刻弹出工具条')
              : state().hold
                ? t('长按输入区即可弹出粘贴')
                : t('点击托盘图标打开主界面'),
        onOpenMain: showMain,
      });
      scheduleTrim(3000);
    }
  }
  handleIncomingArgs(initialArgs);
  void Promise.allSettled([startupUpdateCheck, ruleSubs.sync('@startup', false)]).then(() => {
    if (!disposed && !mainOpenRef) scheduleTrim(1000);
  });
  cleanup(()=>{disposed=true;clearTrimTimer();stopActiveBarGuard();updates.dispose();system.dispose();offSecondInstance?.();offReopen();disposeHud?.();if(isAvailable)Tray.set(null);Toolbar.dismiss();close();});
  function triggers() {
    return <View class={panel()}>
      <Setting label={t('选中文字后显示工具条')} detail={english()?'Show matching actions next to selected text.':'在选区旁显示适用的扩展动作。'} checked={state().auto} onChange={v=>change('auto','',v)} />
      <View class="mx-4 h-px bg-border"/>
      <Setting label={t('长按输入区')} detail={`${t('按住鼠标')} ${state().delay} ${t('毫秒后显示粘贴动作。')}`} checked={state().hold} onChange={v=>change('hold','',v)} />
    </View>;
  }
  const active = () => state().extensions.filter(e=>e.enabled && !e.separator && !e.error);
  const previewActions = (): Action[] => {
    const raw = state().preview;
    if (Array.isArray(raw)) return raw.map(a => ({ ...a, title: t(a.title) }));
    const fallback: Action[] = [];
    let separator = false;
    for (const entry of state().extensions) {
      if (entry.separator) { separator = fallback.length > 0; continue; }
      if (!entry.enabled || entry.error) continue;
      const icon = entry.id === 'mioclip.open-link' ? 'link' : entry.id.startsWith('mioclip.') ? entry.id.slice(8) : null;
      fallback.push({ title: t(entry.name), icon, separator });
      separator = false;
    }
    return fallback;
  };
  const subscribedRuleCount = () => (state().subscriptions??[]).reduce((sum,s)=>sum+(s.enabled?s.activeCount:0),0);
  const rules = () => state().activeRuleCount ?? (subscribedRuleCount() + state().apps.length + state().sites.length);
  const todayCounts = () => state().todayStats?.extensions ?? {};
  const todayPopups = () => state().todayStats?.popups ?? 0;
  const todayRuns = () => state().todayStats?.runs ?? Object.values(todayCounts()).reduce((sum, n) => sum + n, 0);
  const todayTop = () => {
    const counts = todayCounts();
    return state().extensions
      .filter(e => !e.separator && (counts[e.id] ?? 0) > 0)
      .map((entry, idx) => ({ entry, idx, count: counts[entry.id] ?? 0 }))
      .sort((a, b) => b.count - a.count || a.idx - b.idx);
  };
  return <Window id="main" open={mainOpen()} onOpenChange={({open})=>{mainOpenRef=open;mainOpen.set(open);if(open){clearTrimTimer();refreshState();}else{scheduleTrim(500);}}} onFocusChange={({focused})=>{if(focused){refreshState();void updates.check();void ruleSubs.sync('',false);}}} title="MioClip" titleBar={{style:'hidden',height:42}} defaultSize={{width:910,height:620}} minSize={{width:760,height:500}} defaultPosition="center" backdrop={material()}>
    <View class={`flex-1 flex-row min-w-0 min-h-0 ${material()==='none'?'bg-background':material()==='hud'?'bg-[#F4F5F7]/[0.48] dark:bg-[#1A1A1E]/[0.48]':'bg-transparent'}`}>
      <Sidebar hasUpdate={!!updates.available()} tab={tab()} auto={!!state().auto} hold={!!state().hold} counts={[0,active().length,rules()]} onSelect={i=>{tab.set(i);error.set('');}} onToggle={(k,v)=>{change(k,'',v);}}/>
      <View class="flex-1 min-w-0 min-h-0">
        <View desktop={{windowDrag:true}} class="shrink-0 flex-row items-center justify-center" style={{height:isAvailable?Math.max(titleBar().height||0,44):44,paddingLeft:isAvailable?Math.max(titleBar().right+14,152):16,paddingRight:isAvailable?Math.max(titleBar().right+14,152):16}}>
          <Text class="text-[14px] font-semibold text-foreground">{t(pages[tab()])}</Text>
        </View>
        <UiPageTransition keyId={()=>pages[tab()]}>
        <Scroll class="flex-1 min-h-0" contentClass="p-3.5 flex-col gap-3 pb-6">
          {!!error() && <Text class="text-destructive text-[13px]">{error()}</Text>}
          {tab()===0 && <View class="gap-3">
            <View class="flex-row gap-3.5">
              <AppleCard class="flex-1" title={t('扩展')} icon="layers" right={<Text class="text-success text-[14px] font-semibold">{active().length} {english()?'active':'已启用'}</Text>}>
                <Text class="text-[12px] text-muted-foreground">{t('内置')} {active().filter(e=>e.builtin).length}  ·  {t('本地')} {active().filter(e=>!e.builtin).length}</Text>
              </AppleCard>
              <AppleCard class="flex-1" title={t('划词规则')} icon="filter" right={<Text class="text-warning text-[14px] font-semibold">{rules()}{english()?'':' 条'}</Text>}>
                <Text class="text-[12px] text-muted-foreground">{english()?'Subscriptions':'订阅'} {subscribedRuleCount()}  ·  {english()?'Apps':'应用'} {state().apps.length}  ·  {english()?'Sites':'网址'} {state().sites.length}</Text>
              </AppleCard>
            </View>
            <AppleCard
              title={t('工具条动作')}
              icon="appWindow"
              subtitle={t('实时预览工具条样式与顺序。实际弹出的动作随选区内容变化。')}
              right={<Choice icon="layers" label={t('管理扩展')} selected={false} onPress={()=>tab.set(1)}/>}
            >
              <View class="min-h-[82px] px-4 py-4 rounded-[10px] bg-black/[0.026] dark:bg-black/[0.22] border border-black/[0.04] dark:border-white/[0.055] items-center justify-center">
                {previewActions().length ? (
                  <ActionToolbar preview clickFeedback={clickFeedback()} testID="toolbar-preview" actions={previewActions()} onAction={()=>{}}/>
                ) : (
                  <View class="items-center gap-2.5">
                    <Text class="text-[12.5px] text-muted-foreground">{t('暂无已启用的工具条动作')}</Text>
                    <Choice label={t('选择要启用的扩展')} selected={false} onPress={()=>tab.set(1)}/>
                  </View>
                )}
              </View>
            </AppleCard>
            <AppleCard
              title={t('今日统计')}
              icon="activity"
              right={<Choice icon="barChart" label={t('详细统计')} selected={false} onPress={()=>tab.set(3)}/>}
              bodyClass="gap-2.5"
            >
              <View class="flex-row items-center rounded-[10px] px-4 py-3 bg-black/[0.028] dark:bg-white/[0.045]">
                <View testID="today-popups" class="flex-1 min-w-0 gap-0.5">
                  <Text class="text-[11.5px] font-medium text-muted-foreground">{t('今日弹出')}</Text>
                  <View class="flex-row items-baseline gap-1">
                    <Text class="text-[22px] font-semibold tracking-[-0.02em] text-foreground">{todayPopups()}</Text>
                    {!english() && <Text class="text-[12px] text-muted-foreground">次</Text>}
                  </View>
                </View>
                <View class="w-px h-8 mx-4 bg-black/[0.07] dark:bg-white/[0.09]"/>
                <View testID="today-runs" class="flex-1 min-w-0 gap-0.5">
                  <Text class="text-[11.5px] font-medium text-muted-foreground">{t('动作执行')}</Text>
                  <View class="flex-row items-baseline gap-1">
                    <Text class="text-[22px] font-semibold tracking-[-0.02em] text-foreground">{todayRuns()}</Text>
                    {!english() && <Text class="text-[12px] text-muted-foreground">次</Text>}
                  </View>
                </View>
                <View class="w-px h-8 mx-4 bg-black/[0.07] dark:bg-white/[0.09]"/>
                <View testID="today-top" class="flex-1 min-w-0 gap-0.5">
                  <Text class="text-[11.5px] font-medium text-muted-foreground">{t('最常使用')}</Text>
                  <Text class="text-[15px] font-semibold text-foreground truncate">
                    {todayTop()[0] ? t(todayTop()[0].entry.name) : t('暂无')}
                  </Text>
                </View>
              </View>
              {todayTop().length > 0 && <View testID="today-extensions">
                {todayTop().slice(0, 3).map((item,index) => <View>
                  {index>0 && <View class="ml-[36px] h-px bg-black/[0.055] dark:bg-white/[0.07]"/>}
                  <View class="min-h-[34px] flex-row items-center gap-2.5 py-1">
                    <View class="w-[26px] h-[26px] rounded-[7px] items-center justify-center bg-black/[0.045] dark:bg-white/[0.09]">
                      <ExtensionGlyph entry={item.entry} active sizeClass="w-3.5 h-3.5"/>
                    </View>
                    <Text class="flex-1 min-w-0 text-[13px] font-medium text-foreground truncate">{t(item.entry.name)}</Text>
                    <Text class="text-[13px] font-semibold text-foreground">{`${item.count}${english()?'':' 次'}`}</Text>
                  </View>
                </View>)}
              </View>}
            </AppleCard>
          </View>}
          {tab()===1 && <View testID="extension-drop" class={`gap-3 min-h-[410px] ${install.hover()?'bg-muted rounded-xl':''}`} onFileDragEnter={()=>install.hover.set(true)} onFileDragLeave={()=>install.hover.set(false)} onFileDrop={install.drop}>
            <View class="flex-row items-center gap-1.5 flex-wrap">
              <InstallMenu/>
              <ToolbarIconButton icon="separatorVertical" label={english()?'Add divider':'添加分隔线'} onPress={()=>{if(change('separator','',true)) query.set('');}}/>
              <ToolbarIconButton icon="folder" label={english()?'Open folder':'打开扩展目录'} onPress={()=>{if(!Toolbar.openFolder())error.set(english()?'Could not open folder':'无法打开扩展目录');}}/>
              <ToolbarIconButton icon="cloudDownload" label={t('更新所有云端扩展')} disabled={!hasOnlineExtensions() || install.busy()} onPress={()=>void install.updateAll()}/>
              <ToolbarIconButton icon="rotateCcw" label={t('重新加载本地扩展')} onPress={()=>change('refresh','',true)}/>
              <View class="flex-1"/>
              <View role="button" accessible accessibilityLabel={english()?'Extension marketplace':'打开扩展市场'} onPress={()=>void openExternal(english()?'https://mioclip.github.io/extensions/':'https://mioclip.github.io/zh/extensions/')} class="flex-row items-center gap-1.5 h-[32px] px-3 rounded-[8px] bg-primary hover:opacity-90 active:opacity-80">
                <Icon name="layers" size={14} tone="primary-foreground"/><Text class="font-semibold text-[12.5px] text-primary-foreground">{english()?'Extension marketplace':'打开扩展市场'}</Text>
              </View>
            </View>
            <View class="flex-row"><Input class={field} value={query()} placeholder={t('搜索名称或扩展 ID')} onChange={({value})=>query.set(value)}/></View>
            <InstallStatus/>
            <ExtensionList update={install.update} items={state().extensions} query={query()} change={change} onRemoved={refreshState}/>
          </View>}
          {tab()===2 && <Rules apps={state().apps} sites={state().sites} subscriptions={state().subscriptions??[]} ruleSubs={ruleSubs} change={change}/>}
          {tab()===3 && <Statistics extensions={state().extensions} revision={statsRev()}/>}
          {tab()===4 && <View class="gap-3">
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
              <View class="h-px bg-border"/>
              <View class="flex-row justify-between items-center py-3"><Text class="text-[13px] text-foreground">{t('点击反馈')}</Text>
                <AppleSelect class="w-[140px]" accessibilityLabel={t('点击反馈')} value={String(clickFeedback())} items={[{title:t('确认胶囊'),value:String(ClickFeedback.Capsule)},{title:t('关闭'),value:String(ClickFeedback.Off)}]} onChange={value=>change('clickFeedback',value,true)}/>
              </View>
            </View>
            <SystemPanel/>
          </View>}
          {tab()===5 && <View class="gap-3">
            <View class={`p-6 flex-row items-center gap-2 ${panel()}`}>
              <View class="flex-1 gap-1">
                <Text class="font-semibold text-[22px] text-foreground">MioClip</Text>
                <Text class={caption}>v{updates.info.version??"0.1.1"} · Windows</Text>
              </View>
              {[
                {label: english()?'GitHub repository':'GitHub 仓库', icon:'github' as IconName, url:'https://github.com/mioclip/mioclip'},
                {label: english()?'MioClip website':'MioClip 官网', icon:'globe' as IconName, url:english()?'https://mioclip.github.io/':'https://mioclip.github.io/zh/'},
              ].map(link => <Button accessibilityLabel={link.label} tooltip={<ButtonTooltip label={link.label}/>}
                class="w-9 h-9 items-center justify-center rounded-full bg-muted hover:bg-sidebar-accent active:opacity-70 focus-visible:border focus-visible:border-primary"
                onPress={()=>void openExternal(link.url)}>
                <Icon name={link.icon} size={20} strokeWidth={2} tone="foreground"/>
              </Button>)}
            </View>
            <UpdateCard updates={updates} priority={state().updatePriority} onPriority={value=>change('updatePriority',value,true)}/>
          </View>}
        </Scroll></UiPageTransition><InstallConfirm/><RuleSubDialogs/>
      </View>
    </View>
  </Window>;
}
mount(MioClip);
