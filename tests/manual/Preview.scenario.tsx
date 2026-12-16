import {open,test} from 'nsh/test';
test('Inspect desktop shell',async()=>{
 const app=await open('../../App.tsx',{width:960,height:650,colorScheme:'dark',locale:'zh-CN'});
 await app.waitFor('工具条动作');
 await app.screenshot('.nsh/overview-dark.png');
 await app.setColorScheme('light');
 await app.screenshot('.nsh/overview-light.png');
 await app.press('text:扩展中心');
 await app.waitFor('打开扩展市场');
 await app.screenshot('.nsh/extensions-market.png');
 await app.dragAndHold('id:grip-mioclip.copy',{y:-80});
 await app.screenshot('.nsh/drag-held.png');
 await app.drop();
 await app.drag('id:grip-mioclip.copy',{y:55});
 await app.press('label:说明与设置 搜索');
 await app.waitFor('搜索引擎');
 await app.setColorScheme('dark');
 await app.screenshot('.nsh/extension-options-dark.png');
 await app.setColorScheme('light');
 await app.press('text:规则管理');
 await app.waitFor('excel.exe');
 await app.screenshot('.nsh/rules-rows.png');
 await app.press('text:从运行中的应用选择');
 await app.waitFor('选择运行中的应用');
 await app.screenshot('.nsh/running-apps.png');
 await app.press('label:取消');
 await app.press('text:网址规则');

 const patterns = ['*.example.org', 'example.com/projects/very-long-project-name/reports/quarterly-summary/archive/2026/attachments/*'];
 for (const pattern of patterns) {
   await app.type('label:网址规则',pattern);
   await app.press('text:添加规则');
   await app.waitFor(pattern);
 }
 await app.screenshot('.nsh/rules-sites.png');
 await app.press(`label:移除 ${patterns[0]}`);
 await app.waitFor(patterns[1]);
 await app.press('label:匹配示例');
 await app.waitFor('仅匹配主域名');
 await app.screenshot('.nsh/rule-help.png');
 await app.press('label:匹配示例');
 await app.press('text:常规设置');
 await app.waitFor('窗口材质');
 await app.screenshot('.nsh/general-light.png');
});
