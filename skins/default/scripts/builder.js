// The builder edits a private copy. Only Apply changes the article textarea.
const fence = "```";
const moduleName = /^[a-z0-9-]+:[a-zA-Z_][a-zA-Z_0-9]*$/;
const fieldKey = /^[\p{L}\p{N}_-]{1,64}$/u;
const templateName = /^[\p{L}\p{N} _-]{1,120}$/u;

export function locate(text, start, end) {
  // Match complete, standalone fenced calls only. Never guess where an
  // unclosed fence ends or replace a partially selected article.
  const pattern = /^(\{\{([^|{}\n]+)|:::Module:([^\n]+))\n```ya?ml\n((?:(?!^```).*\n)*)```\n(\}\}|:::)$/gm;
  for (const m of text.matchAll(pattern)) {
    const from = m.index,
      to = from + m[0].length;
    if (m[3] ? m[5] !== ":::" : m[5] !== "}}") continue;
    if (start === end ? start < from || start > to : start !== from || end !== to) continue;
    return { from, to, name: (m[2] || m[3]).trim(), module: !!m[3], yaml: m[4].slice(0, -1) };
  }
  return null;
}

export function markup(name, module, yaml) {
  const begin = module ? ":::Module:" : "{{";
  return begin + name + "\n" + fence + "yaml\n" + yaml + "\n" + fence + "\n" + (module ? ":::" : "}}");
}

// The flat subset in naw-markdown/yaml.rs. Keep the source of each field
// until its value changes, including original quoting and comments.
export function readFields(source) {
  if (!source) return { fields: [], comments: "" };
  const lines = source.split("\n"),
    fields = [],
    seen = new Set();
  let comments = "";
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i],
      at = i + 1;
    if (!line.trim() || line.trimStart().startsWith("#")) {
      comments += line + "\n";
      continue;
    }
    const match = line.match(/^([^:：]+)(:|：)(.*)$/);
    if (!match || !fieldKey.test(match[1].trimEnd()) || (match[2] === ":" && /^\S/.test(match[3])))
      return { error: "invalid", at };
    const key = match[1].trimEnd();
    if (new TextEncoder().encode(key).length > 64) return { error: "invalid", at };
    if (seen.has(key)) return { error: "duplicate", at, key };
    seen.add(key);
    let value = match[3].trim(),
      suffix = "";
    if (/^[|>]-?$/.test(value)) {
      const block = [];
      while (i + 1 < lines.length && /^(?:\s|$)/.test(lines[i + 1])) block.push(lines[++i]);
      while (block.length && !block.at(-1).trim()) {
        block.pop();
        i--;
      }
      const indent = block.reduce(
        (min, v) => (v.trim() ? Math.min(min, v.length - v.trimStart().length) : min),
        Infinity,
      );
      value =
        value[0] === ">"
          ? block.map((v) => v.trim()).join(" ")
          : block.map((v) => v.slice(indent)).join("\n");
    } else if (!value && /^\s+- /.test(lines[i + 1] || "")) {
      const items = [];
      while (/^\s+- /.test(lines[i + 1] || "")) {
        const parsed = readFields("item: " + lines[++i].trimStart().slice(2));
        if (parsed.error) return { error: "invalid", at: i + 1 };
        items.push(parsed.fields[0].value);
      }
      value = items.join(", ");
    } else if (value.startsWith('"')) {
      const quoted = value.match(/^("(?:[^"\\]|\\[nt"\\])*")\s*(#.*)?$/);
      if (!quoted) return { error: "invalid", at };
      if (quoted[2]) suffix = " " + quoted[2];
      try {
        value = JSON.parse(quoted[1]);
      } catch {
        return { error: "invalid", at };
      }
    } else if (value.startsWith("'")) {
      const quoted = value.match(/^'((?:[^']|'')*)'\s*(#.*)?$/);
      if (!quoted) return { error: "invalid", at };
      if (quoted[2]) suffix = " " + quoted[2];
      value = quoted[1].replaceAll("''", "'");
    } else {
      if (value.includes(" #")) suffix = value.slice(value.indexOf(" #"));
      value = value.split(" #")[0].trimEnd();
      if (/^[&*!{[%@`]/.test(value) || value.includes(": ")) return { error: "invalid", at };
    }
    fields.push({ key, value, at, comments, suffix, original: lines.slice(at - 1, i + 1).join("\n") });
    comments = "";
  }
  return { fields, comments };
}

