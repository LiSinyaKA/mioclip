import {expect, open, test} from 'nsh/test';
import {BAR_HEIGHT, barWidth} from '../src/ui/ActionButton';

test('Toolbar keeps action indices across dividers and text fallbacks', async () => {
  const app = await open('./ToolbarFixture.tsx', {width:420, height:160});
  for (const [index, title] of ['搜索', '复制', '自定义动作'].entries()) {
    await app.press(`label:${title}`);
    await app.waitFor(`action-${index}`);
  }
});

test('Rules view switches segments and opens compatibility upgrade prompt', async () => {
  const app = await open('./RulesFixture.tsx', {
    width: 880,
    height: 620,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.runningApps': '["notepad.exe"]',
        'Toolbar.confirmSubscription': '',
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.mutateSubscription': () => '',
      },
    },
  });

  expect(app.shows('text:MioClip 官方规则集')).toBe(true);
  expect(app.shows('text:Herdr 终端与 Agent 输入区适配')).toBe(false);
  await app.press('label:展开规则 >> nth=0');
  await app.waitFor('text:Herdr 终端与 Agent 输入区适配');
  expect(app.shows('text:远程控制软件静默')).toBe(true);
  expect(app.shows('text:Microsoft Word / PowerPoint 深度适配')).toBe(true);
  expect(app.shows('text:无感取词')).toBe(true);
  expect(app.shows('text:适配 Herdr 终端与编码输入区')).toBe(false);
  expect(app.shows('text:herdr-app.exe')).toBe(false);

  await app.press('label:规则说明: Herdr 终端与 Agent 输入区适配');
  await app.waitFor('text:适配 Herdr 终端与编码输入区');
  expect(app.shows('text:匹配目标')).toBe(true);
  expect(app.shows('text:herdr-app.exe')).toBe(true);

  await app.keyboard.press('escape');
  expect(app.shows('text:适配 Herdr 终端与编码输入区')).toBe(false);

  await app.press('label:展开规则');
  await app.waitFor('text:未来脚本规则');
  expect(app.shows('text:Requires rule API v2')).toBe(false);
  await app.press('label:规则说明: 未来脚本规则');
  await app.waitFor('text:Requires rule API v2');
  await app.keyboard.press('escape');
  expect(app.shows('text:Requires rule API v2')).toBe(false);

  await app.press('text:查看详情');
  await app.waitFor('text:需要升级 MioClip');
  expect(app.shows('text:未来脚本规则 (future-rule)')).toBe(true);

  await app.press('text:检查应用更新');
  await app.waitFor('text:check-update-triggered');

  await app.press('label:应用规则');
  await app.waitFor('text:从运行中的应用选择');

  await app.press('label:网址规则');
  await app.waitFor('label:匹配示例');
});

