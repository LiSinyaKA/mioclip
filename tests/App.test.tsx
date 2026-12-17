import {expect, open, test} from 'nsh/test';
import {BAR_HEIGHT, barWidth, customTextCaption} from '../src/ui/ActionButton';
import {resolveIconName} from '../src/ui/Icon';
import {MAX_INLINE_SVG_BYTES, parseInlineSvg} from '../src/ui/SvgIcon';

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
        'Toolbar.prepareUpdateAll': () => JSON.stringify({
          ticket: 'batch-test',
          checked: 1,
          upToDate: 0,
          updates: [
            {
              id: 'com.mioclip.extension.stranslate',
              name: 'STranslate 翻译',
              previous: '1.0.0',
              version: '1.1.0',
              source: 'https://example.com/STranslate.mioclipextz',
            },
          ],
          failed: [],
        }),
        'Toolbar.finishUpdateAll': () => JSON.stringify({ updated: 1, failed: [] }),
        'Toolbar.uninstallExtension': () => {},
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
  expect(app.shows('text:点击反馈')).toBe(true);
  expect(app.shows('label:点击反馈')).toBe(true);
  expect(app.shows('text:静默启动')).toBe(true);
  expect(app.enabled('label:静默启动')).toBe(true);
  await app.press('label:静默启动');

  await app.press('label:扩展中心');
  await app.waitFor('label:添加分隔线');
  expect(app.shows('label:安装扩展')).toBe(true);
  expect(app.shows('label:打开扩展目录')).toBe(true);
  expect(app.shows('label:重新加载本地扩展')).toBe(true);
  expect(app.shows('label:更新所有云端扩展')).toBe(true);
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

test('Overview preview skips confirmation pill when clickFeedback is 0 (Off)', async () => {
  const snapshot = {
    language: 1,
    appearance: 0,
    clickFeedback: 0,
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
      { id: 'mioclip.copy', name: '复制', separator: false, enabled: true, builtin: true, online: false, error: null, fields: [] },
    ],
    preview: [
      { title: '复制', icon: 'copy', separator: false },
    ],
    todayStats: { popups: 0, runs: 0, extensions: {} },
  };

  const app = await open('../App.tsx', {
    width: 910,
    height: 620,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.snapshot': JSON.stringify(snapshot),
        'Toolbar.usageStats': '{"range":"today","daysSpan":7,"activeDays":0,"storedDays":0,"popups":0,"runs":0,"triggers":{"sel":0,"hold":0,"key":0},"buckets":[],"extensions":{}}',
        'Toolbar.change': '',
        'Toolbar.poll': '',
        'Toolbar.waitEvent': () => new Promise(() => {}),
        'Toolbar.trimMemory': () => {},
        'Toolbar.dismiss': () => {},
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.takeLaunchArgs': '[]',
        'Toolbar.prepareUpdateAll': () => JSON.stringify({
          ticket: 'batch-test',
          checked: 1,
          upToDate: 0,
          updates: [
            {
              id: 'com.mioclip.extension.stranslate',
              name: 'STranslate 翻译',
              previous: '1.0.0',
              version: '1.1.0',
              source: 'https://example.com/STranslate.mioclipextz',
            },
          ],
          failed: [],
        }),
        'Toolbar.finishUpdateAll': () => JSON.stringify({ updated: 1, failed: [] }),
        'Toolbar.uninstallExtension': () => {},
      },
    },
  });

  await app.waitFor('id:toolbar-preview');
  await app.press('id:toolbar-preview >> label:复制');
  expect(app.shows('text:已复制')).toBe(false);
});

