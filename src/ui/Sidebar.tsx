import {t} from './i18n';
import { View, Text, Image, signal, effect, createAnimatedValue, reduceMotion, token } from 'nsh';
import { isAvailable, titleBar } from 'nsh/desktop';
import { NavIcon } from './NavIcon';
import { Icon } from './Icon';
import { AppleSwitch } from './controls';

import logo from '../../icon.png';

export const pages = ['概览', '扩展中心', '规则管理', '使用统计', '常规设置', '关于'] as const;
const icons = ['gauge', 'layers', 'filter', 'chart', 'settings', 'info'] as const;

// Match MioPipe's 35px rows and 4px spacing with one moving selection surface.
export function Sidebar(props: {
  hasUpdate: boolean;
  tab: number;
  auto: boolean;
  hold: boolean;
  counts: number[];
  onSelect: (index: number) => void;
  onToggle: (key: 'auto' | 'hold', enabled: boolean) => void;
}) {
  const pill = createAnimatedValue(props.tab * 39);
  const triggers = pages.map(()=>signal(0));
  let previous = props.tab;
  function animate(index:number) {
    if (!reduceMotion()) triggers[index].update(n=>n+1);
  }
  effect(() => {
    const current = props.tab;
    if (current===previous) return;
    previous=current;
    if (reduceMotion()) pill.set(current*39);
    else {
      void pill.spring(current*39, {stiffness:340,damping:26,mass:0.85});
      animate(current);
    }
  });
  const active = () => props.auto || props.hold;
  const statusLabel = () => props.auto ? t('正在监听划词') : props.hold ? t('仅长按粘贴') : t('自动划词已暂停');
  return <View class="w-[214px] shrink-0 flex-col bg-transparent">
    <View desktop={{windowDrag:true}} style={{height:isAvailable ? Math.max(titleBar().height || 0,30):14}}/>
    <View class="flex-1 flex-col px-3 pb-3.5 min-h-0">
      <View class="flex-col items-center gap-2.5 px-1">
        <View desktop={{windowDrag:true}} class="w-[56px] h-[56px] rounded-[15px] overflow-hidden shadow-[0_4px_12px_rgba(0,0,0,0.16)]">
          <Image src={logo} class="w-[56px] h-[56px] object-cover"/>
        </View>
        <View class="flex-row items-center justify-center gap-1.5 mt-0.5">
          <View class={`w-2 h-2 rounded-full ${active()?'bg-success':'bg-muted-foreground'}`}/>
          <Text class="text-[12px] font-medium text-muted-foreground">{statusLabel()}</Text>
        </View>
      </View>
      <View class="my-3 mx-1 h-px bg-black/[0.08] dark:bg-white/[0.09]"/>
      <View class="relative flex-1 flex-col gap-1 min-h-0">
        <View class="pointer-events-none absolute left-0 right-0 h-[35px] rounded-[9px] flex-row items-center bg-black/[0.08] dark:bg-white/[0.13] border border-black/[0.03] dark:border-white/[0.05]" style={{transform:[{translateY:pill}]}}>
          <View class="w-[3px] h-[16px] rounded-full ml-1 bg-primary"/>
        </View>
        {pages.map((label,index)=><View role="tab" accessible accessibilityLabel={t(label)} onPress={()=>{if(props.tab===index) animate(index); props.onSelect(index);}} class={`h-[35px] px-3 rounded-[9px] flex-row items-center justify-between transition-all duration-150 active:scale-[0.985] motion-reduce:active:scale-100 motion-reduce:transition-none ${props.tab===index?'':'hover:bg-black/[0.045] dark:hover:bg-white/[0.065]'}`}>
          <View class="flex-row items-center gap-2.5"><NavIcon name={icons[index]} trigger={triggers[index]} color={token(props.tab===index?'primary':'muted-foreground')}/><Text class={`text-[13px] text-foreground ${props.tab===index?'font-semibold':'font-medium'}`}>{t(label)}</Text></View>
          {index===5 && props.hasUpdate && <View testID="update-dot" accessible accessibilityLabel={t("发现新版本")} class="w-2 h-2 rounded-full bg-destructive"/>}
          {(index===1||index===2)&&<View class="px-1.5 py-0.5 rounded-full bg-black/[0.07] dark:bg-white/[0.13]"><Text class="text-[10.5px] font-semibold text-foreground">{props.counts[index]}</Text></View>}
        </View>)}
      </View>
      <View class="mt-1.5 mb-2 mx-1 h-px bg-black/[0.07] dark:bg-white/[0.08]"/>
      <View testID="sidebar-triggers" class="rounded-[11px] px-2.5 py-1 bg-white/62 dark:bg-white/[0.06] border border-black/[0.055] dark:border-white/[0.08] shadow-[0_1px_2px_rgba(0,0,0,0.03)]">
        <View class="h-[34px] flex-row items-center justify-between gap-2">
          <View onPress={()=>props.onToggle('auto',!props.auto)} class="flex-1 flex-row items-center gap-2 min-w-0 py-1">
            <View class={`w-[22px] h-[22px] rounded-[6px] items-center justify-center ${props.auto?'bg-success/14 dark:bg-success/20':'bg-black/[0.045] dark:bg-white/[0.07]'}`}>
              <Icon name="zap" size={12.5} tone={props.auto?'success':'muted-foreground'}/>
            </View>
            <Text class="text-[12.5px] font-medium text-foreground truncate">{t('划词弹出')}</Text>
          </View>
          <AppleSwitch size="sm" accessibilityLabel={t('划词弹出')} checked={props.auto} onChange={v=>props.onToggle('auto',v)}/>
        </View>
        <View class="ml-[30px] h-px bg-black/[0.055] dark:bg-white/[0.07]"/>
        <View class="h-[34px] flex-row items-center justify-between gap-2">
          <View onPress={()=>props.onToggle('hold',!props.hold)} class="flex-1 flex-row items-center gap-2 min-w-0 py-1">
            <View class={`w-[22px] h-[22px] rounded-[6px] items-center justify-center ${props.hold?'bg-success/14 dark:bg-success/20':'bg-black/[0.045] dark:bg-white/[0.07]'}`}>
              <Icon name="clock" size={12.5} tone={props.hold?'success':'muted-foreground'}/>
            </View>
            <Text class="text-[12.5px] font-medium text-foreground truncate">{t('长按粘贴')}</Text>
          </View>
          <AppleSwitch size="sm" accessibilityLabel={t('长按粘贴')} checked={props.hold} onChange={v=>props.onToggle('hold',v)}/>
        </View>
      </View>
    </View>
  </View>;
}
