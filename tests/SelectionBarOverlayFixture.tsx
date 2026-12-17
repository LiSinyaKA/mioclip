import { mount, signal, Text, View } from 'nsh';
import { confirmLabelFor, createSelectionBarController, SelectionBarOverlay, type ActionBarPayload } from '../src/ui/ActionButton';

function SelectionBarOverlayFixture() {
  const index = signal(-1);
  const exited = signal(false);
  const controller = createSelectionBarController();
  const payload = signal<ActionBarPayload>({
    x: 210,
    y: 50,
    rev: 1,
    place: 'above',
    labels: [
      { title: '搜索', icon: 'search', separator: false },
      { title: '复制', icon: 'copy', separator: true },
      { title: '自定义动作', icon: null, separator: false },
    ],
  });

  return (
    <View class="flex-1 bg-background">
      <View class="h-[80px]">
        <SelectionBarOverlay
          actions={payload}
          controller={controller}
          onAction={i => {
            index.set(i);
            controller.playExit({
              delayMs: 120,
              variant: 'confirm',
              place: 'above',
              confirmText: confirmLabelFor(payload().labels[i]),
              onDone: () => exited.set(true),
            });
          }}
        />
      </View>
      <Text>{`overlay-action-${index()}`}</Text>
      <Text>{exited() ? 'overlay-exited' : 'overlay-active'}</Text>
    </View>
  );
}

mount(SelectionBarOverlayFixture);
