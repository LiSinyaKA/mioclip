import {open, test} from 'nsh/test';

test('Toolbar keeps action indices across dividers and text fallbacks', async () => {
  const app = await open('./tests/ToolbarFixture.tsx', {width:420, height:160});
  for (const [index, title] of ['搜索', '复制', '自定义动作'].entries()) {
    await app.press(`label:${title}`);
    await app.waitFor(`action-${index}`);
  }
});
