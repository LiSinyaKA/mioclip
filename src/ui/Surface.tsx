// Adapted from MioPipe's card surfaces and page motion.
import {View, Text, createMotion, effect, reduceMotion, signal, type ViewStyle} from 'nsh';
import type { JSX } from 'nsh/jsx-runtime';
import { Icon, type IconName } from './Icon';
export const material = signal<'window'|'hud'|'none'>('window');
const isWinAcrylic = () => material() === 'hud';
export function cardSurfaceClass(): string {
  return isWinAcrylic()
    ? "bg-white/46 dark:bg-white/[0.08] border border-white/45 dark:border-white/[0.12] shadow-[0_1px_3px_rgba(0,0,0,0.06)] dark:shadow-[0_2px_10px_rgba(0,0,0,0.22)]"
    : "bg-white/84 dark:bg-[#2B2B2E]/78 border border-black/[0.06] dark:border-white/[0.09] shadow-[0_1px_3px_rgba(0,0,0,0.045)] dark:shadow-[0_2px_10px_rgba(0,0,0,0.24)]";
}

export function inputSurfaceClass(): string {
  return isWinAcrylic()
    ? "bg-white/46 dark:bg-white/[0.08] border border-white/40 dark:border-white/[0.12]"
    : "bg-white/84 dark:bg-[#2B2B2E]/78 border border-black/[0.07] dark:border-white/[0.09]";
}

export function UiPageTransition(props: { keyId: () => string; children: JSX.Element }) {
  const motion = createMotion({
    initial: { opacity: 1, translateY: 0 },
  });
  let lastKey = "";

  effect(() => {
    const nextKey = props.keyId();
    if (!lastKey) {
      lastKey = nextKey;
      return;
    }
    if (nextKey === lastKey) return;
    lastKey = nextKey;
    if (reduceMotion()) {
      motion.reset();
      return;
    }
    void motion.play({
      keyframes: [
        { opacity: 0.15, translateY: 7 },
        { opacity: 1, translateY: 0 },
      ],
      duration: 180,
    });
  });

  return (
    <View class="flex-1 min-h-0 min-w-0" style={motion.style}>
      {props.children}
    </View>
  );
}

export function AppleCard(props: {
  title?: string;
  subtitle?: string;

  icon?: IconName;
  iconColor?: string;
  right?: JSX.Element;
  class?: string;
  bodyClass?: string;
  style?: ViewStyle;
  children?: JSX.Element;
}) {


  return (
    <View
      class={`rounded-[14px] ${cardSurfaceClass()} min-w-0 shrink-0 ${props.class ?? ""}`}
      style={props.style}
    >
      {(props.title || props.right) && (
        <View class="flex-row items-center justify-between gap-2 px-4 pt-3.5 pb-2">
          <View class="flex-row items-center gap-2 min-w-0 flex-1">
            {props.icon && (
              <Icon
                name={props.icon}
                size={15}
                color={props.iconColor}
              />
            )}
            <View class="min-w-0 flex-1">
              {props.title && (
                <View class="flex-row items-center gap-1.5 min-w-0">
                  <Text
                    role="header"
                    class="text-[13px] font-semibold tracking-[-0.01em] text-[#1D1D1F] dark:text-[#F5F5F7] truncate"
                  >
                    {props.title}
                  </Text>
                </View>
              )}
              {Boolean(props.subtitle) && (
                <Text class="text-[11px] text-[#5C5C62] dark:text-[#98989D] truncate">
                  {props.subtitle}
                </Text>
              )}
            </View>
          </View>
          {props.right && <View class="shrink-0 flex-row items-center gap-1.5">{props.right}</View>}
        </View>
      )}
      <View class={`px-4 pb-4 ${props.title || props.right ? "pt-1" : "pt-4"} ${props.bodyClass ?? ""}`}>
        {props.children}
      </View>
    </View>
  );
}
