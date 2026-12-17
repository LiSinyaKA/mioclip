import { colorScheme, setColorScheme, Text, View, signal } from 'nsh';
import {Input} from 'nsh/base';
import {Application, GlobalShortcut, isAvailable} from 'nsh/desktop';
import {Choice,Setting,AppleSegmented} from './controls';
import {AppleCard,material} from './Surface';
import {ACCENT_PRESETS,applyAccentTheme,type AccentPresetId} from './theme';
import {t,language} from './i18n';
import type {Change} from './ExtensionList';

export const ClickFeedback = { Off: 0, Capsule: 1 } as const;
export type ClickFeedbackMode = (typeof ClickFeedback)[keyof typeof ClickFeedback];

export type Preferences = {language:number;appearance:number;clickFeedback?:number;accent:AccentPresetId;material:'window'|'hud'|'none';offset:number;hotkey:string;shortcutEnabled:boolean;silentStart?:boolean};
const schemes = ['system','dark','light'] as const;
export function applyAppearance(p:Preferences) {
  language.set(p.language);
  material.set(p.material);
  setColorScheme(schemes[p.appearance] ?? 'system');
  applyAccentTheme(p.accent);
}

function Options(props:{label:string;selected:number;items:string[];choose:(index:number)=>void}) {
  return <View class="flex-row items-center justify-between gap-2 py-2 flex-wrap">
    <Text class="text-[13px] font-medium text-foreground">{t(props.label)}</Text>
    <AppleSegmented class="w-[250px]" size="sm" value={String(props.selected)}
      options={props.items.map((item,i)=>({label:t(item),value:String(i)}))} onChange={v=>props.choose(Number(v))}/>
  </View>;
}
export function Appearance(props:{prefs:Preferences;change:Change}) {
  const materials=['window','hud','none'];
  return <AppleCard title={t('外观与语言')} icon="sliders" bodyClass="gap-1">
    <Options label="显示语言" selected={props.prefs.language} items={['跟随系统','简体中文','English']} choose={i=>props.change('language',String(i),true)}/>
    <View class="h-px bg-border"/>
    <Options label="主题模式" selected={props.prefs.appearance} items={['跟随系统','深色','浅色']} choose={i=>props.change('appearance',String(i),true)}/>
    <View class="h-px bg-border"/>
    <Options label="窗口材质" selected={materials.indexOf(props.prefs.material)} items={['云母','毛玻璃','纯色']} choose={i=>props.change('material',materials[i],true)}/>
    <View class="flex-row items-center justify-between gap-4 pt-2.5 border-t border-black/[0.05] dark:border-white/[0.06]">
      <Text class="text-[13px] font-medium text-foreground">{t('高亮颜色')}</Text>
      <View class="flex-row items-center gap-2.5">
        {ACCENT_PRESETS.map(preset => {
          const selected = () => props.prefs.accent === preset.id;
          return (
            <View role="button" accessible accessibilityLabel={t(preset.label)}
              onPress={() => props.change('accent', preset.id, true)}
              class={`w-[24px] h-[24px] rounded-full items-center justify-center transition-transform duration-150 active:scale-[0.9] motion-reduce:transition-none motion-reduce:active:scale-100 ${
                selected() ? 'border-[1.5px] border-black/[0.28] dark:border-white/[0.55] p-[2px]' : ''
              }`}>
              <View class="w-[18px] h-[18px] rounded-full items-center justify-center shadow-[0_1px_2px_rgba(0,0,0,0.2)]"
                style={{backgroundColor: colorScheme() === 'dark' ? preset.swatchDark : preset.swatchLight}}>
                {selected() && <View class="w-[6px] h-[6px] rounded-full bg-white"/>}
              </View>
            </View>
          );
        })}
      </View>
    </View>
  </AppleCard>;
}

export function systemControls(prefs:()=>Preferences, change:Change, invoke:()=>void) {
  const registered=signal('');
  const pending=signal(false);
  const failure=signal('');
  const login=signal(false);
  const loginAvailable=signal(false);
  const draft=signal(prefs().hotkey);
  let disposed=false;
  async function bind(spec:string,enable:boolean,save=true) {
    if (pending() || !isAvailable) return;
    const old=registered();
    const key=spec.trim().toLowerCase();
    pending.set(true);
    failure.set('');
    try {
      if(enable && old!==key) {
        if(!key || !(await GlobalShortcut.register(key,invoke))) throw Error();
        if(disposed){GlobalShortcut.unregister(key);return;}
      }
      if(save&&!change('shortcut',spec.trim(),enable)) {
        if(enable&&key!==old) GlobalShortcut.unregister(key);
        return;
      }
      if(old && (!enable || key!==old))GlobalShortcut.unregister(old);
      registered.set(enable?key:'');
      draft.set(spec.trim());
    } catch { failure.set('快捷键已被占用或格式无效'); }
    finally {pending.set(false);}
  }
  if(isAvailable){
    void Application.launchAtLogin().then(value=>{login.set(value);loginAvailable.set(true);}).catch(()=>failure.set('使用系统设置失败'));
    if(prefs().shortcutEnabled)void bind(prefs().hotkey,true,false);
  }
  function Panel(){
    return <AppleCard title={t('系统与快捷键')} icon="settings" bodyClass="gap-2">
      <Setting label={t('全局快捷键')} detail={registered()?`${prefs().hotkey} · ${t('暂停自动划词时也能唤起工具条。')}`:t('快捷键尚未启用')} checked={!!registered()} onChange={v=>void bind(v?draft():prefs().hotkey,v)}/>
      <View class="flex-row items-center gap-2"><Input accessibilityLabel={t('全局快捷键')} value={draft()} onChange={({value})=>draft.set(value)} class="flex-1 h-9 px-3 text-foreground rounded-md bg-background border border-border"/><Choice label={t('应用')} selected onPress={()=>void bind(draft(),true)}/><Choice label={t('重置')} selected={false} onPress={()=>draft.set('Ctrl+Alt+Q')}/></View>
      {loginAvailable()&&<Setting label={t('登录时启动')} detail={t('登录 Windows 时自动启动 MioClip。')} checked={login()} onChange={v=>{void Application.setLaunchAtLogin(v).then(()=>login.set(v)).catch(()=>failure.set('使用系统设置失败'));}}/>}
      <View class="h-px bg-border"/>
      <Setting label={t('静默启动')} detail={t('启动时不打开主窗口，仅在后台托盘运行并显示轻提示。')} checked={!!prefs().silentStart} onChange={v=>change('silentStart','',v)}/>
      {!!failure() && <Text class="text-destructive text-[12px]">{t(failure())}</Text>}
    </AppleCard>;
  }
  return {Panel,dispose:()=>{disposed=true;if(registered())GlobalShortcut.unregister(registered());}};
}