test('parseInlineSvg enforces 8KB cap and resolveIconName maps iconify aliases offline', () => {
  const manggoSvg =
    '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="1.22" y="5.44" width="3.38" height="13.31" rx="1.69"/><rect x="5.91" y="5.44" width="3.38" height="8.44" rx="1.69"/><circle cx="12" cy="17.06" r="1.73"/><rect x="14.71" y="5.44" width="3.38" height="8.44" rx="1.69"/><rect x="19.4" y="5.44" width="3.38" height="13.31" rx="1.69"/></svg>';
  const parsedManggo = parseInlineSvg(manggoSvg);
  expect(parsedManggo).not.toBeNull();
  expect(parsedManggo!.primitives.length).toBe(5);

  const stranslateSvg =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M9 2.25V5.25M1.5 5.25H16.5M13.5 5.25Q12.8 13.5 3.75 18M5.25 9Q6.5 13 14.25 17.5M12 21.75L17.25 11.25L22.5 21.75M12.75 20.25H17.25"/></svg>';
  const parsedSTranslate = parseInlineSvg(stranslateSvg);
  expect(parsedSTranslate).not.toBeNull();
  expect(parsedSTranslate!.primitives.length).toBe(1);

  const oversizedSvg = `<svg viewBox="0 0 24 24"><path d="${'M0 0 '.repeat(Math.ceil(MAX_INLINE_SVG_BYTES / 5))}"/></svg>`;
  expect(parseInlineSvg(oversizedSvg)).toBeNull();

  expect(resolveIconName('iconify:simple-icons:github')).toBe('github');
  expect(resolveIconName('iconify:tabler:map-pin')).toBe('mapPin');
  expect(resolveIconName('iconify:simple-icons:deepl')).toBe('translate');
  expect(resolveIconName('atom')).toBe('atom');
  expect(resolveIconName('dna')).toBe('dna');
  expect(resolveIconName('graduation-cap')).toBe('graduationCap');
  expect(resolveIconName('shuffle')).toBe('shuffle');
  expect(resolveIconName('arrow-up-down')).toBe('arrowUpDown');
  expect(resolveIconName('unlink')).toBe('unlink');
  expect(resolveIconName('sigma')).toBe('sigma');
  expect(resolveIconName('percent')).toBe('percent');
  expect(resolveIconName('eraser')).toBe('eraser');
  expect(resolveIconName('award')).toBe('award');
  expect(resolveIconName('leaf')).toBe('leaf');
  expect(resolveIconName('newspaper')).toBe('newspaper');

  const xSvg =
    '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"/></svg>';
  expect(parseInlineSvg(xSvg)?.primitives.length).toBe(1);

  expect(customTextCaption('text:译')).toBe('译');
  expect(customTextCaption('text:.*')).toBe('.*');
  expect(customTextCaption('text')).toBeNull();
});

