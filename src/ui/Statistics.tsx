import { signal, Text, View } from 'nsh';
import { Bar, Grid, Plot, PlotAxis } from 'nsh/base/plot';
import { Toolbar } from 'mioclip-native';
import { AppleSegmented } from './controls';
import { ExtensionGlyph, type Extension } from './ExtensionList';
import { english, t } from './i18n';
import { AppleCard } from './Surface';

export type StatsRange = 'today' | '7d' | '30d' | '6m';

type Bucket = {
  label: string;
  tooltip: string;
  popups: number;
  runs: number;
};

export type UsageReport = {
  range: StatsRange;
  daysSpan: number;
  activeDays: number;
  storedDays: number;
  popups: number;
  runs: number;
  triggers: { sel: number; hold: number; key: number };
  buckets: Bucket[];
  extensions: Record<string, number>;
};

const EMPTY_REPORT = (range: StatsRange): UsageReport => ({
  range,
  daysSpan: range === 'today' ? 1 : range === '7d' ? 7 : range === '30d' ? 30 : 182,
  activeDays: 0,
  storedDays: 0,
  popups: 0,
  runs: 0,
  triggers: { sel: 0, hold: 0, key: 0 },
  buckets: [],
  extensions: {},
});

export function Statistics(props: {
  extensions: Extension[];
  revision: number;
  loadReport?: (range: StatsRange) => UsageReport;
}) {
  const range = signal<StatsRange>('today');
  const metric = signal<'popups' | 'runs'>('popups');
  const hovered = signal<number | null>(null);

  const report = (): UsageReport => {
    void props.revision;
    const currentRange = range();
    if (props.loadReport) {
      return props.loadReport(currentRange);
    }
    try {
      const raw = Toolbar.usageStats(currentRange);
      if (typeof raw === 'string' && raw) {
        return JSON.parse(raw) as UsageReport;
      }
    } catch {}
    return EMPTY_REPORT(currentRange);
  };

  const buckets = () => report().buckets ?? [];
  const rawMax = () => {
    const key = metric();
    return Math.max(0, ...buckets().map(b => (key === 'popups' ? b.popups : b.runs)));
  };
  const niceMax = () => {
    const m = rawMax();
    if (m <= 4) return 4;
    const step = m <= 20 ? 2 : m <= 100 ? 10 : Math.pow(10, Math.floor(Math.log10(m))) / 2;
    return Math.ceil(m / step) * step;
  };
  const xTickIndices = () => {
    const len = buckets().length;
    if (!len) return [];
    if (range() === 'today' && len === 24) return [0, 6, 12, 18, 23];
    if (range() === '7d' && len <= 7) return Array.from({ length: len }, (_, i) => i);
    if (len === 30) return [0, 7, 14, 21, 29];
    if (len === 26) return [0, 6, 13, 19, 25];
    const last = len - 1;
    return Array.from(new Set([0, Math.round(last * 0.25), Math.round(last * 0.5), Math.round(last * 0.75), last]));
  };

  const rankedExtensions = () => {
    const counts = report().extensions ?? {};
    const list = props.extensions
      .filter(e => !e.separator && (e.enabled || (counts[e.id] ?? 0) > 0))
      .map((entry, idx) => ({ entry, idx, count: counts[entry.id] ?? 0 }));
    list.sort((a, b) => b.count - a.count || a.idx - b.idx);
    return list;
  };
  const maxExtCount = () => Math.max(1, ...rankedExtensions().map(item => item.count));

  const actionRate = () => {
    const r = report();
    if (!r.popups) return '0%';
    return `${Math.min(999, Math.round((r.runs / r.popups) * 100))}%`;
  };

  const topExtensionName = () => {
    const first = rankedExtensions()[0];
    return first && first.count > 0 ? t(first.entry.name) : t('暂无');
  };

  const rangeDailyAvg = (total: number) => {
    const span = Math.max(1, report().daysSpan || 1);
    const avg = total / span;
    return avg >= 10 ? avg.toFixed(0) : avg >= 1 ? avg.toFixed(1) : avg.toFixed(2);
  };

  const chartSubtitle = () => {
    const idx = hovered();
    const bs = buckets();
    if (idx !== null && bs[idx]) {
      const b = bs[idx];
      return `${b.tooltip}  ·  ${t('弹出')} ${b.popups}  ·  ${t('调用')} ${b.runs}`;
    }
    if (range() === 'today') return english() ? 'Hourly activity across today' : '今日 24 小时弹出与调用分布';
    if (range() === '7d') return english() ? 'Daily activity over the last 7 days' : '最近 7 天每日弹出与调用趋势';
    if (range() === '30d') return english() ? 'Daily activity over the last 30 days' : '最近 30 天每日弹出与调用趋势';
    return english() ? 'Weekly activity over the last 6 months' : '最近 6 个月按周汇总（共 26 周）';
  };

  return (
    <View class="gap-3">
      <View class="flex-row items-center justify-between gap-2 flex-wrap">
        <AppleSegmented
          class="w-[308px]"
          size="sm"
          value={range()}
          options={[
            { value: 'today', label: t('今天') },
            { value: '7d', label: t('近 7 天') },
            { value: '30d', label: t('近 30 天') },
            { value: '6m', label: t('近 6 个月') },
          ]}
          onChange={v => {
            hovered.set(null);
            range.set(v);
          }}
        />
        <Text class="text-[11.5px] text-muted-foreground">{t('自动保留近 6 个月')}</Text>
      </View>

      <AppleCard bodyClass="gap-3">
        <View class="flex-row items-center rounded-[10px] px-4 py-3 bg-black/[0.028] dark:bg-white/[0.045]">
          <View testID="stats-popups" class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[11.5px] font-medium text-muted-foreground">{t('弹出次数')}</Text>
            <View class="flex-row items-baseline gap-1">
              <Text class="text-[22px] font-semibold tracking-[-0.02em] text-foreground">{report().popups}</Text>
              {range() !== 'today' && (
                <Text class="text-[11px] text-muted-foreground">{`${t('日均')} ${rangeDailyAvg(report().popups)}`}</Text>
              )}
            </View>
          </View>
          <View class="w-px h-8 mx-3 bg-black/[0.07] dark:bg-white/[0.09]" />
          <View testID="stats-runs" class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[11.5px] font-medium text-muted-foreground">{t('扩展调用')}</Text>
            <View class="flex-row items-baseline gap-1">
              <Text class="text-[22px] font-semibold tracking-[-0.02em] text-foreground">{report().runs}</Text>
              {range() !== 'today' && (
                <Text class="text-[11px] text-muted-foreground">{`${t('日均')} ${rangeDailyAvg(report().runs)}`}</Text>
              )}
            </View>
          </View>
          <View class="w-px h-8 mx-3 bg-black/[0.07] dark:bg-white/[0.09]" />
          <View testID="stats-rate" class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[11.5px] font-medium text-muted-foreground">{t('动作转化率')}</Text>
            <View class="flex-row items-baseline gap-1">
              <Text class="text-[22px] font-semibold tracking-[-0.02em] text-foreground">{actionRate()}</Text>
            </View>
          </View>
          <View class="w-px h-8 mx-3 bg-black/[0.07] dark:bg-white/[0.09]" />
          <View testID="stats-top" class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[11.5px] font-medium text-muted-foreground">{t('最常使用')}</Text>
            <Text class="text-[16px] font-semibold text-foreground truncate">{topExtensionName()}</Text>
          </View>
        </View>
        {report().popups > 0 && (
          <View class="flex-row items-center justify-between px-1">
            <Text class="text-[11.5px] text-muted-foreground">{t('触发来源')}</Text>
            <Text class="text-[11.5px] text-muted-foreground">
              {`${t('划词弹出')} ${report().triggers.sel}  ·  ${t('长按粘贴')} ${report().triggers.hold}  ·  ${t('快捷键')} ${report().triggers.key}`}
            </Text>
          </View>
        )}
      </AppleCard>

      <AppleCard
        title={t('趋势分析')}
        icon="barChart"
        subtitle={chartSubtitle()}
        right={
          <AppleSegmented
            class="w-[140px]"
            size="sm"
            value={metric()}
            options={[
              { value: 'popups', label: t('弹出') },
              { value: 'runs', label: t('调用') },
            ]}
            onChange={v => metric.set(v)}
          />
        }
      >
        {buckets().length ? (
          <View testID="stats-chart" class="pl-8 pr-2 pt-2 pb-6 h-[176px]">
            <Plot
              class="flex-1"
              data={buckets()}
              xScale={{ type: 'band', paddingInner: 0.34, paddingOuter: 0.16, maxBandWidth: 28 }}
              yScale={{ type: 'linear', domain: [0, niceMax()] }}
              onHoverChange={({ index }) => hovered.set(index)}
            >
              <Grid y={[0, niceMax() / 2, niceMax()]} class="stroke-black/[0.06] dark:stroke-white/[0.08]" />
              <PlotAxis
                placement="left"
                tickValues={[0, niceMax() / 2, niceMax()]}
                format={v => String(Math.round(v))}
                labelClass="text-[11px] text-muted-foreground pr-1.5"
                lineClass="bg-black/[0.08] dark:bg-white/[0.10]"
              />
              <PlotAxis
                placement="bottom"
                tickValues={xTickIndices()}
                format={v => buckets()[Math.round(v)]?.label ?? ''}
                labelClass="text-[11px] text-muted-foreground pt-1.5"
                lineClass="bg-black/[0.08] dark:bg-white/[0.10]"
              />
              <Bar
                value={metric()}
                cornerRadii={{ topLeft: 4, topRight: 4 }}
                inactiveOpacity={0.45}
                class="fill-primary"
              />
            </Plot>
          </View>
        ) : (
          <View class="h-[140px] items-center justify-center">
            <Text class="text-[12.5px] text-muted-foreground">{t('暂无扩展使用记录')}</Text>
          </View>
        )}
      </AppleCard>

      <AppleCard title={t('扩展使用排行')} icon="layers">
        {rankedExtensions().length ? (
          <View testID="stats-extensions">
            {rankedExtensions().map((item, index) => (
              <View>
                {index > 0 && <View class="ml-[38px] h-px bg-black/[0.055] dark:bg-white/[0.07]" />}
                <View class="min-h-[38px] flex-row items-center gap-2.5 py-1.5">
                  <View class="w-[28px] h-[28px] rounded-[7px] items-center justify-center bg-black/[0.045] dark:bg-white/[0.09]">
                    <ExtensionGlyph entry={item.entry} active={item.count > 0 || item.entry.enabled} sizeClass="w-3.5 h-3.5" />
                  </View>
                  <Text class="flex-1 min-w-0 text-[13px] font-medium text-foreground truncate">{t(item.entry.name)}</Text>
                  {report().runs > 0 && (
                    <View class="flex-row items-center gap-2.5">
                      <View class="w-[140px] h-[5px] rounded-full bg-black/[0.06] dark:bg-white/[0.09] overflow-hidden">
                        <View
                          class="h-full rounded-full bg-primary"
                          style={{
                            width: `${item.count > 0 ? Math.max(5, Math.round((item.count / maxExtCount()) * 100)) : 0}%` as `${number}%`,
                          }}
                        />
                      </View>
                      <Text class="w-[34px] text-right text-[11px] text-muted-foreground">
                        {`${Math.round((item.count / Math.max(1, report().runs)) * 100)}%`}
                      </Text>
                    </View>
                  )}
                  <Text
                    class={`min-w-[48px] text-right text-[13px] ${
                      item.count > 0 ? 'font-semibold text-foreground' : 'text-muted-foreground'
                    }`}
                  >
                    {`${item.count}${english() ? '' : ' 次'}`}
                  </Text>
                </View>
              </View>
            ))}
          </View>
        ) : (
          <Text class="text-[12.5px] text-muted-foreground py-1">{t('暂无扩展使用记录')}</Text>
        )}
      </AppleCard>
    </View>
  );
}
