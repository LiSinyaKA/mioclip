import { Image, Text, View, token } from 'nsh';
import { Button } from 'nsh/base';
import { ButtonTooltip } from './ButtonTooltip';
import copy from '../../assets/icons/copy.svg';
import paste from '../../assets/icons/paste.svg';
import search from '../../assets/icons/search.svg';
import link from '../../assets/icons/link.svg';
import mail from '../../assets/icons/mail.svg';
import translate from '../../assets/icons/translate.svg';
import scissors from '../../assets/icons/scissors.svg';
import code from '../../assets/icons/code.svg';
import terminal from '../../assets/icons/terminal.svg';
import calculator from '../../assets/icons/calculator.svg';

export type Action = {title: string; icon: string | null; separator: boolean};
export const icons = new Map(Object.entries({copy,paste,search,link,mail,translate,st:translate,scissors,cut:scissors,code,terminal,calculator}));
const iconFor = (action: Action) => icons.get(action.icon?.toLowerCase() ?? '');
const caption = (a: Action) => a.icon === 'upper' ? 'AB' : a.icon === 'lower' ? 'ab' : a.title;
function width(a: Action) {
  return iconFor(a) ? 36 : Math.min(136, 20 + Array.from(caption(a)).reduce((w,c)=>w+(c.charCodeAt(0)>127 ? 14 : 8),0));
}
export function barWidth(items: Action[]) {
  return items.reduce((w,a)=>w+width(a)+(a.separator?9:0), 10);
}
export function ActionButton(props: {action:Action; onPress:()=>void}) {
  return <View class="flex-row items-center">
    {props.action.separator && <View class="h-4 w-px mx-1 bg-border"/>}
    <Button accessibilityLabel={props.action.title} onPress={props.onPress}
      tooltip={<ButtonTooltip label={props.action.title}/>}
      style={{width:width(props.action)}} class="items-center justify-center h-9 rounded-md hover:bg-muted active:bg-sidebar-accent">
      {iconFor(props.action) ? <Image src={iconFor(props.action)} style={{tintColor:token('popover-foreground')}} class="w-[18px] h-[18px]"/>
        : <Text class="text-[13px] text-popover-foreground truncate">{caption(props.action)}</Text>}
    </Button>
  </View>;
}
