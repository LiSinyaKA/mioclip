import {t,english} from './i18n';
import {cardSurfaceClass} from './Surface';
import {createAnimatedValue,PanResponder,reduceMotion,signal, Text, View} from 'nsh';
import { Button, Dialog, Input } from 'nsh/base';
import { customTextCaption } from './ActionButton';
import { ButtonTooltip } from './ButtonTooltip';
import { Icon, resolveIconName } from './Icon';
import { IconPickerDialog, type IconPickerTarget } from './IconPickerDialog';
import { isInlineSvg, parseInlineSvg, SvgIcon } from './SvgIcon';
import { AppleSegmented, AppleSelect, AppleSwitch, IconButton, Choice, Setting } from './controls';
import { Toolbar } from 'mioclip-native';

type Field = {id:string; label:string; hint?:string; kind:'choice'|'text'|'multiline'|'path'|'toggle'|'secret'|'heading'; value?:string; choices?:{label:string;value:string}[]; filters?:string[]};
export type Extension = {version?:string; online:boolean; id:string; name:string; separator:boolean; enabled:boolean; builtin:boolean; error:string|null; icon?:string|null; customIcon?:string|null; defaultIcon?:string|null; description?:string; fields:Field[]};
export type Change = (key:string, value:string, enabled:boolean)=>boolean;

export function ExtensionGlyph(props:{entry:Extension; active?:boolean; sizeClass?:string}) {
  const rawIcon = () => props.entry.icon || (props.entry.id==='mioclip.open-link'?'link':props.entry.id.replace(/^mioclip\./,''));
  const svg = () => {
    const raw = rawIcon();
    return isInlineSvg(raw) && parseInlineSvg(raw) !== null ? raw.trim() : null;
  };
  const customCaption = () => customTextCaption(rawIcon());
  const resolved = () => (customCaption() !== null ? undefined : resolveIconName(rawIcon()));
  const lower = () => rawIcon().trim().toLowerCase();
  const size = () => (props.sizeClass ? 14 : 16);
  const tone = () => (props.active ?? props.entry.enabled)?'primary':'muted-foreground';
  return <>{svg()
    ? <SvgIcon svg={svg()!} size={size()} tone={tone()}/>
    : resolved()
      ? <Icon name={resolved()!} size={size()} strokeWidth={2} tone={tone()}/>
      : customCaption()
        ? <Text class="text-[10.5px] font-semibold text-foreground truncate px-0.5">{customCaption()!}</Text>
        : (lower()==='upper'||lower()==='lower')
          ? <Text class="text-[12px] text-muted-foreground font-semibold">{lower()==='upper'?'AB':'ab'}</Text>
          : (lower()==='text'||lower()==='none')
            ? <Text class="text-[11px] text-muted-foreground font-semibold">Aa</Text>
            : <Icon name={props.entry.separator?'moreHorizontal':'code'} size={size()} tone={tone()}/>}</>;
}

function ExtensionSourceBadge(props:{entry:Extension}) {
  const isBuiltin = props.entry.builtin;
  const isCloud = !isBuiltin && props.entry.online;
  const icon = isBuiltin ? 'package' : isCloud ? 'cloud' : 'folder';
  const tone = isCloud ? 'primary' : 'muted-foreground';
  const label = isBuiltin ? t('内置') : isCloud ? t('云端') : t('本地');
  const a11y = isBuiltin ? t('内置扩展') : isCloud ? t('云端扩展') : t('本地扩展');
  const pillClass = isCloud
    ? 'bg-primary/10'
    : isBuiltin
      ? 'bg-black/[0.045] dark:bg-white/[0.075]'
      : 'bg-black/[0.055] dark:bg-white/[0.09]';
  const textClass = isCloud ? 'text-primary' : 'text-muted-foreground';
  return (
    <View accessible accessibilityLabel={a11y} class={`flex-row items-center gap-1 px-1.5 h-[18px] rounded-full shrink-0 ${pillClass}`}>
      <Icon name={icon} size={10.5} strokeWidth={2.1} tone={tone}/>
      <Text class={`text-[10.5px] font-medium ${textClass}`}>{label}</Text>
    </View>
  );
}

