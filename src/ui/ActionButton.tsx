import { cleanup, createMotion, reduceMotion, signal, Text, View, type ViewStyle } from 'nsh';
import { Button } from 'nsh/base';
import { ButtonTooltip } from './ButtonTooltip';
import { Icon, resolveIconName, type IconName } from './Icon';
import { isInlineSvg, parseInlineSvg, SvgIcon } from './SvgIcon';
import { english } from './i18n';

export type Action = {title: string; icon: string | null; separator: boolean};
export type BarPlace = 'above' | 'below';
export type ActionBarPayload = {x: number; y: number; rev: number; place?: BarPlace; labels: Action[]};
export const icons = new Map<string, IconName>(Object.entries({copy:'copy',paste:'paste',search:'search',link:'link',mail:'mail',translate:'translate',st:'translate',scissors:'scissors',cut:'scissors',code:'code',terminal:'terminal',calculator:'calculator'}));
export function customTextCaption(raw?: string | null): string | null {
  const trimmed = raw?.trim();
  if (!trimmed || !trimmed.toLowerCase().startsWith('text:')) return null;
  const label = trimmed.slice(5).trim().slice(0, 16);
  return label || null;
}
const isTextForced = (raw?: string | null) => {
  const lower = raw?.trim().toLowerCase();
  return lower === 'text' || lower === 'none' || customTextCaption(raw) !== null;
};
const validInlineSvg = (raw?: string | null) =>
  raw && isInlineSvg(raw) && parseInlineSvg(raw) !== null ? raw.trim() : null;
const iconFor = (action: Action) =>
  isTextForced(action.icon) ? undefined : resolveIconName(action.icon);
const hasVectorIcon = (action: Action) =>
  validInlineSvg(action.icon) !== null || iconFor(action) !== undefined;
const caption = (a: Action) => customTextCaption(a.icon) ?? (a.icon === 'upper' ? 'AB' : a.icon === 'lower' ? 'ab' : a.title);
export const BAR_HEIGHT = 43;
export const BAR_PAD_X = 16;
export const BAR_PAD_TOP = 12;
export const BAR_PAD_BOTTOM = 18;
export const CONFIRM_PILL_MIN_WIDTH = 136;

export function confirmLabelFor(action?: Action): string {
  const en = english();
  if (!action) return en ? 'Done' : '已完成';
  const icon = action.icon?.toLowerCase() ?? '';
  const title = action.title.trim().toLowerCase();
  if (icon === 'copy' || title === '复制' || title === 'copy') return en ? 'Copied' : '已复制';
  if (icon === 'cut' || icon === 'scissors' || title === '剪切' || title === 'cut') return en ? 'Cut' : '已剪切';
  if (icon === 'paste' || title === '粘贴' || title === 'paste') return en ? 'Pasted' : '已粘贴';
  if (icon === 'search' || title === '搜索' || title === 'search') return en ? 'Searched' : '已搜索';
  if (icon === 'link' || title === '打开链接' || title === 'open link') return en ? 'Opened' : '已打开';
  if (icon === 'mail' || title === '发邮件' || title === 'send email') return en ? 'Composing' : '已撰写';
  if (icon === 'upper' || title === '大写' || title === 'uppercase') return en ? 'Uppercased' : '已转大写';
  if (icon === 'lower' || title === '小写' || title === 'lowercase') return en ? 'Lowercased' : '已转小写';
  if (icon === 'translate' || icon === 'st' || /翻译|translate/.test(title)) {
    return en ? 'Translating' : '已发送翻译';
  }
  return en ? 'Done' : '已完成';
}