test('Overview shows compact today stats without duplicate status pill, and Statistics tab supports 4 ranges', async () => {
  const snapshot = {
    language: 1,
    appearance: 0,
    material: 'window',
    accent: 'blue',
    updatePriority: 'mirror',
    auto: true,
    hold: true,
    fallback: true,
    delay: 500,
    offset: 0,
    hotkey: 'Ctrl+Alt+Q',
    shortcutEnabled: false,
    apps: [],
    sites: [],
    subscriptions: [],
    activeRuleCount: 0,
    extensions: [
      { id: 'mioclip.search', name: '搜索', separator: false, enabled: true, builtin: true, online: false, error: null, fields: [] },
      { id: 'mioclip.copy', name: '复制', separator: false, enabled: true, builtin: true, online: false, error: null, fields: [] },
      { id: 'custom.ext', name: '自定义动作', separator: false, enabled: true, builtin: false, online: false, error: null, fields: [] },
    ],
    preview: [
      { title: '搜索', icon: 'search', separator: false },
      { title: '复制', icon: 'copy', separator: true },
      { title: '自定义动作', icon: null, separator: false },
    ],
    todayStats: {
      popups: 12,
      runs: 7,
      extensions: {
        'mioclip.search': 2,
        'mioclip.copy': 5,
      },
    },
  };

  const usageReport = {
    range: 'today',
    daysSpan: 7,
    activeDays: 3,
    storedDays: 5,
    popups: 24,
    runs: 15,
    triggers: { sel: 18, hold: 4, key: 2 },
    buckets: [
      { label: '09:00', tooltip: '09:00 – 09:59', popups: 6, runs: 4 },
      { label: '10:00', tooltip: '10:00 – 10:59', popups: 18, runs: 11 },
    ],
    extensions: {
      'mioclip.copy': 10,
      'mioclip.search': 5,
    },
  };

  const app = await open('../App.tsx', {
    width: 960,
    height: 650,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.snapshot': JSON.stringify(snapshot),
        'Toolbar.usageStats': JSON.stringify(usageReport),
        'Toolbar.change': '',
        'Toolbar.poll': '',
        'Toolbar.waitEvent': () => new Promise(() => {}),
        'Toolbar.trimMemory': () => {},
        'Toolbar.dismiss': () => {},
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.takeLaunchArgs': '[]',
      },
    },
  });

  await app.waitFor('id:toolbar-preview');
  expect(app.layout('id:toolbar-preview')).toMatchObject({
    width: barWidth(snapshot.preview),
    height: BAR_HEIGHT,
  });
  expect(app.shows('id:toolbar-preview >> label:搜索')).toBe(true);
  expect(app.shows('id:toolbar-preview >> label:复制')).toBe(true);
  expect(app.shows('id:toolbar-preview >> label:自定义动作')).toBe(true);

  await app.press('id:toolbar-preview >> label:搜索');
  await app.waitFor('text:已搜索');
  await app.waitFor('id:toolbar-preview >> label:复制');
  await app.press('id:toolbar-preview >> label:复制');
  await app.waitFor('text:已复制');
  expect(app.shows('text:划词与长按')).toBe(false);
  expect(app.shows('text:监听中')).toBe(false);
  expect(app.shows('text:正在监听划词')).toBe(true);

  expect(app.shows('id:sidebar-triggers >> text:划词弹出')).toBe(true);
  expect(app.shows('id:sidebar-triggers >> text:长按粘贴')).toBe(true);

  expect(app.shows('text:今日统计')).toBe(true);
  expect(app.shows('id:today-popups >> text:12')).toBe(true);
  expect(app.shows('id:today-runs >> text:7')).toBe(true);
  expect(app.shows('id:today-top >> text:复制')).toBe(true);
  const copyLayout = app.layout('id:today-extensions >> text:5 次');
  const searchLayout = app.layout('id:today-extensions >> text:2 次');
  expect(copyLayout).not.toBeNull();
  expect(searchLayout).not.toBeNull();
  expect(copyLayout!.y).toBeLessThan(searchLayout!.y);

  await app.press('text:详细统计');
  await app.waitFor('id:stats-chart');
  expect(app.shows('id:stats-popups >> text:24')).toBe(true);
  expect(app.shows('id:stats-runs >> text:15')).toBe(true);
  expect(app.shows('id:stats-rate >> text:63%')).toBe(true);
  expect(app.shows('id:stats-top >> text:复制')).toBe(true);
  expect(app.shows('id:stats-extensions >> text:10 次')).toBe(true);

  await app.press('text:近 7 天');
  await app.waitFor('text:最近 7 天每日弹出与调用趋势');
  await app.press('text:近 30 天');
  await app.waitFor('text:最近 30 天每日弹出与调用趋势');
  await app.press('text:近 6 个月');
  await app.waitFor('text:最近 6 个月按周汇总（共 26 周）');
  await app.press('text:今天');
  await app.waitFor('text:今日 24 小时弹出与调用分布');

  await app.press('text:调用');
  expect(app.shows('id:stats-chart')).toBe(true);
  expect(app.shows('text:清空统计')).toBe(false);
  expect(app.shows('label:重置统计')).toBe(false);

  await app.press('label:常规设置');
  await app.waitFor('text:系统与快捷键');
  expect(app.shows('text:静默启动')).toBe(true);
  expect(app.enabled('label:静默启动')).toBe(true);
  await app.press('label:静默启动');

  await app.press('label:扩展中心');
  await app.waitFor('text:添加分隔线');
  expect(app.shows('id:sidebar-triggers >> text:划词弹出')).toBe(true);
});

test('Startup HUD pill renders ready state and opens main window on press', async () => {
  const app = await open('./StartupHudFixture.tsx', { width: 360, height: 140, locale: 'zh-CN' });
  await app.waitFor('text:已在后台就绪');
  expect(app.shows('text:选中文本即刻弹出工具条')).toBe(true);
  await app.press('label:MioClip — 已在后台就绪');
  await app.waitFor('text:hud-opened');
});

test('SelectionBarOverlay animates entrance, confirms click feedback, and runs exit cleanly', async () => {
  const app = await open('./SelectionBarOverlayFixture.tsx', { width: 420, height: 140, locale: 'zh-CN' });
  await app.waitFor('label:复制');
  await app.press('label:复制');
  await app.waitFor('text:已复制');
  await app.waitFor('text:overlay-action-1');
  await app.waitFor('text:overlay-exited');
});