test('Inline SVG extension icons render in Overview and ExtensionList opens custom icon picker', async () => {
  const manggoSvg =
    '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="1.22" y="5.44" width="3.38" height="13.31" rx="1.69"/><rect x="5.91" y="5.44" width="3.38" height="8.44" rx="1.69"/><circle cx="12" cy="17.06" r="1.73"/><rect x="14.71" y="5.44" width="3.38" height="8.44" rx="1.69"/><rect x="19.4" y="5.44" width="3.38" height="13.31" rx="1.69"/></svg>';
  const stranslateSvg =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M9 2.25V5.25M1.5 5.25H16.5M13.5 5.25Q12.8 13.5 3.75 18M5.25 9Q6.5 13 14.25 17.5M12 21.75L17.25 11.25L22.5 21.75M12.75 20.25H17.25"/></svg>';
  const snapshot = {
    language: 1,
    appearance: 0,
    clickFeedback: 1,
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
      {
        id: 'mioclip.copy',
        name: '复制',
        separator: false,
        enabled: true,
        builtin: true,
        online: false,
        error: null,
        fields: [],
      },
      {
        id: 'com.mioclip.extension.manggo',
        name: 'Manggo 翻译',
        separator: false,
        enabled: true,
        builtin: false,
        online: false,
        version: '1.0.0',
        error: null,
        icon: manggoSvg,
        customIcon: null,
        defaultIcon: manggoSvg,
        fields: [],
      },
      {
        id: 'com.mioclip.extension.stranslate',
        name: 'STranslate 翻译',
        separator: false,
        enabled: true,
        builtin: false,
        online: true,
        version: '1.0.0',
        error: null,
        icon: stranslateSvg,
        customIcon: null,
        defaultIcon: stranslateSvg,
        fields: [],
      },
    ],
    preview: [
      { title: 'Manggo 翻译', icon: manggoSvg, separator: false },
      { title: 'STranslate 翻译', icon: stranslateSvg, separator: false },
    ],
    todayStats: { popups: 0, runs: 0, extensions: {} },
  };

  const app = await open('../App.tsx', {
    width: 910,
    height: 620,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.snapshot': JSON.stringify(snapshot),
        'Toolbar.usageStats': '{"range":"today","daysSpan":7,"activeDays":0,"storedDays":0,"popups":0,"runs":0,"triggers":{"sel":0,"hold":0,"key":0},"buckets":[],"extensions":{}}',
        'Toolbar.change': '',
        'Toolbar.poll': '',
        'Toolbar.waitEvent': () => new Promise(() => {}),
        'Toolbar.trimMemory': () => {},
        'Toolbar.dismiss': () => {},
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.takeLaunchArgs': '[]',
        'Toolbar.prepareUpdateAll': () => JSON.stringify({
          ticket: 'batch-test',
          checked: 1,
          upToDate: 0,
          updates: [
            {
              id: 'com.mioclip.extension.stranslate',
              name: 'STranslate 翻译',
              previous: '1.0.0',
              version: '1.1.0',
              source: 'https://example.com/STranslate.mioclipextz',
            },
          ],
          failed: [],
        }),
        'Toolbar.finishUpdateAll': () => JSON.stringify({ updated: 1, failed: [] }),
        'Toolbar.uninstallExtension': () => {},
      },
    },
  });

  await app.waitFor('id:toolbar-preview');
  expect(app.shows('id:toolbar-preview >> label:Manggo 翻译')).toBe(true);
  expect(app.shows('id:toolbar-preview >> label:STranslate 翻译')).toBe(true);

  await app.press('label:扩展中心');
  await app.waitFor('text:Manggo 翻译');
  expect(app.shows('label:内置扩展')).toBe(true);
  expect(app.shows('label:云端扩展')).toBe(true);
  expect(app.shows('label:本地扩展')).toBe(true);
  expect(app.shows('label:检查更新 STranslate 翻译')).toBe(true);
  expect(app.shows('label:检查更新 Manggo 翻译')).toBe(false);
  await app.press('label:说明与设置 Manggo 翻译');
  await app.waitFor('text:com.mioclip.extension.manggo');
  expect(app.shows('text:自定义图标')).toBe(false);
  await app.press('label:更换图标 Manggo 翻译');
  await app.waitFor('text:图标库');
  expect(app.shows('text:保存')).toBe(true);
  expect(app.shows('text:取消')).toBe(true);
  await app.press('text:图标库');
  await app.waitFor('label:picker-icon-sparkles');
  await app.press('text:文字');
  await app.waitFor('label:自定义显示文字');
  await app.press('text:取消');

  expect(app.shows('label:删除扩展 复制')).toBe(false);
  expect(app.shows('label:删除扩展 Manggo 翻译')).toBe(true);
  await app.press('label:删除扩展 Manggo 翻译');
  await app.waitFor('text:删除「Manggo 翻译」？');
  expect(app.shows('label:确认删除')).toBe(true);
  await app.press('text:取消');

  await app.press('label:更新所有云端扩展');
  await app.waitFor('text:发现 1 个云端扩展更新');
  expect(app.shows('text:v1.0.0 → v1.1.0')).toBe(true);
  await app.press('text:取消');
});

test('IconPickerDialog keeps SVG mode and draft across edits and submission', async () => {
  const editedSvg = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8"/></svg>';
  const expectedSizeText = `${(new TextEncoder().encode(editedSvg).length / 1024).toFixed(1)} / 8.0 KB`;
  const snapshot = {
    language: 1,
    appearance: 0,
    clickFeedback: 1,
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
      {
        id: 'mioclip.copy',
        name: '复制',
        separator: false,
        enabled: true,
        builtin: true,
        online: false,
        error: null,
        icon: 'copy',
        customIcon: null,
        defaultIcon: 'copy',
        fields: [],
      },
    ],
    preview: [{ title: '复制', icon: 'copy', separator: false }],
    todayStats: { popups: 0, runs: 0, extensions: {} },
  };

  const app = await open('../App.tsx', {
    width: 910,
    height: 620,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.snapshot': JSON.stringify(snapshot),
        'Toolbar.usageStats': '{"range":"today","daysSpan":7,"activeDays":0,"storedDays":0,"popups":0,"runs":0,"triggers":{"sel":0,"hold":0,"key":0},"buckets":[],"extensions":{}}',
        'Toolbar.change': '',
        'Toolbar.poll': '',
        'Toolbar.waitEvent': () => new Promise<string>(() => {}),
        'Toolbar.trimMemory': () => {},
        'Toolbar.dismiss': () => {},
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.takeLaunchArgs': '[]',
        'Toolbar.uninstallExtension': () => {},
      },
    },
  });

  await app.waitFor('id:toolbar-preview');
  await app.press('label:扩展中心');
  await app.waitFor('label:更换图标 复制');
  await app.press('label:更换图标 复制');
  await app.waitFor('text:图标库');
  expect(app.shows('text:恢复默认')).toBe(true);
  expect(app.enabled('text:恢复默认')).toBe(false);
  expect(app.enabled('text:保存')).toBe(true);

  await app.press('text:SVG');
  await app.waitFor('label:SVG');
  expect(app.shows('text:恢复默认')).toBe(true);
  expect(app.enabled('text:恢复默认')).toBe(true);
  expect(app.enabled('text:保存')).toBe(false);
  await app.type('label:SVG', editedSvg.slice(0, 20));
  await app.waitFor('text:SVG 格式无效或超过 8 KB');
  expect(app.enabled('text:恢复默认')).toBe(true);
  expect(app.enabled('text:保存')).toBe(false);
  await app.type('label:SVG', editedSvg.slice(20));
  await app.waitFor(`text:${expectedSizeText}`);
  expect(app.shows('text:SVG 格式无效或超过 8 KB')).toBe(false);
  expect(app.enabled('text:保存')).toBe(true);
  expect(app.value('label:SVG')).toBe(editedSvg);

  await app.press('text:保存');
  await app.waitFor('label:SVG', { state: 'gone' });
});

