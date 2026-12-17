import { Scroll, Picker, Text, View, signal } from 'nsh';
import { Button, Input, Dialog, Popover } from 'nsh/base';
import { Toolbar } from 'mioclip-native';
import { Icon } from './Icon';
import { AppleCard, inputSurfaceClass } from './Surface';
import { Choice, AppleSegmented, AppleSelect, IconButton } from './controls';
import { t, english } from './i18n';
import type { Change } from './ExtensionList';
import type { RuleSubscriptionView, RuleSubscriptionsController } from './RuleSubscriptions';

const modes = [['disabled','完全静默'],['pure_uia','无感取词'],['aggressive','剪贴板增强']];
export function Rules(props: {
  apps:{pattern:string;mode:string}[];
  sites:string[];
  subscriptions:RuleSubscriptionView[];
  ruleSubs:RuleSubscriptionsController;
  change:Change;
}) {
  const segment = signal<'subs'|'apps'|'sites'>('subs'), draft = signal(''), notice = signal('');
  const running = signal<string[] | null>(null), filter = signal('');
  const showAll = signal(false);
  const site = () => segment() === 'sites';
  const processes = () => (running()??[]).filter(name=>name.toLowerCase().includes(filter().trim().toLowerCase()));
  function showProcesses(all:boolean) {
    showAll.set(all);
    running.set(JSON.parse(Toolbar.runningApps(all)));
  }
  const rows = () => site() ? props.sites.map(pattern=>({pattern,mode:''})) : props.apps;
  const field = () => `flex-1 min-w-0 h-9 rounded-lg border px-3 text-[13px] text-foreground ${inputSurfaceClass()}`;
  function add(pattern:string) {
    const value=pattern.trim();
    if (!value) return;
    const exists=rows().some(r=>site()?r.pattern===value:r.pattern.toLowerCase()===value.toLowerCase());
    if (exists) { notice.set(english()?'Rule already exists':'该规则已存在');return; }
    if (props.change(site()?'site':'app',value,true)) {draft.set('');running.set(null);notice.set('');}
  }
  async function browse() {
    try {
      const [file]=await Picker.pickFiles({filters:[{name:'Windows',extensions:['exe']}],maxSize:1});
      if (file && !site() && /\.exe$/i.test(file.name)) add(file.name);
    } catch {notice.set(english()?'Could not open the file picker':'无法打开文件选择器');}
  }
  const SubsSection = props.ruleSubs.Section;
  return <View class="gap-3">
    <AppleSegmented class="w-[330px]" value={segment()}
      options={[{label:t('规则订阅'),value:'subs'},{label:t('应用规则'),value:'apps'},{label:t('网址规则'),value:'sites'}]}
      onChange={value=>{segment.set(value);draft.set('');notice.set('');running.set(null);}}/>
    {segment()==='subs' ? <SubsSection items={props.subscriptions}/> : <AppleCard title={site()?t('网址规则'):t('应用规则')} icon={site()?'shield':'appWindow'} right={<View class="flex-row items-center gap-1">
        <Text class="text-[13px] text-muted-foreground">{rows().length}</Text>
        {site() && <Popover placement="bottom" align="end" offset={6} popupClass="w-[350px] p-4 bg-popover rounded-xl border border-border shadow-lg"
          trigger={<View role="button" accessible accessibilityLabel={english()?'Matching examples':'匹配示例'} class="w-8 h-8 items-center justify-center hover:bg-muted rounded-full"><Icon name="alertCircle" size={17} tone="primary"/></View>}>
          <View class="gap-3"><Text class="text-foreground text-[14px] font-semibold">{english()?'Matching examples':'匹配示例'}</Text>
      {['figma.com','*.figma.com','!docs.figma.com','figma.com/design/*'].map((example,i)=><View class="flex-row gap-3"><Text class="w-[160px] text-[12px] text-foreground">{example}</Text><Text class="flex-1 text-[12px] text-muted-foreground">{(english()?['Exact domain','Domain and subdomains','Exception','Only matching paths']:['仅匹配主域名','包含所有子域名','例外放行','仅匹配指定路径'])[i]}</Text></View>)}
          </View>
        </Popover>}
      </View>}
      subtitle={site()?t('在匹配的网页中暂停划词。使用 *.example.com 包含子域名。'):(english()?'New rules silence the toolbar. Select a capture mode for each app.':'新添加的应用默认静默。可为每个应用单独选择取词方式。')} bodyClass="gap-1.5">
      <View class="flex-row gap-2 items-center">
        <Input class={field()} accessibilityLabel={site()?t('网址规则'):t('应用规则')} value={draft()} onChange={({value})=>{draft.set(value);notice.set('');}} onSubmit={()=>add(draft())} placeholder={site()?t('例如 figma.com'):t('例如 notepad.exe')}/>
        <Button disabled={!draft().trim()} accessibilityLabel={t('添加规则')} onPress={()=>add(draft())} class="h-9 px-3 flex-row items-center gap-1 rounded-lg bg-primary hover:opacity-90 disabled:opacity-50 active:opacity-80"><Icon name="plus" size={14} tone="primary-foreground"/><Text class="text-primary-foreground font-medium text-[13px]">{t('添加规则')}</Text></Button>
      </View>
      {!site() && <View class="flex-row gap-1">
        <Choice icon="folder" label={english()?'Choose .exe…':'选择 .exe 文件…'} selected={false} onPress={()=>void browse()}/>
        <Choice icon="appWindow" label={english()?'Running apps':'从运行中的应用选择'} selected={running()!==null} onPress={()=>{filter.set('');notice.set('');showProcesses(false);}}/>
      </View>}
      {!!notice() && <Text class="text-destructive text-[12px]">{notice()}</Text>}
      {!rows().length && <Text class="py-5 text-[13px] text-muted-foreground">{english()?'No rules yet':'还没有规则'}</Text>}
      {rows().map(rule=><View class="flex-col">
        <View class="h-px bg-border"/>
        <View class="flex-row min-h-[42px] items-center gap-2 px-1 py-1">
          <Icon name={site()?'shield':'appWindow'} size={16} tone="muted-foreground"/>
          <Text class="flex-1 min-w-0 text-[13px] font-medium text-foreground truncate">{rule.pattern}</Text>
          {!site() && <AppleSelect class="w-[148px]" accessibilityLabel={rule.pattern} value={rule.mode}
            items={modes.map(([value,label])=>({value,title:t(label)}))}
            onChange={key=>{if(rule.mode!==key)props.change('mode',JSON.stringify([rule.pattern,key]),true);}}/>}
          <IconButton icon="trash" danger label={`${t('移除')} ${rule.pattern}`} onPress={()=>props.change(site()?'site':'app',rule.pattern,false)}/>
        </View>
      </View>)}
    </AppleCard>}
    <Dialog open={running()!==null} animation="fade" accessibilityLabel={english()?'Running apps':'选择运行中的应用'} onOpenChange={({open})=>{if(!open) running.set(null);}}
      class="w-full h-full items-center justify-center pointer-events-none" backdropClass="bg-black/25 dark:bg-black/50">
      <View class="pointer-events-auto w-[460px] max-w-[90%] h-[410px] max-h-[85%] rounded-[16px] bg-popover border border-border shadow-xl p-4 gap-3">
      <View class="flex-row items-center justify-between">
        <Text class="text-[15px] text-foreground font-semibold">{english()?'Running apps':'选择运行中的应用'}</Text>
        <IconButton icon="x" label={english()?'Cancel':'取消'} onPress={()=>running.set(null)}/>
      </View>
      <View class="flex-row items-center gap-2">
        <Input class={field()} value={filter()} onChange={({value})=>filter.set(value)} placeholder={english()?'Filter processes':'搜索进程名'}/>
        <Choice label={english()?'Show all':'显示全部'} selected={showAll()} onPress={()=>showProcesses(!showAll())}/>
        <IconButton icon="rotateCcw" label={english()?'Refresh':'刷新'} onPress={()=>showProcesses(showAll())}/>
      </View>
      <Scroll class="flex-1 min-h-0">
        {!processes().length && <Text class="py-4 text-muted-foreground text-[13px]">{english()?'No matching processes':'没有匹配的进程'}</Text>}
        {processes().map(name=>{
          const exists=props.apps.some(r=>r.pattern.toLowerCase()===name.toLowerCase());
          return <Button accessibilityLabel={name} disabled={exists} onPress={()=>add(name)} class="h-10 px-2 flex-row items-center gap-2 rounded-lg hover:bg-muted disabled:opacity-50">
            <Icon name="appWindow" size={15} tone="muted-foreground"/><Text class="flex-1 text-[13px] text-foreground truncate">{name}</Text>
            <Icon name={exists?'check':'plus'} size={14} tone={exists?'muted-foreground':'primary'}/>
          </Button>;
        })}
      </Scroll>
      </View>
    </Dialog>
  </View>;
}
