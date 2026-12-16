import { mount, signal, Text, View } from 'nsh';
import { Rules } from '../src/ui/Rules';
import {
  ruleSubscriptionController,
  type RuleSubscriptionView,
} from '../src/ui/RuleSubscriptions';

function RulesFixture() {
  const status = signal('idle');
  const apps = signal<{ pattern: string; mode: string }[]>([]);
  const sites = signal<string[]>([]);
  const subscriptions = signal<RuleSubscriptionView[]>([
    {
      id: 'flyclip-official',
      name: 'FlyClip 官方规则集',
      description: '官方规则集',
      author: 'FlyClip Team',
      homepage: 'https://github.com/flyclip-app/flyclip-rules',
      version: '1.0.0',
      url: 'https://raw.githubusercontent.com/flyclip-app/flyclip-rules/main/rules/official.json',
      isLocal: false,
      enabled: true,
      lastSyncedMs: null,
      lastError: null,
      lastErrorCode: null,
      activeCount: 3,
      totalCount: 3,
      incompatibleCount: 0,
      rules: [
        {
          id: 'remote-control-apps',
          name: '远程控制软件静默',
          description: '在使用 UU 远程控制等远控客户端时保持完全静默，避免划词工具条误触发。',
          kind: 'app',
          mode: 'disabled',
          enabled: true,
          status: 'supported',
          compatReason: null,
          requiredVersion: null,
          summary: 'gameviewer.exe · gameviewerserver.exe',
        },
        {
          id: 'office-docs-slides',
          name: 'Microsoft Word / PowerPoint 深度适配',
          description: '针对 Word 与 PowerPoint 启用纯 UIA 读取，结合文档编辑状态与选区锚点优化工具条位置。',
          kind: 'adapter',
          mode: 'pure_uia',
          enabled: true,
          status: 'supported',
          compatReason: null,
          requiredVersion: null,
          summary: 'winword.exe · powerpnt.exe',
        },
        {
          id: 'herdr-terminal',
          name: 'Herdr 终端与 Agent 输入区适配',
          description: '适配 Herdr 终端与编码输入区',
          kind: 'adapter',
          mode: null,
          enabled: true,
          status: 'supported',
          compatReason: null,
          requiredVersion: null,
          summary: 'herdr-app.exe',
        },
      ],
    },
    {
      id: 'community-pack',
      name: 'Community Pack',
      description: 'Includes future v2 primitive',
      author: 'Community',
      homepage: null,
      version: '2.0.0',
      url: 'https://example.com/rules.json',
      isLocal: false,
      enabled: true,
      lastSyncedMs: null,
      lastError: null,
      lastErrorCode: null,
      activeCount: 0,
      totalCount: 1,
      incompatibleCount: 1,
      rules: [
        {
          id: 'future-rule',
          name: '未来脚本规则',
          description: 'Uses future rule API',
          kind: 'unknown',
          mode: null,
          enabled: false,
          status: 'upgrade_required',
          compatReason: 'Requires rule API v2',
          requiredVersion: '0.2.0',
          summary: '',
        },
      ],
    },
  ]);

  const ruleSubs = ruleSubscriptionController(
    () => status.set('refreshed'),
    () => status.set('check-update-triggered'),
    async () => {},
  );
  const RuleSubDialogs = ruleSubs.Dialogs;

  return (
    <View class="flex-1 p-4 bg-background gap-2">
      <Rules
        apps={apps()}
        sites={sites()}
        subscriptions={subscriptions()}
        ruleSubs={ruleSubs}
        change={(key, value, enabled) => {
          if (key === 'site') {
            sites.update((prev) =>
              enabled ? [...prev.filter((s) => s !== value), value] : prev.filter((s) => s !== value),
            );
          } else if (key === 'app') {
            apps.update((prev) =>
              enabled ? [...prev, { pattern: value, mode: 'disabled' }] : prev.filter((r) => r.pattern !== value),
            );
          }
          return true;
        }}
      />
      <Text>{status()}</Text>
      <RuleSubDialogs />
    </View>
  );
}

mount(RulesFixture);
