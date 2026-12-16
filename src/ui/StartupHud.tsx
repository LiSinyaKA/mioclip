import { cleanup, createMotion, effect, Image, Text, View, type ViewStyle } from 'nsh';
import { Window } from 'nsh/desktop';
import { t } from './i18n';
import logo from '../../icon.png';

export const HUD_CARD_WIDTH = 352;
export const HUD_CARD_HEIGHT = 78;
export const HUD_PAD = 28;
export const HUD_WIDTH = HUD_CARD_WIDTH + HUD_PAD * 2;
export const HUD_HEIGHT = HUD_CARD_HEIGHT + HUD_PAD * 2;
export const HUD_TRACK_WIDTH = HUD_CARD_WIDTH - 32;

export function StartupHudSurface(props: {
  subtitle: string;
  onPress?: () => void;
  progressStyle?: ViewStyle;
}) {
  return (
    <View
      role="button"
      accessible
      accessibilityLabel={`FlyClip — ${t('已在后台就绪')}`}
      onPress={props.onPress}
      class="w-[352px] rounded-[20px] bg-[#FFFFFF]/[0.97] dark:bg-[#242426]/[0.97] border border-black/[0.08] dark:border-white/[0.13] shadow-[0_14px_34px_rgba(0,0,0,0.16),0_3px_10px_rgba(0,0,0,0.07)] dark:shadow-[0_18px_40px_rgba(0,0,0,0.52),0_4px_12px_rgba(0,0,0,0.32)]"
    >
      <View class="flex-row items-center gap-3.5 px-4 pt-3.5 pb-2.5">
        <Image src={logo} class="w-[42px] h-[42px] shrink-0" />
        <View class="flex-1 min-w-0 gap-1">
          <View class="flex-row items-center gap-2">
            <Text class="text-[14.5px] font-semibold tracking-[-0.015em] text-[#1D1D1F] dark:text-[#F5F5F7]">FlyClip</Text>
            <View class="flex-row items-center gap-1 px-2 py-[2px] rounded-full bg-[#34C759]/[0.14] dark:bg-[#30D158]/[0.18]">
              <View class="w-1.5 h-1.5 rounded-full bg-[#248A3D] dark:bg-[#30D158]" />
              <Text class="text-[11px] font-semibold text-[#248A3D] dark:text-[#30D158]">{t('已在后台就绪')}</Text>
            </View>
          </View>
          <Text class="text-[12px] text-[#6E6E73] dark:text-[#98989D] truncate">{props.subtitle}</Text>
        </View>
      </View>
      <View class="mx-4 mb-2.5 h-[3px] rounded-full bg-black/[0.055] dark:bg-white/[0.09] overflow-hidden">
        <View class="h-full rounded-full bg-[#007AFF] dark:bg-[#0A84FF]" style={[{ width: HUD_TRACK_WIDTH }, props.progressStyle]} />
      </View>
    </View>
  );
}

export function showStartupHud(opts: { subtitle: () => string; onOpenMain: () => void }): () => void {
  let fallbackTimer: ReturnType<typeof setTimeout> | undefined;
  let fadeTimer: ReturnType<typeof setTimeout> | undefined;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;

  const dismiss = () => {
    if (closed) return;
    closed = true;
    clearTimeout(fallbackTimer);
    clearTimeout(fadeTimer);
    clearTimeout(closeTimer);
    Window.get('startup-hud')?.close();
  };

  Window.open(
    () => {
      const cardMotion = createMotion({
        initial: { opacity: 0, translateY: 14, scaleX: 0.94, scaleY: 0.94 },
      });
      const barMotion = createMotion({
        initial: { translateX: 0 },
      });
      let started = false;

      const startMotion = () => {
        if (started || closed) return;
        started = true;
        clearTimeout(fallbackTimer);
        void cardMotion.play({
          keyframes: [
            { opacity: 0, translateY: 14, scaleX: 0.94, scaleY: 0.94 },
            { opacity: 1, translateY: 0, scaleX: 1, scaleY: 1 },
          ],
          duration: 280,
          easing: 'easeOut',
          ignoreReduceMotion: true,
        });
        void barMotion.play({
          keyframes: [{ translateX: 0 }, { translateX: -HUD_TRACK_WIDTH }],
          duration: 2400,
          easing: 'linear',
          ignoreReduceMotion: true,
        });
        fadeTimer = setTimeout(() => {
          if (closed) return;
          void cardMotion.play({
            keyframes: [
              { opacity: 1, translateY: 0, scaleX: 1, scaleY: 1 },
              { opacity: 0, translateY: -10, scaleX: 0.96, scaleY: 0.96 },
            ],
            duration: 240,
            easing: 'easeIn',
            ignoreReduceMotion: true,
          });
        }, 2180);
        closeTimer = setTimeout(dismiss, 2450);
      };

      effect(() => {
        if (Window.get('startup-hud')?.state()?.visible) {
          startMotion();
        }
      });
      fallbackTimer = setTimeout(startMotion, 60);
      cleanup(() => {
        clearTimeout(fallbackTimer);
        clearTimeout(fadeTimer);
        clearTimeout(closeTimer);
      });

      return (
        <View class="flex-1 items-center justify-center p-7">
          <View style={cardMotion.style}>
            <StartupHudSurface
              subtitle={opts.subtitle()}
              progressStyle={barMotion.style}
              onPress={() => {
                dismiss();
                opts.onOpenMain();
              }}
            />
          </View>
        </View>
      );
    },
    {
      id: 'startup-hud',
      title: 'FlyClip',
      kind: 'overlay',
      transparent: true,
      shadow: false,
      focusable: false,
      activate: false,
      taskbar: false,
      pointerEvents: 'box-none',
      defaultPosition: 'center',
      defaultSize: { width: HUD_WIDTH, height: HUD_HEIGHT },
    },
  );

  return dismiss;
}
