import { View, Text, token, signal, createAnimatedValue, effect, reduceMotion } from 'nsh';
import { Button, Switch, Select, type SelectItem } from 'nsh/base';
import { ButtonTooltip } from './ButtonTooltip';
import {material} from './Surface';
import {Icon, type IconName} from './Icon';
const isWinAcrylic = () => material()==='hud';
// Adapted from MioBox AppleUI. Keep green switches independent of the accent palette.
export function AppleSwitch(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  size?: "sm" | "md";
  accessibilityLabel?: string;
}) {
  const sm = () => props.size === "sm";

  return (
    <Switch
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel ?? "Toggle"}
      onChange={({ checked }) => props.onChange(checked)}
      trackClass={`${sm() ? "w-[34px] h-[20px]" : "w-[42px] h-[24px]"} rounded-full p-[2px] bg-[#E5E5EA] dark:bg-white/[0.18] transition-colors duration-200 motion-reduce:transition-none disabled:opacity-45`}
      trackStyle={props.checked ? { backgroundColor: token("success") } : undefined}
      thumbClass={`${sm() ? "w-[16px] h-[16px] checked:translate-x-[14px]" : "w-[20px] h-[20px] checked:translate-x-[18px]"} rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.22)] origin-left checked:origin-right active:scale-x-125 transition-transform duration-200 motion-reduce:transition-none motion-reduce:active:scale-x-100`}
    />
  );
}

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

export function AppleSegmented<T extends string>(props: {
  options: SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  size?: "sm" | "md";
  disabled?: boolean;
  class?: string;
}) {
  const trackWidth = signal(0);
  const pillX = createAnimatedValue(0);
  const padding = 3;

  const pillWidth = () => {
    const count = Math.max(1, props.options.length);
    const w = trackWidth();
    if (w <= padding * 2) return 0;
    return (w - padding * 2) / count;
  };

  effect(() => {
    const idx = Math.max(
      0,
      props.options.findIndex((o) => o.value === props.value),
    );
    const pw = pillWidth();
    if (pw > 0) {
      if (reduceMotion()) {
        pillX.set(idx * pw);
      } else {
        void pillX.spring(idx * pw, { stiffness: 380, damping: 30, mass: 0.8 });
      }
    }
  });

  const heightCls = () => (props.size === "sm" ? "h-[30px]" : "h-[34px]");

  return (
    <View
      onLayout={({ bounds }) => {
        if (Math.abs(bounds.size.width - trackWidth()) > 0.5) {
          trackWidth.set(bounds.size.width);
          const idx = Math.max(
            0,
            props.options.findIndex((o) => o.value === props.value),
          );
          const pw = (bounds.size.width - padding * 2) / Math.max(1, props.options.length);
          pillX.set(idx * pw);
        }
      }}
      class={`relative flex-row items-center rounded-[10px] p-[3px] bg-black/[0.06] dark:bg-black/[0.28] border border-black/[0.04] dark:border-white/[0.07] ${heightCls()} ${
        props.disabled ? "opacity-55" : ""
      } ${props.class ?? ""}`}
    >
      {pillWidth() > 0 && (
        <View
          class={`absolute top-[3px] bottom-[3px] left-[3px] rounded-[7px] shadow-[0_1px_3px_rgba(0,0,0,0.12)] dark:shadow-[0_1px_4px_rgba(0,0,0,0.38)] border border-black/[0.05] dark:border-white/[0.13] ${
            isWinAcrylic() ? "bg-white/72 dark:bg-white/[0.18]" : "bg-white dark:bg-[#48484C]"
          }`}
          style={{
            width: pillWidth(),
            transform: [{ translateX: pillX }],
          }}
        />
      )}
      {props.options.map((opt) => {
        const active = () => props.value === opt.value;
        return (
          <View
            accessibilityLabel={opt.label}
            role="tab"
            accessible
            onPress={() => {
              if (!props.disabled) props.onChange(opt.value);
            }}
            class={`flex-1 h-full items-center justify-center rounded-[7px] px-2 transition-opacity duration-150 ${
              pillWidth() <= 0 && active()
                ? isWinAcrylic()
                  ? "bg-white/72 dark:bg-white/[0.18]"
                  : "bg-white dark:bg-[#3A3A3D]"
                : ""
            }`}
          >
            <Text
              class={`${props.size === "sm" ? "text-[12px]" : "text-[13px]"} truncate ${
                active()
                  ? "font-semibold text-[#1D1D1F] dark:text-[#F5F5F7]"
                  : "font-medium text-[#515156] dark:text-[#98989D] hover:text-[#1D1D1F] dark:hover:text-[#F5F5F7]"
              }`}
            >
              {opt.label}
            </Text>
          </View>
        );
      })}
    </View>
  );
}

