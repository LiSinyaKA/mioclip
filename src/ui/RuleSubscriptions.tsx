import { Picker, Scroll, Text, View, signal, type ViewProps } from 'nsh';
import { Button, Dialog, Input, Popover } from 'nsh/base';
import { Toolbar } from 'flyclip-native';
import { Icon } from './Icon';
import { AppleCard, inputSurfaceClass } from './Surface';
import { AppleSwitch, Choice, IconButton } from './controls';
import { english, t } from './i18n';

export const OFFICIAL_RULES_URL =
  'https://raw.githubusercontent.com/flyclip-app/flyclip-rules/main/rules/official.json';
export const OFFICIAL_RULES_REPO_URL = 'https://github.com/flyclip-app/flyclip-rules';
const MAX_MANIFEST_BYTES = 2 * 1024 * 1024;

export type RuleItemView = {
  id: string;
  name: string;
  description: string;
  kind: 'website' | 'app' | 'adapter' | string;
  mode?: string | null;
  enabled: boolean;
  status: 'supported' | 'upgrade_required' | 'unsupported';
  compatReason?: string | null;
  requiredVersion?: string | null;
  summary: string;
};

export type RuleSubscriptionView = {
  id: string;
  name: string;
  description: string;
  author?: string | null;
  homepage?: string | null;
  version: string;
  url?: string | null;
  isLocal: boolean;
  enabled: boolean;
  lastSyncedMs?: number | null;
  lastError?: string | null;
  lastErrorCode?: string | null;
  activeCount: number;
  totalCount: number;
  incompatibleCount: number;
  rules: RuleItemView[];
};

type ProbePreview = RuleSubscriptionView & {
  ticket: string;
  existing: boolean;
  previousVersion?: string;
};

const tr = (cn: string, en: string) => (english() ? en : cn);

function parseErrorInfo(err: unknown): { upgradeRequired: boolean; text: string } {
  const raw = String(err).replace(/^Error:\s*/, '');
  if (raw.startsWith('[UPGRADE_REQUIRED]')) {
    return {
      upgradeRequired: true,
      text: raw.replace(/^\[UPGRADE_REQUIRED\]\s*/, ''),
    };
  }
  return {
    upgradeRequired: false,
    text: raw.replace(/^\[[A-Z_]+\]\s*/, ''),
  };
}

function kindLabel(kind: string): string {
  if (kind === 'website') return t('网址');
  if (kind === 'app') return t('应用');
  if (kind === 'adapter') return t('深度适配');
  return tr('扩展规则', 'Future');
}

function modeLabel(mode?: string | null): string {
  if (mode === 'disabled') return t('完全静默');
  if (mode === 'pure_uia') return t('无感取词');
  if (mode === 'aggressive') return t('剪贴板增强');
  return '';
}

function RuleHelpPopover(props: { rule: RuleItemView }) {
  const incompatible = props.rule.status !== 'supported';
  const mode = modeLabel(props.rule.mode);
  const hasDetails = Boolean(
    props.rule.description || props.rule.summary || props.rule.compatReason,
  );
  if (!hasDetails) {
    return <View class="w-7 h-7 shrink-0" />;
  }

  return (
    <Popover
      placement="bottom"
      align="end"
      offset={6}
      popupClass="w-[320px] p-3.5 bg-popover rounded-xl border border-border shadow-lg"
      trigger={
        <View
          role="button"
          accessible
          accessibilityLabel={`${tr('规则说明', 'Rule details')}: ${props.rule.name}`}
          class="w-7 h-7 shrink-0 items-center justify-center rounded-full hover:bg-muted active:bg-muted aria-expanded:bg-muted focus-visible:bg-muted"
        >
          <Icon
            name="alertCircle"
            size={15}
            tone={incompatible ? 'warning' : 'muted-foreground'}
          />
        </View>
      }
    >
      <View class="gap-2">
        <View class="flex-row items-center justify-between gap-2">
          <Text class="flex-1 min-w-0 text-[13px] font-semibold text-foreground">
            {props.rule.name}
          </Text>
          <View class="flex-row items-center gap-1 shrink-0">
            <View class="px-1.5 py-0.5 rounded bg-muted">
              <Text class="text-[11px] font-medium text-muted-foreground">
                {kindLabel(props.rule.kind)}
              </Text>
            </View>
            {!!mode && (
              <View class="px-1.5 py-0.5 rounded bg-primary/12">
                <Text class="text-[11px] font-medium text-primary">{mode}</Text>
              </View>
            )}
          </View>
        </View>
        {!!props.rule.description && (
          <Text class="text-[12.5px] text-muted-foreground">{props.rule.description}</Text>
        )}
        {!!props.rule.summary && (
          <View class="gap-1 pt-0.5">
            <Text class="text-[11.5px] font-medium text-muted-foreground">
              {tr('匹配目标', 'Matched targets')}
            </Text>
            <View class="px-2.5 py-1.5 rounded-lg bg-muted">
              <Text class="text-[12px] text-foreground">{props.rule.summary}</Text>
            </View>
          </View>
        )}
        {!!props.rule.compatReason && (
          <View class="flex-row items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-warning/15 border border-warning/30">
            <Icon name="shieldAlert" size={14} tone="warning" />
            <Text class="flex-1 text-[12px] text-warning">{props.rule.compatReason}</Text>
          </View>
        )}
      </View>
    </Popover>
  );
}