export function ConfirmationPill(props: { label: string; style?: ViewStyle }) {
  return (
    <View
      style={props.style}
      class="h-[38px] px-3.5 rounded-full bg-[#FFFFFF]/[0.97] dark:bg-[#242426]/[0.96] border border-black/[0.08] dark:border-white/[0.14] shadow-[0_10px_28px_rgba(0,0,0,0.14),0_2px_6px_rgba(0,0,0,0.08)] dark:shadow-[0_14px_34px_rgba(0,0,0,0.52),0_2px_8px_rgba(0,0,0,0.34)] flex-row items-center justify-center gap-2"
    >
      <View class="w-[18px] h-[18px] rounded-full bg-[#34C759] dark:bg-[#30D158] items-center justify-center">
        <Icon name="check" size={11.5} strokeWidth={3} color="#FFFFFF" />
      </View>
      <Text class="text-[12.5px] font-semibold tracking-[-0.01em] text-[#1D1D1F] dark:text-[#F5F5F7]">
        {props.label}
      </Text>
    </View>
  );
}
function width(a: Action) {
  return hasVectorIcon(a) ? 35 : Math.min(132, Math.round(19 + Array.from(caption(a)).reduce((w,c)=>w+(c.charCodeAt(0)>127 ? 13.5 : 7.8),0)));
}
export function barWidth(items: Action[]) {
  return items.reduce((w,a)=>w+width(a)+(a.separator?9:0), 10);
}
export function ActionButton(props: {action:Action; onPress:()=>void; showConfirm?:boolean}) {
  const pressMotion = createMotion({ initial: { scaleX: 1, scaleY: 1 } });
  const confirmed = signal(false);
  let confirmTimer: ReturnType<typeof setTimeout> | undefined;
  let pressing = false;

  cleanup(() => {
    if (confirmTimer !== undefined) {
      clearTimeout(confirmTimer);
      confirmTimer = undefined;
    }
    pressMotion.stop();
  });

  const handlePressDown = () => {
    pressing = true;
    if (reduceMotion()) return;
    void pressMotion.play({
      keyframes: [{ scaleX: 0.88, scaleY: 0.88 }],
      duration: 50,
      easing: 'easeOut',
    });
  };

  const handlePressUp = () => {
    if (!pressing) return;
    pressing = false;
    if (reduceMotion()) return;
    void pressMotion.play({
      keyframes: [{ scaleX: 1, scaleY: 1 }],
      duration: 100,
      easing: 'easeOut',
    });
  };

  const handlePress = () => {
    pressing = false;
    const showConfirm = props.showConfirm !== false;
    if (showConfirm) {
      confirmed.set(true);
      if (confirmTimer !== undefined) clearTimeout(confirmTimer);
      confirmTimer = setTimeout(() => {
        confirmTimer = undefined;
        confirmed.set(false);
      }, 240);
      if (!reduceMotion()) {
        void pressMotion.play({
          keyframes: [
            { scaleX: 0.88, scaleY: 0.88 },
            { scaleX: 1.05, scaleY: 1.05 },
            { scaleX: 1, scaleY: 1 },
          ],
          duration: 140,
          easing: 'easeOut',
        });
      }
    }
    props.onPress();
  };

  return <View class="flex-row items-center">
    {props.action.separator && <View class="h-[18px] w-px mx-[4px] bg-black/[0.09] dark:bg-white/[0.12]"/>}
    <Button accessibilityLabel={props.action.title} selected={confirmed()} onPress={handlePress} onPressDown={handlePressDown} onPressUp={handlePressUp}
      tooltip={<ButtonTooltip label={props.action.title}/>}
      style={{width:width(props.action)}}
      class={`items-center justify-center h-[35px] rounded-[8px] focus-visible:border focus-visible:border-primary ${
        confirmed()
          ? 'bg-primary'
          : 'hover:bg-black/[0.07] dark:hover:bg-white/[0.12] active:bg-black/[0.13] dark:active:bg-white/[0.18]'
      }`}>
      <View class="flex-1 items-center justify-center" style={pressMotion.style}>
        {hasVectorIcon(props.action)
          ? (confirmed()
              ? <Icon name="check" size={17} strokeWidth={2.5} tone="primary-foreground"/>
              : validInlineSvg(props.action.icon)
                ? <SvgIcon svg={validInlineSvg(props.action.icon)!} size={17.5} tone="popover-foreground"/>
                : <Icon name={iconFor(props.action)!} size={17.5} strokeWidth={2} tone="popover-foreground"/>)
          : <Text class={`text-[12.5px] truncate ${confirmed() ? 'text-primary-foreground font-semibold' : 'text-popover-foreground'}`}>{caption(props.action)}</Text>}
      </View>
    </Button>
  </View>;
}
export function ActionToolbar(props: {actions: Action[]; onAction: (index: number) => void; preview?: boolean; clickFeedback?: number; testID?: string; style?: ViewStyle}) {
  const previewConfirm = signal<string | null>(null);
  const previewMotion = createMotion({ initial: { opacity: 1, scaleX: 1, scaleY: 1 } });
  let previewTimer: ReturnType<typeof setTimeout> | undefined;

  cleanup(() => {
    if (previewTimer !== undefined) {
      clearTimeout(previewTimer);
      previewTimer = undefined;
    }
    previewMotion.stop();
  });

  const handleAction = (index: number) => {
    if (props.preview && (props.clickFeedback ?? 1) === 1) {
      previewConfirm.set(confirmLabelFor(props.actions[index]));
      if (!reduceMotion()) {
        previewMotion.opacity.set(0.75);
        previewMotion.scaleX.set(0.92);
        previewMotion.scaleY.set(0.92);
        void previewMotion.play({
          keyframes: [
            { opacity: 0.75, scaleX: 0.92, scaleY: 0.92 },
            { opacity: 1, scaleX: 1.03, scaleY: 1.03, offset: 0.65 },
            { opacity: 1, scaleX: 1, scaleY: 1 },
          ],
          duration: 140,
          easing: 'easeOut',
        });
      }
      if (previewTimer !== undefined) clearTimeout(previewTimer);
      previewTimer = setTimeout(() => {
        previewTimer = undefined;
        previewConfirm.set(null);
      }, 650);
    }
    props.onAction(index);
  };

  if (props.preview) {
    return (
      <View class="min-h-[43px] items-center justify-center">
        {previewConfirm() ? (
          <ConfirmationPill label={previewConfirm()!} style={previewMotion.style} />
        ) : (
          <View
            testID={props.testID}
            style={props.style}
            class="flex-row flex-wrap items-center justify-center rounded-[11px] bg-[#FFFFFF]/[0.96] dark:bg-[#242426]/[0.95] border border-black/[0.08] dark:border-white/[0.13] px-1 py-[3px] shadow-[0_10px_28px_rgba(0,0,0,0.14),0_2px_6px_rgba(0,0,0,0.08)] dark:shadow-[0_14px_34px_rgba(0,0,0,0.52),0_2px_8px_rgba(0,0,0,0.34)]"
          >
            {props.actions.map((action, index) => (
              <ActionButton action={action} showConfirm={(props.clickFeedback ?? 1) !== 0} onPress={() => handleAction(index)} />
            ))}
          </View>
        )}
      </View>
    );
  }

  return <View testID={props.testID} style={props.style}
    class="flex-row items-center justify-center rounded-[11px] bg-[#FFFFFF]/[0.96] dark:bg-[#242426]/[0.95] border border-black/[0.08] dark:border-white/[0.13] px-1 py-[3px] h-[43px] shadow-[0_10px_28px_rgba(0,0,0,0.14),0_2px_6px_rgba(0,0,0,0.08)] dark:shadow-[0_14px_34px_rgba(0,0,0,0.52),0_2px_8px_rgba(0,0,0,0.34)]">
    {props.actions.map((action, index) => <ActionButton action={action} showConfirm={(props.clickFeedback ?? 1) !== 0} onPress={() => handleAction(index)}/>)}
  </View>;
}

