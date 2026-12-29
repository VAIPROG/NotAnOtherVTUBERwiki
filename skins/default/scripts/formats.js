// Reuse the editor's commands so selection, undo and keyboard editing stay in sync.
export function blockWithSelection(block, text) {
  if (block.includes("\n\n")) return block.replace("\n\n", () => "\n" + text + "\n");
  if (block.endsWith("> ")) return block + text.replaceAll("\n", "\n> ");
  if (block.endsWith(": ")) return block + text;
  return text + "\n" + block;
}

// A mark command keeps the inner text selected. A following block must
// carry the enclosing delimiters too, or it would strand them on empty lines.
export function markedRange(text, from, to) {
  while (from > 0 && to < text.length) {
    const left = text.slice(Math.max(0, from - 11), from);
    const token = left.match(
      /(?:==(?:red|orange|yellow|green|blue|violet|pink|gray|mint|sky|coral|lilac|aurora|sunrise|lagoon|twilight|#[a-fA-F0-9]{6})\||\*\*|~~|\+\+|==|\|\||\*|`|\(\()$/,
    )?.[0];
    if (!token) break;
    const end = token === "((" ? "))" : token.startsWith("==") ? "==" : token;
    if (!text.startsWith(end, to)) break;
    from -= token.length;
    to += end.length;
  }
  return [from, to];
}

export function markerColor(input) {
  const value = input.trim().replace(/^#/, "").toUpperCase();
  if (!/^[A-F0-9]{6}$/.test(value)) return null;
  const [r, g, b] = value.match(/../g).map((pair) => {
    const c = parseInt(pair, 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return { hex: "#" + value, ink: 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.1791287847 ? "#000" : "#fff" };
}

function mount(dialog) {
  const byId = (id) => document.getElementById("formats-" + id);
  const opener = byId("open"),
    search = byId("search"),
    groups = byId("groups"),
    results = byId("results");
  const bar = document.getElementById("editor-bar"),
    area = document.getElementById("body-md");
  const commands = new Map(Array.from(bar.querySelectorAll("[data-format]"), (b) => [b.dataset.format, b]));
  const sections = Array.from(results.querySelectorAll("section"));
  const actions = new Map();
  let active = dialog.dataset.default,
    selection = "",
    start,
    end;
  for (const item of results.querySelectorAll("[data-item]")) {
    const d = item.dataset;
    const original = commands.get(d.item);
    const cmd = original ? { ...original.dataset } : {};
    if (d.mark) {
      cmd.wrap = d.mark;
      cmd.suffix = d.end ?? d.mark;
    }
    if (d.line) cmd.prefix = d.line;
    if (d.insert) cmd.block = d.insert;
    const syntax = cmd.wrap
      ? cmd.wrap + "…" + (cmd.suffix || cmd.wrap)
      : cmd.prefix
        ? cmd.prefix + "…"
        : cmd.block || cmd.snippet || ("link" in cmd ? "[…](https://)" : "footnote" in cmd ? "[^1]" : "");
    if (!syntax && !("builder" in d && document.getElementById("open-builder"))) {
      item.remove();
      continue;
    }
    const code = document.createElement("code");
    code.textContent = syntax.trim().replaceAll("\n", " ↵ ");
    code.setAttribute("aria-hidden", "true");
    item.append(code);
    const label = item.children[1].textContent;
    const hint = original?.title.match(/\(Ctrl[^)]+\)/)?.[0] || "";
    item.setAttribute("aria-label", label);
    actions.set(item, {
      cmd,
      syntax: code.textContent,
      hint,
      keywords: [label, d.item, d.tags, syntax, hint].join(" ").toLowerCase(),
    });
    item.onclick = () => {
      dialog.close();
      area.setSelectionRange(start, end);
      if ("builder" in d) {
        document.getElementById("open-builder").click();
        return;
      }
      const proxy = document.createElement("button");
      proxy.type = "button";
      proxy.hidden = true;
      if (selection && (cmd.block || cmd.snippet)) {
        const [from, to] = markedRange(area.value, area.selectionStart, area.selectionEnd);
        if (from !== area.selectionStart) {
          area.setSelectionRange(from, to);
          area.dispatchEvent(new Event("input"));
          selection = area.value.slice(from, to);
        }
      }
      if (selection && "footnote" in cmd) {
        area.setSelectionRange(area.selectionEnd, area.selectionEnd);
        area.dispatchEvent(new Event("input"));
      }
      if (selection && cmd.block) {
        proxy.dataset.snippet = "\n" + blockWithSelection(cmd.block, selection) + "\n";
      } else if (selection && cmd.snippet) proxy.dataset.snippet = selection + "\n" + cmd.snippet;
      else Object.assign(proxy.dataset, cmd);
      bar.append(proxy);
      try {
        proxy.click();
      } finally {
        proxy.remove();
      }
    };
  }
  if (!actions.size) return;
  function hint(item) {
    const action = actions.get(item);
    byId("hint").textContent = action ? [action.syntax, action.hint].filter(Boolean).join("   ") : "";
  }
  const custom = byId("custom");
  if (custom) {
    const picker = byId("picker"),
      field = byId("hex"),
      apply = custom.querySelector("[data-item]");
    const editor = byId("color");
    const preview = byId("preview");
    const save = byId("save");
    const insert = apply.onclick;
    const colorKey = "naw.editor.highlight";
    const quick = results.querySelector('[data-item="color_mark"]');
    function syncColor(button, color) {
      const action = actions.get(button);
      action.cmd.wrap = "==" + color.hex + "|";
      action.syntax = action.cmd.wrap + "…==";
      button.querySelector(":scope > code").textContent = action.syntax;
      const sample = button.querySelector("mark");
      sample.classList.remove("mark-yellow");
      sample.style.backgroundColor = color.hex;
      sample.style.color = color.ink;
    }
    function commitColor(color) {
      if (quick) syncColor(quick, color);
      const command = commands.get("color_mark");
      if (command) command.dataset.wrap = "==" + color.hex + "|";
    }
    let previous, previousScroll;
    apply.setAttribute("aria-haspopup", "dialog");
    apply.onclick = () => {
      previous = picker.value;
      preview.textContent = selection || apply.querySelector("mark").textContent;
      editor.classList.remove("long-preview");
      previousScroll = results.scrollTop;
      dialog.close();
      editor.showModal();
      editor.classList.toggle("long-preview", preview.scrollHeight > preview.clientHeight || preview.clientHeight > 3 * parseFloat(getComputedStyle(preview).fontSize));
      preview.scrollTop = 0;
      field.select();
    };
    const cancel = () => {
      field.value = previous.toUpperCase();
      update();
      editor.close();
      dialog.showModal();
      results.scrollTop = previousScroll;
      apply.focus({ preventScroll: true });
    };
    editor.oncancel = (event) => {
      event.preventDefault();
      cancel();
    };
    byId("cancel").onclick = byId("dismiss").onclick = cancel;
    save.onclick = () => {
      const color = markerColor(field.value);
      if (!color) return;
      commitColor(color);
      try {
        localStorage.setItem(colorKey, color.hex);
      } catch {
        // Keep the active color when storage is unavailable.
      }
      editor.close();
      insert();
    };
    const update = () => {
      const color = markerColor(field.value);
      save.disabled = !color;
      field.setAttribute("aria-invalid", String(!color));
      editor.querySelector("small").hidden = !!color;
      if (!color) return;
      preview.style.backgroundColor = color.hex;
      preview.style.color = color.ink;
      picker.value = color.hex;
      syncColor(apply, color);
      hint(apply);
    };
    picker.oninput = () => {
      field.value = picker.value.toUpperCase();
      update();
    };
    field.oninput = update;
    field.onkeydown = (e) => {
      if (e.key === "Enter" && !e.isComposing) {
        e.preventDefault();
        save.click();
      }
    };
    try {
      const saved = markerColor(localStorage.getItem(colorKey) || "");
      if (saved) {
        field.value = saved.hex;
        commitColor(saved);
      }
    } catch {
      // Storage may be blocked in embedded editors.
    }
    update();
  }
  const buttons = new Map();
  const mobile = matchMedia("(max-width: 700px)");
  const expanded = new Set();
  const headings = new Map();
  for (const section of sections) {
    if (!section.querySelector("[data-item]")) continue;
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = section.getAttribute("aria-label");

    if (section.dataset.icon) {
      const icon = opener.querySelector("svg").cloneNode(true);
      icon.querySelector("use").setAttribute("href", "#i-" + section.dataset.icon);
      b.prepend(icon);
    }
    b.onclick = () => {
      active = section.dataset.group;
      search.value = "";
      filter();
    };
    const heading = b.cloneNode(true);
    heading.className = "fmt-heading";
    section.id = "formats-section-" + section.dataset.group;
    heading.setAttribute("aria-controls", section.id);
    heading.onclick = () => {
      if (expanded.has(section)) expanded.delete(section);
      else expanded.add(section);
      filter(false);
    };
    section.before(heading);
    headings.set(section, heading);
    groups.append(b);
    buttons.set(section, b);
  }
  mobile.addEventListener("change", () => filter());
  const ending = byId("end");
  function fitEnding() {
    ending.hidden = true;
    if (!dialog.open || !byId("empty").hidden || !matchMedia("(min-width: 701px)").matches) return;
    const remaining = results.clientHeight - Array.from(sections).reduce((h, s) => h + s.offsetHeight, 0);
    if (remaining < 84) return;
    ending.hidden = false;
    if (results.scrollHeight > results.clientHeight) ending.hidden = true;
  }
  new ResizeObserver(fitEnding).observe(results);
  function filter(reset = true) {
    const q = search.value.trim().toLowerCase();

    for (const [section, b] of buttons) {
      const visible = mobile.matches ? expanded.has(section) : section.dataset.group === active;
      const heading = headings.get(section);
      heading.hidden = !mobile.matches || !!q;
      heading.setAttribute("aria-expanded", String(visible));
      b.setAttribute("aria-pressed", String(!q && section.dataset.group === active));
      for (const item of section.querySelectorAll("[data-item]")) {
        item.hidden = q ? !actions.get(item).keywords.includes(q) : !visible;
      }
      section.hidden = !section.querySelector("[data-item]:not([hidden])");
    }
    const first = results.querySelector("[data-item]:not([hidden])");
    if (custom) custom.hidden = custom.querySelector("[data-item]").hidden;
    byId("empty").hidden = !q || !!first;
    const index = q ? 2 : Array.from(buttons.keys()).findIndex(s => s.dataset.group === active);
    Array.from(ending.children).forEach((label, i) => {
      label.hidden = i !== index % ending.children.length;
    });
    fitEnding();
    if (reset) results.scrollTop = 0;
    hint(first);
  }
  search.oninput = filter;
  search.onkeydown = (e) => {
    if (e.isComposing) return;
    const first = results.querySelector("[data-item]:not([hidden])");
    if (e.key === "ArrowDown") {
      e.preventDefault();
      first?.focus();
    }
    if (e.key === "Enter" && search.value.trim()) {
      e.preventDefault();
      first?.click();
    }
  };
  for (const type of ["focusin", "pointerover"])
    results.addEventListener(type, (e) => {
      const item = e.target.closest("[data-item]");
      if (item) hint(item);
    });
  byId("empty").querySelector("button").onclick = () => {
    search.value = "";
    filter();
    search.focus();
  };
  const restore = () => area.setSelectionRange(start, end);
  dialog.addEventListener("cancel", restore);
  byId("close").onclick = () => {
    dialog.close();
    restore();
  };
  byId("syntax").onchange = (e) => dialog.classList.toggle("show-syntax", e.target.checked);
  opener.onclick = () => {
    start = area.selectionStart;
    end = area.selectionEnd;
    selection = area.value.slice(area.selectionStart, area.selectionEnd);
    for (const el of results.querySelectorAll("[data-example]")) {
      el.dataset.sample ??= el.textContent;
      el.textContent = selection.trim().slice(0, 40) || el.dataset.sample;
    }
    search.value = "";
    filter();
    dialog.showModal();
    fitEnding();
    if (matchMedia("(pointer:fine)").matches) search.focus();
  };
  if (!sections.some((s) => s.dataset.group === active && buttons.has(s)))
    active = buttons.keys().next().value.dataset.group;
  const pins = new Set((dialog.dataset.pins || "").split(/\s+/));
  for (const [id, b] of commands) b.hidden = !pins.has(id);
  for (const group of bar.querySelectorAll(".eb-group")) {
    if (
      group.querySelector("[data-format]") &&
      !group.querySelector("button:not([hidden]),[data-image],[data-emotes]")
    )
      group.hidden = true;
  }
  const more = bar.querySelector(".eb-more:not(.eb-view)");
  if (more && !more.querySelector("button:not([hidden])")) more.hidden = true;
  byId("fallback").hidden = true;
  opener.hidden = false;
}
if (typeof document !== "undefined") {
  const dialog = document.getElementById("formats");
  if (dialog?.showModal) mount(dialog);
}
