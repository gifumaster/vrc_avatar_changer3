<template>
  <AppDialog v-if="open" title="Eye height" @close="emit('close')">
    <div class="height-control" @wheel.prevent="adjust($event.deltaY > 0 ? 1 : -1)">
      <div class="height-reading">
        <button class="ghost-button" :disabled="cm <= 100" aria-label="Decrease by 1 cm" @click="adjust(-1)">−</button>
        <output for="eye-height">{{ (cm / 100).toFixed(2) }} <small>m</small></output>
        <button class="ghost-button" :disabled="cm >= 200" aria-label="Increase by 1 cm" @click="adjust(1)">+</button>
      </div>
      <input id="eye-height" v-model.number="cm" type="range" min="100" max="200" step="1"
        aria-label="Eye height" :aria-valuetext="cm + ' cm'" />
      <div class="height-scale"><span>1.00 m</span><span>1.50 m</span><span>2.00 m</span></div>
      <p>ホイールまたは ± ボタンで 1 cm ずつ調整できます。</p>
    </div>
    <footer class="dialog-actions">
      <button class="ghost-button" @click="cm = 144">Reset to 1.44 m</button>
      <button class="primary-button" @click="emit('send', cm / 100)">Send via OSC</button>
    </footer>
  </AppDialog>
</template>

<script setup lang="ts">
import { ref } from "vue";
import AppDialog from "./AppDialog.vue";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: []; send: [eyeHeightMeters: number] }>();
const cm = ref(144);

function adjust(step: number) {
  cm.value = Math.max(100, Math.min(200, cm.value + step));
}
</script>

<style scoped>
.height-control { padding: 24px; }
.height-reading, .height-scale {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
output { font-size: 38px; font-weight: 600; font-variant-numeric: tabular-nums; }
small { font-size: 20px; font-weight: 400; }
.height-reading button { font-size: 20px; padding: 4px 12px; }
input { display: block; width: 100%; margin: 22px 0 6px; accent-color: #0067cf; cursor: pointer; }
.height-scale, p { color: #536274; font-size: 13px; }
p { margin: 20px 0 0; }
</style>
