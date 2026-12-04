<!-- A live preview of a theme (Dioxus `ThemeTile`'s iframe, spec §7). The
     document has no script (see `lib/preview.ts`): the theme is written into
     its `<style id="theme">` as text on every `load` (it can fire more than
     once) and again whenever the CSS changes. -->
<script lang="ts">
  import { applyPreviewTheme, PREVIEW_DOC } from "../lib/preview";

  let { name, css }: { name: string; css: string } = $props();

  let frame = $state<HTMLIFrameElement | null>(null);

  function apply(): void {
    const doc = frame?.contentDocument;
    if (doc) applyPreviewTheme(doc, css);
  }

  $effect(() => {
    // Read `css` here, so a new theme is applied at once.
    void css;
    apply();
  });
</script>

<iframe
  bind:this={frame}
  class="theme-preview"
  title="Preview of {name}"
  tabindex="-1"
  srcdoc={PREVIEW_DOC}
  onload={apply}
></iframe>
