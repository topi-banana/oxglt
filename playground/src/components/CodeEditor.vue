<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { basicSetup } from 'codemirror';
import { javascript } from '@codemirror/lang-javascript';
import { indentUnit } from '@codemirror/language';
import { oneDark } from '@codemirror/theme-one-dark';
import { EditorState, Prec } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';

const props = defineProps<{ modelValue: string }>();
const emit = defineEmits<{ 'update:modelValue': [value: string]; run: [] }>();

const host = ref<HTMLDivElement | null>(null);
let view: EditorView | null = null;

const playgroundTheme = EditorView.theme(
  {
    '&': {
      height: '100%',
      backgroundColor: '#0e141c',
      fontSize: '13.5px',
    },
    '.cm-scroller': {
      fontFamily:
        "'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
      lineHeight: '1.68',
    },
    '.cm-content': {
      padding: '14px 0 24px',
      caretColor: '#5eead4',
    },
    '.cm-gutters': {
      backgroundColor: '#0e141c',
      borderRight: '1px solid rgba(148, 163, 184, 0.1)',
      color: '#46566b',
      paddingRight: '4px',
    },
    '.cm-activeLine': {
      backgroundColor: 'rgba(148, 163, 184, 0.055)',
    },
    '.cm-activeLineGutter': {
      backgroundColor: 'rgba(148, 163, 184, 0.055)',
      color: '#94a3b8',
    },
    '.cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection': {
      backgroundColor: 'rgba(56, 189, 248, 0.22) !important',
    },
    '.cm-matchingBracket': {
      backgroundColor: 'rgba(52, 211, 153, 0.18)',
      outline: '1px solid rgba(52, 211, 153, 0.35)',
    },
    '.cm-tooltip': {
      backgroundColor: '#151e29',
      border: '1px solid rgba(148, 163, 184, 0.2)',
      borderRadius: '8px',
    },
    '&.cm-focused': {
      outline: 'none',
    },
  },
  { dark: true },
);

onMounted(() => {
  if (!host.value) return;
  const updateListener = EditorView.updateListener.of((update) => {
    if (update.docChanged) {
      emit('update:modelValue', update.state.doc.toString());
    }
  });
  // Bound with highest precedence so CodeMirror's default `Mod-Enter` binding
  // (insertBlankLine) does not add a newline before running the snippet.
  const runKeymap = Prec.highest(
    keymap.of([
      {
        key: 'Mod-Enter',
        run: () => {
          emit('run');
          return true;
        },
      },
    ]),
  );
  view = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: props.modelValue,
      extensions: [
        runKeymap,
        basicSetup,
        javascript(),
        oneDark,
        playgroundTheme,
        indentUnit.of('  '),
        EditorState.tabSize.of(2),
        EditorView.lineWrapping,
        updateListener,
      ],
    }),
  });
});

watch(
  () => props.modelValue,
  (value) => {
    if (!view || view.state.doc.toString() === value) return;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: value },
    });
  },
);

onBeforeUnmount(() => {
  view?.destroy();
  view = null;
});
</script>

<template>
  <div ref="host" class="code-editor" spellcheck="false"></div>
</template>

<style scoped>
.code-editor {
  height: 100%;
  min-height: 0;
  overflow: hidden;
}

.code-editor :deep(.cm-editor) {
  height: 100%;
}

.code-editor :deep(.cm-scroller) {
  overflow: auto;
}
</style>
