<script setup lang="ts">
import { PhTrash } from '@phosphor-icons/vue';
import Button from './ui/Button.vue';
import Input from './ui/Input.vue';
import Select from './ui/Select.vue';
import SelectContent from './ui/SelectContent.vue';
import SelectItem from './ui/SelectItem.vue';
import SelectTrigger from './ui/SelectTrigger.vue';
import SelectValue from './ui/SelectValue.vue';
import Timeline from './ui/Timeline.vue';
import TimelineConnector from './ui/TimelineConnector.vue';
import TimelineContent from './ui/TimelineContent.vue';
import TimelineDot from './ui/TimelineDot.vue';
import TimelineItem from './ui/TimelineItem.vue';
import ScrollArea from './ui/ScrollArea.vue';
import { Laws, lawsSelect } from '@/utils/shared.ts';
import { useSimplificationStore } from '@/stores/simplification.ts';

const props = defineProps<{
  verificationResults: boolean[];
}>();

const simplificationStore = useSimplificationStore();

function addStep() {
  simplificationStore.steps.push({value: '', law: Laws.Final});
}

function removeStep(index: number) {
  simplificationStore.steps.splice(index, 1);
}

function selectColorBackgroundHelper(index: number) {
  if (props.verificationResults[index] === undefined) {
    return 'bg-none';
  } else if (props.verificationResults[index] === true) {
    return 'bg-secondary text-black';
  } else {
    return 'bg-destructive';
  }
}
</script>

<template>
  <ScrollArea class="min-h-0 min-w-0 flex-1">
    <Timeline class="@container py-1 ps-1 pe-4">
      <TimelineItem
        v-for="(step, index) in simplificationStore.steps"
        :key="index"
        status="completed"
        class="pb-8"
      >
        <TimelineDot
          status="current" class="mt-1.5 shrink-0 font-bold text-white"
          :class="selectColorBackgroundHelper(index)"
        >
          {{ index + 1 }}
        </TimelineDot>
        <TimelineConnector
          v-if="index < simplificationStore.steps.length - 1"
          status="completed"
          class="absolute start-[14.5px] top-[22px] ml-0 h-full"
        />
        <TimelineContent class="min-w-0 pb-0">
          <div
            class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-3
              text-muted-foreground @[28rem]:grid-cols-[minmax(0,1fr)_11rem_auto]"
          >
            <Input
              v-model="step.value"
              placeholder="Expressão após esse passo"
              class="col-span-full min-w-0 font-bold @[28rem]:col-span-1"
            />

            <Select v-model="step.law">
              <SelectTrigger class="min-w-0">
                <SelectValue placeholder="Identidades" class="min-w-0 truncate" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem
                  v-for="law in lawsSelect"
                  :key="law.value"
                  :value="law.value"
                >
                  {{ law.text }}
                </SelectItem>
              </SelectContent>
            </Select>

            <Button
              class="bg-destructive" @click="removeStep(index)"
              animation="pop"
            >
              <PhTrash :size="32" />
            </Button>
          </div>
        </TimelineContent>
      </TimelineItem>

      <TimelineItem status="completed" class="ps-12">
        <TimelineContent class="min-w-0 pb-1">
          <Button
            class="bg-secondary text-black" @click="addStep"
            animation="pop"
          >
            <PhTrash :size="32" weight="fill" />
            <p>Adicionar</p>
          </Button>
        </TimelineContent>
      </TimelineItem>
    </Timeline>
  </ScrollArea>
</template>
