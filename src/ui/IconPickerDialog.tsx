import { linkedSignal, Scroll, Text, View } from 'nsh';
import { Button, Dialog, Input } from 'nsh/base';
import { customTextCaption } from './ActionButton';
import { ButtonTooltip } from './ButtonTooltip';
import { AppleSegmented, Choice, IconButton } from './controls';
import { english, t } from './i18n';
import {
  ICON_CATEGORIES,
  ICON_SEARCH_KEYWORDS,
  Icon,
  resolveIconName,
  type IconName,
} from './Icon';
import {
  isInlineSvg,
  MAX_INLINE_SVG_BYTES,
  parseInlineSvg,
  SvgIcon,
  utf8ByteLength,
} from './SvgIcon';

export interface IconPickerTarget {
  id: string;
  name: string;
  icon?: string | null;
  customIcon?: string | null;
  defaultIcon?: string | null;
}

type PickerMode = 'icon' | 'text' | 'svg';

function deriveTextSuggestions(name: string): string[] {
  const clean = name.trim();
  if (!clean) return [];
  const out: string[] = [];
  const chars = Array.from(clean.replace(/\s+/g, ''));
  if (chars.length >= 1) out.push(chars[0]);
  if (chars.length >= 2) out.push(chars.slice(0, 2).join(''));
  const words = clean.split(/\s+/).filter(Boolean);
  if (words.length >= 2) {
    const initials = words
      .map((w) => Array.from(w)[0] ?? '')
      .join('')
      .slice(0, 3)
      .toUpperCase();
    if (initials && !out.includes(initials)) out.push(initials);
  }
  return out.slice(0, 3);
}

