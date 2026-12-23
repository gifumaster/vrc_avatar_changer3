<template>
  <form id="avatar-settings" @submit.prevent="handleSave">
    <h3>Avatar switching</h3>

    <label>
      <span class="label">Method</span>
      <select v-model="localMethod" class="text-input">
        <option value="osc">OSC</option>
        <option value="api">VRChat API</option>
      </select>
    </label>
    <p class="muted settings-hint">
      {{
        localMethod === "api"
          ? "別PC/VR機器で動作中ならこちら。反映はやや遅く、クライアント側で反映されない場合があります。"
          : "このPCで VRChat を起動しているときOSC機能で切り替えます。(推奨)"
      }}
    </p>
    <div v-show="localMethod === 'osc'" class="osc-settings-group">
      <label>
        <span class="label">OSC Host</span>
        <input v-model.trim="localHost" class="text-input" type="text" placeholder="127.0.0.1" :disabled="localMethod !== 'osc'" />
      </label>
      <label>
        <span class="label">OSC Port</span>
        <input v-model.number="localPort" class="text-input" type="number" min="1" max="65535" :disabled="localMethod !== 'osc'" />
      </label>
    </div>
    <h3>Library</h3>
    <label class="row">
      <span>タグ機能を使う</span>
      <input v-model="localTagsEnabled" type="checkbox" />
    </label>
    <label class="row">
      <span>Switchボタンを表示</span>
      <input v-model="localSwitchButtonsEnabled" type="checkbox" />
    </label>
    <label class="row fetch-count">
      <span>最新取得件数</span>
      <select v-model.number="localLatestFetchCount" class="text-input">
        <option :value="20">20</option>
        <option :value="50">50</option>
        <option :value="100">100</option>
      </select>
    </label>

  </form>
</template>

<script setup lang="ts">
import { ref, watch } from "vue";

import type { AvatarSwitchState, UiSettings } from "@/types";

const props = defineProps<{
  switchSettings: AvatarSwitchState;
  ui: UiSettings;
}>();

const emit = defineEmits<{
  save: [payload: { switchSettings: AvatarSwitchState; ui: UiSettings }];
}>();

const localMethod = ref(props.switchSettings.method);
const localHost = ref(props.switchSettings.osc.host);
const localPort = ref(props.switchSettings.osc.port);
const localTagsEnabled = ref(props.ui.tagsEnabled);
const localSwitchButtonsEnabled = ref(props.ui.switchButtonsEnabled);
const localLatestFetchCount = ref<20 | 50 | 100>(props.ui.latestFetchCount);

watch(
  () => props.switchSettings,
  (switchSettings) => {
    localMethod.value = switchSettings.method;
    localHost.value = switchSettings.osc.host;
    localPort.value = switchSettings.osc.port;
  },
  { deep: true },
);

watch(
  () => props.ui,
  (ui) => {
    localTagsEnabled.value = ui.tagsEnabled;
    localSwitchButtonsEnabled.value = ui.switchButtonsEnabled;
    localLatestFetchCount.value = ui.latestFetchCount;
  },
  { deep: true },
);

function handleSave() {
  const normalizedHost = localHost.value.trim() === "" ? "127.0.0.1" : localHost.value.trim();
  const normalizedPort = Number(localPort.value) || 9000;

  emit("save", {
    switchSettings: {
      method: localMethod.value,
      osc: {
        enabled: true,
        host: normalizedHost,
        port: normalizedPort,
      },
    },
    ui: {
      tagsEnabled: localTagsEnabled.value,
      switchButtonsEnabled: localSwitchButtonsEnabled.value,
      latestFetchCount: localLatestFetchCount.value,
    },
  });

  localHost.value = normalizedHost;
  localPort.value = normalizedPort;
}
</script>

<style scoped>
.settings-hint {
  margin: -6px 0 0;
  line-height: 1.55;
}

.osc-settings-group {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 104px;
  gap: 12px;
}

.fetch-count select { width: 104px; }
input[type="checkbox"] {
  appearance: none;
  width: 36px;
  height: 20px;
  border: 1px solid #788391;
  border-radius: 10px;
  margin: 0;
  cursor: pointer;
  background: radial-gradient(circle at 9px center, #647182 5px, transparent 6px);
}
input:checked {
  border-color: #0067cf;
  background: radial-gradient(circle at 25px center, white 5px, transparent 6px) #0067cf;
}
@media (forced-colors: active) {
  input[type="checkbox"] { appearance: auto; }
}
</style>
