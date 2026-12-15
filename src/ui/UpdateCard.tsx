import {View,Text} from 'nsh';
import {Progress} from 'nsh/base';
import {AppleCard} from './Surface';
import {AppleSelect,Choice} from './controls';
import {english} from './i18n';
import type {Updates, Phase} from '../updater';

const messages: Record<Phase,[string,string]> = {
  development:['开发模式下不检查更新','Updates are disabled in development builds'],
  idle:['等待检查','Waiting to check'],checking:['正在检查更新…','Checking for updates…'],
  current:['已是最新版本','Up to date'], available:['发现新版本','Update available'],
  downloading:['正在下载更新','Downloading update'],ready:['更新已验证，重启后生效','Verified and ready to install'],
  installing:['正在安装并重启…','Installing and restarting…'],failed:['检查更新失败','Could not check for updates'],
};
const tr=(cn:string,en:string)=>english()?en:cn;
const mb=(n:number)=>(n/1048576).toFixed(1)+' MB';
export function UpdateCard(props:{updates:Updates;priority:string;onPriority:(value:string)=>void}) {
  const u=props.updates;
  const total=()=>u.progress().total||0;
  const percent=()=>total()?Math.min(100,Math.floor(100*u.progress().received/total())):0;
  return <AppleCard title={tr('软件更新','Software update')} icon="rotateCcw" bodyClass="gap-3">
    <View class="flex-row items-center justify-between gap-2">
      <Text class="text-[13px] font-medium text-foreground">{tr('更新来源','Update source')}</Text>
      <AppleSelect class="w-[185px]" value={props.priority} accessibilityLabel={tr('更新来源','Update source')}
        items={[{value:'mirror',title:tr('加速镜像优先','Mirrors first')},{value:'official',title:tr('GitHub 直连优先','GitHub first')}]}
        onChange={props.onPriority}/>
    </View>
    <View class="h-px bg-border"/>
    <View class="flex-row items-center gap-2">
      {!!u.available() && <View class="w-2 h-2 rounded-full bg-destructive"/>}
      <Text class="text-[14px] font-semibold text-foreground">{messages[u.phase()][english()?1:0]}</Text>
      {!!u.available() && <Text class="text-[13px] text-primary">v{u.available()?.version}</Text>}
    </View>
    {!!u.source() && <Text class="text-[12px] text-muted-foreground">{u.source()} {u.lastCheck()!==null ? ` · ${tr('上次检查','Last checked')} ${new Date(u.lastCheck()!).toLocaleString()}`:''}</Text>}
    {!!u.available()?.notes && <Text class="text-[13px] text-foreground">{u.available()?.notes}</Text>}
    {u.available()?.canInstall===false && <Text class="text-[13px] text-destructive">{tr('当前目录不可写。请将应用放在当前用户可写的独立目录后重试。','Move the app to its own writable folder and try again.')}</Text>}
    {u.phase()==='downloading' && <View class="gap-2">
      <Progress accessibilityLabel={tr('更新下载进度','Update progress')} value={percent()} indeterminate={!total()} trackClass="rounded-full h-2 bg-muted" indicatorClass={total()?'h-full rounded-full bg-primary':'w-1/4 h-full rounded-full bg-primary'}/>
      <Text class="text-[12px] text-muted-foreground">{mb(u.progress().received)}{total()?` / ${mb(total())} · ${percent()}%`:''}</Text>
    </View>}
    {!!u.error() && <Text class="text-[12px] text-destructive">{u.error()}</Text>}
    <View class="flex-row justify-end gap-2">
      {['idle','current','available','failed'].includes(u.phase()) && <Choice label={tr('检查更新','Check for updates')} selected={false} onPress={()=>void u.check(true)}/>}
      {u.phase()==='available' && !!u.available()?.canInstall && <Choice label={tr('下载更新','Download update')} selected onPress={()=>void u.download()}/>}
      {u.phase()==='downloading' && <Choice label={tr('取消下载','Cancel download')} selected={false} onPress={u.cancel}/>}
      {u.phase()==='ready' && <Choice label={tr('安装并重启','Install and restart')} selected onPress={()=>void u.install()}/>}
    </View>
  </AppleCard>;
}
