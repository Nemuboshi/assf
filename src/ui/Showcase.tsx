import { signal, Text, View } from "nsh";
import { BellButton } from "./BellButton";
import { Button } from "./Button";
import { FlipSwitch } from "./FlipSwitch";
import { surface, typography } from "./theme";

/**
 * A small gallery for the three components. Mount it as the root of a scratch
 * NSH app; every interactive value below is a signal.
 */
export function UiShowcase() {
  const notified = signal(true);
  const enabled = signal(true);
  const busy = signal(false);

  return (
    <View class="flex flex-1 flex-col items-center justify-center bg-[#eef2f9] p-8 dark:bg-[#10141d]">
      <View class={surface.panel + " w-full max-w-[760px] gap-6"}>
        <View class="gap-1">
          <Text class={typography.display}>RicoUI / NSH</Text>
          <Text class={typography.muted}>
            厚描边、硬阴影、实体按压；按压、聚焦、禁用都由 signal 驱动。
          </Text>
        </View>

        <View class={surface.well + " gap-4"}>
          <Text class={typography.title}>Buttons</Text>
          <View class="flex-row flex-wrap items-center gap-3">
            <Button label="保存更改" variant="primary" />
            <Button label="预览" variant="secondary" />
            <Button label="更多选项" variant="outline" />
            <Button label="稍后" variant="ghost" />
            <Button label="删除" variant="destructive" />
            <Button label="发布" variant="success" />
          </View>
          <View class="flex-row flex-wrap items-center gap-3">
            <Button label="小号" size="sm" variant="primary" />
            <Button label="中号" size="md" variant="secondary" />
            <Button label="大号" size="lg" variant="outline" />
            <Button label="处理中" loading variant="primary" />
            <Button label="禁用" disabled variant="secondary" />
          </View>
        </View>

        <View class={surface.well + " gap-4"}>
          <Text class={typography.title}>Notifications</Text>
          <View class="flex-row flex-wrap items-center gap-3">
            <BellButton
              label={notified() ? "已关注" : "关注更新"}
              active={notified()}
              count={12}
              onPress={() => notified.set(!notified())}
            />
            <BellButton label="已静音" muted variant="outline" />
          </View>
        </View>

        <View class={surface.well + " gap-4"}>
          <Text class={typography.title}>Flip switch</Text>
          <View class="flex-row flex-wrap items-center gap-4">
            <FlipSwitch
              checked={enabled()}
              label="自动播放"
              onCheckedChange={enabled.set}
            />
            <Text class={typography.body}>{enabled() ? "已开启" : "已关闭"}</Text>
            <FlipSwitch checked={enabled()} disabled label="禁用状态" />
          </View>
        </View>

        <View class="flex-row items-center justify-between gap-4">
          <Text class={typography.muted}>pressed / focused / disabled 均为 signal</Text>
          <View class="flex-row items-center gap-2">
            <Button
              label={busy() ? "处理中" : "模拟任务"}
              loading={busy()}
              variant="secondary"
              size="sm"
              onPress={() => busy.set(true)}
            />
            <Button
              label="重置"
              variant="ghost"
              size="sm"
              onPress={() => busy.set(false)}
            />
          </View>
        </View>
      </View>
    </View>
  );
}

