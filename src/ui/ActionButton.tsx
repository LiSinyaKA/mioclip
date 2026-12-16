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
export const BAR_HEIGHT = 43;
function width(a: Action) {
  return iconFor(a) ? 35 : Math.min(132, Math.round(19 + Array.from(caption(a)).reduce((w,c)=>w+(c.charCodeAt(0)>127 ? 13.5 : 7.8),0)));
}
export function barWidth(items: Action[]) {
  return items.reduce((w,a)=>w+width(a)+(a.separator?9:0), 10);
}
export function ActionButton(props: {action:Action; onPress:()=>void}) {
  return <View class="flex-row items-center">
    {props.action.separator && <View class="h-4 w-px mx-1 bg-border"/>}
    <Button accessibilityLabel={props.action.title} onPress={props.onPress}
      tooltip={<ButtonTooltip label={props.action.title}/>}
      style={{width:width(props.action)}} class="items-center justify-center h-[35px] rounded-md hover:bg-muted active:bg-sidebar-accent dark:active:bg-accent active:scale-[0.93] transition-transform duration-100 motion-reduce:transition-none motion-reduce:active:scale-100 focus-visible:border focus-visible:border-primary">
      {iconFor(props.action) ? <Image src={iconFor(props.action)} style={{tintColor:token('popover-foreground')}} class="w-[17.5px] h-[17.5px]"/>
        : <Text class="text-[12.5px] text-popover-foreground truncate">{caption(props.action)}</Text>}
    </Button>
  </View>;
}
export function ActionToolbar(props: {actions: Action[]; onAction: (index: number) => void; preview?: boolean; testID?: string}) {
  return <View testID={props.testID}
    class={`flex-row items-center justify-center bg-popover rounded-lg border border-border px-1 py-[3px] ${props.preview ? 'flex-wrap shadow-[0_4px_14px_rgba(0,0,0,0.08),0_1px_3px_rgba(0,0,0,0.06)] dark:shadow-[0_6px_18px_rgba(0,0,0,0.38)]' : 'flex-1'}`}>
    {props.actions.map((action, index) => <ActionButton action={action} onPress={() => props.onAction(index)}/>)}
  </View>;
}
