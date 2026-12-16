import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { ActivityRow, type TranscriptItem } from "../src/features/workspace";
import { Button, LogView } from "../src/ui";

function makeItems(count: number): TranscriptItem[] {
  return Array.from({ length: count }, (_, i) => ({
    type: "message" as const,
    id: String(i + 1),
    text: `row-${i + 1}-body`,
    streaming: false,
  }));
}

/**
 * Short viewport + many rows to force List recycling; opens at the end,
 * scrolls up (recycles), appends to the last message, then checks texts.
 */
function Harness() {
  const items = signal<TranscriptItem[]>(makeItems(200));
  const visibleProbe = signal("");

  function appendToLast(): void {
    const list = items();
    const last = list[list.length - 1];
    if (last == null || last.type !== "message") {
      return;
    }
    items.set([
      ...list.slice(0, -1),
      { ...last, text: `${last.text}+chunk` },
    ]);
  }

  function reportVisible(): void {
    visibleProbe.set(
      items()
        .map((item) => (item.type === "message" ? item.text : item.id))
        .join("|"),
    );
  }

  return (
    <View testID="recycle-root" class="flex-1 bg-background p-2 gap-2">
      <View class="flex-row gap-2 flex-none">
        <Button label="Append" size="sm" testID="recycle-append" onPress={appendToLast} />
        <Button label="Probe" size="sm" testID="recycle-probe" onPress={reportVisible} />
      </View>
      <Text testID="recycle-probe-text" class="text-[10px] text-muted-foreground flex-none">
        {visibleProbe() || "(no probe)"}
      </Text>
      <LogView
        testID="recycle-log"
        class="flex-1 min-h-0"
        lines={items()}
        estimatedItemSize={22}
        followEnd
        selectable
      >
        {(item) => <ActivityRow item={item as () => TranscriptItem} />}
      </LogView>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <View style={{ width: 400, height: 220 }}>
      <Harness />
    </View>
  </Window>
));
