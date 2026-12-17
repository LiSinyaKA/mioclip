import { Text } from 'nsh';
import { Tooltip } from 'nsh/base';

// Selection tools float over other apps, so the text needs its own opaque surface.
export function ButtonTooltip(props: { label: string }) {
  return (
    <Tooltip placement="bottom" delay={260} offset={6}
      class="max-w-[320px] min-h-[26px] justify-center rounded-[7px] px-[9px] py-1 bg-[#1A1A1C] border border-white/[0.16] shadow-[0_3px_10px_rgba(0,0,0,0.22)]">
      <Text class="text-[12px] font-medium text-[#F0F0F2]">{props.label}</Text>
    </Tooltip>
  );
}