export function IconPickerDialog(props: {
  entry: IconPickerTarget | null;
  onClose: () => void;
  onApply: (id: string, value: string) => void;
}) {
  const entryKey = () => (props.entry ? `${props.entry.id}\0${props.entry.icon ?? ''}` : '');
  const mode = linkedSignal<PickerMode>(() => {
    void entryKey();
    const raw = (props.entry?.icon ?? '').trim();
    const lower = raw.toLowerCase();
    if (isInlineSvg(raw)) return 'svg';
    if (lower === 'text' || lower === 'none' || customTextCaption(raw) !== null) return 'text';
    return 'icon';
  });
  const selectedIcon = linkedSignal<IconName | ''>(() => {
    void entryKey();
    const raw = (props.entry?.icon ?? '').trim();
    return resolveIconName(raw) ?? resolveIconName(props.entry?.defaultIcon) ?? '';
  });
  const textDraft = linkedSignal<string>(() => {
    void entryKey();
    const raw = (props.entry?.icon ?? '').trim();
    return customTextCaption(raw) ?? '';
  });
  const svgDraft = linkedSignal<string>(() => {
    void entryKey();
    const raw = (props.entry?.icon ?? '').trim();
    return isInlineSvg(raw) ? raw : '';
  });
  const search = linkedSignal<string>(() => {
    void entryKey();
    return '';
  });

  const candidateValue = (): string => {
    const m = mode();
    if (m === 'icon') return selectedIcon();
    if (m === 'text') {
      const caption = textDraft().trim().slice(0, 16);
      return caption ? `text:${caption}` : 'text';
    }
    return svgDraft().trim();
  };

  const svgBytes = () => utf8ByteLength(svgDraft().trim());
  const svgValid = () => {
    const raw = svgDraft().trim();
    return raw.length > 0 && svgBytes() <= MAX_INLINE_SVG_BYTES && parseInlineSvg(raw) !== null;
  };

  const canSave = () => {
    const m = mode();
    if (m === 'icon') return selectedIcon().length > 0;
    if (m === 'svg') return svgValid();
    return true;
  };

  const PreviewGlyph = (p: { entry: IconPickerTarget }) => {
    const val = candidateValue();
    const parsedSvg = isInlineSvg(val) && parseInlineSvg(val) !== null ? val : null;
    if (parsedSvg) {
      return (
        <View class="w-[26px] h-[26px] rounded-[6px] items-center justify-center bg-black/[0.06] dark:bg-white/[0.12]">
          <SvgIcon svg={parsedSvg} size={15} tone="foreground" />
        </View>
      );
    }
    const resolved = !val.toLowerCase().startsWith('text') ? resolveIconName(val) : undefined;
    if (resolved) {
      return (
        <View class="w-[26px] h-[26px] rounded-[6px] items-center justify-center bg-black/[0.06] dark:bg-white/[0.12]">
          <Icon name={resolved} size={15} strokeWidth={2} tone="foreground" />
        </View>
      );
    }
    const caption =
      customTextCaption(val) ??
      (val.trim().toLowerCase() === 'upper'
        ? 'AB'
        : val.trim().toLowerCase() === 'lower'
          ? 'ab'
          : t(p.entry.name));
    return (
      <View class="h-[26px] px-2 max-w-[92px] rounded-[6px] items-center justify-center bg-black/[0.06] dark:bg-white/[0.12]">
        <Text class="text-[11.5px] font-medium text-foreground truncate">{caption}</Text>
      </View>
    );
  };

  return (
    <Dialog
      open={!!props.entry}
      onOpenChange={(e) => {
        if (!e.open) props.onClose();
      }}
      class="w-full h-full items-center justify-center pointer-events-none"
      backdropClass="bg-black/35"
    >
      {props.entry &&
        (() => {
          const entry = props.entry;
          const q = search().trim().toLowerCase();
          const hasCustomOrModified =
            !!entry.customIcon ||
            (candidateValue().length > 0 && candidateValue() !== (entry.defaultIcon ?? ''));
          const suggestions = deriveTextSuggestions(t(entry.name));

          return (
            <View class="pointer-events-auto w-[476px] max-w-[92%] rounded-[16px] border border-black/[0.10] dark:border-white/[0.14] bg-popover shadow-[0_24px_60px_rgba(0,0,0,0.22)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.58)] overflow-hidden">
              {/* Top Header + Live Miniature Toolbar Capsule Preview */}
              <View class="px-5 pt-4 pb-3.5 border-b border-black/[0.06] dark:border-white/[0.08] flex-row items-center justify-between gap-3">
                <View class="flex-1 min-w-0 gap-0.5">
                  <Text class="text-[15px] font-semibold text-foreground">{t('自定义图标')}</Text>
                  <Text class="text-[12px] text-muted-foreground truncate">{t(entry.name)}</Text>
                </View>
                <View class="flex-row items-center gap-2 shrink-0">
                  <View
                    accessible
                    accessibilityLabel={t('工具条实时预览')}
                    class="flex-row items-center gap-1 px-1.5 h-[34px] rounded-[9px] bg-[#FFFFFF] dark:bg-[#242426] border border-black/[0.08] dark:border-white/[0.14] shadow-[0_4px_14px_rgba(0,0,0,0.10)]"
                  >
                    <View class="w-[22px] h-[22px] items-center justify-center opacity-45">
                      <Icon name="search" size={13} strokeWidth={2} tone="foreground" />
                    </View>
                    <View class="h-[14px] w-px bg-black/[0.08] dark:bg-white/[0.12]" />
                    <PreviewGlyph entry={entry} />
                  </View>
                  <IconButton icon="x" label={t('取消')} onPress={props.onClose} />
                </View>
              </View>

              {/* Body */}
              <View class="px-5 py-4 gap-3">
                <AppleSegmented
                  size="sm"
                  options={[
                    { value: 'icon', label: t('图标库') },
                    { value: 'text', label: t('文字') },
                    { value: 'svg', label: 'SVG' },
                  ]}
                  value={mode()}
                  onChange={mode.set}
                />

                {mode() === 'icon' && (
                  <View class="gap-2.5">
                    <Input
                      accessibilityLabel={t('搜索图标…')}
                      placeholder={t('搜索图标…')}
                      value={search()}
                      onChange={({ value }) => search.set(value)}
                      class="h-8 px-3 rounded-[8px] border border-black/[0.10] dark:border-white/[0.12] bg-background text-[12.5px] text-foreground"
                    />
                    <Scroll class="h-[236px]">
                      <View class="gap-3 pr-1">
                        {(() => {
                          const groups = ICON_CATEGORIES.map((cat) => {
                            const matched = cat.icons.filter((name) => {
                              if (!q) return true;
                              const hyphen = name.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`);
                              const kw = ICON_SEARCH_KEYWORDS[name] ?? '';
                              return `${name.toLowerCase()} ${hyphen} ${kw}`.includes(q);
                            });
                            return { cat, matched };
                          }).filter((g) => g.matched.length > 0);

                          if (groups.length === 0) {
                            return (
                              <View class="h-[200px] items-center justify-center">
                                <Text class="text-[12.5px] text-muted-foreground">
                                  {t('无匹配图标')}
                                </Text>
                              </View>
                            );
                          }

                          return groups.map(({ cat, matched }) => (
                            <View class="gap-1.5">
                              <Text class="text-[11px] font-medium text-muted-foreground">
                                {english() ? cat.en : cat.zh}
                              </Text>
                              <View class="flex-row flex-wrap gap-1.5">
                                {matched.map((iconName) => {
                                  const active = selectedIcon() === iconName;
                                  return (
                                    <Button
                                      accessibilityLabel={`picker-icon-${iconName}`}
                                      tooltip={<ButtonTooltip label={iconName} />}
                                      onPress={() => selectedIcon.set(iconName)}
                                      class={`w-[38px] h-[38px] rounded-[9px] items-center justify-center border ${
                                        active
                                          ? 'border-primary bg-primary/12'
                                          : 'border-black/[0.06] dark:border-white/[0.08] bg-background/80 hover:bg-muted'
                                      }`}
                                    >
                                      <Icon
                                        name={iconName}
                                        size={17}
                                        strokeWidth={2}
                                        tone={active ? 'primary' : 'foreground'}
                                      />
                                    </Button>
                                  );
                                })}
                              </View>
                            </View>
                          ));
                        })()}
                      </View>
                    </Scroll>
                  </View>
                )}

                {mode() === 'text' && (
                  <View class="gap-3 py-1">
                    <Input
                      accessibilityLabel={t('自定义显示文字')}
                      placeholder={t('留空则显示扩展名称，或输入简短文字（如 译、AI）')}
                      value={textDraft()}
                      onChange={({ value }) => textDraft.set(value.slice(0, 16))}
                      class="h-9 px-3 rounded-[8px] border border-black/[0.10] dark:border-white/[0.12] bg-background text-[13px] text-foreground"
                    />
                    <Text class="text-[12px] text-muted-foreground">
                      {t('留空将显示扩展完整名称，建议 1–4 个字符以保持工具条紧凑。')}
                    </Text>
                    <View class="flex-row flex-wrap gap-1.5">
                      <Choice
                        label={t('使用扩展名称')}
                        selected={textDraft().trim() === ''}
                        onPress={() => textDraft.set('')}
                      />
                      {suggestions.map((s) => (
                        <Choice
                          label={s}
                          selected={textDraft().trim() === s}
                          onPress={() => textDraft.set(s)}
                        />
                      ))}
                    </View>
                  </View>
                )}

                {mode() === 'svg' && (
                  <View class="gap-2">
                    <Input
                      multiline
                      accessibilityLabel="SVG"
                      placeholder='<svg viewBox="0 0 24 24" ...>...</svg>'
                      value={svgDraft()}
                      onChange={({ value }) => svgDraft.set(value)}
                      class="min-h-[120px] p-3 rounded-[9px] border border-black/[0.10] dark:border-white/[0.12] bg-background text-[12px] font-mono text-foreground"
                    />
                    <View class="flex-row items-center justify-between gap-2">
                      <Text
                        class={`text-[11.5px] font-mono ${
                          svgDraft().trim().length > 0 && !svgValid()
                            ? 'text-destructive'
                            : 'text-muted-foreground'
                        }`}
                      >
                        {`${(svgBytes() / 1024).toFixed(1)} / 8.0 KB`}
                      </Text>
                      {svgDraft().trim().length > 0 && !svgValid() && (
                        <Text class="text-[11.5px] text-destructive">
                          {t('SVG 格式无效或超过 8 KB')}
                        </Text>
                      )}
                    </View>
                  </View>
                )}
              </View>

              {/* Footer */}
              <View class="px-5 py-3.5 border-t border-black/[0.06] dark:border-white/[0.08] flex-row items-center justify-between gap-2 bg-black/[0.015] dark:bg-white/[0.02]">
                <View>
                  {hasCustomOrModified && (
                    <Choice
                      icon="rotateCcw"
                      label={t('恢复默认')}
                      selected={false}
                      onPress={() => {
                        props.onApply(entry.id, '');
                        props.onClose();
                      }}
                    />
                  )}
                </View>
                <View class="flex-row items-center gap-2">
                  <Choice label={t('取消')} selected={false} onPress={props.onClose} />
                  <Choice
                    label={t('保存')}
                    selected={canSave()}
                    onPress={() => {
                      if (!canSave()) return;
                      props.onApply(entry.id, candidateValue());
                      props.onClose();
                    }}
                  />
                </View>
              </View>
            </View>
          );
        })()}
    </Dialog>
  );
}