export function writeFields(rows, trailing = "") {
  const lines = rows.map(({ key, value, old }) => {
    const prefix = old?.comments || "";
    if (old && old.key === key && old.value === value) return prefix + old.original;
    return prefix + key + ": " + JSON.stringify(value) + (old?.suffix || "");
  });
  return lines.join("\n") + (trailing ? (lines.length ? "\n" : "") + trailing.slice(0, -1) : "");
}

function mount(dialog) {
  const byId = (id) => document.getElementById(id);
  const el = (tag, text) => {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    return node;
  };
  const t = byId("call-labels").dataset;
  const area = byId("body-md"),
    open = byId("open-builder"),
    kind = byId("call-kind");
  const name = byId("call-name"),
    matches = byId("call-matches"),
    fields = byId("call-fields");
  const yaml = byId("call-yaml"),
    output = byId("call-output"),
    error = byId("call-error");
  const save = byId("call-save"),
    retry = byId("call-retry"),
    keys = byId("call-keys");
  const defs = [
    ["card:show", "card", { title: t.exampletitle, body: t.examplebody, label: "" }, ["title", "body"]],
    [
      "calendar:events",
      "events",
      {
        title: t.events,
        month: "2028-04",
        events: "2028-04-03 | " + t.opening + "\n2028-04-21 | " + t.discussion,
      },
      ["events"],
    ],
    ["age:years", "age", { date: "2020-02-29", as_of: "2028-04-03" }, ["date"]],
    ["stats:line", "stats", {}, []],
    ["#time", "time", { format: "Y-m-d", date: "now", lang: "" }, ["format"]],
    ["#switch", "switch", { value: "live", case_live: t.yes, default: t.no }, ["value"]],
    ["#ifexist", "ifexist", { page: "guide", then: t.yes, else: t.no }, ["page"]],
    ["#ifexpr", "ifexpr", { expr: "12 > 5", then: t.yes, else: t.no }, ["expr"]],
    ["#expr", "expr", { expr: "(3 + 5) / 2" }, ["expr"]],
    ["#if", "if", { test: "1", then: t.yes, else: t.no }, ["test"]],
    ["#ifeq", "ifeq", { left: "a", right: "b", then: t.yes, else: t.no }, ["left", "right"]],
    ["#formatnum", "formatnum", { number: "1234567.80", mode: "" }, ["number"]],
    ["template", "template", {}, []],
    ["custom", "custom", {}, []],
  ];
  const groups = {};
  for (const [id, label] of defs) {
    const group = id.startsWith("#") ? "tools" : id === "template" ? "templates" : "modules";
    if (!groups[group]) {
      groups[group] = el("optgroup");
      groups[group].label = t[group];
      kind.append(groups[group]);
    }
    groups[group].append(new Option(t[label] + (id.startsWith("#") ? "  " + id : ""), id));
  }
  const current = () => defs.find((d) => d[0] === kind.value);
  const isModule = () => kind.value === "custom" || kind.value.includes(":");
  const named = () => ["template", "custom"].includes(kind.value);
  const callName = () => (named() ? name.value.trim() : kind.value);
  let base,
    from,
    to,
    source,
    trailing,
    raw,
    schema,
    pending,
    timer,
    searchTimer,
    version = 0,
    lookup = 0;
  const drafts = new Map();
  let previous;
  const button = (label, fn) => {
    const b = el("button", label);
    b.type = "button";
    b.addEventListener("click", fn);
    return b;
  };
  function row(key = "", value = "", old) {
    const pair = el("div"),
      k = el("input"),
      v = el("textarea");
    pair.className = "call-pair";
    pair.origin = old;
    k.className = "field-input call-key";
    k.value = key;
    k.placeholder = t.key;
    k.setAttribute("aria-label", t.key);
    k.setAttribute("list", "call-keys");
    v.className = "field-input";
    v.value = value;
    v.setAttribute("aria-label", key || t.value);
    const describe = () => {
      const info = schema.find((f) => f.name === k.value);
      v.rows = k.value === "events" ? 5 : Math.min(6, Math.max(1, v.value.split("\n").length));
      v.placeholder = info?.kind || (["date", "as_of"].includes(k.value) ? t.datehint : t.value);
      v.setAttribute("aria-label", k.value || t.value);
      v.setAttribute("aria-required", String(!!info?.required));
      k.title = info?.required ? t.required : t.key;
    };
    k.addEventListener("input", describe);
    describe();
    const del = button("×", () => {
      pair.remove();
      change();
    });
    del.className = "call-remove";
    del.setAttribute("aria-label", t.remove + " " + key);
    pair.append(k, v, del);
    fields.append(pair);
    return k;
  }
  function rows() {
    return Array.from(fields.children, (p) => ({
      key: p.children[0].value.trim(),
      value: p.children[1].value,
      old: p.origin,
    }));
  }
  function display(parsed) {
    fields.replaceChildren();
    trailing = parsed.comments;
    for (const f of parsed.fields) row(f.key, f.value, f);
  }
  function setMode(next) {
    if (!next) {
      const parsed = readFields(yaml.value);
      if (parsed.error) {
        report(issue(parsed));
        return;
      }
      display(parsed);
    }
    raw = next;
    byId("call-form").hidden = raw;
    yaml.hidden = !raw;
    dialog
      .querySelectorAll("[data-mode]")
      .forEach((b) => b.setAttribute("aria-pressed", String((b.dataset.mode === "yaml") === raw)));
    byId("call-help").textContent = raw
      ? t.guide
      : kind.value === "calendar:events"
        ? t.eventhint
        : kind.value === "#switch"
          ? t.casehint
          : t.fieldhint;
    change();
  }
  function setSchema(list) {
    schema = list;
    keys.replaceChildren(...list.map((f) => new Option(f.name, f.name)));
  }
  function choose(id, draft) {
    kind.value = previous = id;
    const [, , defaults, required] = current();
    const names = Object.keys(defaults);
    setSchema(draft?.schema || names.map((name) => ({ name, required: required.includes(name) })));
    byId("call-lookup").hidden = !named();
    name.value = draft?.name || "";
    name.placeholder = id === "template" ? t.search : "module:function";
    matches.replaceChildren();
    lookup++;
    yaml.value = draft?.text ?? writeFields(names.map((key) => ({ key, value: defaults[key] })));
    setMode(!!draft?.raw || !!readFields(yaml.value).error);
    if (id === "template") search();
  }
  function search() {
    const request = ++lookup,
      query = name.value.trim();
    clearTimeout(searchTimer);
    matches.replaceChildren();
    searchTimer = setTimeout(async () => {
      try {
        const res = await fetch("/api/complete?kind=template&q=" + encodeURIComponent(query));
        if (!res.ok || res.redirected) throw Error();
        const items = await res.json();
        if (request !== lookup || dialog.hidden) return;
        if (!items.length) matches.textContent = t.noresults;
        for (const item of items) {
          const select = () => {
            const parsed = readFields(yaml.value);
            if (parsed.error) return report(issue(parsed));
            name.value = item.apply;
            setSchema(item.fields || []);
            const existing = new Set(parsed.fields.map((f) => f.key));
            const extra = schema
              .filter((f) => !existing.has(f.name))
              .map((f) => ({ key: f.name, value: "" }));
            yaml.value = writeFields(
              [...parsed.fields.map((f) => ({ ...f, old: f })), ...extra],
              parsed.comments,
            );
            matches.replaceChildren();
            setMode(raw);
          };
          matches.append(button(item.detail || item.label, select));
          if (item.apply === query) {
            setSchema(item.fields || []);
            change();
          }
        }
      } catch {
        if (request === lookup) matches.textContent = t.failed;
      }
    }, 200);
  }
  const issue = (p) => t.line + " " + p.at + " · " + t[p.error] + (p.key ? " · " + p.key : "");
  function validate(parsed) {
    if (named() && !(isModule() ? moduleName : templateName).test(callName())) return t.badname;
    if (parsed.error) return issue(parsed);
    for (const f of parsed.fields) {
      if (isModule() && !/^[a-zA-Z0-9_-]{1,40}$/.test(f.key)) return issue({ ...f, error: "invalid" });
      if (
        !named() &&
        !isModule() &&
        !schema.some((x) => x.name === f.key) &&
        !(kind.value === "#switch" && f.key.startsWith("case_"))
      )
        return issue({ ...f, error: "unknown" });
    }
    const missing =
      !isModule() &&
      schema.find(
        (f) =>
          f.required &&
          !parsed.fields.some(
            (v) => v.key === f.name && (v.value.trim() || ["#if", "#ifeq", "#switch"].includes(kind.value)),
          ),
      );
    if (missing) return t.required + " · " + missing.name;
    if (
      isModule() &&
      (yaml.value.split("\n").length > 50 || new TextEncoder().encode(yaml.value).length > 16384)
    )
      return t.invalid;
    return "";
  }
  function report(msg) {
    error.hidden = !msg;
    error.textContent = msg;
    save.disabled = !!msg;
  }
  function change() {
    const request = ++version;
    clearTimeout(timer);
    pending?.abort();
    retry.hidden = true;
    if (!raw) yaml.value = writeFields(rows(), trailing);
    source = markup(callName(), isModule(), yaml.value);
    byId("call-code").textContent = source;
    const parsed = readFields(yaml.value);
    const suggestions = byId("call-suggestions");
    suggestions.replaceChildren();
    if (raw && !parsed.error) {
      for (const field of schema.filter((f) => !parsed.fields.some((v) => v.key === f.name))) {
        suggestions.append(
          button("+ " + field.name, () => {
            yaml.value += (yaml.value && !yaml.value.endsWith("\n") ? "\n" : "") + field.name + ': ""';
            yaml.focus();
            yaml.setSelectionRange(yaml.value.length - 1, yaml.value.length - 1);
            change();
          }),
        );
      }
    }
    const problem = !raw && rows().some((r) => !fieldKey.test(r.key)) ? t.invalid : validate(parsed);
    report(problem);
    output.setAttribute("aria-busy", String(!problem));
    output.textContent = problem ? "" : t.wait;
    if (problem) return;
    timer = setTimeout(async () => {
      pending = new AbortController();
      try {
        const res = await fetch("/preview?fragment=1", {
          method: "POST",
          body: new URLSearchParams({ title: "Preview", body_md: source }),
          signal: pending.signal,
        });
        if (!res.ok || res.redirected || !res.headers.get("content-type")?.includes("text/html"))
          throw Error();
        const html = await res.text();
        if (request !== version) return;
        if (html.trim()) output.innerHTML = html;
        else output.textContent = t.empty;
      } catch {
        if (request === version) {
          output.textContent = t.failed;
          retry.hidden = false;
        }
      } finally {
        if (request === version) output.setAttribute("aria-busy", "false");
      }
    }, 350);
  }
  open.hidden = false;
  open.title = open.dataset.hint;
  let scrollY = 0;
  open.onclick = () => {
    base = area.value;
    from = area.selectionStart;
    to = area.selectionEnd;
    const found = locate(base, from, to);
    if (!found && from !== to) {
      byId("call-notice").textContent = t.errorselection;
      return;
    }
    byId("call-notice").textContent = "";
    drafts.clear();
    save.textContent = found ? t.update : t.insert;
    scrollY = window.scrollY;
    dialog.hidden = false;
    document.body.classList.add("building-block");
    byId("call-heading").focus({ preventScroll: true });
    window.scrollTo(0, 0);
    if (found) {
      from = found.from;
      to = found.to;
      const id = defs.find(
        ([id]) => id === found.name && (found.module ? id.includes(":") : id.startsWith("#")),
      )?.[0];
      choose(id || (found.module ? "custom" : "template"), { name: found.name, text: found.yaml });
    } else choose("card:show");
  };
  const closeBuilder = () => {
    dialog.hidden = true;
    document.body.classList.remove("building-block");
    open.focus({ preventScroll: true });
    window.scrollTo(0, scrollY);
    version++;
    lookup++;
    pending?.abort();
    clearTimeout(timer);
    clearTimeout(searchTimer);
  };
  document.addEventListener("keydown", (event) => {
    if (!dialog.hidden && event.key === "Escape" && !event.defaultPrevented && !event.isComposing) {
      event.preventDefault();
      closeBuilder();
    }
  });
  dialog.querySelectorAll("[data-close]").forEach((b) => (b.onclick = closeBuilder));
  dialog.querySelectorAll("[data-mode]").forEach(
    (b) =>
      (b.onclick = () => {
        if (raw !== (b.dataset.mode === "yaml")) setMode(!raw);
      }),
  );
  kind.onchange = () => {
    drafts.set(previous, { name: name.value, text: yaml.value, raw, schema });
    choose(kind.value, drafts.get(kind.value));
  };
  name.oninput = () => {
    setSchema([]);
    if (kind.value === "template") search();
    change();
  };
  fields.oninput = yaml.oninput = change;
  byId("call-add").onclick = () => {
    row().focus();
    change();
  };
  retry.onclick = change;
  save.onclick = () => {
    if (area.value !== base) {
      report(t.stale);
      return;
    }
    const before = from && base[from - 1] !== "\n" ? "\n" : "";
    const after = to < base.length && base[to] !== "\n" ? "\n" : "";
    area.setRangeText(before + source + after, from, to, "end");
    closeBuilder();
    area.focus();
    area.dispatchEvent(new Event("input", { bubbles: true }));
  };
}
if (typeof document !== "undefined") {
  const dialog = document.getElementById("call-builder");
  if (dialog) mount(dialog);
}