test('Extension Center groups enabled and disabled extensions cleanly and handles search', async () => {
  const snapshot = {
    language: 1,
    appearance: 0,
    clickFeedback: 1,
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
      { id: 'mioclip.copy', name: '复制', separator: false, enabled: true, builtin: true, online: false, error: null, fields: [] },
      { id: 'mioclip.sep-1', name: 'Separator', separator: true, enabled: true, builtin: false, online: false, error: null, fields: [] },
      { id: 'mioclip.upper', name: '大写', separator: false, enabled: false, builtin: true, online: false, error: null, fields: [] },
      { id: 'mioclip.search', name: '搜索', separator: false, enabled: true, builtin: true, online: false, error: null, fields: [] },
    ],
    preview: [
      { title: '复制', icon: 'copy', separator: false },
      { title: '搜索', icon: 'search', separator: true },
    ],
    todayStats: { popups: 0, runs: 0, extensions: {} },
  };

  const app = await open('../App.tsx', {
    width: 910,
    height: 620,
    locale: 'zh-CN',
    modules: {
      'mioclip-native': {
        'Toolbar.snapshot': JSON.stringify(snapshot),
        'Toolbar.usageStats': '{"range":"today","daysSpan":7,"activeDays":0,"storedDays":0,"popups":0,"runs":0,"triggers":{"sel":0,"hold":0,"key":0},"buckets":[],"extensions":{}}',
        'Toolbar.change': '',
        'Toolbar.poll': '',
        'Toolbar.waitEvent': () => new Promise<string>(() => {}),
        'Toolbar.trimMemory': () => {},
        'Toolbar.dismiss': () => {},
        'Toolbar.syncSubscriptions': () => '{"changed":false}',
        'Toolbar.takeLaunchArgs': '[]',
        'Toolbar.uninstallExtension': () => {},
      },
    },
  });

  await app.press('label:扩展中心');
  await app.waitFor('id:extensions-enabled');

  expect(app.shows('text:已启用 · 2')).toBe(true);
  expect(app.shows('text:未启用 · 1')).toBe(true);
  expect(app.shows('text:拖动调整工具条顺序')).toBe(true);

  expect(app.shows('id:extensions-enabled >> text:复制')).toBe(true);
  expect(app.shows('id:extensions-enabled >> id:grip-mioclip.copy')).toBe(true);
  expect(app.shows('id:extensions-enabled >> text:分隔线')).toBe(true);
  expect(app.shows('id:extensions-enabled >> text:搜索')).toBe(true);
  expect(app.shows('id:extensions-enabled >> text:大写')).toBe(false);

  expect(app.shows('id:extensions-disabled >> text:大写')).toBe(true);
  expect(app.shows('id:extensions-disabled >> id:grip-mioclip.upper')).toBe(false);

  await app.type('text:搜索名称或扩展 ID', '大写');
  await app.waitFor('id:extensions-enabled', { state: 'gone' });
  expect(app.shows('text:未启用 · 1')).toBe(true);
  expect(app.shows('id:extensions-disabled >> text:大写')).toBe(true);

  await app.clear('text:大写');
  await app.type('text:搜索名称或扩展 ID', '__nomatch__');
  await app.waitFor('text:没有匹配的扩展');
  expect(app.shows('id:extensions-enabled')).toBe(false);
  expect(app.shows('id:extensions-disabled')).toBe(false);
});
