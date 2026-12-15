import { mount, signal, Text, View } from 'nsh';
import { ActionButton } from '../src/ui/ActionButton';

function Fixture() {
  const index = signal(-1);
  const actions = [
    { title: '搜索', icon: 'search', separator: false },
    { title: '复制', icon: 'copy', separator: true },
    { title: '自定义动作', icon: null, separator: false },
  ];
  return <View class="flex-1"><View class="flex-row">
    {actions.map((action,i) => <ActionButton action={action} onPress={() => index.set(i)}/>)}
  </View><Text>{`action-${index()}`}</Text></View>;
}
mount(Fixture);
