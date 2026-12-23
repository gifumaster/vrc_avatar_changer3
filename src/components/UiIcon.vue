<template>
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
    <path :d="paths[name]" />
  </svg>
</template>

<script setup lang="ts">
const paths = {
  check: "M4 12l5 5L20 6",
  box: "M12 2 2 7v10l10 5 10-5V7z M2 7l10 5 10-5 M12 12v10 M7 4.5l10 5",
  star: "M12 2l3 6.5 7 1-5 5 1 7-6-3.4-6 3.4 1-7-5-5 7-1z",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0 M15 15l6 6",
  settings: "M10 2h4l.6 2.5 2.5 1.4 2.5-.7 2 3.5-1.9 2v2.6l1.9 2-2 3.5-2.5-.7-2.5 1.4L14 22h-4l-.6-2.5-2.5-1.4-2.5.7-2-3.5 1.9-2v-2.6l-1.9-2 2-3.5 2.5.7 2.5-1.4z M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  dice: "M12 2 2 7v10l10 5 10-5V7z M2 7l10 5 10-5 M12 12v10 M12 7h.2 M6 11v.3 M9 16v.3 M16 16v.3 M19 11v.3",
  eye: "M1 12Q12-4 23 12 12 28 1 12z M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  refresh: "M21 4v6h-6 M3 20v-6h6 M21 10A9 9 0 0 0 4 8 M3 14a9 9 0 0 0 17 2",
  swap: "M3 7h18l-4-4 M21 17H3l4 4",
};
defineProps<{ name: keyof typeof paths }>();
</script>
