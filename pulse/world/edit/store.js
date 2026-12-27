// @ts-check
// Saves what the editor has, one change after the other, and notices when the file was changed by hand.

/** How often it looks whether the file is another one, and how soon it tries again. */
const LOOK_MS = 2000;

/** @param {{ state: () => any, told: (layout: any, why: string) => void, status: (text: string, isWrong?: boolean) => void, isBusy: () => boolean }} editor */
export function store({ state, told, status, isBusy }) {
  let build = "", dirty = false, saving = false;

  const read = async () => (await fetch("/world/layout", { cache: "no-store" })).json();
  /** @param {any} layout @param {string} why */
  function take(layout, why) {
    build = layout.build;
    dirty = false;
    told(layout, why);
  }

  async function save() {
    if (saving || !dirty) return;
    saving = true;
    dirty = false;
    status("Saving…");
    try {
      const answer = await fetch("/world/layout", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ build, edit: state() }) });
      if (answer.status === 409) {
        take(await read(), "world.toml was changed by hand, so that is here now. Your last change was not saved.");
      } else if (!answer.ok) {
        // It tries again, because the owner may correct the file.
        dirty = true;
        status(`Not saved: ${await answer.text()}`, true);
      } else {
        ({ build } = await answer.json());
        if (!dirty) status("Saved ✓");
      }
    } catch {
      dirty = true;
      status("Not saved yet: Pulse does not answer.", true);
    }
    saving = false;
  }

  setInterval(async () => {
    if (saving || isBusy()) return;
    if (dirty) return save();
    try {
      const layout = await read();
      if (layout.build !== build && !dirty && !saving && !isBusy()) take(layout, "world.toml was changed by hand, so that is here now.");
    } catch {
      status("Pulse does not answer.", true);
    }
  }, LOOK_MS);

  return {
    async open() { take(await read(), ""); },
    save() {
      dirty = true;
      // What came meanwhile goes as soon as this one is done.
      if (!saving) save().then(() => { if (dirty) save(); });
    },
  };
}