export function AppleSelect(props: {
  items: SelectItem[];
  value: string;
  onChange: (value: string) => void;
  accessibilityLabel?: string;
  disabled?: boolean;
  class?: string;
}) {
  const selectedTitle = () => props.items.find((i) => i.value === props.value)?.title ?? props.value;

  return (
    <Select
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel ?? "Select"}
      onChange={({ value }) => {
        if (value !== null) props.onChange(value);
      }}
      popupClass={`rounded-[11px] bg-white/95 dark:bg-[#2C2C2E]/95 border border-black/[0.09] dark:border-white/[0.12] shadow-[0_10px_28px_rgba(0,0,0,0.16)] p-1 min-w-[130px]`}
      itemClass="rounded-[7px] px-2.5 py-1.5 text-[12.5px] text-[#1D1D1F] dark:text-[#F5F5F7] focus:bg-black/[0.08] dark:focus:bg-white/[0.14] selected:font-semibold flex-row items-center justify-between"
      trigger={
        <View
          class={`h-[30px] px-2.5 rounded-[8px] flex-row items-center justify-between gap-2 ${
            isWinAcrylic()
              ? "bg-white/58 hover:bg-white/76 border border-black/[0.09] shadow-[0_1px_1.5px_rgba(0,0,0,0.05)] dark:bg-white/[0.10] dark:hover:bg-white/[0.15] dark:border-white/[0.13]"
              : "bg-white hover:bg-[#FAFAFC] border border-black/[0.12] shadow-[0_1px_1.5px_rgba(0,0,0,0.06)] dark:bg-white/[0.11] dark:hover:bg-white/[0.15] dark:border-white/[0.13]"
          } ${props.disabled ? "opacity-55" : ""} ${props.class ?? ""}`}
        >
          <Text class="text-[12.5px] font-medium text-[#1D1D1F] dark:text-[#F5F5F7] truncate">
            {selectedTitle()}
          </Text>
          <Icon name="chevronDown" size={13} tone="muted-foreground"/>
        </View>
      }
      renderItem={(item) => (
        <View class="flex-row items-center justify-between gap-3 w-full">
          <Text class="text-[12.5px]">{item.title}</Text>
          {item.value === props.value && <Icon name="check" size={13} tone="primary"/>}
        </View>
      )}
    />
  );
}

export const toolbarButtonClass =
  "h-[32px] items-center justify-center rounded-[8px] border border-black/[0.10] dark:border-white/[0.13] bg-white/85 dark:bg-white/[0.09] shadow-[0_1px_1.5px_rgba(0,0,0,0.05)] hover:bg-black/[0.05] dark:hover:bg-white/[0.14] active:opacity-75 disabled:opacity-35 focus-visible:border-primary";

export function ToolbarIconButton(props: { icon: IconName; label: string; onPress: () => void; active?: boolean; disabled?: boolean }) {
  return (
    <Button
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      tooltip={<ButtonTooltip label={props.label}/>}
      class={`w-[32px] ${toolbarButtonClass}`}
    >
      <Icon name={props.icon} size={15} strokeWidth={1.9} tone={props.active ? 'primary' : 'foreground'}/>
    </Button>
  );
}

export function Choice(props: {label:string, selected:boolean, disabled?:boolean, icon?:IconName, onPress:()=>void}) {
  return <Button
    selected={props.selected}
    disabled={props.disabled}
    onPress={props.onPress}
    class={`flex-row items-center justify-center gap-1.5 h-[30px] px-2.5 rounded-[8px] border disabled:opacity-35 focus-visible:border-primary ${
      props.selected
        ? 'bg-primary border-primary hover:opacity-90 active:opacity-80'
        : 'border-black/[0.10] dark:border-white/[0.12] bg-white/80 dark:bg-white/[0.08] hover:bg-muted active:opacity-75'
    }`}
  >
    {props.icon && <Icon name={props.icon} size={14} tone={props.selected?'primary-foreground':'muted-foreground'}/>}
    <Text class={`text-[12.5px] font-medium ${props.selected?'text-primary-foreground':'text-foreground'}`}>{props.label}</Text>
  </Button>;
}

export function Setting(props:{label:string, detail:string, checked:boolean, onChange:(value:boolean)=>void}) {
  return <View class="flex-row items-center gap-5 px-3.5 py-2.5">
    <View class="flex-1 gap-1"><Text class="text-[13px] font-medium text-foreground">{props.label}</Text><Text class="text-[11.5px] text-muted-foreground">{props.detail}</Text></View>
    <AppleSwitch accessibilityLabel={props.label} checked={props.checked} onChange={props.onChange}/>
  </View>;
}

export function IconButton(props:{icon:IconName;label:string;onPress:()=>void;active?:boolean;danger?:boolean;disabled?:boolean}) {
  return <Button accessibilityLabel={props.label} disabled={props.disabled} onPress={props.onPress}
    tooltip={<ButtonTooltip label={props.label}/>}
    class="w-8 h-8 items-center justify-center rounded-lg hover:bg-black/[0.06] dark:hover:bg-white/[0.10] active:opacity-60 disabled:opacity-25 focus-visible:bg-muted">
    <Icon name={props.icon} size={15} tone={props.active?'primary':props.danger?'destructive':'muted-foreground'}/>
  </Button>;
}
