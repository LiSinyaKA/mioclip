import { mount, signal, Text, View } from 'nsh';
import { StartupHudSurface } from '../src/ui/StartupHud';

function StartupHudFixture() {
  const opened = signal(false);
  return (
    <View class="flex-1 p-4 gap-2 bg-background">
      <View class="w-[352px]">
        <StartupHudSurface
          subtitle="选中文本即刻弹出工具条"
          onPress={() => opened.set(true)}
        />
      </View>
      <Text>{opened() ? 'hud-opened' : 'hud-idle'}</Text>
    </View>
  );
}

mount(StartupHudFixture);