export type SelectionBarExitOptions = {
  delayMs?: number;
  variant: 'confirm' | 'dismiss';
  place?: BarPlace;
  confirmText?: string;
  onDone: () => void;
};

export type SelectionBarController = {
  playEnter: (place?: BarPlace) => void;
  playExit: (opts: SelectionBarExitOptions) => void;
  cancelExit: () => void;
  attach: (handlers: {
    enter: (place: BarPlace) => void;
    exit: (opts: SelectionBarExitOptions) => void;
    cancel: () => void;
  }) => () => void;
};

export function createSelectionBarController(): SelectionBarController {
  let bound: {
    enter: (place: BarPlace) => void;
    exit: (opts: SelectionBarExitOptions) => void;
    cancel: () => void;
  } | null = null;

  return {
    playEnter(place = 'below') {
      bound?.enter(place);
    },
    playExit(opts) {
      if (bound) bound.exit(opts);
      else opts.onDone();
    },
    cancelExit() {
      bound?.cancel();
    },
    attach(handlers) {
      bound = handlers;
      return () => {
        if (bound === handlers) bound = null;
      };
    },
  };
}

export function SelectionBarOverlay(props: {
  actions: () => ActionBarPayload;
  controller: SelectionBarController;
  clickFeedback?: number | (() => number);
  onAction: (index: number) => void;
}) {
  const feedbackMode = () =>
    typeof props.clickFeedback === 'function'
      ? props.clickFeedback()
      : (props.clickFeedback ?? 1);
  const initialPlace: BarPlace = props.actions().place ?? 'below';
  const enterOffset = (place: BarPlace) => (place === 'above' ? 4 : -4);
  const confirmLabel = signal<string | null>(null);
  const motion = createMotion({
    initial: reduceMotion()
      ? { opacity: 1, translateY: 0, scaleX: 1, scaleY: 1 }
      : { opacity: 0.15, translateY: enterOffset(initialPlace), scaleX: 0.94, scaleY: 0.94 },
  });
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  let exiting = false;
  let exitVariant: 'confirm' | 'dismiss' | null = null;
  let exitToken = 0;

  const clearHoldTimer = () => {
    if (holdTimer !== undefined) {
      clearTimeout(holdTimer);
      holdTimer = undefined;
    }
  };

  const playEnter = (place: BarPlace) => {
    clearHoldTimer();
    confirmLabel.set(null);
    exiting = false;
    exitVariant = null;
    exitToken += 1;
    if (reduceMotion()) {
      motion.reset();
      return;
    }
    const fromY = enterOffset(place);
    motion.opacity.set(0.15);
    motion.translateY.set(fromY);
    motion.scaleX.set(0.94);
    motion.scaleY.set(0.94);
    void motion.play({
      keyframes: [
        { opacity: 0.15, translateY: fromY, scaleX: 0.94, scaleY: 0.94 },
        { opacity: 1, translateY: 0, scaleX: 1, scaleY: 1 },
      ],
      duration: 110,
      easing: 'easeOut',
    });
  };

  const playExit = (opts: SelectionBarExitOptions) => {
    if (exiting && !(opts.variant === 'confirm' && exitVariant === 'dismiss')) {
      return;
    }
    clearHoldTimer();
    exiting = true;
    exitVariant = opts.variant;
    exitToken += 1;
    const token = exitToken;
    const finish = () => {
      if (token !== exitToken || !exiting) return;
      opts.onDone();
    };

    if (opts.variant === 'confirm') {
      confirmLabel.set(opts.confirmText ?? confirmLabelFor());
      if (!reduceMotion()) {
        motion.stop();
        motion.opacity.set(0.75);
        motion.translateY.set(0);
        motion.scaleX.set(0.9);
        motion.scaleY.set(0.9);
        void motion.play({
          keyframes: [
            { opacity: 0.75, translateY: 0, scaleX: 0.9, scaleY: 0.9 },
            { opacity: 1, translateY: 0, scaleX: 1.03, scaleY: 1.03, offset: 0.65 },
            { opacity: 1, translateY: 0, scaleX: 1, scaleY: 1 },
          ],
          duration: 140,
          easing: 'easeOut',
        });
      } else {
        motion.reset();
      }
      const holdMs = opts.delayMs ?? (reduceMotion() ? 240 : 360);
      holdTimer = setTimeout(() => {
        holdTimer = undefined;
        if (token !== exitToken || !exiting) return;
        if (reduceMotion()) {
          finish();
          return;
        }
        const place = opts.place ?? props.actions().place ?? 'below';
        void motion
          .play({
            keyframes: [
              {
                opacity: 0,
                translateY: place === 'above' ? 6 : -6,
                scaleX: 0.95,
                scaleY: 0.95,
              },
            ],
            duration: 130,
            easing: 'easeIn',
          })
          .then(finish);
      }, holdMs);
      return;
    }

    if (reduceMotion()) {
      finish();
      return;
    }
    void motion
      .play({
        keyframes: [
          {
            opacity: 0,
            translateY: 0,
            scaleX: 0.96,
            scaleY: 0.96,
          },
        ],
        duration: 80,
        easing: 'easeIn',
      })
      .then(finish);
  };

  const cancelExit = () => {
    clearHoldTimer();
    confirmLabel.set(null);
    exiting = false;
    exitVariant = null;
    exitToken += 1;
  };

  const detach = props.controller.attach({
    enter: playEnter,
    exit: playExit,
    cancel: cancelExit,
  });

  queueMicrotask(() => {
    if (!exiting) playEnter(props.actions().place ?? 'below');
  });

  cleanup(() => {
    clearHoldTimer();
    exitToken += 1;
    motion.stop();
    detach();
  });

  return (
    <View
      class="flex-1 items-center justify-start"
      style={{
        paddingLeft: BAR_PAD_X,
        paddingRight: BAR_PAD_X,
        paddingTop: BAR_PAD_TOP,
        paddingBottom: BAR_PAD_BOTTOM,
      }}
    >
      {confirmLabel() ? (
        <ConfirmationPill label={confirmLabel()!} style={motion.style} />
      ) : (
        <ActionToolbar
          actions={props.actions().labels}
          clickFeedback={feedbackMode()}
          onAction={props.onAction}
          style={motion.style}
        />
      )}
    </View>
  );
}
