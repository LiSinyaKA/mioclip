import {t,english} from './i18n';
import {cardSurfaceClass} from './Surface';
import {createAnimatedValue,PanResponder,reduceMotion,signal, Text, View} from 'nsh';
import {Input} from 'nsh/base';
import {Icon} from './Icon';
import {icons} from './ActionButton';
import {AppleSegmented, AppleSelect, AppleSwitch, IconButton, Choice, Setting} from './controls';
import {Toolbar} from 'mioclip-native';

type Field = {id:string; label:string; hint?:string; kind:'choice'|'text'|'multiline'|'path'|'toggle'|'secret'|'heading'; value?:string; choices?:{label:string;value:string}[]; filters?:string[]};
export type Extension = {version?:string; online:boolean; id:string; name:string; separator:boolean; enabled:boolean; builtin:boolean; error:string|null; icon?:string|null; description?:string; fields:Field[]};
export type Change = (key:string, value:string, enabled:boolean)=>boolean;

export function ExtensionGlyph(props:{entry:Extension; active?:boolean; sizeClass?:string}) {
  const key = () => (props.entry.icon || (props.entry.id==='mioclip.open-link'?'link':props.entry.id.replace(/^mioclip\./,''))).toLowerCase();
  const icon = () => icons.get(key());
  const tone = () => (props.active ?? props.entry.enabled)?'primary':'muted-foreground';
  return <>{icon()
    ? <Icon name={icon()!} size={props.sizeClass ? 14 : 16} strokeWidth={2} tone={tone()}/>
    : (key()==='upper'||key()==='lower')
      ? <Text class="text-[12px] text-muted-foreground font-semibold">{key()==='upper'?'AB':'ab'}</Text>
      : <Icon name={props.entry.separator?'moreHorizontal':'code'} size={props.sizeClass ? 14 : 16} tone={tone()}/>}</>;
}

export function ExtensionList(props:{update:(id:string)=>void;items:Extension[]; query:string; change:Change}) {
  const expanded = signal('');
  const patch = signal<Record<string,string>>({});
  function toggle(id:string) {
    if (expanded() !== id && Object.keys(patch()).length) return;
    expanded.set(expanded() === id ? '' : id);
    patch.set({});
  }
  function update(id:string,value:string) { patch.set({...patch(),[id]:value}); }
  const items = () => props.items.filter(e=>`${t(e.name)} ${e.name} ${e.id} ${e.description??''}`.toLowerCase().includes(props.query.trim().toLowerCase()));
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
      onStartShouldSetPanResponder:()=>!props.query.trim() && props.items.length>1,
      onPanResponderTerminationRequest:()=>false,
      onPanResponderGrant:()=>{
        offset.set(0);
        drag.set({id:entry.id,from,to:from,height:heights.get(entry.id)??55});
      },
      onPanResponderMove:(_,gesture)=>{
        const cur=drag();
        if (!cur || cur.id!==entry.id) return;
        const dir=gesture.dy<0?-1:1;
        let distance=0, to=from;
        for(let i=from+dir;i>=0&&i<props.items.length;i+=dir) {
          const height=heights.get(props.items[i].id)??55;
          if(Math.abs(gesture.dy)>=distance+height/2)to=i;
          distance+=height;
        }
        offset.set(dir*Math.min(distance,Math.abs(gesture.dy)));
        if (to!==cur.to) drag.set({...cur,to});
      },
      onPanResponderRelease:()=>{
        const d=drag();drag.set(null);
        if(d && d.id===entry.id && d.to!==d.from && !props.query.trim()) props.change('reorder',JSON.stringify([d.id,d.to]),true);
      },
      onPanResponderTerminate:()=>drag.set(null),
    });
    return <View {...pan.panHandlers} testID={`grip-${entry.id}`} accessible accessibilityLabel={`${english()?'Drag to reorder':'拖动排序'} ${t(entry.name)}`}
      class="w-7 h-9 justify-center items-center hover:bg-muted rounded-md" style={{cursor:drag()?.id===entry.id?'grabbing':'grab'}}>
      <Icon name="grip" size={17} tone="muted-foreground"/>
    </View>;
  }
  return <View class={`px-3 rounded-[14px] ${cardSurfaceClass()}`}>
    {!items().length && <Text class="py-6 text-muted-foreground text-[13px]">{t('没有匹配的扩展')}</Text>}
    {items().map((entry,index)=><View onLayout={e=>{if(!drag() && e.bounds.size.height>0)heights.set(entry.id,e.bounds.size.height);}}
      class={drag()?.id===entry.id?'rounded-lg bg-card shadow-lg':''}
      style={{zIndex:drag()?.id===entry.id?50:0,transform:[{translateY:shift(index)}],
        ...(drag() && drag()?.id!==entry.id && !reduceMotion()
          ? {transitionProperty:'transform',transitionDuration:140,transitionTimingFunction:'ease-out'}
          : {transitionProperty:'none',transitionDuration:0})}}>
      {index>0 && <View class="h-px ml-[46px] bg-border"/>}
      <View class="flex-row min-h-[54px] items-center px-1 py-2 gap-1">
        {!props.query.trim() && moveHandle(entry,index)}
        <View class="w-[30px] h-[30px] rounded-[8px] items-center justify-center mr-2 bg-black/[0.045] dark:bg-white/[0.09]">
          <ExtensionGlyph entry={entry}/>
        </View>
        <View class="flex-1 min-w-0 gap-0.5">
          <Text class="text-[13px] font-semibold text-foreground truncate">{entry.separator?t('分隔线'):t(entry.name)}</Text>
          {!entry.builtin && !entry.separator && <Text class="text-[11px] text-muted-foreground">{entry.version || (english()?"Unknown version":"版本未知")}</Text>}
          {!entry.separator && <Text class={`text-[11.5px] truncate ${entry.error?'text-destructive':'text-muted-foreground'}`}>{entry.error || (entry.builtin?t('内置动作'):entry.id)}</Text>}
        </View>
        {entry.separator ? <IconButton label={t('移除')} danger icon="trash" onPress={()=>props.change('separator',entry.id,false)}/> : !entry.error && <View class="flex-row gap-3 items-center">
          {entry.online && <IconButton icon="rotateCcw" label={`${english()?'Check for updates':'检查更新'} ${entry.name}`} onPress={()=>props.update(entry.id)}/>}
          <IconButton label={`${expanded()===entry.id?t('收起'):t('说明与设置')} ${t(entry.name)}`} icon={entry.fields.length?'sliders':'info'} active={expanded()===entry.id} onPress={()=>toggle(entry.id)}/>
          <AppleSwitch accessibilityLabel={t(entry.name)} checked={entry.enabled} onChange={v=>props.change('extension',entry.id,v)}/>
        </View>}
      </View>
      {expanded()===entry.id && <View class="ml-[46px] pr-3 pb-4 gap-3">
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
            <Choice icon="folder" label={t('浏览')} selected={false} onPress={()=>{void Toolbar.pickFilePath((f.filters??['exe']).join(',')).then(picked=>{if(picked)update(f.id,picked);});}}/>
          </View>}
          {f.kind==='secret' && <Text class="text-muted-foreground text-[12px]">{t('暂不支持编辑密钥。')}</Text>}
        </View>)}
        {!!Object.keys(patch()).length && <View class="flex-row gap-2">
          <Choice label={t('保存设置')} selected={true} onPress={()=>{if(props.change('options', JSON.stringify([entry.id,patch()]),true))patch.set({});}}/>
          <Choice label={t('取消更改')} selected={false} onPress={()=>patch.set({})}/>
        </View>}
      </View>}
    </View>)}
  </View>;
}