export function ExtensionList(props:{update:(id:string)=>void;items:Extension[]; query:string; change:Change; onRemoved?:()=>void}) {
  const expanded = signal('');
  const patch = signal<Record<string,string>>({});
  const iconPickerEntry = signal<IconPickerTarget|null>(null);
  function openIconPicker(entry: Extension) {
    iconPickerEntry.set({
      id: entry.id,
      name: entry.name,
      icon: entry.icon,
      customIcon: entry.customIcon,
      defaultIcon: entry.defaultIcon,
    });
  }
  const deleteTarget = signal<Extension|null>(null);
  const deleting = signal(false);
  const deleteError = signal('');
  function formatDeleteError(err:unknown) {
    const raw = String(err).replace(/^Error:\s*/,'');
    const parts = raw.split(' / ');
    return parts.length === 2 ? parts[english() ? 1 : 0] : raw;
  }
  async function confirmDelete() {
    const target = deleteTarget();
    if (!target || deleting()) return;
    deleting.set(true);
    deleteError.set('');
    try {
      await Toolbar.uninstallExtension(target.id);
      if (expanded() === target.id) expanded.set('');
      deleteTarget.set(null);
      if (props.onRemoved) props.onRemoved();
      else props.change('refresh', '', true);
    } catch (err) {
      deleteError.set(formatDeleteError(err));
    } finally {
      deleting.set(false);
    }
  }
  function toggle(id:string) {
    if (expanded() !== id && Object.keys(patch()).length) return;
    expanded.set(expanded() === id ? '' : id);
    patch.set({});
  }
  function update(id:string,value:string) { patch.set({...patch(),[id]:value}); }
  const items = () => props.items.filter(e=>`${t(e.name)} ${e.name} ${e.id} ${e.description??''}`.toLowerCase().includes(props.query.trim().toLowerCase()));
  const hasQuery = () => props.query.trim().length > 0;
  const enabledItems = () => items().filter(e => e.enabled && !e.error);
  const disabledItems = () => items().filter(e => !e.enabled || !!e.error);
  const enabledCount = () => enabledItems().filter(e => !e.separator).length;
  const sortableEnabled = () => !hasQuery() && enabledItems().length > 1;
  const heights = new Map<string,number>();
  // Pointer updates only write the active row's transform. Publish a list
  // change when the insertion slot changes, not for every mouse move.
  const offset = createAnimatedValue(0);
  const drag = signal<{id:string;from:number;to:number;height:number}|null>(null);
  function shift(i:number) {
    const d=drag();
    if (!d) return 0;
    if (i===d.from) return offset;
    if (i>d.from && i<=d.to) return -d.height;
    if (i<d.from && i>=d.to) return d.height;
    return 0;
  }
  function moveHandle(entry:Extension,from:number) {
    const pan = PanResponder.create({
      onStartShouldSetPanResponder:()=>sortableEnabled(),
      onPanResponderTerminationRequest:()=>false,
      onPanResponderGrant:()=>{
        offset.set(0);
        drag.set({id:entry.id,from,to:from,height:heights.get(entry.id)??55});
      },
      onPanResponderMove:(_,gesture)=>{
        const cur=drag();
        const list=enabledItems();
        if (!cur || cur.id!==entry.id) return;
        const dir=gesture.dy<0?-1:1;
        let distance=0, to=from;
        for(let i=from+dir;i>=0&&i<list.length;i+=dir) {
          const height=heights.get(list[i].id)??55;
          if(Math.abs(gesture.dy)>=distance+height/2)to=i;
          distance+=height;
        }
        offset.set(dir*Math.min(distance,Math.abs(gesture.dy)));
        if (to!==cur.to) drag.set({...cur,to});
      },
      onPanResponderRelease:()=>{
        const d=drag();drag.set(null);
        const list=enabledItems();
        if(d && d.id===entry.id && d.to!==d.from && !hasQuery()) {
          const targetEntry = list[d.to];
          const fullTarget = targetEntry ? props.items.findIndex(x => x.id === targetEntry.id) : -1;
          if (fullTarget >= 0) props.change('reorder', JSON.stringify([d.id, fullTarget]), true);
        }
      },
      onPanResponderTerminate:()=>drag.set(null),
    });
    return <View {...pan.panHandlers} testID={`grip-${entry.id}`} accessible accessibilityLabel={`${english()?'Drag to reorder':'拖动排序'} ${t(entry.name)}`}
      class="w-7 h-9 justify-center items-center hover:bg-muted rounded-md" style={{cursor:drag()?.id===entry.id?'grabbing':'grab'}}>
      <Icon name="grip" size={17} tone="muted-foreground"/>
    </View>;
  }
  function renderRow(entry: Extension, index: number, sortable: boolean) {
    const showGrip = sortable && !hasQuery();
    const indentCls = showGrip ? 'ml-[46px]' : 'ml-[38px]';
    const titleTone = entry.separator || entry.enabled || entry.error ? 'text-foreground' : 'text-foreground/75';
    return <View onLayout={e=>{if(!drag() && e.bounds.size.height>0)heights.set(entry.id,e.bounds.size.height);}}
      class={sortable && drag()?.id===entry.id?'rounded-lg bg-card shadow-lg':''}
      style={sortable ? {zIndex:drag()?.id===entry.id?50:0,transform:[{translateY:shift(index)}],
        ...(drag() && drag()?.id!==entry.id && !reduceMotion()
          ? {transitionProperty:'transform',transitionDuration:140,transitionTimingFunction:'ease-out'}
          : {transitionProperty:'none',transitionDuration:0})} : undefined}>
      {index>0 && <View class={`h-px ${indentCls} bg-border`}/>}
      <View class="flex-row min-h-[54px] items-center px-1 py-2 gap-1">
        {showGrip && moveHandle(entry,index)}
        {entry.separator || entry.error ? (
          <View class="w-[30px] h-[30px] rounded-[8px] items-center justify-center mr-2 bg-black/[0.045] dark:bg-white/[0.09]">
            <ExtensionGlyph entry={entry}/>
          </View>
        ) : (
          <Button
            accessibilityLabel={`${t('自定义图标')} ${t(entry.name)}`}
            tooltip={<ButtonTooltip label={t('自定义图标')}/>}
            onPress={() => openIconPicker(entry)}
            class="w-[30px] h-[30px] rounded-[8px] items-center justify-center mr-2 bg-black/[0.045] dark:bg-white/[0.09] border border-black/[0.06] dark:border-white/[0.09] hover:border-primary/45 hover:bg-primary/[0.08] active:opacity-75"
          >
            <ExtensionGlyph entry={entry}/>
          </Button>
        )}
        <View class="flex-1 min-w-0 gap-0.5">
          <View class="flex-row items-center gap-1.5 min-w-0">
            <Text class={`text-[13px] font-semibold ${titleTone} truncate`}>{entry.separator?t('分隔线'):t(entry.name)}</Text>
            {!entry.separator && <ExtensionSourceBadge entry={entry}/>}
          </View>
          {!entry.separator && <Text class={`text-[11.5px] truncate ${entry.error?'text-destructive':'text-muted-foreground'}`}>{entry.error || (entry.builtin ? t('内置动作') : `${entry.version ? `v${entry.version.replace(/^v/i, '')} · ` : ''}${entry.id}`)}</Text>}
        </View>
        {entry.separator ? (
          <IconButton label={t('移除')} danger icon="trash" onPress={()=>props.change('separator',entry.id,false)}/>
        ) : entry.error ? (
          !entry.builtin && <IconButton danger icon="trash" label={`${t('删除扩展')} ${t(entry.name)}`} onPress={()=>{deleteError.set('');deleteTarget.set(entry);}}/>
        ) : (
          <View class="flex-row gap-2 items-center">
            {entry.online && <IconButton icon="download" label={`${english()?'Check for updates':'检查更新'} ${entry.name}`} onPress={()=>props.update(entry.id)}/>}
            <IconButton icon="palette" label={`${t('更换图标')} ${t(entry.name)}`} onPress={()=>openIconPicker(entry)}/>
            <IconButton label={`${expanded()===entry.id?t('收起'):t('说明与设置')} ${t(entry.name)}`} icon={entry.fields.length?'sliders':'info'} active={expanded()===entry.id} onPress={()=>toggle(entry.id)}/>
            {!entry.builtin && <IconButton danger icon="trash" label={`${t('删除扩展')} ${t(entry.name)}`} onPress={()=>{deleteError.set('');deleteTarget.set(entry);}}/>}
            <AppleSwitch accessibilityLabel={t(entry.name)} checked={entry.enabled} onChange={v=>props.change('extension',entry.id,v)}/>
          </View>
        )}
      </View>
      {expanded()===entry.id && <View class={`${indentCls} pr-3 pb-4 gap-3`}>
        <Text class="text-[13px] text-muted-foreground">{t(entry.description || entry.id)}</Text>
        {entry.fields.map(f=><View class="gap-2">
          {f.kind==='toggle' ? <Setting label={t(f.label)} detail={f.hint??''} checked={(patch()[f.id]??f.value)==='1'} onChange={v=>update(f.id,v?'1':'0')}/> :
            <Text class="text-[13px] font-semibold text-foreground">{t(f.label)}</Text>}
          {f.kind!=='toggle' && f.hint && <Text class="text-[12px] text-muted-foreground">{f.hint}</Text>}
          {f.kind==='choice' && f.choices && (f.choices.length<=4 && f.choices.every(c=>c.label.length<=12) ?
            <AppleSegmented size="sm" options={f.choices} value={patch()[f.id]??f.value??''} onChange={value=>update(f.id,value)}/> :
            <AppleSelect accessibilityLabel={t(f.label)} items={f.choices.map(c=>({title:c.label,value:c.value}))} value={patch()[f.id]??f.value??''} onChange={value=>update(f.id,value)}/>)}
          {(f.kind==='text'||f.kind==='multiline') && <Input accessibilityLabel={t(f.label)} multiline={f.kind==='multiline'} class="min-h-9 px-3 rounded-md border border-border text-foreground bg-background" value={patch()[f.id]??f.value??''} onChange={({value})=>update(f.id,value)}/>}
          {f.kind==='path' && <View class="flex-row items-center gap-2">
            <Input accessibilityLabel={t(f.label)} class="flex-1 min-w-0 min-h-9 px-3 rounded-md border border-border text-foreground bg-background" value={patch()[f.id]??f.value??''} onChange={({value})=>update(f.id,value)}/>
            <Choice icon="folder" label={t('浏览')} selected={false} onPress={()=>{void Toolbar.pickFilePath((f.filters??[]).join(',')).then(picked=>{if(picked)update(f.id,picked);});}}/>
          </View>}
          {f.kind==='secret' && <Text class="text-muted-foreground text-[12px]">{t('暂不支持编辑密钥。')}</Text>}
        </View>)}
        {!!Object.keys(patch()).length && <View class="flex-row gap-2">
          <Choice label={t('保存设置')} selected={true} onPress={()=>{if(props.change('options', JSON.stringify([entry.id,patch()]),true))patch.set({});}}/>
          <Choice label={t('取消更改')} selected={false} onPress={()=>patch.set({})}/>
        </View>}
      </View>}
    </View>;
  }
  return <View class="gap-3.5">
    {!items().length ? (
      <View class={`px-3 rounded-[14px] ${cardSurfaceClass()}`}>
        <Text class="py-6 text-muted-foreground text-[13px]">{t('没有匹配的扩展')}</Text>
      </View>
    ) : (
      <>
        {(!hasQuery() || enabledItems().length > 0) && (
          <View class="gap-1.5">
            <View class="flex-row items-center justify-between px-1">
              <View class="flex-row items-center gap-1.5">
                <View class="w-1.5 h-1.5 rounded-full bg-success"/>
                <Text class="text-[12px] font-semibold text-muted-foreground">{`${t('已启用')} · ${enabledCount()}`}</Text>
              </View>
              {sortableEnabled() && (
                <Text class="text-[11px] text-muted-foreground/80">{t('拖动调整工具条顺序')}</Text>
              )}
            </View>
            <View testID="extensions-enabled" class={`px-3 rounded-[14px] ${cardSurfaceClass()}`}>
              {enabledItems().length === 0 ? (
                <Text class="py-5 text-muted-foreground text-[12.5px]">{t('暂无已启用的扩展，开启下方开关即可在工具条中使用')}</Text>
              ) : (
                enabledItems().map((entry, index) => renderRow(entry, index, true))
              )}
            </View>
          </View>
        )}
        {disabledItems().length > 0 && (
          <View class="gap-1.5">
            <View class="flex-row items-center justify-between px-1 pt-0.5">
              <View class="flex-row items-center gap-1.5">
                <View class="w-1.5 h-1.5 rounded-full bg-muted-foreground/40"/>
                <Text class="text-[12px] font-semibold text-muted-foreground">{`${t('未启用')} · ${disabledItems().length}`}</Text>
              </View>
            </View>
            <View testID="extensions-disabled" class={`px-3 rounded-[14px] ${cardSurfaceClass()}`}>
              {disabledItems().map((entry, index) => renderRow(entry, index, false))}
            </View>
          </View>
        )}
      </>
    )}
    <IconPickerDialog
      entry={iconPickerEntry()}
      onClose={() => iconPickerEntry.set(null)}
      onApply={(id, value) => {
        props.change('icon', JSON.stringify([id, value]), true);
      }}
    />
    <Dialog
      open={!!deleteTarget()}
      onOpenChange={(e) => {
        if (!e.open && !deleting()) deleteTarget.set(null);
      }}
      class="w-full h-full items-center justify-center pointer-events-none"
      backdropClass="bg-black/35"
    >
      {deleteTarget() && (() => {
        const target = deleteTarget()!;
        return (
          <View class="pointer-events-auto w-[400px] max-w-[92%] p-5 gap-3.5 rounded-[16px] border border-black/[0.10] dark:border-white/[0.14] bg-popover shadow-[0_24px_60px_rgba(0,0,0,0.22)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.58)]">
            <View class="gap-1">
              <Text class="text-[15px] font-semibold text-foreground">
                {english() ? `Delete "${t(target.name)}"?` : `删除「${t(target.name)}」？`}
              </Text>
              <Text class="text-[11.5px] font-mono text-muted-foreground truncate">{target.id}</Text>
            </View>
            <Text class="text-[13px] text-muted-foreground">
              {t('将移除该扩展的本地文件及全部个人配置，此操作无法撤销。')}
            </Text>
            {!!deleteError() && (
              <Text class="text-[12px] text-destructive">{deleteError()}</Text>
            )}
            <View class="flex-row justify-end gap-2">
              <Choice
                label={t('取消')}
                selected={false}
                onPress={() => { if (!deleting()) deleteTarget.set(null); }}
              />
              <Button
                accessibilityLabel={t('确认删除')}
                disabled={deleting()}
                onPress={() => void confirmDelete()}
                class="h-[30px] px-3 rounded-[8px] items-center justify-center bg-[#FF3B30] dark:bg-[#FF453A] hover:opacity-90 active:opacity-80 disabled:opacity-45"
              >
                <Text class="text-[12.5px] font-semibold text-white">
                  {deleting() ? t('正在删除…') : t('确认删除')}
                </Text>
              </Button>
            </View>
          </View>
        );
      })()}
    </Dialog>
  </View>;
}