export function ruleSubscriptionController(
  onRefresh: () => void,
  onCheckAppUpdate: () => void,
  onOpenExternal: (url: string) => Promise<void>,
) {
  const menu = signal(false);
  const linkOpen = signal(false);
  const urlDraft = signal('');
  const busy = signal(false);
  const hover = signal(false);
  const notice = signal('');
  const upgradeHint = signal(false);
  const preview = signal<ProbePreview | null>(null);
  const selectedIds = signal<Set<string>>(new Set());
  const expanded = signal<Record<string, boolean>>({});
  const editTarget = signal<RuleSubscriptionView | null>(null);
  const editDraft = signal('');
  const editError = signal('');
  const editUpgrade = signal(false);
  const compatTarget = signal<RuleSubscriptionView | null>(null);
  const deleteTarget = signal<RuleSubscriptionView | null>(null);

  function clearFeedback() {
    notice.set('');
    upgradeHint.set(false);
  }

  async function probeSource(kind: 'url' | 'file' | 'drop', value: string) {
    if (busy()) return;
    menu.set(false);
    busy.set(true);
    clearFeedback();
    try {
      const raw = await Toolbar.probeSubscription(kind, value);
      const parsed: ProbePreview = JSON.parse(raw);
      selectedIds.set(
        new Set(
          parsed.rules
            .filter((r) => r.status === 'supported' && r.enabled)
            .map((r) => r.id),
        ),
      );
      linkOpen.set(false);
      preview.set(parsed);
    } catch (e) {
      const info = parseErrorInfo(e);
      notice.set(info.text);
      upgradeHint.set(info.upgradeRequired);
    } finally {
      busy.set(false);
    }
  }

  function openLinkPrompt(initialUrl = '') {
    menu.set(false);
    clearFeedback();
    urlDraft.set(initialUrl);
    linkOpen.set(true);
    if (initialUrl.trim()) {
      void probeSource('url', initialUrl);
    }
  }

  async function pickLocalFile() {
    menu.set(false);
    clearFeedback();
    try {
      const [picked] = await Picker.pickFiles({
        filters: [{ name: 'FlyClip Rules', extensions: ['json'] }],
        maxSize: MAX_MANIFEST_BYTES,
      });
      if (!picked) return;
      if (!picked.file || picked.status === 'tooLarge' || !/\.json$/i.test(picked.name)) {
        notice.set(tr('请选择不超过 2 MB 的 .json 规则文件。', 'Choose a .json rule file up to 2 MB.'));
        return;
      }
      const text = await picked.file.text();
      await probeSource('file', text);
    } catch (e) {
      const info = parseErrorInfo(e);
      notice.set(info.text);
    }
  }

  const drop: NonNullable<ViewProps['onFileDrop']> = (e) => {
    hover.set(false);
    if (e.files.length + e.links.length + e.uris.length !== 1) {
      notice.set(tr('请一次拖入一个规则文件或订阅链接。', 'Drop one rule file or subscription link at a time.'));
      return;
    }
    if (e.uris.length) {
      void probeSource('drop', e.uris[0]);
    } else if (e.files.length) {
      const f = e.files[0];
      if (!f.file || f.size > MAX_MANIFEST_BYTES || !/\.json$/i.test(f.name)) {
        notice.set(tr('请选择不超过 2 MB 的 .json 规则文件。', 'Choose a .json rule file up to 2 MB.'));
        return;
      }
      void f.file.text().then((txt) => probeSource('file', txt));
    } else if (e.links.length) {
      void probeSource('url', e.links[0]);
    }
  };

  function finishPreview(confirm: boolean) {
    const item = preview();
    if (!item) {
      linkOpen.set(false);
      clearFeedback();
      return;
    }
    const ids = confirm ? JSON.stringify(Array.from(selectedIds())) : '[]';
    const err = Toolbar.confirmSubscription(item.ticket, ids, confirm);
    preview.set(null);
    if (err) {
      notice.set(err);
      return;
    }
    if (confirm) {
      notice.set(tr(`已订阅 ${item.name}`, `Subscribed to ${item.name}`));
      onRefresh();
    }
  }

  async function sync(id = '', force = true) {
    if (busy()) return false;
    if (force) {
      busy.set(true);
      clearFeedback();
    }
    try {
      const res = JSON.parse(await Toolbar.syncSubscriptions(id, force)) as { changed: boolean };
      if (res.changed) onRefresh();
      return res.changed;
    } catch (e) {
      if (force) {
        const info = parseErrorInfo(e);
        notice.set(info.text);
        upgradeHint.set(info.upgradeRequired);
      }
      return false;
    } finally {
      if (force) busy.set(false);
    }
  }

  async function toggleSubscription(id: string, enabled: boolean) {
    try {
      await Toolbar.mutateSubscription('toggle', id, '', enabled);
      onRefresh();
    } catch (e) {
      notice.set(parseErrorInfo(e).text);
    }
  }

  async function toggleRule(subId: string, ruleId: string, enabled: boolean) {
    try {
      await Toolbar.mutateSubscription('toggleRule', subId, ruleId, enabled);
      onRefresh();
    } catch (e) {
      notice.set(parseErrorInfo(e).text);
    }
  }

  async function saveEditUrl() {
    const target = editTarget();
    const nextUrl = editDraft().trim();
    if (!target || !nextUrl || busy()) return;
    busy.set(true);
    editError.set('');
    editUpgrade.set(false);
    try {
      await Toolbar.mutateSubscription('setUrl', target.id, nextUrl, true);
      editTarget.set(null);
      onRefresh();
    } catch (e) {
      const info = parseErrorInfo(e);
      editError.set(info.text);
      editUpgrade.set(info.upgradeRequired);
    } finally {
      busy.set(false);
    }
  }

  async function confirmDelete() {
    const target = deleteTarget();
    if (!target) return;
    try {
      await Toolbar.mutateSubscription('remove', target.id, '', false);
      deleteTarget.set(null);
      onRefresh();
    } catch (e) {
      notice.set(parseErrorInfo(e).text);
    }
  }

  function Section(props: { items: RuleSubscriptionView[] }) {
    const hasOfficial = () => props.items.some((s) => s.id === 'flyclip-official');
    const isExpanded = (sub: RuleSubscriptionView) => Boolean(expanded()[sub.id]);

    return (
      <View
        testID="rules-sub-drop"
        class={`gap-3 ${hover() ? 'bg-muted/60 rounded-xl p-1' : ''}`}
        onFileDragEnter={() => hover.set(true)}
        onFileDragLeave={() => hover.set(false)}
        onFileDrop={drop}
      >
        <View class="flex-row items-center gap-2 flex-wrap">
          <Popover
            open={menu()}
            onOpenChange={(e) => menu.set(e.open)}
            placement="bottom"
            align="start"
            offset={5}
            popupClass="bg-popover rounded-xl p-1 border border-border shadow-lg"
            trigger={
              <View
                role="button"
                accessible
                accessibilityLabel={t('添加订阅')}
                class="flex-row gap-1.5 h-8 items-center rounded-lg px-2.5 bg-card border border-border hover:bg-muted"
              >
                <Icon name="plus" size={14} tone="primary" />
                <Text class="text-[13px] font-medium text-foreground">{t('添加订阅')}</Text>
                <Icon name="chevronDown" size={12} tone="muted-foreground" />
              </View>
            }
          >
            <View class="gap-1">
              <Choice
                label={tr('从链接订阅', 'Subscribe from URL')}
                icon="globe"
                selected={false}
                onPress={() => openLinkPrompt('')}
              />
              <Choice
                label={tr('导入本地规则 (.json)', 'Import local file (.json)')}
                icon="folder"
                selected={false}
                onPress={() => void pickLocalFile()}
              />
            </View>
          </Popover>

          <Choice
            icon="rotateCcw"
            label={busy() ? tr('同步中…', 'Syncing…') : t('全部同步')}
            selected={false}
            onPress={() => void sync('', true)}
          />

          {!hasOfficial() && (
            <Choice
              icon="shield"
              label={tr('恢复官方订阅', 'Restore official rules')}
              selected={false}
              onPress={() => void probeSource('url', OFFICIAL_RULES_URL)}
            />
          )}

          <View class="flex-1" />

          <View
            role="button"
            accessible
            accessibilityLabel={t('官方规则库')}
            onPress={() => void onOpenExternal(OFFICIAL_RULES_REPO_URL)}
            class="flex-row items-center gap-1.5 h-8 px-3 rounded-lg bg-primary hover:opacity-90 active:opacity-80"
          >
            <Icon name="externalLink" size={13} tone="primary-foreground" />
            <Text class="font-semibold text-[12.5px] text-primary-foreground">
              {t('官方规则库')}
            </Text>
          </View>
        </View>

        {hover() && (
          <View class="p-3 rounded-xl border border-primary/40 bg-primary/10">
            <Text class="text-[12.5px] text-primary font-medium">
              {tr('松开以检查 .json 规则清单或订阅链接', 'Drop to inspect rule manifest or URL')}
            </Text>
          </View>
        )}

        {!!notice() && (
          <View class="flex-row items-center justify-between gap-2 px-3 py-2 rounded-lg bg-muted border border-border">
            <Text
              class={`flex-1 text-[12.5px] ${upgradeHint() ? 'text-warning font-medium' : 'text-foreground'}`}
            >
              {notice()}
            </Text>
            {upgradeHint() && (
              <Choice
                label={t('检查应用更新')}
                selected
                onPress={onCheckAppUpdate}
              />
            )}
          </View>
        )}

        {!props.items.length && (
          <AppleCard title={t('规则订阅')} icon="globe">
            <Text class="text-[13px] text-muted-foreground py-2">
              {tr(
                '暂无已订阅的规则集。你可以恢复官方规则集或通过链接导入社区规则。',
                'No rule subscriptions yet. Restore the official ruleset or subscribe via URL.',
              )}
            </Text>
          </AppleCard>
        )}

        {props.items.map((sub) => {
          const open = isExpanded(sub);
          const hasCompatIssue =
            sub.lastErrorCode === 'UPGRADE_REQUIRED' || sub.incompatibleCount > 0;

          return (
            <AppleCard
              title={sub.name}
              subtitle={sub.description || sub.url || tr('本地导入规则集', 'Local rule file')}
              icon="globe"
              right={
                <View class="flex-row items-center gap-1">
                  <View class="px-2 py-0.5 rounded-full bg-muted">
                    <Text class="text-[11px] font-medium text-muted-foreground">
                      v{sub.version || '—'} · {sub.activeCount}/{sub.totalCount}
                    </Text>
                  </View>
                  {!sub.isLocal && (
                    <IconButton
                      icon="rotateCcw"
                      label={tr('立即同步', 'Sync now')}
                      disabled={busy()}
                      onPress={() => void sync(sub.id, true)}
                    />
                  )}
                  {!sub.isLocal && (
                    <IconButton
                      icon="edit"
                      label={tr('修改订阅地址', 'Edit URL')}
                      onPress={() => {
                        editTarget.set(sub);
                        editDraft.set(sub.url ?? '');
                        editError.set('');
                        editUpgrade.set(false);
                      }}
                    />
                  )}
                  <IconButton
                    icon="trash"
                    danger
                    label={`${t('移除')} ${sub.name}`}
                    onPress={() => deleteTarget.set(sub)}
                  />
                  <AppleSwitch
                    accessibilityLabel={sub.name}
                    checked={sub.enabled}
                    onChange={(v) => void toggleSubscription(sub.id, v)}
                  />
                  <IconButton
                    icon={open ? 'chevronUp' : 'chevronDown'}
                    label={open ? t('收起') : tr('展开规则', 'Expand rules')}
                    onPress={() =>
                      expanded.update((prev) => ({ ...prev, [sub.id]: !open }))
                    }
                  />
                </View>
              }
              bodyClass="gap-2"
            >
              <View class="flex-row items-center gap-2 flex-wrap">
                {!!sub.author && (
                  <Text class="text-[11.5px] text-muted-foreground">
                    {tr('作者', 'By')} {sub.author}
                  </Text>
                )}
                {sub.lastSyncedMs ? (
                  <Text class="text-[11.5px] text-muted-foreground">
                    · {tr('上次同步', 'Last synced')}{' '}
                    {new Date(sub.lastSyncedMs).toLocaleString()}
                  </Text>
                ) : (
                  <Text class="text-[11.5px] text-muted-foreground">
                    · {tr('内置初始缓存', 'Seed cache')}
                  </Text>
                )}
              </View>

              {hasCompatIssue && (
                <View
                  role="button"
                  accessible
                  accessibilityLabel={t('需升级应用')}
                  onPress={() => compatTarget.set(sub)}
                  class="flex-row items-center justify-between gap-2 px-3 py-2 rounded-lg bg-warning/15 border border-warning/30 hover:opacity-90"
                >
                  <View class="flex-row items-center gap-2 flex-1 min-w-0">
                    <Icon name="shieldAlert" size={15} tone="warning" />
                    <Text class="text-[12.5px] font-medium text-warning truncate">
                      {sub.lastErrorCode === 'UPGRADE_REQUIRED'
                        ? tr(
                            '新版本规则需要升级 FlyClip（当前仍在使用旧版可用规则）',
                            'Updated ruleset requires a newer FlyClip version (cached rules remain active)',
                          )
                        : tr(
                            `有 ${sub.incompatibleCount} 条规则需升级 FlyClip 后启用`,
                            `${sub.incompatibleCount} rule(s) require a newer FlyClip version`,
                          )}
                    </Text>
                  </View>
                  <Text class="text-[12px] font-semibold text-warning shrink-0">
                    {tr('查看详情', 'Details')}
                  </Text>
                </View>
              )}

              {!!sub.lastError && sub.lastErrorCode !== 'UPGRADE_REQUIRED' && (
                <Text class="text-[12px] text-destructive">
                  {tr('同步失败：', 'Sync failed: ')}
                  {sub.lastError}
                </Text>
              )}

              {open && (
                <View class="flex-col pt-1">
                  {sub.rules.map((rule) => {
                    const incompatible = rule.status !== 'supported';
                    return (
                      <View class="flex-col">
                        <View class="h-px bg-border" />
                        <View class="flex-row min-h-[40px] items-center gap-2 px-1 py-1">
                          <View class="flex-1 min-w-0 flex-row items-center gap-1.5">
                            <Text class="min-w-0 text-[13px] font-medium text-foreground truncate">
                              {rule.name}
                            </Text>
                            <View class="px-1.5 py-0.5 rounded bg-muted shrink-0">
                              <Text class="text-[10.5px] font-medium text-muted-foreground">
                                {kindLabel(rule.kind)}
                              </Text>
                            </View>
                            {!!modeLabel(rule.mode) && (
                              <View class="px-1.5 py-0.5 rounded bg-primary/12 shrink-0">
                                <Text class="text-[10.5px] font-medium text-primary">
                                  {modeLabel(rule.mode)}
                                </Text>
                              </View>
                            )}
                            {incompatible && (
                              <View
                                role="button"
                                accessible
                                onPress={() => compatTarget.set(sub)}
                                class="px-1.5 py-0.5 rounded bg-warning/15 shrink-0"
                              >
                                <Text class="text-[10.5px] font-semibold text-warning">
                                  {rule.status === 'upgrade_required'
                                    ? t('需升级应用')
                                    : tr('不支持', 'Unsupported')}
                                </Text>
                              </View>
                            )}
                          </View>
                          <RuleHelpPopover rule={rule} />
                          <AppleSwitch
                            accessibilityLabel={rule.name}
                            disabled={!sub.enabled || incompatible}
                            checked={sub.enabled && rule.enabled && !incompatible}
                            onChange={(checked) => void toggleRule(sub.id, rule.id, checked)}
                          />
                        </View>
                      </View>
                    );
                  })}
                </View>
              )}
            </AppleCard>
          );
        })}
      </View>
    );
  }

  function Dialogs() {
    const fieldCls = `flex-1 min-w-0 h-9 rounded-lg border px-3 text-[13px] text-foreground ${inputSurfaceClass()}`;
    return (
      <View>
        {/* 1. Enter URL or flyclip:// link */}
        <Dialog
          open={linkOpen()}
          onOpenChange={(e) => {
            if (!e.open) linkOpen.set(false);
          }}
          class="w-full h-full items-center justify-center pointer-events-none"
          backdropClass="bg-black/30"
        >
          <View class="pointer-events-auto w-[450px] max-w-[92%] p-5 gap-3 rounded-2xl border border-border bg-popover shadow-xl">
            <Text class="font-semibold text-[16px] text-foreground">
              {tr('从链接订阅规则集', 'Subscribe via URL')}
            </Text>
            <Text class="text-[12.5px] text-muted-foreground">
              {tr(
                '输入 https:// 规则清单直链或 flyclip://subscribe-rules 链接。',
                'Enter an https:// rules JSON URL or flyclip://subscribe-rules link.',
              )}
            </Text>
            <View class="flex-row">
              <Input
                accessibilityLabel={tr('订阅链接', 'Subscription URL')}
                class={fieldCls}
                placeholder="https://raw.githubusercontent.com/.../rules.json"
                value={urlDraft()}
                onChange={({ value }) => {
                  urlDraft.set(value);
                  clearFeedback();
                }}
                onSubmit={() => void probeSource('url', urlDraft())}
              />
            </View>
            {!!notice() && (
              <View class="gap-2 p-3 rounded-lg bg-warning/10 border border-warning/30">
                <Text class="text-[12px] text-destructive">{notice()}</Text>
                {upgradeHint() && (
                  <View class="flex-row justify-end">
                    <Choice
                      label={t('检查应用更新')}
                      selected
                      onPress={() => {
                        linkOpen.set(false);
                        onCheckAppUpdate();
                      }}
                    />
                  </View>
                )}
              </View>
            )}
            <View class="flex-row justify-end gap-2">
              <Choice
                label={tr('取消', 'Cancel')}
                selected={false}
                onPress={() => linkOpen.set(false)}
              />
              <Choice
                label={busy() ? tr('正在解析…', 'Checking…') : tr('下一步', 'Inspect')}
                selected
                onPress={() => void probeSource('url', urlDraft())}
              />
            </View>
          </View>
        </Dialog>

        {/* 2. Preview & select rule items before installing */}
        <Dialog
          open={!!preview()}
          onOpenChange={(e) => {
            if (!e.open) finishPreview(false);
          }}
          class="w-full h-full items-center justify-center pointer-events-none"
          backdropClass="bg-black/30"
        >
          <View class="pointer-events-auto w-[490px] max-w-[92%] max-h-[85%] p-5 gap-3 rounded-2xl border border-border bg-popover shadow-xl">
            <View class="flex-row items-center justify-between gap-2">
              <Text class="font-semibold text-[16px] text-foreground truncate flex-1">
                {preview()?.name}
              </Text>
              <Text class="text-[12px] text-muted-foreground shrink-0">
                {preview()?.existing && preview()?.previousVersion
                  ? `v${preview()?.previousVersion} → v${preview()?.version}`
                  : `v${preview()?.version}`}
              </Text>
            </View>
            <Text class="text-[12.5px] text-muted-foreground">
              {preview()?.description || preview()?.url || tr('本地规则文件', 'Local rule file')}
            </Text>
            {(preview()?.incompatibleCount ?? 0) > 0 && (
              <View class="flex-row items-center justify-between gap-2 p-2.5 rounded-lg bg-warning/15 border border-warning/30">
                <Text class="text-[12px] text-warning flex-1">
                  {tr(
                    `有 ${preview()?.incompatibleCount} 条规则需要更新 FlyClip 后才可启用，其余规则可正常安装。`,
                    `${preview()?.incompatibleCount} rule(s) require a newer FlyClip; other rules can be installed normally.`,
                  )}
                </Text>
                <Choice
                  label={t('检查应用更新')}
                  selected={false}
                  onPress={() => {
                    finishPreview(false);
                    onCheckAppUpdate();
                  }}
                />
              </View>
            )}
            <Scroll class="max-h-[260px]">
              <View class="gap-1.5">
                {(preview()?.rules ?? []).map((rule) => {
                  const supported = rule.status === 'supported';
                  const checked = () => supported && selectedIds().has(rule.id);
                  return (
                    <View
                      class={`flex-row items-center gap-2 p-2 rounded-lg border ${
                        supported
                          ? 'border-border hover:bg-muted/60'
                          : 'border-warning/30 bg-warning/10 opacity-75'
                      }`}
                    >
                      <View
                        role="checkbox"
                        accessible
                        accessibilityLabel={rule.name}
                        accessibilityState={{ checked: checked(), disabled: !supported }}
                        onPress={() => {
                          if (!supported) return;
                          selectedIds.update((prev) => {
                            const next = new Set(prev);
                            if (next.has(rule.id)) next.delete(rule.id);
                            else next.add(rule.id);
                            return next;
                          });
                        }}
                        class="flex-1 min-w-0 flex-row items-center gap-2.5 py-0.5 rounded"
                      >
                        <View
                          class={`w-4 h-4 shrink-0 rounded items-center justify-center border ${
                            checked()
                              ? 'bg-primary border-primary'
                              : 'bg-background border-border'
                          }`}
                        >
                          {checked() && <Icon name="check" size={11} tone="primary-foreground" />}
                        </View>
                        <Text class="min-w-0 text-[12.5px] font-medium text-foreground truncate">
                          {rule.name}
                        </Text>
                        <View class="px-1.5 py-0.5 rounded bg-muted shrink-0">
                          <Text class="text-[10px] text-muted-foreground">
                            {kindLabel(rule.kind)}
                          </Text>
                        </View>
                      </View>
                      <RuleHelpPopover rule={rule} />
                    </View>
                  );
                })}
              </View>
            </Scroll>
            <View class="flex-row justify-end gap-2">
              <Choice
                label={tr('取消', 'Cancel')}
                selected={false}
                onPress={() => finishPreview(false)}
              />
              <Choice
                label={
                  preview()?.existing
                    ? tr('确认更新订阅', 'Update subscription')
                    : tr('确认订阅', 'Subscribe')
                }
                selected
                onPress={() => finishPreview(true)}
              />
            </View>
          </View>
        </Dialog>

        {/* 3. Edit remote subscription URL */}
        <Dialog
          open={!!editTarget()}
          onOpenChange={(e) => {
            if (!e.open) editTarget.set(null);
          }}
          class="w-full h-full items-center justify-center pointer-events-none"
          backdropClass="bg-black/30"
        >
          <View class="pointer-events-auto w-[450px] max-w-[92%] p-5 gap-3 rounded-2xl border border-border bg-popover shadow-xl">
            <Text class="font-semibold text-[16px] text-foreground">
              {tr('修改订阅地址', 'Edit subscription URL')}
            </Text>
            <View class="flex-row">
              <Input
                accessibilityLabel={tr('订阅地址', 'Subscription URL')}
                class={fieldCls}
                value={editDraft()}
                onChange={({ value }) => {
                  editDraft.set(value);
                  editError.set('');
                  editUpgrade.set(false);
                }}
                onSubmit={() => void saveEditUrl()}
              />
            </View>
            {!!editError() && (
              <View class="gap-2">
                <Text class="text-[12px] text-destructive">{editError()}</Text>
                {editUpgrade() && (
                  <View class="flex-row justify-end">
                    <Choice
                      label={t('检查应用更新')}
                      selected
                      onPress={() => {
                        editTarget.set(null);
                        onCheckAppUpdate();
                      }}
                    />
                  </View>
                )}
              </View>
            )}
            <View class="flex-row justify-end gap-2">
              <Choice
                label={tr('取消', 'Cancel')}
                selected={false}
                onPress={() => editTarget.set(null)}
              />
              <Choice
                label={busy() ? tr('保存中…', 'Saving…') : tr('保存并同步', 'Save & sync')}
                selected
                onPress={() => void saveEditUrl()}
              />
            </View>
          </View>
        </Dialog>

        {/* 4. Compatibility Upgrade Modal */}
        <Dialog
          open={!!compatTarget()}
          onOpenChange={(e) => {
            if (!e.open) compatTarget.set(null);
          }}
          class="w-full h-full items-center justify-center pointer-events-none"
          backdropClass="bg-black/30"
        >
          <View class="pointer-events-auto w-[460px] max-w-[92%] p-5 gap-3 rounded-2xl border border-border bg-popover shadow-xl">
            <View class="flex-row items-center gap-2.5">
              <Icon name="shieldAlert" size={20} tone="warning" />
              <Text class="font-semibold text-[16px] text-foreground flex-1">
                {tr('需要升级 FlyClip', 'FlyClip update required')}
              </Text>
            </View>
            <Text class="text-[12.5px] text-muted-foreground">
              {compatTarget()?.lastErrorCode === 'UPGRADE_REQUIRED'
                ? compatTarget()?.lastError
                : tr(
                    '此订阅包含使用新版本规则能力的条目。升级 FlyClip 前，其余已兼容规则仍可继续使用。',
                    'This subscription includes rules targeting a newer FlyClip release. Compatible rules continue working normally.',
                  )}
            </Text>
            <Scroll class="max-h-[220px]">
              <View class="gap-1.5">
                {(compatTarget()?.rules ?? [])
                  .filter((r) => r.status !== 'supported')
                  .map((r) => (
                    <View class="p-2.5 rounded-lg bg-warning/10 border border-warning/25 gap-0.5">
                      <Text class="text-[12.5px] font-medium text-foreground">
                        {r.name} ({r.id})
                      </Text>
                      <Text class="text-[11.5px] text-warning">
                        {r.compatReason || tr('需升级应用版本', 'Requires newer FlyClip')}
                      </Text>
                    </View>
                  ))}
              </View>
            </Scroll>
            <View class="flex-row justify-end gap-2">
              <Choice
                label={tr('稍后再说', 'Later')}
                selected={false}
                onPress={() => compatTarget.set(null)}
              />
              <Choice
                label={t('检查应用更新')}
                selected
                onPress={() => {
                  compatTarget.set(null);
                  onCheckAppUpdate();
                }}
              />
            </View>
          </View>
        </Dialog>

        {/* 5. Confirm delete subscription */}
        <Dialog
          open={!!deleteTarget()}
          onOpenChange={(e) => {
            if (!e.open) deleteTarget.set(null);
          }}
          class="w-full h-full items-center justify-center pointer-events-none"
          backdropClass="bg-black/30"
        >
          <View class="pointer-events-auto w-[410px] max-w-[90%] p-5 gap-3 rounded-2xl border border-border bg-popover shadow-xl">
            <Text class="font-semibold text-[16px] text-foreground">
              {tr(`移除订阅 "${deleteTarget()?.name}"？`, `Remove "${deleteTarget()?.name}"?`)}
            </Text>
            <Text class="text-[12.5px] text-muted-foreground">
              {tr(
                '移除后将停用该订阅包含的所有规则，您可以随时重新添加。',
                'All rules in this subscription will stop applying until subscribed again.',
              )}
            </Text>
            <View class="flex-row justify-end gap-2">
              <Choice
                label={tr('取消', 'Cancel')}
                selected={false}
                onPress={() => deleteTarget.set(null)}
              />
              <Choice
                label={t('移除')}
                selected
                onPress={() => void confirmDelete()}
              />
            </View>
          </View>
        </Dialog>
      </View>
    );
  }

  return {
    Section,
    Dialogs,
    sync,
    openLinkPrompt,
    probeSource,
  };
}

export type RuleSubscriptionsController = ReturnType<typeof ruleSubscriptionController>;
